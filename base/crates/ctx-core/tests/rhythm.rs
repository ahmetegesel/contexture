//! The rhythm verbs called with data: the list's catalog answered whole, the line `ctx rhythm
//! current` decides from the last stamped entry and the rhythm its owner answers, and the show
//! verb's text, its missing and unreadable copies, and its name rule. No storage and no process.

#![cfg(test)]

use ctx_core::contract::{
    Answer, Ask, Data, Decision, Function, GroupAnswer, Key, Lacked, Part, Refusal, RefusalKind,
    RhythmCatalog, RhythmCurrent, RhythmInForce, RhythmLine, RhythmOrigin, RhythmSkip, RhythmStep,
    RhythmText, Unit,
};
use ctx_core::job::{Job, RhythmCurrent as CurrentJob, RhythmList, RhythmShow};

fn unit() -> Unit {
    Unit::new(b"u").expect("the unit")
}

fn state() -> Vec<u8> {
    b"status: ACTIVE\ncurrent_anchor: A1\nobjective: \"a unit\"\nrepos: []\n".to_vec()
}

const JOURNAL: &str = "@anchor A1 1999-12-01\n\n@entry 1999-12-30-one\n  ANCHOR: A1\n  WHAT: \"one\"\n  RHYTHM: probe 1 OPEN\n  THREAD: none\n\n@entry 1999-12-30-two\n  ANCHOR: A1\n  WHAT: \"two\"\n  RHYTHM: probe 2 CLOSE\n  THREAD: none\n\n@entry 1999-12-30-late\n  ANCHOR: A1\n  WHAT: \"late\"\n  THREAD: none\n";

fn group(state: Option<Vec<u8>>, journal: Option<Vec<u8>>) -> Ask {
    Ask::Group {
        keys: vec![
            Key::unit_part(&unit(), &Part::state()),
            Key::unit_part(&unit(), &Part::journal()),
        ],
        answer: GroupAnswer::Keys(vec![state, journal]),
    }
}

fn data() -> Data {
    Data::with(vec![group(
        Some(state()),
        Some(JOURNAL.as_bytes().to_vec()),
    )])
}

fn steps() -> RhythmInForce {
    RhythmInForce::Steps {
        declared: b"probe".to_vec(),
        steps: vec![
            RhythmStep {
                step: 1,
                gate: b"OPEN".to_vec(),
                outcome: b"the open gate".to_vec(),
            },
            RhythmStep {
                step: 2,
                gate: b"CLOSE".to_vec(),
                outcome: b"the close gate".to_vec(),
            },
            RhythmStep {
                step: 3,
                gate: b"LAND".to_vec(),
                outcome: b"the land gate".to_vec(),
            },
        ],
    }
}

fn current() -> CurrentJob {
    CurrentJob {
        caller: ctx_core::job::Caller::default(),
        unit: b"u".to_vec(),
    }
}

