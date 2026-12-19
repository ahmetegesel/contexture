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
use ctx_core::load::{select, wire, Arts, EntryForm};
use ctx_core::model::{Art, BlockKind};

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

// TC03 [the-record-r1]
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

// R6 [the-record-r8]
// LR-35 [the-record-r-njns2, modules-r-zv4ny]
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

// RA-0 [the-record-r-ftait]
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

// ---------------------------------------------------------------- reading verbs assertions

const FOLD_READ_JOURNAL: &str = "@anchor A1 1999-12-01\n\n@entry 1999-12-31-fr-01\n  ANCHOR: A1\n  WHAT: \"Kickoff: the work begins\"\n  THREAD: none\n\n@entry 1999-12-31-fr-02\n  ANCHOR: A1\n  WHAT: \"Open thread: waiting on the human\"\n  THREAD: the human's answer\n\n@entry 1999-12-31-fr-03\n  ANCHOR: A1\n  WHAT: \"A note on the approach\"\n  THREAD: none\n\n@entry 1999-12-31-fr-04\n  ANCHOR: A1\n  WHAT: \"backlog/alpha: DONE (the probe ran rc 0)\"\n  THREAD: none\n\n@entry 1999-12-31-fold-start\n  ANCHOR: A1\n  WHAT: \"FOLD START v4 fold-read\"\n  GROUP: fold\n  THREAD: none\n\n@entry 1999-12-31-batch-one\n  ANCHOR: A1\n  WHAT: \"Batch one: the kickoff and the note on the approach, the human's answer still awaited\"\n  GROUP: fr\n  THREAD: none\n  REF: \"unit#fold-read/entry/1999-12-31-fr-01\"\n  REF: \"unit#fold-read/entry/1999-12-31-fr-02\"\n  REF: \"unit#fold-read/entry/1999-12-31-fr-03\"\n  REF: \"unit#fold-read/entry/1999-12-31-fr-04\"\n  CLOSES: 1999-12-31-fr-01 1999-12-31-fr-03 (folded: consolidated)\n  CLOSES: 1999-12-31-fr-04 (folded: consolidated)\n\n@entry 1999-12-31-fold-finish\n  ANCHOR: A1\n  WHAT: \"FOLD FINISH v4 1999-12-31-fold-start batches=1 covered=3 carried=1 open threads :: coverage zero; audit clean\"\n  GROUP: fold\n  THREAD: none\n  CLOSES: 1999-12-31-fold-start (done: the v4 consolidation fold complete)\n@anchor A2 1999-12-31\n\n@entry 1999-12-31-fr-05\n  ANCHOR: A2\n  WHAT: \"A note after the fold\"\n  THREAD: none\n";

const FOLD_OPEN_JOURNAL: &str = "@anchor A1 1999-12-01\n\n@entry 1999-12-31-fo-01\n  ANCHOR: A1\n  WHAT: \"A first note\"\n  THREAD: none\n\n@entry 1999-12-31-fo-02\n  ANCHOR: A1\n  WHAT: \"A second note\"\n  THREAD: none\n\n@entry 1999-12-31-fold-open\n  ANCHOR: A1\n  WHAT: \"FOLD START v4 fold-open\"\n  GROUP: fold\n  THREAD: none\n";

fn plain_data(backlog: &str, journal: &str) -> Data {
    Data::with(vec![
        Ask::Group {
            keys: parts(),
            answer: GroupAnswer::Keys(vec![
                Some(state()),
                Some(backlog.as_bytes().to_vec()),
                Some(journal.as_bytes().to_vec()),
            ]),
        },
        Ask::RhythmInForce {
            name: None,
            answer: ctx_core::contract::RhythmInForce::Absent,
        },
    ])
}

fn entry_slugs(wire: &str) -> Vec<String> {
    let marker = "\"kind\":\"entry\",\"slug\":\"";
    let mut out = Vec::new();
    let mut rest = wire;
    while let Some(at) = rest.find(marker) {
        let after = &rest[at + marker.len()..];
        let end = after.find('"').unwrap_or(0);
        out.push(after[..end].to_string());
        rest = &after[end..];
    }
    out
}

