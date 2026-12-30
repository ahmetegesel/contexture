//! The migrated record landing mode called directly over data fixtures: no clock reading, unknown
//! birth and change times omitted, `_change` not_said, `_version` one, no trace, one conditional
//! batch per list, an identical standing record answered unchanged with no action, a different
//! standing record refused all-or-nothing, removals refused, malformed wire and caller mechanical
//! fields refused, and references checked through the shared walk. Pure: no storage, file, process,
//! or clock.

#![cfg(test)]

use ctx_core::contract::RecordWireProblem as P;
use ctx_core::contract::{
    AddressOutcome, Ask, Data, Decision, Expect, Function, GroupAnswer, Key, Lacked, Landing,
    ReadFailed, Refusal, RefusalKind, RefusalKind::RecordWire, Write, ERR_ENTITY_EXISTS,
    ERR_ENTITY_NOT_FOUND, ERR_INVALID_ARGUMENT,
};
use ctx_core::record_write::declaration::DeclarationRecord;
use ctx_core::record_write::door::{answer_migrated_door, decide_migrated_door, MigrateDoor};
use ctx_core::record_write::mechanical::Change;
use ctx_core::store_text::{Decl, Field, StoreTextKind};

const PLAN_BYTES: &[u8] =
    b"title: \"Ship the record\"\nstatus: \"in_hand\"\n_change: \"not_said\"\n_version: \"1\"\n";
const PLAN_FP: &str = "c1b38de5e8cb015878b61120475122af3d4d166b87ca75d3d04edc93e8fcd4ee";

const WIRE_ONE: &[u8] = b"item=record\ncontainer=doc\naddress=acme/ship\ntitle: \"Ship the record\"\nstatus: \"in_hand\"\n";

fn mech() -> Vec<Field> {
    vec![
        Field::line(b"_born", vec![b"2026-12-25T09:00:00.000001Z".to_vec()]),
        Field::line(b"_changed", vec![b"2026-12-25T09:00:00.000001Z".to_vec()]),
        Field::line(b"_change", vec![b"not_said".to_vec()]),
        Field::line(b"_version", vec![b"1".to_vec()]),
    ]
}

fn decl_bytes(module: &str, parent: &str, name: &str, fields: &[&str]) -> Vec<u8> {
    DeclarationRecord::new(
        module.as_bytes(),
        parent.as_bytes(),
        name.as_bytes(),
        b"a test container",
        b"given",
    )
    .with_fields(fields.iter().map(|s| s.as_bytes().to_vec()).collect())
    .with_moves(Vec::new())
    .with_mechanical(mech())
    .with_remove_never()
    .emit()
}

fn doc_decl() -> Vec<u8> {
    decl_bytes(
        "docs",
        "",
        "doc",
        &["title: required line", "status: optional line"],
    )
}

fn doc_ref_decl() -> Vec<u8> {
    decl_bytes(
        "docs",
        "",
        "doc",
        &[
            "title: required line",
            "status: optional line",
            "part_of: optional line",
        ],
    )
}

struct Fixture {
    values: Vec<(Vec<u8>, Option<Vec<u8>>)>,
    addresses: Vec<(Vec<u8>, AddressOutcome)>,
    fail_read: bool,
}

impl Fixture {
    fn new() -> Fixture {
        Fixture {
            values: Vec::new(),
            addresses: Vec::new(),
            fail_read: false,
        }
    }

    fn put(mut self, key: &[u8], value: Option<&[u8]>) -> Fixture {
        self.values.push((key.to_vec(), value.map(<[u8]>::to_vec)));
        self
    }

    fn address(mut self, r: &str, outcome: AddressOutcome) -> Fixture {
        self.addresses.push((r.as_bytes().to_vec(), outcome));
        self
    }

    fn value(&self, key: &[u8]) -> Option<Vec<u8>> {
        self.values
            .iter()
            .find(|(k, _)| k.as_slice() == key)
            .and_then(|(_, v)| v.clone())
    }

    fn outcome(&self, address: &[u8]) -> AddressOutcome {
        self.addresses
            .iter()
            .find(|(a, _)| a.as_slice() == address)
            .map(|(_, o)| *o)
            .unwrap_or(AddressOutcome::Missing)
    }
}

