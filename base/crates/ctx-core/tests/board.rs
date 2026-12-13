//! The board and the audit called with data: each decides from a fetched round and answers in the
//! record's data protocol bytes; the audit's answer says whether the record was clean. A fixed
//! state, backlog, and journal, no storage and no process.

#![cfg(test)]

use ctx_core::contract::{
    Answer, Ask, Data, Decision, Function, GroupAnswer, Key, Lacked, Landed, Landing, Part, Plan,
    ReadCall, ReadFailed, Refusal, RefusalKind, TurnSet, Unit, ERR_ENTITY_NOT_FOUND,
    ERR_INVALID_ARGUMENT, ERR_STORAGE_READ,
};
use ctx_core::job::{Audit, Board, Caller, Job, Mode};

fn unit() -> Unit {
    Unit::new(b"u").expect("the unit")
}

fn state() -> Vec<u8> {
    b"status: ACTIVE\ncurrent_anchor: A2\nobjective: \"a unit\"\nrepos: []\n".to_vec()
}

const BACKLOG: &str = "# tasks\n\n@task t-open\n  STATUS: TODO\n  OBJECTIVE: \"the open task\"\n\n@task t-done\n  STATUS: DONE\n  OBJECTIVE: \"the done task\"\n\n@task t-running\n  STATUS: IN_PROGRESS\n  OBJECTIVE: \"the running task\"\n";

const JOURNAL: &str = "@anchor A1 1999-12-01\n\n@entry 1999-12-30-alpha\n  ANCHOR: A1\n  WHAT: \"alpha\"\n  THREAD: none\n\n@entry 1999-12-30-done\n  ANCHOR: A1\n  WHAT: \"backlog/t-done: DONE (shipped)\"\n  THREAD: none\n\n@entry 1999-12-31-beta\n  ANCHOR: A1\n  WHAT: \"beta\"\n  THREAD: the human's answer\n\n@entry 1999-12-31-gamma\n  ANCHOR: A1\n  WHAT: \"gamma\"\n  THREAD: none\n  RHYTHM: probe 1 DECIDE\n";

const DANGLING: &str = "\n@entry 1999-12-31-bad\n  ANCHOR: A1\n  WHAT: \"a bad closer\"\n  THREAD: none\n  CLOSES: 1999-01-01-nonexistent (done: nothing)\n";

fn parts() -> Vec<Key> {
    vec![
        Key::unit_part(&unit(), &Part::state()),
        Key::unit_part(&unit(), &Part::backlog()),
        Key::unit_part(&unit(), &Part::journal()),
    ]
}

fn rhythm_answer() -> ctx_core::contract::RhythmInForce {
    ctx_core::contract::RhythmInForce::Steps {
        declared: b"probe".to_vec(),
        steps: vec![ctx_core::contract::RhythmStep {
            step: 1,
            gate: b"DECIDE".to_vec(),
            outcome: b"the human's verdict".to_vec(),
        }],
    }
}

fn rhythm_ask() -> Ask {
    Ask::RhythmInForce {
        name: Some(b"probe".to_vec()),
        answer: rhythm_answer(),
    }
}

fn data(backlog: &str, journal: &str) -> Data {
    Data::with(vec![
        Ask::Group {
            keys: parts(),
            answer: GroupAnswer::Keys(vec![
                Some(state()),
                Some(backlog.as_bytes().to_vec()),
                Some(journal.as_bytes().to_vec()),
            ]),
        },
        rhythm_ask(),
    ])
}

fn board() -> Board {
    Board {
        caller: Caller::default(),
        unit: b"u".to_vec(),
    }
}

fn audit() -> Audit {
    Audit {
        caller: Caller::default(),
        unit: b"u".to_vec(),
    }
}

fn planned(d: Decision) -> Plan {
    match d {
        Decision::Planned(p) => p,
        other => panic!("expected a plan, got {other:?}"),
    }
}

