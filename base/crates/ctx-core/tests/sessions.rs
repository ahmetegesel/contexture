//! The session's writing verbs called with data: the stamp, the objective, and the reference
//! units, each decision with a fixed state and journal and nothing started; each answer after a
//! landing; today's refusals, plan writes, receipts and wire bytes.

#![cfg(test)]

use ctx_core::contract::{
    Anchor, Answer, Ask, Data, Decision, Entry, Function, GroupAnswer, HookPoint, Key, Lacked,
    Landing, ListAnswer, Part, Plan, ReadCall, ReadFailed, Refusal, RefusalKind, TurnSet, Unit,
    ERR_ENTITY_NOT_FOUND, ERR_INVALID_ARGUMENT, ERR_INVALID_TRANSITION, ERR_STORAGE_CORRUPT,
    ERR_STORAGE_READ, ERR_UNIT_CLOSED,
};
use ctx_core::job::{Caller, Close, Job, Objective, SetRefs, Stamp, UnitReopen};
use ctx_core::model::{anchor_json, entry_json, Art, BlockKind, Kind, State};

fn unit() -> Unit {
    Unit::new(b"u").expect("the unit")
}

fn state_bytes(status: &str, objective: &str, anchor: &str) -> Vec<u8> {
    format!("status: {status}\ncurrent_anchor: {anchor}\nobjective: \"{objective}\"\nrepos: []\n")
        .into_bytes()
}

const JOURNAL: &str = "@anchor A1 1999-12-01\n\n@entry 1999-12-09-x-completed\n  ANCHOR: A2\n  WHAT: \"backlog/x: DONE (shipped)\"\n  THREAD: none\n";

fn stamp_keys() -> Vec<Key> {
    vec![
        Key::unit_part(&unit(), &Part::state()),
        Key::unit_part(&unit(), &Part::journal()),
    ]
}