// R-d [the-record-r-ftait]
#[test]
fn a_missing_unit_refuses_the_audit_with_session_audit_and_unit_not_found() {
    let d = Data::with(vec![Ask::Group {
        keys: parts(),
        answer: GroupAnswer::Keys(vec![None, None, None]),
    }]);
    let r = refused(ctx_core::board::decide_audit(&audit(), &d));
    assert_eq!(r.function, Function::SessionAudit);
    assert_eq!(
        r.kind,
        RefusalKind::UnitNotFound {
            unit: b"u".to_vec()
        }
    );
    assert_eq!(r.code, ERR_ENTITY_NOT_FOUND);
    assert!(
        ctx_core::board::answer_audit(&audit(), &d, &Plan::read(), &landed()).is_none(),
        "the audit answers nothing for a missing unit"
    );
    let empty = Audit {
        caller: Caller::default(),
        unit: Vec::new(),
    };
    let r = refused(ctx_core::board::decide_audit(&empty, &Data::new()));
    assert_eq!(r.function, Function::SessionAudit);
    assert_eq!(r.kind, RefusalKind::MissingUnit);
    let bad = Audit {
        caller: Caller::default(),
        unit: b"bad/unit".to_vec(),
    };
    let r = refused(ctx_core::board::decide_audit(&bad, &Data::new()));
    assert_eq!(r.function, Function::SessionAudit);
    assert_eq!(
        r.kind,
        RefusalKind::MalformedUnit {
            unit: b"bad/unit".to_vec()
        }
    );
}

// FOLD-LOAD-BOARD [the-record-r3, the-record-r-agqjp]
#[test]
fn a_folded_record_boards_and_loads_its_live_entries_only() {
    let a = ctx_core::board::answer_board(
        &board(),
        &plain_data("", FOLD_READ_JOURNAL),
        &Plan::read(),
        &landed(),
    )
    .expect("the board answers");
    let board_text = text(&a.wire());
    assert_eq!(
        entry_slugs(&board_text),
        vec![
            "1999-12-31-fr-02".to_string(),
            "1999-12-31-batch-one".to_string(),
            "1999-12-31-fold-finish".to_string(),
            "1999-12-31-fr-05".to_string(),
        ],
        "the board carries the carried thread, the consolidated entry, the finish receipt, and the later note: {board_text}"
    );
    assert!(
        board_text.contains(
            "{\"kind\":\"CLOSES\",\"targets\":[\"1999-12-31-fr-01\",\"1999-12-31-fr-03\"],\"verdict\":\"folded\",\"reason\":\"consolidated\""
        ),
        "{board_text}"
    );
    assert!(
        board_text.contains(
            "{\"kind\":\"CLOSES\",\"targets\":[\"1999-12-31-fold-start\"],\"verdict\":\"done\",\"reason\":\"the v4 consolidation fold complete\""
        ),
        "{board_text}"
    );
    assert!(
        board_text.contains(
            "{\"slug\":\"1999-12-31-fr-02\",\"anchor\":\"A1\",\"thread\":\"the human's answer\"}"
        ),
        "{board_text}"
    );

    let arts = Arts {
        state: Art::value(true, &state(), None),
        backlog: Art::value(true, b"", Some(BlockKind::Backlog)),
        knowledge: Art::absent(),
        journal: Art::value(true, FOLD_READ_JOURNAL.as_bytes(), Some(BlockKind::Journal)),
    };
    let sel = select(&arts, &[]);
    let forms: Vec<(usize, EntryForm)> = sel.entries.iter().map(|e| (e.ordinal, e.form)).collect();
    assert_eq!(
        forms,
        vec![
            (1, EntryForm::Whole),
            (2, EntryForm::Whole),
            (3, EntryForm::Whole),
            (4, EntryForm::Whole),
        ]
    );
    assert_eq!(sel.counts.older, 0);
    let load_wire = text(&wire(b"fold-read", &arts, &[]));
    assert_eq!(
        entry_slugs(&load_wire),
        vec![
            "1999-12-31-fr-02".to_string(),
            "1999-12-31-batch-one".to_string(),
            "1999-12-31-fold-finish".to_string(),
            "1999-12-31-fr-05".to_string(),
        ],
        "the load carries the same four live entries: {load_wire}"
    );
}

