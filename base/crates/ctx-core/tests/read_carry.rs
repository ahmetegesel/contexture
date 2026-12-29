//! The failed-read carriers: one key's read state, the record family's value and declaration
//! carries, the address and rhythm failure answers, and the lack's own words.

#![cfg(test)]

use ctx_core::contract::{
    Ask, Data, DataCall, Decision, Function, GroupAnswer, Key, Lacked, ListAnswer, ReadCall,
    ReadFailed, ReadFailure, Ref, Refusal, RefusalKind, RhythmInForce, ValueRead, ERR_STORAGE_READ,
};
use ctx_core::job::{Caller, Job, RhythmCurrent, RhythmList, RhythmShow};
use ctx_core::refs::RefCheck;
use ctx_core::unit_records::{need_decl, need_prefix, need_value, read_decl, DeclGap};

fn key(s: &str) -> Key {
    Key::new(s.as_bytes().to_vec())
}

fn failed(code: i32, line: &str) -> ReadFailed {
    ReadFailed {
        code,
        line: line.as_bytes().to_vec(),
    }
}

fn storage_line() -> ReadFailed {
    failed(2, "store.get: error: driver refused (ERR_STORAGE_READ)\n")
}

fn refused(d: Decision) -> Refusal {
    match d {
        Decision::Refused(r) => *r,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[test]
fn value_read_tells_unanswered_absent_value_and_failure_apart() {
    assert_eq!(Data::new().value_state(&key("k")), ValueRead::Unanswered);
    let value = b"v".to_vec();
    let d = Data::with(vec![Ask::Group {
        keys: vec![key("k")],
        answer: GroupAnswer::Keys(vec![Some(value.clone())]),
    }]);
    assert_eq!(d.value_state(&key("k")), ValueRead::Value(b"v"));
    let absent = Data::with(vec![Ask::Group {
        keys: vec![key("k")],
        answer: GroupAnswer::Keys(vec![None]),
    }]);
    assert_eq!(absent.value_state(&key("k")), ValueRead::Absent);
    let f = storage_line();
    let failed_data = Data::with(vec![Ask::Group {
        keys: vec![key("k")],
        answer: GroupAnswer::Failed(f.clone()),
    }]);
    assert_eq!(failed_data.value_state(&key("k")), ValueRead::Failed(&f));
    // a later successful group for the same key answers the value; with no success the first
    // failed group is the failure
    let recovered = Data::with(vec![
        Ask::Group {
            keys: vec![key("k")],
            answer: GroupAnswer::Failed(f.clone()),
        },
        Ask::Group {
            keys: vec![key("k")],
            answer: GroupAnswer::Keys(vec![Some(value)]),
        },
    ]);
    assert_eq!(recovered.value_state(&key("k")), ValueRead::Value(b"v"));
    let first = failed(2, "store.get: error: first\n");
    let second = failed(127, "driver: error: second\n");
    let two_failed = Data::with(vec![
        Ask::Group {
            keys: vec![key("k")],
            answer: GroupAnswer::Failed(first.clone()),
        },
        Ask::Group {
            keys: vec![key("k")],
            answer: GroupAnswer::Failed(second),
        },
    ]);
    assert_eq!(two_failed.value_state(&key("k")), ValueRead::Failed(&first));
}

#[test]
fn need_value_carries_each_read_state_under_the_function() {
    let function = Function::RecordLoad;
    assert_eq!(
        need_value(&Data::new(), b"k", function),
        Err(Decision::Lacked(Lacked::Group {
            keys: vec![key("k")]
        }))
    );
    let value = Data::with(vec![Ask::Group {
        keys: vec![key("k")],
        answer: GroupAnswer::Keys(vec![Some(b"v".to_vec())]),
    }]);
    assert_eq!(need_value(&value, b"k", function), Ok(Some(b"v".to_vec())));
    let absent = Data::with(vec![Ask::Group {
        keys: vec![key("k")],
        answer: GroupAnswer::Keys(vec![None]),
    }]);
    assert_eq!(need_value(&absent, b"k", function), Ok(None));
    let f = storage_line();
    let failed_data = Data::with(vec![Ask::Group {
        keys: vec![key("k")],
        answer: GroupAnswer::Failed(f.clone()),
    }]);
    let r = need_value(&failed_data, b"k", function)
        .err()
        .map(refused_decision)
        .expect("the refusal");
    assert_eq!(r.function, function);
    assert_eq!(r.code, ERR_STORAGE_READ);
    assert_eq!(
        r.kind,
        RefusalKind::ReadFailed {
            call: ReadCall::Get,
            code: f.code,
            line: f.line.clone(),
        }
    );
}

fn refused_decision(d: Decision) -> Refusal {
    match d {
        Decision::Refused(r) => *r,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[test]
fn read_decl_and_need_decl_carry_a_failed_group() {
    let f = storage_line();
    let k = key("_decl/unit/unit");
    let d = Data::with(vec![Ask::Group {
        keys: vec![k],
        answer: GroupAnswer::Failed(f.clone()),
    }]);
    assert_eq!(
        read_decl(&d, b"unit", b"_decl/unit/unit"),
        Err(DeclGap::Failed(f.clone()))
    );
    let decision = need_decl(
        &d,
        b"unit",
        &[b"unit", b"unit"],
        Function::RecordLoad,
        b"load",
    )
    .expect_err("the failed declaration");
    let r = refused_decision(decision);
    assert_eq!(r.function, Function::RecordLoad);
    assert_eq!(r.code, ERR_STORAGE_READ);
    assert_eq!(
        r.kind,
        RefusalKind::ReadFailed {
            call: ReadCall::Get,
            code: f.code,
            line: f.line.clone(),
        }
    );
}

#[test]
fn prefix_and_listed_group_failures_carry_under_the_function() {
    let f = storage_line();
    let prefix = key("u/scope/");
    let d = Data::with(vec![Ask::Prefix {
        prefix: prefix.clone(),
        answer: ListAnswer::Failed(f.clone()),
    }]);
    let r = refused_decision(
        need_prefix(&d, b"u/scope/", Function::RecordLoad, b"load").expect_err("the failure"),
    );
    assert_eq!(r.function, Function::RecordLoad);
    assert_eq!(
        r.kind,
        RefusalKind::ReadFailed {
            call: ReadCall::List,
            code: f.code,
            line: f.line.clone(),
        }
    );
    let d = Data::with(vec![Ask::Group {
        keys: vec![key("u/a")],
        answer: GroupAnswer::Failed(f.clone()),
    }]);
    let r = refused_decision(
        ctx_core::unit_records::fetch_listed(&d, &[b"u/a".to_vec()], Function::RecordLoad, b"load")
            .expect_err("the failure"),
    );
    assert_eq!(r.function, Function::RecordLoad);
    assert_eq!(
        r.kind,
        RefusalKind::ReadFailed {
            call: ReadCall::Get,
            code: f.code,
            line: f.line.clone(),
        }
    );
    let d = Data::with(vec![Ask::Prefix {
        prefix: key(""),
        answer: ListAnswer::Failed(f.clone()),
    }]);
    let r = refused_decision(
        ctx_core::unit_records::referrers_ensure(&d, Function::RecordLoad, b"load")
            .expect_err("the failure"),
    );
    assert_eq!(
        r.kind,
        RefusalKind::ReadFailed {
            call: ReadCall::List,
            code: f.code,
            line: f.line.clone(),
        }
    );
    let d = Data::with(vec![
        Ask::Prefix {
            prefix: key(""),
            answer: ListAnswer::Keys(vec![b"u/a".to_vec()]),
        },
        Ask::Group {
            keys: vec![key("u/a")],
            answer: GroupAnswer::Failed(f.clone()),
        },
    ]);
    let r = refused_decision(
        ctx_core::unit_records::referrers_ensure(&d, Function::RecordLoad, b"load")
            .expect_err("the failure"),
    );
    assert_eq!(
        r.kind,
        RefusalKind::ReadFailed {
            call: ReadCall::Get,
            code: f.code,
            line: f.line.clone(),
        }
    );
}

#[test]
fn address_probe_failure_is_carried_by_the_reference_checks() {
    let f = storage_line();
    let rf = Ref::new(b"unit#u/task/t").expect("the address");
    let d = Data::with(vec![Ask::Address {
        address: rf.clone(),
        answer: Err(ReadFailure {
            call: ReadCall::Get,
            failed: f.clone(),
        }),
    }]);
    let r = refused_decision(
        ctx_core::unit_records::check_address_ref(
            &d,
            b"unit#u/task/t",
            Function::RecordLoad,
            b"load",
            b"--ref",
            b"fix",
        )
        .expect_err("the failed probe"),
    );
    assert_eq!(r.function, Function::RecordLoad);
    assert_eq!(
        r.kind,
        RefusalKind::ReadFailed {
            call: ReadCall::Get,
            code: f.code,
            line: f.line.clone(),
        }
    );
    let check = RefCheck {
        label: b"finding".to_vec(),
        unit: b"u".to_vec(),
        values: vec![b"unit#u/task/t".to_vec()],
        shape: false,
        walk: true,
    };
    let r = refused(ctx_core::refs::decide_ref_check(&check, &d));
    assert_eq!(r.function, Function::RefCheck);
    assert_eq!(
        r.kind,
        RefusalKind::ReadFailed {
            call: ReadCall::Get,
            code: f.code,
            line: f.line.clone(),
        }
    );
}

#[test]
fn rhythm_decisions_carry_failed_reads_under_their_functions() {
    let f = storage_line();
    // list: the catalog's listing failed
    let d = Data::with(vec![Ask::RhythmCatalog {
        catalog: Err(ReadFailure {
            call: ReadCall::List,
            failed: f.clone(),
        }),
    }]);
    let r = refused_decision(Job::RhythmList(RhythmList).decide(&d));
    assert_eq!(r.function, Function::RhythmList);
    assert_eq!(
        r.kind,
        RefusalKind::ReadFailed {
            call: ReadCall::List,
            code: f.code,
            line: f.line.clone(),
        }
    );
    // show: the effective copy's read failed
    let d = Data::with(vec![Ask::RhythmText {
        name: b"probe".to_vec(),
        text: Err(ReadFailure {
            call: ReadCall::Get,
            failed: f.clone(),
        }),
    }]);
    let r = refused_decision(
        Job::RhythmShow(RhythmShow {
            caller: Caller::default(),
            name: b"probe".to_vec(),
        })
        .decide(&d),
    );
    assert_eq!(r.function, Function::RhythmShow);
    assert_eq!(
        r.kind,
        RefusalKind::ReadFailed {
            call: ReadCall::Get,
            code: f.code,
            line: f.line.clone(),
        }
    );
    // current: the journal is read and the rhythm in force failed
    let state = b"status: ACTIVE\ncurrent_anchor: A1\nobjective: \"a unit\"\nrepos: []\n";
    let journal = b"@anchor A1 1999-12-01\n\n@entry 1999-12-30-one\n  ANCHOR: A1\n  WHAT: \"one\"\n  RHYTHM: probe 1 OPEN\n  THREAD: none\n";
    let keys = vec![
        Key::unit_part(
            &ctx_core::contract::Unit::new(b"u").expect("the unit"),
            &ctx_core::contract::Part::state(),
        ),
        Key::unit_part(
            &ctx_core::contract::Unit::new(b"u").expect("the unit"),
            &ctx_core::contract::Part::journal(),
        ),
    ];
    let d = Data::with(vec![
        Ask::Group {
            keys,
            answer: GroupAnswer::Keys(vec![Some(state.to_vec()), Some(journal.to_vec())]),
        },
        Ask::RhythmInForce {
            name: Some(b"probe".to_vec()),
            answer: Err(ReadFailure {
                call: ReadCall::Get,
                failed: f.clone(),
            }),
        },
    ]);
    let r = refused_decision(
        Job::RhythmCurrent(RhythmCurrent {
            caller: Caller::default(),
            unit: b"u".to_vec(),
        })
        .decide(&d),
    );
    assert_eq!(r.function, Function::EntryList);
    assert_eq!(
        r.kind,
        RefusalKind::ReadFailed {
            call: ReadCall::Get,
            code: f.code,
            line: f.line.clone(),
        }
    );
    // board: the rhythm in force's listing failed
    let d = Data::with(vec![
        Ask::Group {
            keys: vec![
                Key::unit_part(
                    &ctx_core::contract::Unit::new(b"u").expect("the unit"),
                    &ctx_core::contract::Part::state(),
                ),
                Key::unit_part(
                    &ctx_core::contract::Unit::new(b"u").expect("the unit"),
                    &ctx_core::contract::Part::backlog(),
                ),
                Key::unit_part(
                    &ctx_core::contract::Unit::new(b"u").expect("the unit"),
                    &ctx_core::contract::Part::journal(),
                ),
            ],
            answer: GroupAnswer::Keys(vec![
                Some(state.to_vec()),
                Some(b"@task t1\n  STATUS: TODO\n  OBJECTIVE: \"x\"\n".to_vec()),
                Some(journal.to_vec()),
            ]),
        },
        Ask::RhythmInForce {
            name: Some(b"probe".to_vec()),
            answer: Err(ReadFailure {
                call: ReadCall::List,
                failed: f.clone(),
            }),
        },
    ]);
    let r = refused_decision(ctx_core::board::decide_board(
        &ctx_core::job::Board {
            caller: Caller::default(),
            unit: b"u".to_vec(),
        },
        &d,
    ));
    assert_eq!(r.function, Function::SessionBoard);
    assert_eq!(
        r.kind,
        RefusalKind::ReadFailed {
            call: ReadCall::List,
            code: f.code,
            line: f.line.clone(),
        }
    );
    // an answered list and show decision still plans on Out-of-band states
    assert!(matches!(
        ctx_core::board::decide_board(
            &ctx_core::job::Board {
                caller: Caller::default(),
                unit: b"u".to_vec(),
            },
            &Data::with(vec![
                Ask::Group {
                    keys: vec![
                        Key::unit_part(
                            &ctx_core::contract::Unit::new(b"u").expect("the unit"),
                            &ctx_core::contract::Part::state(),
                        ),
                        Key::unit_part(
                            &ctx_core::contract::Unit::new(b"u").expect("the unit"),
                            &ctx_core::contract::Part::backlog(),
                        ),
                        Key::unit_part(
                            &ctx_core::contract::Unit::new(b"u").expect("the unit"),
                            &ctx_core::contract::Part::journal(),
                        ),
                    ],
                    answer: GroupAnswer::Keys(vec![
                        Some(state.to_vec()),
                        Some(b"@task t1\n  STATUS: TODO\n  OBJECTIVE: \"x\"\n".to_vec()),
                        Some(journal.to_vec()),
                    ]),
                },
                Ask::RhythmInForce {
                    name: Some(b"probe".to_vec()),
                    answer: Ok(RhythmInForce::Missing),
                },
            ]),
        ),
        Decision::Planned(_)
    ));
}

#[test]
fn lacked_describe_pins_each_grammar_form() {
    let k = |s: &str| Key::new(s.as_bytes().to_vec());
    let rf = Ref::new(b"unit#u/task/t").expect("the address");
    let cases: Vec<(Lacked, &str)> = vec![
        (
            Lacked::Data {
                call: DataCall::Get {
                    keys: vec![k("a"), k("b")],
                },
            },
            "data get a,b",
        ),
        (
            Lacked::Data {
                call: DataCall::List { prefix: k("u/") },
            },
            "data list u/",
        ),
        (
            Lacked::Data {
                call: DataCall::Scan,
            },
            "data scan",
        ),
        (
            Lacked::Data {
                call: DataCall::Search {
                    mode: b"exact".to_vec(),
                    limit: Some(b"5".to_vec()),
                    query: b"q".to_vec(),
                },
            },
            "data search exact q",
        ),
        (
            Lacked::Data {
                call: DataCall::Place,
            },
            "data place",
        ),
        (
            Lacked::Group {
                keys: vec![k("u/a"), k("u/b")],
            },
            "get u/a,u/b",
        ),
        (
            Lacked::Groups {
                groups: vec![vec![k("g1"), k("g2")], vec![k("g3")]],
            },
            "get-groups g1,g2; g3",
        ),
        (Lacked::Prefix { prefix: k("u/") }, "list u/"),
        (Lacked::PrefixChecked { prefix: k("u/") }, "list-checked u/"),
        (Lacked::Scan, "scan"),
        (
            Lacked::Search {
                mode: b"exact".to_vec(),
                limit: None,
                query: b"q".to_vec(),
            },
            "search exact q",
        ),
        (
            Lacked::Capability {
                name: b"token".to_vec(),
            },
            "capability token",
        ),
        (Lacked::Modes, "modes"),
        (Lacked::StoreModes, "store-modes"),
        (
            Lacked::File {
                path: b"a/b".to_vec(),
            },
            "file a/b",
        ),
        (
            Lacked::Resolved {
                driver: b"posix".to_vec(),
            },
            "resolve posix",
        ),
        (Lacked::MoveState, "move-state"),
        (Lacked::Declarations, "declarations"),
        (
            Lacked::DriverKeys {
                driver: b"held".to_vec(),
                namespace: b"unit".to_vec(),
            },
            "list unit through held",
        ),
        (Lacked::Stdin, "stdin"),
        (
            Lacked::Address {
                address: rf.clone(),
            },
            "address unit#u/task/t",
        ),
        (
            Lacked::RefFull {
                value: b"x".to_vec(),
            },
            "ref-full x",
        ),
        (Lacked::VersionControl, "version-control"),
        (
            Lacked::Rhythm {
                name: b"work".to_vec(),
            },
            "rhythm work",
        ),
        (
            Lacked::RhythmInForce {
                name: Some(b"work".to_vec()),
            },
            "rhythm-in-force work",
        ),
        (Lacked::RhythmInForce { name: None }, "rhythm-in-force none"),
        (
            Lacked::RhythmText {
                name: b"work".to_vec(),
            },
            "rhythm-text work",
        ),
        (Lacked::RhythmCatalog, "rhythm-catalog"),
        (Lacked::Descriptor, "capability"),
        (
            Lacked::Health {
                namespace: b"unit".to_vec(),
            },
            "health unit",
        ),
        (
            Lacked::Leftovers {
                namespace: b"unit".to_vec(),
            },
            "leftovers unit",
        ),
        (Lacked::Fingerprint { key: k("u/a") }, "fingerprint u/a"),
    ];
    for (lack, want) in cases {
        assert_eq!(lack.describe(), want.as_bytes(), "{lack:?}");
    }
}