fn drive(door: &MigrateDoor<'_>, fx: &Fixture) -> (Data, Decision) {
    let mut data = Data::new();
    loop {
        match decide_migrated_door(door, &data) {
            Decision::Lacked(Lacked::Group { keys }) => {
                if fx.fail_read {
                    data.add(Ask::Group {
                        keys,
                        answer: GroupAnswer::Failed(ReadFailed {
                            code: 2,
                            line: b"store.get: error: the storage read failed (ERR_STORAGE_READ)\n"
                                .to_vec(),
                        }),
                    });
                } else {
                    let values: Vec<Option<Vec<u8>>> =
                        keys.iter().map(|k| fx.value(k.as_bytes())).collect();
                    data.add(Ask::Group {
                        keys,
                        answer: GroupAnswer::Keys(values),
                    });
                }
            }
            Decision::Lacked(Lacked::Address { address }) => {
                let out = fx.outcome(address.as_bytes());
                data.add(Ask::Address {
                    address,
                    answer: Ok(out),
                });
            }
            other => return (data, other),
        }
    }
}

fn planned(decision: Decision) -> ctx_core::contract::Plan {
    match decision {
        Decision::Planned(p) => p,
        other => panic!("expected a plan, got {other:?}"),
    }
}

fn refused(decision: Decision) -> Refusal {
    match decision {
        Decision::Refused(r) => *r,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn base_fx() -> Fixture {
    Fixture::new().put(b"_decl/doc", Some(&doc_decl()))
}

#[test]
fn migrated_create_omits_times_and_writes_one_absent_put_with_no_trace() {
    let door = MigrateDoor {
        module: b"docs",
        wire: WIRE_ONE,
    };
    // the whole declaration and old bytes travel through one record-path group read
    match decide_migrated_door(&door, &Data::new()) {
        Decision::Lacked(Lacked::Group { keys }) => assert_eq!(
            keys,
            vec![
                Key::new(b"_decl/doc".to_vec()),
                Key::new(b"acme/ship".to_vec())
            ]
        ),
        other => panic!("expected the group read, got {other:?}"),
    }
    let fx = base_fx().put(b"acme/ship", None);
    let (data, decision) = drive(&door, &fx);
    let plan = planned(decision);
    assert_eq!(
        plan.writes,
        vec![Write::PutIf {
            key: Key::new(b"acme/ship".to_vec()),
            value: PLAN_BYTES.to_vec(),
            expect: Expect::Absent,
        }]
    );
    assert!(plan
        .writes
        .iter()
        .all(|w| !matches!(w, Write::PutIf { key, .. } if key.as_bytes().starts_with(b"_trace/"))));
    let answer = answer_migrated_door(&door, &data, &plan, &Landing::all()).expect("the answer");
    assert_eq!(
        String::from_utf8(answer).expect("utf8"),
        format!(
            "{{\"key\":\"acme/ship\",\"state\":\"created\",\"version\":1,\"fingerprint\":\"{PLAN_FP}\",\"trace\":\"\"}}\n"
        )
    );
}

#[test]
fn an_identical_rerun_answers_unchanged_and_writes_no_action() {
    let door = MigrateDoor {
        module: b"docs",
        wire: WIRE_ONE,
    };
    let fx = base_fx().put(b"acme/ship", Some(PLAN_BYTES));
    let (data, decision) = drive(&door, &fx);
    let plan = planned(decision);
    assert!(plan.writes.is_empty(), "an identical rerun lands nothing");
    let answer = answer_migrated_door(&door, &data, &plan, &Landing::all()).expect("the answer");
    assert_eq!(
        String::from_utf8(answer).expect("utf8"),
        format!(
            "{{\"key\":\"acme/ship\",\"state\":\"unchanged\",\"version\":1,\"fingerprint\":\"{PLAN_FP}\",\"trace\":\"\"}}\n"
        )
    );
}

#[test]
fn a_different_standing_record_refuses_entity_exists_and_lands_none_of_the_list() {
    let wire = b"item=record\ncontainer=doc\naddress=acme/new\ntitle: \"New\"\nstatus: \"in_hand\"\nitem=record\ncontainer=doc\naddress=acme/taken\ntitle: \"Other\"\nstatus: \"in_hand\"\n";
    let old = b"title: \"Taken\"\nstatus: \"in_hand\"\n_change: \"not_said\"\n_version: \"2\"\n";
    let fx = base_fx()
        .put(b"acme/new", None)
        .put(b"acme/taken", Some(old));
    let door = MigrateDoor {
        module: b"docs",
        wire,
    };
    let r = refused(drive(&door, &fx).1);
    assert_eq!(r.function, Function::RecordMigrate);
    assert_eq!(r.code, ERR_ENTITY_EXISTS);
    assert_eq!(
        r.kind,
        RefusalKind::RecordAlreadyExists {
            record: b"acme/taken".to_vec(),
            version: 2,
        }
    );
}

#[test]
fn a_removal_item_is_refused_in_migrated_mode() {
    let wire = b"item=remove\ncontainer=doc\naddress=acme/ship\nreason=cleanup\n";
    let door = MigrateDoor {
        module: b"docs",
        wire,
    };
    let r = refused(drive(&door, &base_fx()).1);
    assert_eq!(r.function, Function::RecordMigrate);
    assert_eq!(r.code, ERR_INVALID_ARGUMENT);
    assert_eq!(
        r.kind,
        RefusalKind::RecordCommand {
            act: Vec::new(),
            why: b"a migrated record list carries no removals".to_vec(),
            next: Vec::new(),
        }
    );
}

#[test]
fn malformed_wires_and_caller_mechanical_fields_refuse() {
    let run = |wire: &[u8]| {
        let door = MigrateDoor {
            module: b"docs",
            wire,
        };
        refused(drive(&door, &base_fx()).1)
    };
    let r = run(b"");
    assert_eq!(r.code, ERR_INVALID_ARGUMENT);
    assert_eq!(
        r.kind,
        RecordWire {
            item: 0,
            problem: P::EmptyRequest,
        }
    );
    for field in [b"_born".as_slice(), b"_changed", b"_change", b"_version"] {
        let mut wire =
            b"item=record\ncontainer=doc\naddress=acme/ship\ntitle: \"x\"\nstatus: \"in_hand\"\n"
                .to_vec();
        wire.extend_from_slice(field);
        wire.extend_from_slice(b": \"2026-12-25T00:00:00.000000Z\"\n");
        let r = run(&wire);
        assert_eq!(r.code, ERR_INVALID_ARGUMENT);
        assert_eq!(
            r.kind,
            RefusalKind::RecordMechanicalField {
                field: field.to_vec()
            }
        );
    }
    let r = run(
        b"item=record\ncontainer=doc\naddress=acme/ship\ntitle: \"x\"\nstatus: \"in_hand\"\ncolour: \"red\"\n",
    );
    assert_eq!(r.code, ERR_INVALID_ARGUMENT);
    assert!(matches!(
        r.kind,
        RefusalKind::StoreGrammar {
            kind: StoreTextKind::FieldNotDeclaredInContainer { .. },
            ..
        }
    ));
}

#[test]
fn a_migrated_create_checks_built_in_refs_and_declared_reference_fields() {
    let wire = b"item=record\ncontainer=doc\naddress=acme/ship\ntitle: \"Ship\"\nstatus: \"in_hand\"\nref: \"file#./README.md\"\npart_of: \"unit#u/scope/s\"\n";
    let door = MigrateDoor {
        module: b"docs",
        wire,
    };
    let fx = |readme, part_of| {
        Fixture::new()
            .put(b"_decl/doc", Some(&doc_ref_decl()))
            .put(b"acme/ship", None)
            .address("file#./README.md", readme)
            .address("unit#u/scope/s", part_of)
    };
    // both targets seen: the plan lands
    let (_, decision) = drive(&door, &fx(AddressOutcome::Seen, AddressOutcome::Seen));
    assert_eq!(planned(decision).writes.len(), 1);
    // a missing built-in ref target refuses
    let r = refused(drive(&door, &fx(AddressOutcome::Missing, AddressOutcome::Seen)).1);
    assert_eq!(r.function, Function::RecordMigrate);
    assert_eq!(r.code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        r.kind,
        RefusalKind::RefTargetMissing {
            reference: b"file#./README.md".to_vec()
        }
    );
    // a missing declared reference field target refuses
    let r = refused(drive(&door, &fx(AddressOutcome::Seen, AddressOutcome::Missing)).1);
    assert_eq!(r.code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        r.kind,
        RefusalKind::RefTargetMissing {
            reference: b"unit#u/scope/s".to_vec()
        }
    );
    // a malformed ref shape refuses before any address walk
    let bad = MigrateDoor {
        module: b"docs",
        wire: b"item=record\ncontainer=doc\naddress=acme/ship\ntitle: \"Ship\"\nstatus: \"in_hand\"\nref: \"nope\"\n",
    };
    let r = refused(drive(&bad, &fx(AddressOutcome::Seen, AddressOutcome::Seen)).1);
    assert_eq!(r.code, ERR_INVALID_ARGUMENT);
    assert_eq!(
        r.kind,
        RefusalKind::RefBrokenShape {
            reference: b"nope".to_vec()
        }
    );
}

#[test]
fn a_multi_item_list_lands_as_one_batch_in_request_order() {
    let wire = b"item=record\ncontainer=doc\naddress=acme/a\ntitle: \"A\"\nstatus: \"in_hand\"\nitem=record\ncontainer=doc\naddress=acme/b\ntitle: \"B\"\nstatus: \"in_hand\"\nitem=record\ncontainer=doc\naddress=acme/c\ntitle: \"C\"\nstatus: \"in_hand\"\n";
    let c_bytes = b"title: \"C\"\nstatus: \"in_hand\"\n_change: \"not_said\"\n_version: \"1\"\n";
    let fx = base_fx()
        .put(b"acme/a", None)
        .put(b"acme/b", None)
        .put(b"acme/c", Some(c_bytes));
    let door = MigrateDoor {
        module: b"docs",
        wire,
    };
    let (data, decision) = drive(&door, &fx);
    let plan = planned(decision);
    assert_eq!(
        plan.writes,
        vec![
            Write::PutIf {
                key: Key::new(b"acme/a".to_vec()),
                value:
                    b"title: \"A\"\nstatus: \"in_hand\"\n_change: \"not_said\"\n_version: \"1\"\n"
                        .to_vec(),
                expect: Expect::Absent,
            },
            Write::PutIf {
                key: Key::new(b"acme/b".to_vec()),
                value:
                    b"title: \"B\"\nstatus: \"in_hand\"\n_change: \"not_said\"\n_version: \"1\"\n"
                        .to_vec(),
                expect: Expect::Absent,
            },
        ]
    );
    let answer = answer_migrated_door(&door, &data, &plan, &Landing::all()).expect("the answer");
    let text = String::from_utf8(answer).expect("utf8");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 3);
    assert!(lines[0].starts_with("{\"key\":\"acme/a\",\"state\":\"created\",\"version\":1,"));
    assert!(lines[1].starts_with("{\"key\":\"acme/b\",\"state\":\"created\",\"version\":1,"));
    let c_fp = String::from_utf8(ctx_core::record_write::trace::fingerprint(c_bytes))
        .expect("hex fingerprint");
    assert_eq!(
        lines[2],
        format!(
            "{{\"key\":\"acme/c\",\"state\":\"unchanged\",\"version\":1,\"fingerprint\":\"{c_fp}\",\"trace\":\"\"}}"
        )
    );
    for line in &lines {
        assert!(line.ends_with(",\"trace\":\"\"}"), "no trace: {line}");
    }
}

#[test]
fn a_migrated_put_never_carries_a_birth_or_change_time() {
    // a second content shape, to hold the omitted times beyond one pinned record
    let wire = b"item=record\ncontainer=doc\naddress=acme/block\ntitle: \"A longer title\"\nstatus: \"waiting\"\n";
    let door = MigrateDoor {
        module: b"docs",
        wire,
    };
    let fx = base_fx().put(b"acme/block", None);
    let (_, decision) = drive(&door, &fx);
    let plan = planned(decision);
    let Some(Write::PutIf { value, .. }) = plan.writes.first() else {
        panic!("expected one put");
    };
    let text = String::from_utf8_lossy(value);
    assert!(!text.contains("_born"), "{text}");
    assert!(!text.contains("_changed"), "{text}");
    assert!(text.contains("_change: \"not_said\"\n"), "{text}");
    assert!(text.contains("_version: \"1\"\n"), "{text}");
    assert_eq!(
        text,
        "title: \"A longer title\"\nstatus: \"waiting\"\n_change: \"not_said\"\n_version: \"1\"\n"
    );
    // a Change import stays used by the declaration fixture's stored grammar checks
    assert_eq!(Change::parse(b"not_said"), Some(Change::NotSaid));
    let decl: Decl = DeclarationRecord::parse_at(b"docs", b"_decl/doc", &doc_decl())
        .expect("declaration")
        .decl()
        .expect("decl");
    assert_eq!(decl.container, b"doc".to_vec());
}