fn refused(d: Decision) -> Refusal {
    match d {
        Decision::Refused(r) => *r,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn current_answer(d: &Data) -> RhythmCurrent {
    let job = Job::RhythmCurrent(current());
    let p = match job.decide(d) {
        Decision::Planned(p) => p,
        other => panic!("expected a read plan, got {other:?}"),
    };
    match job.answer(d, &p, &ctx_core::contract::Landing::all()) {
        Some(Answer::RhythmCurrent { current }) => current,
        other => panic!("expected the current answer, got {other:?}"),
    }
}

#[test]
fn list_answers_the_loops_catalog_whole() {
    let catalog = RhythmCatalog {
        rhythms: vec![RhythmLine {
            name: b"probe".to_vec(),
            origin: RhythmOrigin::Workspace,
            extension_copy: true,
            builtin_copy: false,
            use_when: b"the suite needs it".to_vec(),
            activation: b"auto".to_vec(),
            defects: vec![b"no step line".to_vec()],
        }],
        skipped: vec![RhythmSkip {
            name: b"b".to_vec(),
            origin: RhythmOrigin::Extension,
            holds_rhythm: true,
        }],
    };
    let job = Job::RhythmList(RhythmList);
    assert_eq!(
        job.decide(&Data::new()),
        Decision::Lacked(Lacked::RhythmCatalog)
    );
    let mut d = Data::new();
    d.add(Ask::RhythmCatalog {
        catalog: catalog.clone(),
    });
    let p = match job.decide(&d) {
        Decision::Planned(p) => p,
        other => panic!("expected a read plan, got {other:?}"),
    };
    match job.answer(&d, &p, &ctx_core::contract::Landing::all()) {
        Some(Answer::RhythmsListed { catalog: got }) => assert_eq!(got, catalog),
        other => panic!("expected the list's answer, got {other:?}"),
    }
}

#[test]
fn current_asks_the_rhythm_in_force_once_for_the_last_stamps_name() {
    let job = Job::RhythmCurrent(current());
    let mut d = data();
    assert_eq!(
        job.decide(&d),
        Decision::Lacked(Lacked::RhythmInForce {
            name: Some(b"probe".to_vec())
        }),
        "the last stamped entry's name is asked in the record's own words after the journal"
    );
    d.add(Ask::RhythmInForce {
        name: Some(b"probe".to_vec()),
        answer: steps(),
    });
    assert!(matches!(job.decide(&d), Decision::Planned(_)));
}

#[test]
fn current_reads_in_force_at_a_step_past_a_later_unstamped_entry() {
    let mut d = data();
    d.add(Ask::RhythmInForce {
        name: Some(b"probe".to_vec()),
        answer: steps(),
    });
    assert_eq!(
        current_answer(&d),
        RhythmCurrent::At {
            name: b"probe".to_vec(),
            step: b"2".to_vec(),
            gate: b"CLOSE".to_vec(),
            entry: b"1999-12-30-two".to_vec(),
            next: Some(RhythmStep {
                step: 3,
                gate: b"LAND".to_vec(),
                outcome: b"the land gate".to_vec(),
            }),
        }
    );
}

// LR-35 [the-record-r-njns2, modules-r-zv4ny]
#[test]
fn current_reads_completed_at_the_last_step() {
    let last = "@anchor A1 1999-12-01\n\n@entry 1999-12-30-last\n  ANCHOR: A1\n  WHAT: \"last\"\n  RHYTHM: probe 3 LAND\n  THREAD: none\n";
    let mut d = Data::with(vec![group(Some(state()), Some(last.as_bytes().to_vec()))]);
    d.add(Ask::RhythmInForce {
        name: Some(b"probe".to_vec()),
        answer: steps(),
    });
    assert_eq!(
        current_answer(&d),
        RhythmCurrent::At {
            name: b"probe".to_vec(),
            step: b"3".to_vec(),
            gate: b"LAND".to_vec(),
            entry: b"1999-12-30-last".to_vec(),
            next: None,
        }
    );
}

// LR-35 [the-record-r-njns2, modules-r-zv4ny]
// LR-36 [the-record-r-njns2]
#[test]
fn current_reads_none_without_a_stamp_and_absent_without_a_source() {
    let mut none = Data::with(vec![group(
        Some(state()),
        Some(b"@anchor A1 1999-12-01\n".to_vec()),
    )]);
    assert_eq!(
        Job::RhythmCurrent(current()).decide(&none),
        Decision::Lacked(Lacked::RhythmInForce { name: None }),
        "no stamp asks only whether a rhythm source is present"
    );
    none.add(Ask::RhythmInForce {
        name: None,
        answer: RhythmInForce::Present,
    });
    assert_eq!(current_answer(&none), RhythmCurrent::None);
    let mut absent = Data::with(vec![group(
        Some(state()),
        Some(b"@anchor A1 1999-12-01\n".to_vec()),
    )]);
    absent.add(Ask::RhythmInForce {
        name: None,
        answer: RhythmInForce::Absent,
    });
    assert_eq!(current_answer(&absent), RhythmCurrent::Absent);
    assert_eq!(
        Job::RhythmCurrent(current()).decide(&absent),
        Decision::Planned(ctx_core::contract::Plan::read()),
        "no rhythm file is asked when no source is present"
    );
}

// LR-30 [modules-r-zv4ny]
#[test]
fn current_reads_stale_for_a_changed_gate_a_missing_rhythm_and_a_legacy_stamp() {
    let mut changed = data();
    let mut other = steps();
    if let RhythmInForce::Steps { steps, .. } = &mut other {
        steps[1].gate = b"SHUT".to_vec();
    }
    changed.add(Ask::RhythmInForce {
        name: Some(b"probe".to_vec()),
        answer: other,
    });
    assert_eq!(
        current_answer(&changed),
        RhythmCurrent::Stale {
            stamp: b"probe 2 CLOSE".to_vec(),
            entry: b"1999-12-30-two".to_vec(),
            first: b"probe".to_vec(),
        }
    );
    let mut gone = data();
    gone.add(Ask::RhythmInForce {
        name: Some(b"probe".to_vec()),
        answer: RhythmInForce::Missing,
    });
    assert!(matches!(current_answer(&gone), RhythmCurrent::Stale { .. }));
    let legacy = "@anchor A1 1999-12-01\n\n@entry 1999-12-30-old\n  ANCHOR: A1\n  WHAT: \"old\"\n  RHYTHM: oldwork\n  THREAD: none\n";
    let mut d = Data::with(vec![group(Some(state()), Some(legacy.as_bytes().to_vec()))]);
    assert_eq!(
        Job::RhythmCurrent(current()).decide(&d),
        Decision::Lacked(Lacked::RhythmInForce { name: None }),
        "a stamp outside the three-word shape asks only the source's presence"
    );
    d.add(Ask::RhythmInForce {
        name: None,
        answer: RhythmInForce::Present,
    });
    assert_eq!(
        current_answer(&d),
        RhythmCurrent::Stale {
            stamp: b"oldwork".to_vec(),
            entry: b"1999-12-30-old".to_vec(),
            first: b"oldwork".to_vec(),
        }
    );
    assert_eq!(
        Job::RhythmCurrent(current()).decide(&d),
        Decision::Planned(ctx_core::contract::Plan::read()),
        "a stamp outside the three-word shape asks no rhythm"
    );
}

// LR-31 [modules-r-zv4ny]
#[test]
fn current_refuses_a_missing_unit_with_the_entry_listings_own_function() {
    let d = Data::with(vec![group(None, None)]);
    let r = refused(Job::RhythmCurrent(current()).decide(&d));
    assert_eq!(r.function, Function::EntryList);
    assert_eq!(
        r.kind,
        RefusalKind::UnitNotFound {
            unit: b"u".to_vec()
        }
    );
}

// LR-31 [modules-r-zv4ny]
#[test]
fn current_refuses_a_malformed_unit_before_any_read() {
    for bad in [&b"bad unit"[..], b""] {
        let job = Job::RhythmCurrent(CurrentJob {
            caller: ctx_core::job::Caller::default(),
            unit: bad.to_vec(),
        });
        let r = refused(job.decide(&Data::new()));
        assert_eq!(r.function, Function::EntryList);
        assert_eq!(r.code, ctx_core::contract::ERR_INVALID_ARGUMENT);
        assert_eq!(r.kind, RefusalKind::MalformedUnit { unit: bad.to_vec() });
    }
}

#[test]
fn current_refuses_a_failed_group_as_the_storages_read() {
    let keys = vec![
        Key::unit_part(&unit(), &Part::state()),
        Key::unit_part(&unit(), &Part::journal()),
    ];
    let mut d = Data::with(vec![Ask::Group {
        keys,
        answer: GroupAnswer::Failed(ctx_core::contract::ReadFailed {
            code: 2,
            line: b"store.get: error: cannot read key 'u/state' (ERR_STORAGE_READ)\n".to_vec(),
        }),
    }]);
    // the group failed, so the core asks the state alone, as today's fallback did
    d.add(Ask::Group {
        keys: vec![Key::unit_part(&unit(), &Part::state())],
        answer: GroupAnswer::Failed(ctx_core::contract::ReadFailed {
            code: 2,
            line: b"store.get: error: cannot read key 'u/state' (ERR_STORAGE_READ)\n".to_vec(),
        }),
    });
    let r = refused(Job::RhythmCurrent(current()).decide(&d));
    assert_eq!(r.function, Function::EntryList);
    assert!(matches!(r.kind, RefusalKind::ReadFailed { code: 2, .. }));
}

fn show(name: &[u8]) -> Job {
    Job::RhythmShow(RhythmShow {
        caller: ctx_core::job::Caller::default(),
        name: name.to_vec(),
    })
}

// LR-39 [modules-r-w86c2]
#[test]
fn show_answers_the_effective_text_and_refuses_a_missing_copy() {
    let job = show(b"probe");
    assert_eq!(
        job.decide(&Data::new()),
        Decision::Lacked(Lacked::RhythmText {
            name: b"probe".to_vec()
        })
    );
    let mut d = Data::new();
    d.add(Ask::RhythmText {
        name: b"probe".to_vec(),
        text: RhythmText::Text(b"@rhythm probe\n  1. GO: the gate\n".to_vec()),
    });
    let p = match job.decide(&d) {
        Decision::Planned(p) => p,
        other => panic!("expected a read plan, got {other:?}"),
    };
    match job.answer(&d, &p, &ctx_core::contract::Landing::all()) {
        Some(Answer::RhythmShown { name, body }) => {
            assert_eq!(name, b"probe".to_vec());
            assert_eq!(body, b"@rhythm probe\n  1. GO: the gate\n".to_vec());
        }
        other => panic!("expected the show answer, got {other:?}"),
    }
    let mut missing = Data::new();
    missing.add(Ask::RhythmText {
        name: b"probe".to_vec(),
        text: RhythmText::Missing,
    });
    let r = refused(job.decide(&missing));
    assert_eq!(r.function, Function::RhythmShow);
    assert_eq!(
        r.kind,
        RefusalKind::NoSuchRhythm {
            name: b"probe".to_vec()
        }
    );
}

#[test]
fn show_answers_an_unreadable_copy_for_the_apps_silent_second_class() {
    let job = show(b"probe");
    let mut d = Data::new();
    d.add(Ask::RhythmText {
        name: b"probe".to_vec(),
        text: RhythmText::Unreadable,
    });
    let p = match job.decide(&d) {
        Decision::Planned(p) => p,
        other => panic!("expected a read plan, got {other:?}"),
    };
    assert!(matches!(
        job.answer(&d, &p, &ctx_core::contract::Landing::all()),
        Some(Answer::RhythmUnreadable { .. })
    ));
}

// LR-40 [modules-r-w86c2]
// LR-41 [modules-r-w86c2]
// LR-42 [modules-r-w86c2]
#[test]
fn show_refuses_a_malformed_name_before_any_read() {
    for name in [&b"../x"[..], b".hidden", b"a/b"] {
        let r = refused(show(name).decide(&Data::new()));
        assert_eq!(r.function, Function::RhythmShow);
        assert_eq!(
            r.kind,
            RefusalKind::RhythmShowName {
                name: name.to_vec()
            }
        );
    }
}