fn stamp_data(status: &str, objective: &str, anchor: &str, journal: &str) -> Data {
    Data::with(vec![Ask::Group {
        keys: stamp_keys(),
        answer: GroupAnswer::Keys(vec![
            Some(state_bytes(status, objective, anchor)),
            Some(journal.as_bytes().to_vec()),
        ]),
    }])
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

fn jstr(v: &[u8]) -> String {
    String::from_utf8_lossy(v).to_string()
}

// ---------------------------------------------------------------- stamp

fn stamp_job() -> Stamp {
    Stamp {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        date: Some(b"1999-12-31".to_vec()),
    }
}

// TC04 [the-record-r3, the-record-r21]
// TC73 [the-record-r3]
// S1-a [the-record-r1]
#[test]
fn stamp_moves_the_anchor_and_appends_its_dated_line() {
    let data = stamp_data("ACTIVE", "a unit", "A2", JOURNAL);
    let plan = planned(Job::Stamp(stamp_job()).decide(&data));
    assert_eq!(plan.writes.len(), 2);
    let state = State::from_art(&Art::value(
        true,
        plan.put(&Key::unit_part(&unit(), &Part::state()))
            .expect("the state"),
        None,
    ));
    assert_eq!(state.anchor, b"A3".to_vec());
    assert_eq!(state.objective, b"a unit".to_vec());
    let journal = Art::value(
        true,
        plan.put(&Key::unit_part(&unit(), &Part::journal()))
            .expect("the journal"),
        Some(BlockKind::Journal),
    );
    let last = journal.items.len() - 1;
    assert_eq!(journal.items[last].kind(), Kind::Anchor);
    assert_eq!(journal.items[last].anchor.as_deref(), Some(&b"A3"[..]));
    assert_eq!(
        journal.items[last].adate.as_deref(),
        Some(&b"1999-12-31"[..])
    );
    assert_eq!(plan.hooks.len(), 1);
    assert_eq!(plan.hooks[0].point, HookPoint::Stamp);
    assert_eq!(plan.hooks[0].pairs[0], (&b"CTX_UNIT"[..], b"u".to_vec()));
    assert_eq!(plan.hooks[0].pairs[1], (&b"CTX_ANCHOR"[..], b"A3".to_vec()));
    // a stamp rewrites the state canonical, keeping sed metacharacters and erasing next_action
    let tricky_state = b"status: ACTIVE\ncurrent_anchor: A2\nnext_action: \"drop me\"\nobjective: \"rewrite / & \\1 unit\"\nrepos: []\n".to_vec();
    let tricky = Data::with(vec![Ask::Group {
        keys: stamp_keys(),
        answer: GroupAnswer::Keys(vec![Some(tricky_state), Some(JOURNAL.as_bytes().to_vec())]),
    }]);
    let tricky_plan = planned(Job::Stamp(stamp_job()).decide(&tricky));
    let written = String::from_utf8_lossy(
        tricky_plan
            .put(&Key::unit_part(&unit(), &Part::state()))
            .expect("the state"),
    )
    .to_string();
    assert_eq!(
        written,
        "status: ACTIVE\ncurrent_anchor: A3\nobjective: \"rewrite / & \\1 unit\"\nrepos: []\n"
    );
    assert!(!written.contains("next_action"));
}

#[test]
fn stamp_bumps_a_bare_anchor_to_a_one_as_today() {
    let data = stamp_data("ACTIVE", "a unit", "A", JOURNAL);
    let job = Job::Stamp(stamp_job());
    let plan = planned(job.decide(&data));
    let state = State::from_art(&Art::value(
        true,
        plan.put(&Key::unit_part(&unit(), &Part::state()))
            .expect("the state"),
        None,
    ));
    assert_eq!(state.anchor, b"A1".to_vec());
    assert_eq!(plan.hooks[0].pairs[1], (&b"CTX_ANCHOR"[..], b"A1".to_vec()));
    let answer = job
        .answer(&data, &plan, &Landing::all())
        .expect("the answer");
    match answer {
        Answer::Stamped {
            previous_anchor,
            current_anchor,
            ..
        } => {
            assert_eq!(previous_anchor, b"A".to_vec());
            assert_eq!(current_anchor, b"A1".to_vec());
        }
        other => panic!("expected the stamp answer, got {other:?}"),
    }
}

// TC04 [the-record-r3, the-record-r21]
#[test]
fn stamp_answers_todays_wire_and_reads_one_answer_twice() {
    let data = stamp_data("ACTIVE", "a unit", "A2", JOURNAL);
    let job = Job::Stamp(stamp_job());
    let plan = planned(job.decide(&data));
    let landing = Landing::all();
    let answer = job.answer(&data, &plan, &landing).expect("the answer");
    let journal = Art::value(
        true,
        plan.put(&Key::unit_part(&unit(), &Part::journal()))
            .expect("the journal"),
        Some(BlockKind::Journal),
    );
    let receipt = anchor_json(&journal, journal.items.len() - 1);
    let want = format!(
        "{{\"unit\":\"u\",\"previous_anchor\":\"A2\",\"current_anchor\":\"A3\",\"receipt\":{}}}",
        jstr(&receipt)
    );
    assert_eq!(jstr(&answer.wire()), want);
    let again = job
        .answer(&data, &plan, &landing)
        .expect("the answer again");
    assert_eq!(answer.wire(), again.wire());
    assert_eq!(
        Anchor::of(&journal, journal.items.len() - 1).map(|a| a.wire()),
        Some(receipt)
    );
    assert!(job
        .answer(
            &data,
            &plan,
            &Landing {
                writes: ctx_core::contract::Landed::NotAtAll {
                    refusal: Refusal::new(
                        Function::SessionStamp,
                        ERR_STORAGE_READ,
                        RefusalKind::DateMalformed
                    )
                },
                upkeep: None,
                notice: None
            }
        )
        .is_none());
}

// TC73 [the-record-r3]
// TC52 [the-record-r9, the-record-r11]
// TC78 [the-engine-r18]
#[test]
fn stamp_refuses_todays_lines() {
    let job = |date: &[u8], u: &[u8]| Stamp {
        caller: Caller::default(),
        unit: u.to_vec(),
        date: Some(date.to_vec()),
    };
    let r = refused(Job::Stamp(job(b"1999-12-31", b"")).decide(&Data::new()));
    assert_eq!(
        (r.function, r.code),
        (Function::SessionStamp, ERR_INVALID_ARGUMENT)
    );
    assert_eq!(r.kind, RefusalKind::MissingUnit);
    let r = refused(Job::Stamp(job(b"1999-12-31", b"a b")).decide(&Data::new()));
    assert_eq!(
        r.kind,
        RefusalKind::MalformedUnit {
            unit: b"a b".to_vec()
        }
    );
    let absent = Data::with(vec![Ask::Group {
        keys: stamp_keys(),
        answer: GroupAnswer::Keys(vec![None, None]),
    }]);
    let r = refused(Job::Stamp(job(b"1999-12-31", b"u")).decide(&absent));
    assert_eq!(r.code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        r.kind,
        RefusalKind::UnitNotFound {
            unit: b"u".to_vec()
        }
    );
    let closed = stamp_data("CLOSED", "a unit", "A2", JOURNAL);
    let r = refused(Job::Stamp(job(b"1999-12-31", b"u")).decide(&closed));
    assert_eq!(r.code, ERR_UNIT_CLOSED);
    assert_eq!(
        r.kind,
        RefusalKind::UnitClosed {
            unit: b"u".to_vec()
        }
    );
    let missing = stamp_data("ACTIVE", "a unit", "A2", JOURNAL);
    let none = Stamp {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        date: None,
    };
    let r = refused(Job::Stamp(none).decide(&missing));
    assert_eq!(
        r.kind,
        RefusalKind::MissingPayloadKey {
            key: b"date".to_vec()
        }
    );
    let bad = stamp_data("ACTIVE", "a unit", "A2", JOURNAL);
    let r = refused(Job::Stamp(job(b"27-09-1999", b"u")).decide(&bad));
    assert_eq!(r.kind, RefusalKind::DateMalformed);
    let corrupt = stamp_data("ACTIVE", "a unit", "nope", JOURNAL);
    let r = refused(Job::Stamp(job(b"1999-12-31", b"u")).decide(&corrupt));
    assert_eq!(r.code, ERR_STORAGE_CORRUPT);
    assert_eq!(
        r.kind,
        RefusalKind::AnchorMalformed {
            anchor: b"nope".to_vec()
        }
    );
}

#[test]
fn stamp_asks_the_state_alone_and_then_the_journal_when_the_group_fails() {
    let failed = Data::with(vec![Ask::Group {
        keys: stamp_keys(),
        answer: GroupAnswer::Failed(ReadFailed {
            code: 2,
            line: b"store.get: error: x\n".to_vec(),
        }),
    }]);
    let d = Job::Stamp(stamp_job()).decide(&failed);
    let Decision::Lacked(Lacked::Group { keys }) = d else {
        panic!("expected the state's own group");
    };
    assert_eq!(keys, vec![stamp_keys()[0].clone()]);
    let mut data = failed;
    data.add(Ask::Group {
        keys: vec![stamp_keys()[0].clone()],
        answer: GroupAnswer::Keys(vec![Some(state_bytes("ACTIVE", "a unit", "A2"))]),
    });
    let d = Job::Stamp(stamp_job()).decide(&data);
    let Decision::Lacked(Lacked::Group { keys }) = d else {
        panic!("expected the journal's own group");
    };
    assert_eq!(keys, vec![stamp_keys()[1].clone()]);
    data.add(Ask::Group {
        keys: vec![stamp_keys()[1].clone()],
        answer: GroupAnswer::Keys(vec![Some(JOURNAL.as_bytes().to_vec())]),
    });
    let plan = planned(Job::Stamp(stamp_job()).decide(&data));
    assert_eq!(plan.writes.len(), 2);
}

#[test]
fn a_failed_read_is_the_storage_code_and_line() {
    let data = Data::with(vec![
        Ask::Group {
            keys: stamp_keys(),
            answer: GroupAnswer::Failed(ReadFailed {
                code: 127,
                line: b"driver: error: gone\n".to_vec(),
            }),
        },
        Ask::Group {
            keys: vec![stamp_keys()[0].clone()],
            answer: GroupAnswer::Failed(ReadFailed {
                code: 127,
                line: b"driver: error: gone\n".to_vec(),
            }),
        },
    ]);
    let r = refused(Job::Stamp(stamp_job()).decide(&data));
    assert_eq!(
        (r.function, r.code),
        (Function::SessionStamp, ERR_STORAGE_READ)
    );
    assert_eq!(
        r.kind,
        RefusalKind::ReadFailed {
            call: ReadCall::Get,
            code: 127,
            line: b"driver: error: gone\n".to_vec(),
        }
    );
}

// ---------------------------------------------------------------- objective

fn objective_job(objective: &[u8]) -> Job {
    Job::Objective(Objective {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        objective: Some(objective.to_vec()),
        date: Some(b"1999-12-31".to_vec()),
    })
}

// TC87 [the-record-r1, the-record-r-objv1]
#[test]
fn objective_rewrites_the_state_and_appends_its_receipt() {
    let data = stamp_data("ACTIVE", "the old wording", "A2", JOURNAL);
    let job = objective_job(b"the new wording");
    let plan = planned(job.decide(&data));
    let state = State::from_art(&Art::value(
        true,
        plan.put(&Key::unit_part(&unit(), &Part::state()))
            .expect("the state"),
        None,
    ));
    assert_eq!(state.objective, b"the new wording".to_vec());
    let journal = Art::value(
        true,
        plan.put(&Key::unit_part(&unit(), &Part::journal()))
            .expect("the journal"),
        Some(BlockKind::Journal),
    );
    let last = journal.items[journal.items.len() - 1].clone();
    assert_eq!(last.kind(), Kind::Entry);
    assert_eq!(last.slug(), b"1999-12-31-objective");
    assert_eq!(last.anchor.as_deref(), Some(&b"A2"[..]));
    assert_eq!(
        last.what.as_deref(),
        Some(&b"objective reworded from \"the old wording\" to \"the new wording\""[..])
    );
    assert_eq!(last.thread.as_deref(), Some(&b"none"[..]));
    assert!(last.closers.is_empty());
    let answer = job
        .answer(&data, &plan, &Landing::all())
        .expect("the answer");
    let receipt = entry_json(&journal, journal.items.len() - 1, false);
    let want = format!(
        "{{\"unit\":\"u\",\"previous_objective\":\"the old wording\",\"objective\":\"the new wording\",\"receipt\":{}}}",
        jstr(&receipt)
    );
    assert_eq!(jstr(&answer.wire()), want);
    assert_eq!(
        Entry::of(&journal, journal.items.len() - 1).map(|e| e.wire()),
        Some(receipt)
    );
}

// TC88 [the-record-r-objv1]
#[test]
fn a_rewording_closes_the_live_objective_receipts_oldest_first() {
    let journal = "@anchor A1 1999-12-01\n\n@entry 1999-12-02-objective\n  ANCHOR: A1\n  WHAT: \"objective reworded from \"\" to \"first\"\"\n  THREAD: none\n\n@entry 1999-12-05-objective\n  ANCHOR: A1\n  WHAT: \"objective reworded from \"first\" to \"one\"\"\n  THREAD: none\n";
    let data = stamp_data("ACTIVE", "one", "A1", journal);
    let plan = planned(objective_job(b"two").decide(&data));
    let bytes = plan
        .put(&Key::unit_part(&unit(), &Part::journal()))
        .expect("the journal")
        .to_vec();
    let text = String::from_utf8_lossy(&bytes);
    assert_eq!(
        text.matches("  CLOSES:").count(),
        1,
        "one CLOSES line for every live receipt: {text}"
    );
    assert!(
        text.contains(
            "  CLOSES: 1999-12-02-objective 1999-12-05-objective (superseded: reworded again)\n"
        ),
        "oldest first: {text}"
    );
    let art = Art::value(true, &bytes, Some(BlockKind::Journal));
    let last = art.items[art.items.len() - 1].clone();
    assert_eq!(last.slug(), b"1999-12-31-objective");
    assert_eq!(last.closers.len(), 1);
    assert_eq!(
        last.closers[0].targets,
        vec![
            b"1999-12-02-objective".to_vec(),
            b"1999-12-05-objective".to_vec()
        ]
    );
    assert_eq!(last.closers[0].verdict.as_deref(), Some(&b"superseded"[..]));
    assert_eq!(
        last.closers[0].reason.as_deref(),
        Some(&b"reworded again"[..])
    );
    for slug in [
        b"1999-12-02-objective".as_slice(),
        b"1999-12-05-objective".as_slice(),
    ] {
        let rewritten = art
            .items
            .iter()
            .find(|i| i.slug() == slug)
            .expect("the old receipt");
        assert_eq!(rewritten.closed_by, art.items.len());
    }
}

// TC87 [the-record-r1, the-record-r-objv1]
#[test]
fn a_held_same_day_objective_receipt_takes_the_suffix_one() {
    let journal = "@anchor A1 1999-12-01\n\n@entry 1999-12-31-objective\n  ANCHOR: A1\n  WHAT: \"objective reworded from \"\" to \"one\"\"\n  THREAD: none\n";
    let data = stamp_data("ACTIVE", "one", "A1", journal);
    let plan = planned(objective_job(b"two").decide(&data));
    let art = Art::value(
        true,
        plan.put(&Key::unit_part(&unit(), &Part::journal()))
            .expect("the journal"),
        Some(BlockKind::Journal),
    );
    let last = art.items[art.items.len() - 1].clone();
    assert_eq!(last.slug(), b"1999-12-31-objective-1");
    assert_eq!(last.anchor.as_deref(), Some(&b"A1"[..]));
    assert_eq!(
        last.what.as_deref(),
        Some(&b"objective reworded from \"one\" to \"two\""[..])
    );
    assert_eq!(last.closers.len(), 1);
    assert_eq!(
        last.closers[0].targets,
        vec![b"1999-12-31-objective".to_vec()]
    );
}

// TC52 [the-record-r9, the-record-r11]
// TC87 [the-record-r1, the-record-r-objv1]
// OB-b [the-record-r-objv1]
#[test]
fn objective_refuses_todays_lines() {
    let closed = stamp_data("CLOSED", "one", "A1", JOURNAL);
    let r = refused(objective_job(b"two").decide(&closed));
    assert_eq!(r.code, ERR_UNIT_CLOSED);
    let same = stamp_data("ACTIVE", "one", "A1", JOURNAL);
    let r = refused(objective_job(b"one").decide(&same));
    assert_eq!(r.code, ERR_INVALID_ARGUMENT);
    assert_eq!(r.kind, RefusalKind::ObjectiveUnchanged);
    let none = Job::Objective(Objective {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        objective: None,
        date: Some(b"1999-12-31".to_vec()),
    });
    let d = none.decide(&same);
    let r = refused(d);
    assert_eq!(
        r.kind,
        RefusalKind::MissingPayloadKey {
            key: b"objective".to_vec()
        }
    );
    let newline = objective_job(b"one\ntwo");
    let r = refused(newline.decide(&same));
    assert_eq!(
        r.kind,
        RefusalKind::TakesOneLine {
            field: ctx_core::contract::Field::Objective
        }
    );
    let cr = objective_job(b"one\rtwo");
    let r = refused(cr.decide(&same));
    assert_eq!(
        r.kind,
        RefusalKind::HoldsCarriageReturn {
            field: ctx_core::contract::Field::Objective
        }
    );
    let bad = Job::Objective(Objective {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        objective: Some(b"two".to_vec()),
        date: Some(b"27-09-1999".to_vec()),
    });
    let r = refused(bad.decide(&same));
    assert_eq!(r.kind, RefusalKind::DateMalformed);
}

// ---------------------------------------------------------------- refs

fn refs_data(states: &[(&[u8], Option<&[u8]>)]) -> Data {
    let mut asks = vec![Ask::Prefix {
        prefix: Key::new(Vec::new()),
        answer: ListAnswer::Keys(
            states
                .iter()
                .map(|(u, _)| [*u, b"/state"].concat())
                .collect(),
        ),
    }];
    for (u, state) in states {
        asks.push(Ask::Group {
            keys: vec![Key::new([*u, b"/state"].concat())],
            answer: GroupAnswer::Keys(vec![state.map(<[u8]>::to_vec)]),
        });
    }
    Data::with(asks)
}

fn refs_job(units: &[&[u8]]) -> Job {
    Job::Refs(SetRefs {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        units: units.iter().map(|u| u.to_vec()).collect(),
    })
}

// UD-10 [the-record-r1]
// TC65 [the-record-r1]
// DP-NEXT-ACTION [the-record-r1]
#[test]
fn refs_lists_the_namespace_and_sets_the_state() {
    let data = refs_data(&[
        (b"u", Some(&state_bytes("ACTIVE", "one", "A1")[..])),
        (b"v", Some(&state_bytes("ACTIVE", "two", "A1")[..])),
    ]);
    let job = refs_job(&[b"v"]);
    let plan = planned(job.decide(&data));
    assert_eq!(plan.writes.len(), 1);
    let state = State::from_art(&Art::value(
        true,
        plan.put(&Key::unit_part(&unit(), &Part::state()))
            .expect("the state"),
        None,
    ));
    assert_eq!(state.ref_sessions, Some(vec![b"v".to_vec()]));
    assert_eq!(state.objective, b"one".to_vec());
    let answer = job
        .answer(&data, &plan, &Landing::all())
        .expect("the answer");
    assert_eq!(
        jstr(&answer.wire()),
        "{\"unit\":\"u\",\"ref_sessions\":[\"v\"]}"
    );
    let clear = planned(refs_job(&[]).decide(&refs_data(&[(
        b"u",
        Some(&state_bytes("ACTIVE", "one", "A1")[..]),
    )])));
    let state = State::from_art(&Art::value(
        true,
        clear
            .put(&Key::unit_part(&unit(), &Part::state()))
            .expect("the state"),
        None,
    ));
    assert_eq!(state.ref_sessions, Some(Vec::new()));
}

#[test]
fn refs_asks_the_prefix_and_each_state_in_the_listings_order() {
    let d = Job::Refs(SetRefs {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        units: Vec::new(),
    })
    .decide(&Data::new());
    let Decision::Lacked(Lacked::Prefix { prefix }) = d else {
        panic!("expected the namespace prefix");
    };
    assert!(prefix.as_bytes().is_empty());
    let mut data = Data::with(vec![Ask::Prefix {
        prefix: Key::new(Vec::new()),
        answer: ListAnswer::Keys(vec![
            b"u/state".to_vec(),
            b"u/backlog".to_vec(),
            b"v/state".to_vec(),
            b"bad-name/state".to_vec(),
        ]),
    }]);
    let d = Job::Refs(SetRefs {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        units: Vec::new(),
    })
    .decide(&data);
    let Decision::Lacked(Lacked::Group { keys }) = d else {
        panic!("expected the first state's own group");
    };
    assert_eq!(keys, vec![Key::new(b"u/state".to_vec())]);
    data.add(Ask::Group {
        keys: keys.clone(),
        answer: GroupAnswer::Keys(vec![Some(state_bytes("ACTIVE", "one", "A1"))]),
    });
    let d = Job::Refs(SetRefs {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        units: Vec::new(),
    })
    .decide(&data);
    let Decision::Lacked(Lacked::Group { keys }) = d else {
        panic!("expected the next state's own group");
    };
    assert_eq!(keys, vec![Key::new(b"v/state".to_vec())]);
}

// TC52 [the-record-r9, the-record-r11]
// UD-10 [the-record-r1]
#[test]
fn refs_refuses_a_malformed_or_missing_unit_and_a_closed_target() {
    let data = refs_data(&[
        (b"u", Some(&state_bytes("ACTIVE", "one", "A1")[..])),
        (b"v", Some(&state_bytes("ACTIVE", "two", "A1")[..])),
    ]);
    let r = refused(refs_job(&[b"a b"]).decide(&data));
    assert_eq!(
        (r.function, r.code),
        (Function::SessionRefs, ERR_INVALID_ARGUMENT)
    );
    assert_eq!(
        r.kind,
        RefusalKind::MalformedUnit {
            unit: b"a b".to_vec()
        }
    );
    let r = refused(refs_job(&[b"v", b"nosuch"]).decide(&data));
    assert_eq!(r.code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        r.kind,
        RefusalKind::UnitNotFound {
            unit: b"nosuch".to_vec()
        }
    );
    let closed = refs_data(&[(b"u", Some(&state_bytes("CLOSED", "one", "A1")[..]))]);
    let r = refused(refs_job(&[]).decide(&closed));
    assert_eq!(r.code, ERR_UNIT_CLOSED);
    assert_eq!(
        r.kind,
        RefusalKind::UnitClosed {
            unit: b"u".to_vec()
        }
    );
}

#[test]
fn refs_writes_a_missing_target_state_from_the_default_as_today() {
    let data = refs_data(&[(b"v", Some(&state_bytes("ACTIVE", "two", "A1")[..]))]);
    let plan = planned(refs_job(&[b"v"]).decide(&data));
    let state = State::from_art(&Art::value(
        true,
        plan.put(&Key::unit_part(&unit(), &Part::state()))
            .expect("the state"),
        None,
    ));
    assert_eq!(state.status, Vec::new());
    assert_eq!(state.ref_sessions, Some(vec![b"v".to_vec()]));
}

#[test]
fn refs_answers_a_failed_listing_and_a_failed_state_read_as_refusals() {
    let data = Data::with(vec![Ask::Prefix {
        prefix: Key::new(Vec::new()),
        answer: ListAnswer::Failed(ReadFailed {
            code: 2,
            line: b"store.list: error: x\n".to_vec(),
        }),
    }]);
    let r = refused(refs_job(&[]).decide(&data));
    assert_eq!(
        r.kind,
        RefusalKind::ReadFailed {
            call: ReadCall::List,
            code: 2,
            line: b"store.list: error: x\n".to_vec(),
        }
    );
    let data = Data::with(vec![
        Ask::Prefix {
            prefix: Key::new(Vec::new()),
            answer: ListAnswer::Keys(vec![b"u/state".to_vec()]),
        },
        Ask::Group {
            keys: vec![Key::new(b"u/state".to_vec())],
            answer: GroupAnswer::Failed(ReadFailed {
                code: 2,
                line: b"store.get: error: x\n".to_vec(),
            }),
        },
    ]);
    let r = refused(refs_job(&[]).decide(&data));
    assert_eq!(
        r.kind,
        RefusalKind::ReadFailed {
            call: ReadCall::Get,
            code: 2,
            line: b"store.get: error: x\n".to_vec(),
        }
    );
}

#[test]
fn refs_refuses_the_ninetyninth_reference_unit_as_todays_dispatch_did() {
    let units: Vec<Vec<u8>> = (0..99).map(|i| format!("u{i}").into_bytes()).collect();
    let job = Job::Refs(SetRefs {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        units: units.clone(),
    });
    let r = refused(job.decide(&Data::new()));
    assert_eq!(
        (r.function, r.code),
        (Function::SessionRefs, ERR_INVALID_ARGUMENT)
    );
    assert_eq!(
        r.kind,
        RefusalKind::UnexpectedArgument {
            argument: units[98].clone()
        }
    );
}

#[test]
fn the_three_carry_their_turn_sets_and_functions() {
    let stamp = stamp_job();
    let objective = Objective {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        objective: Some(b"two".to_vec()),
        date: Some(b"1999-12-31".to_vec()),
    };
    let refs = SetRefs {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        units: vec![b"v".to_vec()],
    };
    let stamp = Job::Stamp(stamp);
    let objective = Job::Objective(objective);
    let refs = Job::Refs(refs);
    assert_eq!(stamp.turn_set(), TurnSet::Units(vec![unit()]));
    assert_eq!(objective.turn_set(), TurnSet::Units(vec![unit()]));
    assert_eq!(refs.turn_set(), TurnSet::Units(vec![unit()]));
    assert_eq!(stamp.function(), Function::SessionStamp);
    assert_eq!(objective.function(), Function::SessionObjective);
    assert_eq!(refs.function(), Function::SessionRefs);
    assert_eq!(stamp.mode(), ctx_core::job::Mode::Write);
    assert_eq!(refs.mode(), ctx_core::job::Mode::Write);
}

// ---------------------------------------------------------------- close and reopen

const BACKLOG: &str = "@task t-open\n  STATUS: TODO\n  OBJECTIVE: \"left open\"\n\n@task t-start\n  STATUS: IN_PROGRESS\n  OBJECTIVE: \"under way\"\n";

fn close_job() -> Job {
    Job::Close(Close {
        caller: Caller::default(),
        unit: b"u".to_vec(),
    })
}

fn reopen_job() -> Job {
    Job::UnitReopen(UnitReopen {
        caller: Caller::default(),
        unit: b"u".to_vec(),
    })
}

fn close_keys() -> Vec<Key> {
    vec![
        Key::unit_part(&unit(), &Part::state()),
        Key::unit_part(&unit(), &Part::backlog()),
        Key::unit_part(&unit(), &Part::journal()),
    ]
}

fn close_data(status: &str, backlog: &str, journal: &str) -> Data {
    Data::with(vec![Ask::Group {
        keys: close_keys(),
        answer: GroupAnswer::Keys(vec![
            Some(state_bytes(status, "a unit", "A1")),
            Some(backlog.as_bytes().to_vec()),
            Some(journal.as_bytes().to_vec()),
        ]),
    }])
}

fn state_only(status: &str) -> Data {
    Data::with(vec![Ask::Group {
        keys: vec![Key::unit_part(&unit(), &Part::state())],
        answer: GroupAnswer::Keys(vec![Some(state_bytes(status, "a unit", "A1"))]),
    }])
}

fn not_landed(function: Function) -> Landing {
    Landing {
        writes: ctx_core::contract::Landed::NotAtAll {
            refusal: Refusal::new(function, ERR_STORAGE_READ, RefusalKind::DateMalformed),
        },
        upkeep: None,
        notice: None,
    }
}

// TC04 [the-record-r3, the-record-r21]
#[test]
fn close_marks_the_unit_closed_with_its_open_tasks_and_audit() {
    let data = close_data("ACTIVE", BACKLOG, JOURNAL);
    let job = close_job();
    let plan = planned(job.decide(&data));
    assert_eq!(plan.writes.len(), 1);
    let state = State::from_art(&Art::value(
        true,
        plan.put(&Key::unit_part(&unit(), &Part::state()))
            .expect("the state"),
        None,
    ));
    assert_eq!(state.status, b"CLOSED".to_vec());
    assert_eq!(state.objective, b"a unit".to_vec());
    assert_eq!(plan.hooks.len(), 1);
    assert_eq!(plan.hooks[0].point, HookPoint::Close);
    assert_eq!(plan.hooks[0].pairs[0], (&b"CTX_UNIT"[..], b"u".to_vec()));
    let answer = job
        .answer(&data, &plan, &Landing::all())
        .expect("the answer");
    assert_eq!(
        jstr(&answer.wire()),
        "{\"unit\":\"u\",\"status\":\"CLOSED\",\"open_tasks\":[\"t-open\",\"t-start\"],\"audit\":{\"unit\":\"u\",\"clean\":true,\"findings\":[],\"open_threads\":[]}}"
    );
    let again = job
        .answer(&data, &plan, &Landing::all())
        .expect("the answer again");
    assert_eq!(answer.wire(), again.wire());
    assert!(job
        .answer(&data, &plan, &not_landed(Function::SessionClose))
        .is_none());
}

#[test]
fn close_carries_the_audits_findings_as_the_protocol_object() {
    let journal = "@anchor A1 1999-12-01\n\n@entry 2026-09-19-x\n  WHAT: \"an event\"\n";
    let data = close_data("ACTIVE", BACKLOG, journal);
    let job = close_job();
    let plan = planned(job.decide(&data));
    let answer = job
        .answer(&data, &plan, &Landing::all())
        .expect("the answer");
    let wire = jstr(&answer.wire());
    assert!(wire.contains("\"clean\":false"), "{wire}");
    assert!(wire.contains("\"code\":\"MISSING_THREAD\""), "{wire}");
    assert!(wire.contains("\"slug\":\"2026-09-19-x\""), "{wire}");
}

// TC66 [the-record-r21]
#[test]
fn close_refuses_the_moves_it_cannot_make() {
    let r = refused(
        Job::Close(Close {
            caller: Caller::default(),
            unit: Vec::new(),
        })
        .decide(&Data::new()),
    );
    assert_eq!(
        (r.function, r.code),
        (Function::SessionClose, ERR_INVALID_ARGUMENT)
    );
    assert_eq!(r.kind, RefusalKind::MissingUnit);
    let r = refused(
        Job::Close(Close {
            caller: Caller::default(),
            unit: b"a b".to_vec(),
        })
        .decide(&Data::new()),
    );
    assert_eq!(
        r.kind,
        RefusalKind::MalformedUnit {
            unit: b"a b".to_vec()
        }
    );
    let absent = Data::with(vec![Ask::Group {
        keys: close_keys(),
        answer: GroupAnswer::Keys(vec![None, None, None]),
    }]);
    let r = refused(close_job().decide(&absent));
    assert_eq!(r.code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        r.kind,
        RefusalKind::UnitNotFound {
            unit: b"u".to_vec()
        }
    );
    let r = refused(close_job().decide(&close_data("CLOSED", BACKLOG, JOURNAL)));
    assert_eq!(
        (r.function, r.code),
        (Function::SessionClose, ERR_INVALID_TRANSITION)
    );
    assert_eq!(
        r.kind,
        RefusalKind::UnitTransition {
            unit: b"u".to_vec(),
            status: b"CLOSED".to_vec(),
            allowed: b"ACTIVE".to_vec(),
        }
    );
}

#[test]
fn close_asks_state_backlog_and_journal_as_one_group() {
    let d = close_job().decide(&Data::new());
    let Decision::Lacked(Lacked::Group { keys }) = d else {
        panic!("expected the whole group");
    };
    assert_eq!(keys, close_keys());
    let failed = Data::with(vec![Ask::Group {
        keys: close_keys(),
        answer: GroupAnswer::Failed(ReadFailed {
            code: 2,
            line: b"store.get: error: x\n".to_vec(),
        }),
    }]);
    let d = close_job().decide(&failed);
    let Decision::Lacked(Lacked::Group { keys }) = d else {
        panic!("expected the state's own group");
    };
    assert_eq!(keys, vec![close_keys()[0].clone()]);
}

#[test]
fn reopen_marks_a_closed_unit_active() {
    let data = state_only("CLOSED");
    let job = reopen_job();
    let plan = planned(job.decide(&data));
    assert_eq!(plan.writes.len(), 1);
    assert!(plan.hooks.is_empty());
    let state = State::from_art(&Art::value(
        true,
        plan.put(&Key::unit_part(&unit(), &Part::state()))
            .expect("the state"),
        None,
    ));
    assert_eq!(state.status, b"ACTIVE".to_vec());
    let answer = job
        .answer(&data, &plan, &Landing::all())
        .expect("the answer");
    assert_eq!(
        jstr(&answer.wire()),
        "{\"unit\":\"u\",\"status\":\"ACTIVE\"}"
    );
    let again = job
        .answer(&data, &plan, &Landing::all())
        .expect("the answer again");
    assert_eq!(answer.wire(), again.wire());
    assert!(job
        .answer(&data, &plan, &not_landed(Function::SessionReopen))
        .is_none());
}

// TC66 [the-record-r21]
#[test]
fn reopen_refuses_an_active_or_missing_unit() {
    let r = refused(reopen_job().decide(&state_only("ACTIVE")));
    assert_eq!(
        (r.function, r.code),
        (Function::SessionReopen, ERR_INVALID_TRANSITION)
    );
    assert_eq!(
        r.kind,
        RefusalKind::UnitTransition {
            unit: b"u".to_vec(),
            status: b"ACTIVE".to_vec(),
            allowed: b"CLOSED".to_vec(),
        }
    );
    let absent = Data::with(vec![Ask::Group {
        keys: vec![Key::unit_part(&unit(), &Part::state())],
        answer: GroupAnswer::Keys(vec![None]),
    }]);
    let r = refused(reopen_job().decide(&absent));
    assert_eq!(r.code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        r.kind,
        RefusalKind::UnitNotFound {
            unit: b"u".to_vec()
        }
    );
    let failed = Data::with(vec![Ask::Group {
        keys: vec![Key::unit_part(&unit(), &Part::state())],
        answer: GroupAnswer::Failed(ReadFailed {
            code: 127,
            line: b"driver: error: gone\n".to_vec(),
        }),
    }]);
    let r = refused(reopen_job().decide(&failed));
    assert_eq!(
        r.kind,
        RefusalKind::ReadFailed {
            call: ReadCall::Get,
            code: 127,
            line: b"driver: error: gone\n".to_vec(),
        }
    );
}

#[test]
fn the_two_carry_their_turn_sets_and_functions() {
    let close = close_job();
    let reopen = reopen_job();
    assert_eq!(close.turn_set(), TurnSet::Units(vec![unit()]));
    assert_eq!(reopen.turn_set(), TurnSet::Units(vec![unit()]));
    assert_eq!(close.function(), Function::SessionClose);
    assert_eq!(reopen.function(), Function::SessionReopen);
    assert_eq!(close.mode(), ctx_core::job::Mode::Write);
    assert_eq!(reopen.mode(), ctx_core::job::Mode::Write);
}