// FOLD-AUDIT [the-record-r-ftait]
#[test]
fn a_folded_record_audits_clean_with_the_carried_thread_in_its_tail() {
    let a = ctx_core::board::answer_audit(
        &audit(),
        &plain_data("", FOLD_READ_JOURNAL),
        &Plan::read(),
        &landed(),
    )
    .expect("the audit answers");
    match &a {
        Answer::Audited { clean, wire, .. } => {
            assert!(*clean, "the folded record audits clean");
            let w = text(wire);
            assert!(w.contains("\"clean\":true,\"findings\":[]"), "{w}");
            assert!(
                w.contains("{\"slug\":\"1999-12-31-fr-02\",\"thread\":\"the human's answer\""),
                "{w}"
            );
        }
        other => panic!("expected the audit's answer, got {other:?}"),
    }
    let open = ctx_core::board::answer_audit(
        &audit(),
        &plain_data("", FOLD_OPEN_JOURNAL),
        &Plan::read(),
        &landed(),
    )
    .expect("the audit answers");
    match open {
        Answer::Audited { clean, wire, .. } => {
            assert!(clean, "the unfinished fold audits clean");
            let w = text(&wire);
            assert!(
                w.contains("\"clean\":true,\"findings\":[],\"open_threads\":[]"),
                "{w}"
            );
        }
        other => panic!("expected the audit's answer, got {other:?}"),
    }
    let board = ctx_core::board::answer_board(
        &board(),
        &plain_data("", FOLD_OPEN_JOURNAL),
        &Plan::read(),
        &landed(),
    )
    .expect("the board answers");
    assert_eq!(
        entry_slugs(&text(&board.wire())),
        vec![
            "1999-12-31-fo-01".to_string(),
            "1999-12-31-fo-02".to_string(),
            "1999-12-31-fold-open".to_string(),
        ]
    );
}

// S1-e [the-record-r6]
// LR-35 [the-record-r-njns2, modules-r-zv4ny]
// LR-36 [the-record-r-njns2]
#[test]
fn the_board_answers_completed_none_and_absent_rhythms() {
    let parts_key = parts();
    let plain = "@anchor A1 1999-12-01\n\n@entry 1999-12-30-plain\n  ANCHOR: A1\n  WHAT: \"plain\"\n  THREAD: none\n";
    let completed = "@anchor A1 1999-12-01\n\n@entry 1999-12-30-last\n  ANCHOR: A1\n  WHAT: \"last\"\n  THREAD: none\n  RHYTHM: probe 2 CLOSE\n";
    let data_of =
        |journal: &str, name: Option<&[u8]>, answer: ctx_core::contract::RhythmInForce| -> Data {
            Data::with(vec![
                Ask::Group {
                    keys: parts_key.clone(),
                    answer: GroupAnswer::Keys(vec![
                        Some(state()),
                        Some(BACKLOG.as_bytes().to_vec()),
                        Some(journal.as_bytes().to_vec()),
                    ]),
                },
                Ask::RhythmInForce {
                    name: name.map(|n| n.to_vec()),
                    answer,
                },
            ])
        };
    // no stamp asks only the source's presence, and None answers a Present source
    let d = Data::with(vec![Ask::Group {
        keys: parts_key.clone(),
        answer: GroupAnswer::Keys(vec![
            Some(state()),
            Some(BACKLOG.as_bytes().to_vec()),
            Some(plain.as_bytes().to_vec()),
        ]),
    }]);
    assert_eq!(
        ctx_core::board::decide_board(&board(), &d),
        Decision::Lacked(Lacked::RhythmInForce { name: None })
    );
    let d = data_of(plain, None, ctx_core::contract::RhythmInForce::Present);
    assert!(matches!(
        ctx_core::board::decide_board(&board(), &d),
        Decision::Planned(_)
    ));
    let a = ctx_core::board::answer_board(&board(), &d, &Plan::read(), &landed())
        .expect("the board answers");
    match a {
        Answer::Boarded { rhythm, wire, .. } => {
            assert_eq!(rhythm, ctx_core::contract::RhythmCurrent::None);
            let w = text(&wire);
            assert!(w.ends_with(",\"rhythm\":null}"), "{w}");
        }
        other => panic!("expected the board's answer, got {other:?}"),
    }
    // an absent source answers Absent even when the record carries a stamp
    let d = data_of(
        completed,
        Some(b"probe"),
        ctx_core::contract::RhythmInForce::Absent,
    );
    let a = ctx_core::board::answer_board(&board(), &d, &Plan::read(), &landed())
        .expect("the board answers");
    match a {
        Answer::Boarded { rhythm, .. } => {
            assert_eq!(rhythm, ctx_core::contract::RhythmCurrent::Absent);
        }
        other => panic!("expected the board's answer, got {other:?}"),
    }
    // a stamp at its last step answers the completed rhythm line, next gate none
    let d = data_of(
        completed,
        Some(b"probe"),
        ctx_core::contract::RhythmInForce::Steps {
            declared: b"probe".to_vec(),
            steps: vec![
                ctx_core::contract::RhythmStep {
                    step: 1,
                    gate: b"OPEN".to_vec(),
                    outcome: b"the open gate".to_vec(),
                },
                ctx_core::contract::RhythmStep {
                    step: 2,
                    gate: b"CLOSE".to_vec(),
                    outcome: b"the close gate".to_vec(),
                },
            ],
        },
    );
    assert!(matches!(
        ctx_core::board::decide_board(&board(), &d),
        Decision::Planned(_)
    ));
    let a = ctx_core::board::answer_board(&board(), &d, &Plan::read(), &landed())
        .expect("the board answers");
    match a {
        Answer::Boarded { rhythm, wire, .. } => {
            assert_eq!(
                rhythm,
                ctx_core::contract::RhythmCurrent::At {
                    name: b"probe".to_vec(),
                    step: b"2".to_vec(),
                    gate: b"CLOSE".to_vec(),
                    entry: b"1999-12-30-last".to_vec(),
                    next: None,
                }
            );
            let w = text(&wire);
            assert!(
                w.ends_with(
                    ",\"rhythm\":{\"slug\":\"1999-12-30-last\",\"stamp\":\"probe 2 CLOSE\"}}"
                ),
                "{w}"
            );
        }
        other => panic!("expected the board's answer, got {other:?}"),
    }
}