fn refused(d: Decision) -> Refusal {
    match d {
        Decision::Refused(r) => *r,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn landed() -> Landing {
    Landing {
        writes: Landed::All,
        upkeep: None,
        notice: None,
    }
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).to_string()
}

#[test]
fn the_board_decides_a_read_with_no_write_and_no_hook() {
    let p = planned(ctx_core::board::decide_board(
        &board(),
        &data(BACKLOG, JOURNAL),
    ));
    assert!(p.writes.is_empty(), "the board writes nothing");
    assert!(p.hooks.is_empty(), "the board tells no hook");
    assert!(p.upkeep.is_none());
}

#[test]
fn the_board_answers_the_live_entries_the_open_tasks_the_threads_and_the_rhythm() {
    let a =
        ctx_core::board::answer_board(&board(), &data(BACKLOG, JOURNAL), &Plan::read(), &landed())
            .expect("the board answers");
    assert_eq!(Some(Mode::Read), Some(Job::Board(board()).mode()));
    let Answer::Boarded {
        rhythm: current, ..
    } = &a
    else {
        panic!("expected the board's answer, got {a:?}");
    };
    assert!(matches!(
        current,
        ctx_core::contract::RhythmCurrent::At { name, step, gate, entry, next: None }
            if name.as_slice() == b"probe"
                && step.as_slice() == b"1"
                && gate.as_slice() == b"DECIDE"
                && entry.as_slice() == b"1999-12-31-gamma"
    ));
    let wire = a.wire();
    let w = text(&wire);
    assert!(
        w.starts_with("{\"unit\":\"u\",\"backlog_present\":true,\"live\":["),
        "{w}"
    );
    for slug in [
        "1999-12-30-alpha",
        "1999-12-30-done",
        "1999-12-31-beta",
        "1999-12-31-gamma",
    ] {
        assert!(w.contains(slug), "the live entry {slug} is on the board");
    }
    assert!(
        w.contains("],\"open_tasks\":[\"t-open\",\"t-running\"],\"open_threads\":["),
        "{w}"
    );
    assert!(
        w.contains(
            "{\"slug\":\"1999-12-31-beta\",\"anchor\":\"A1\",\"thread\":\"the human's answer\"}"
        ),
        "{w}"
    );
    assert!(
        w.ends_with("],\"rhythm\":{\"slug\":\"1999-12-31-gamma\",\"stamp\":\"probe 1 DECIDE\"}}"),
        "{w}"
    );
}

#[test]
fn the_audit_answers_clean_over_a_clean_journal() {
    let a =
        ctx_core::board::answer_audit(&audit(), &data(BACKLOG, JOURNAL), &Plan::read(), &landed())
            .expect("the audit answers");
    match a {
        Answer::Audited { clean, wire, .. } => {
            assert!(clean, "a clean journal answers clean");
            assert_eq!(
                text(&wire),
                "{\"unit\":\"u\",\"clean\":true,\"findings\":[],\"open_threads\":[{\"slug\":\"1999-12-31-beta\",\"thread\":\"the human's answer\",\"line\":16}]}"
            );
        }
        other => panic!("expected the audit's answer, got {other:?}"),
    }
}

#[test]
fn the_audit_answers_unclean_over_a_dangling_closer() {
    let journal = format!("{JOURNAL}{DANGLING}");
    let a =
        ctx_core::board::answer_audit(&audit(), &data(BACKLOG, &journal), &Plan::read(), &landed())
            .expect("the audit answers");
    match a {
        Answer::Audited { clean, wire, .. } => {
            assert!(!clean, "a dangling closer is an error finding");
            let w = text(&wire);
            assert!(w.contains("\"clean\":false"), "{w}");
            assert!(w.contains("\"code\":\"DANGLING_CLOSER\""), "{w}");
            assert!(w.contains("1999-01-01-nonexistent"), "{w}");
        }
        other => panic!("expected the audit's answer, got {other:?}"),
    }
}

#[test]
fn a_unit_the_store_lacks_is_a_refusal_after_the_smaller_asks() {
    let d = Data::with(vec![Ask::Group {
        keys: parts(),
        answer: GroupAnswer::Keys(vec![None, None, None]),
    }]);
    let r = refused(ctx_core::board::decide_board(&board(), &d));
    assert_eq!(r.function, Function::SessionBoard);
    assert_eq!(
        r.kind,
        RefusalKind::UnitNotFound {
            unit: b"u".to_vec()
        }
    );
    assert_eq!(r.code, ERR_ENTITY_NOT_FOUND);
}

#[test]
fn a_unit_without_a_journal_is_refused_with_todays_kind() {
    let d = Data::with(vec![Ask::Group {
        keys: parts(),
        answer: GroupAnswer::Keys(vec![Some(state()), Some(BACKLOG.as_bytes().to_vec()), None]),
    }]);
    let r = refused(ctx_core::board::decide_board(&board(), &d));
    assert_eq!(
        r.kind,
        RefusalKind::JournalMissing {
            unit: b"u".to_vec()
        }
    );
    assert_eq!(r.code, ERR_ENTITY_NOT_FOUND);
}

#[test]
fn an_empty_unit_and_a_malformed_one_refuse_before_any_read() {
    let empty = Board {
        caller: Caller::default(),
        unit: Vec::new(),
    };
    let r = refused(ctx_core::board::decide_board(&empty, &Data::new()));
    assert_eq!(r.kind, RefusalKind::MissingUnit);
    assert_eq!(r.code, ERR_INVALID_ARGUMENT);
    let bad = Board {
        caller: Caller::default(),
        unit: b"bad/unit".to_vec(),
    };
    let r = refused(ctx_core::board::decide_board(&bad, &Data::new()));
    assert_eq!(
        r.kind,
        RefusalKind::MalformedUnit {
            unit: b"bad/unit".to_vec()
        }
    );
    assert_eq!(r.code, ERR_INVALID_ARGUMENT);
}

#[test]
fn a_failed_group_falls_back_to_the_state_and_then_each_part_alone() {
    let singles = vec![
        (vec![Key::unit_part(&unit(), &Part::state())], Some(state())),
        (
            vec![Key::unit_part(&unit(), &Part::backlog())],
            Some(BACKLOG.as_bytes().to_vec()),
        ),
        (
            vec![Key::unit_part(&unit(), &Part::journal())],
            Some(JOURNAL.as_bytes().to_vec()),
        ),
    ];
    let mut asks = vec![Ask::Group {
        keys: parts(),
        answer: GroupAnswer::Failed(ReadFailed {
            code: 2,
            line: b"store.get: error: the storage layer read failed (ERR_STORAGE_READ)\n".to_vec(),
        }),
    }];
    for (keys, value) in singles {
        asks.push(Ask::Group {
            keys,
            answer: GroupAnswer::Keys(vec![value]),
        });
    }
    asks.push(rhythm_ask());
    let d = Data::with(asks);
    let p = planned(ctx_core::board::decide_board(&board(), &d));
    assert!(p.writes.is_empty());
    // the group, the state alone, the backlog alone, the journal alone: today's calls, in order
    let asked: Vec<Vec<Key>> = d
        .asks()
        .iter()
        .filter_map(|a| match a {
            Ask::Group { keys, .. } => Some(keys.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(asked.len(), 4, "the group and the three smaller asks");
    assert_eq!(asked[1].len(), 1, "the state alone");
    assert_eq!(
        asked[1][0],
        Key::unit_part(&unit(), &Part::state()),
        "the state is asked first, before an unreadable part"
    );
}

#[test]
fn a_failed_state_read_is_a_storage_refusal_never_an_absent_unit() {
    let failed = || {
        GroupAnswer::Failed(ReadFailed {
            code: 2,
            line: b"store.get: error: the storage layer read failed (ERR_STORAGE_READ)\n".to_vec(),
        })
    };
    let d = Data::with(vec![
        Ask::Group {
            keys: parts(),
            answer: failed(),
        },
        Ask::Group {
            keys: vec![Key::unit_part(&unit(), &Part::state())],
            answer: failed(),
        },
    ]);
    let r = refused(ctx_core::board::decide_audit(&audit(), &d));
    assert_eq!(r.function, Function::SessionAudit);
    match &r.kind {
        RefusalKind::ReadFailed { call, code, line } => {
            assert_eq!(*call, ReadCall::Get);
            assert_eq!(*code, 2);
            assert!(
                text(line).contains("ERR_STORAGE_READ"),
                "the storage's line rides"
            );
        }
        other => panic!("expected a read failure, got {other:?}"),
    }
    assert_eq!(r.code, ERR_STORAGE_READ);
}

#[test]
fn a_read_job_names_its_unit_and_takes_no_turn() {
    assert_eq!(Job::Board(board()).mode(), Mode::Read);
    assert_eq!(Job::Audit(audit()).mode(), Mode::Read);
    assert_eq!(Job::Board(board()).function().name(), b"session.board");
    assert_eq!(Job::Audit(audit()).function().name(), b"session.audit");
    // the set is the core's computation; the loop takes it only for a write, so a read takes none
    assert_eq!(Job::Board(board()).turn_set(), TurnSet::Units(vec![unit()]));
    assert_eq!(Job::Audit(audit()).turn_set(), TurnSet::Units(vec![unit()]));
}

#[test]
fn the_unfetched_decision_asks_the_group() {
    let d = Data::new();
    match ctx_core::board::decide_board(&board(), &d) {
        Decision::Lacked(Lacked::Group { keys }) => assert_eq!(keys, parts()),
        other => panic!("expected the group's lack, got {other:?}"),
    }
}