#[test]
fn a_legacy_repeated_slug_warns_in_the_audit_and_keeps_the_record_clean() {
    let journal = "@anchor A1 1999-12-01\n\n@entry 1999-12-31-dup\n  ANCHOR: A1\n  WHAT: \"first\"\n  THREAD: none\n\n@entry 1999-12-31-closer\n  ANCHOR: A1\n  WHAT: \"closes the first\"\n  THREAD: none\n  CLOSES: 1999-12-31-dup (done: resolved)\n\n@entry 1999-12-31-dup\n  ANCHOR: A1\n  WHAT: \"second\"\n  THREAD: none\n";
    let backlog = "@task t-open\n  STATUS: TODO\n  OBJECTIVE: \"open\"\n";
    let d = data(backlog, journal);
    planned(ctx_core::board::decide_audit(&audit(), &d));
    let a = ctx_core::board::answer_audit(&audit(), &d, &Plan::read(), &landed())
        .expect("the audit answers");
    match a {
        Answer::Audited { clean, wire, .. } => {
            assert!(
                clean,
                "a legacy duplicate slug is a warning and keeps the record clean"
            );
            let w = text(&wire);
            assert!(
                w.contains("\"code\":\"LEGACY_DUPLICATE_SLUG\",\"severity\":\"warning\",\"slug\":\"1999-12-31-dup\""),
                "{w}"
            );
            assert!(w.contains("\"occurrence\":2"), "{w}");
            assert!(!w.contains("\"severity\":\"error\""), "{w}");
        }
        other => panic!("expected the audit's answer, got {other:?}"),
    }
    let art = Art::value(true, journal.as_bytes(), Some(BlockKind::Journal));
    let last = art
        .last_occurrence(b"1999-12-31-dup")
        .expect("the repeated slug's last occurrence");
    assert_eq!(art.items[last].occurrence, 2);
    assert_eq!(art.items[last].what.as_deref(), Some(&b"second"[..]));
    let first = art
        .items
        .iter()
        .position(|it| it.kind() == ctx_core::model::Kind::Entry && it.slug() == b"1999-12-31-dup")
        .expect("the first occurrence");
    assert_ne!(
        art.items[first].closed_by, 0,
        "the closer closes the earlier occurrence"
    );
}
