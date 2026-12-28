//! The store delete job and the declaration's own jobs called with data: the declaration the
//! loop answered, the container's keys, the handed write forms and day. No storage, no process,
//! no clock.

#![cfg(test)]

use ctx_core::contract::{
    Answer, Ask, Data, Decision, Function, GroupAnswer, Key, Lacked, Landed, Landing, ListAnswer,
    Plan, ReadCall, ReadFailed, Refusal, RefusalKind, StoreOwnedWrite, TurnSet, Write,
    ERR_ENTITY_EXISTS, ERR_ENTITY_NOT_FOUND, ERR_INVALID_ARGUMENT, ERR_STORAGE_READ,
};
use ctx_core::job::{Caller, Job, Mode, StoreChange, StoreDeclare, StoreDelete};
use ctx_core::store_text::{Action, StoreTextKind, ERR_SCHEMA_VIOLATION};

fn declaration() -> Vec<u8> {
    b"description: \"items\"\nminting: \"given\"\nfields: \"what: required line\"\n".to_vec()
}

fn delete(container: &[u8], id: &[u8]) -> StoreDelete {
    StoreDelete {
        caller: Caller::default(),
        namespace: b"store".to_vec(),
        container: container.to_vec(),
        id: id.to_vec(),
        reason: b"test reason".to_vec(),
        now: b"2026-12-25T09:40:03.120544Z".to_vec(),
        migrated: None,
    }
}

fn declare(container: &[u8], actions: Vec<Action>) -> StoreDeclare {
    StoreDeclare {
        caller: Caller::default(),
        namespace: b"store".to_vec(),
        container: container.to_vec(),
        actions,
        date: b"1999-12-31".to_vec(),
        now: b"2026-12-25T09:40:03.120544Z".to_vec(),
        migrated: None,
    }
}

fn change(container: &[u8], actions: Vec<Action>) -> StoreChange {
    StoreChange {
        caller: Caller::default(),
        namespace: b"store".to_vec(),
        container: container.to_vec(),
        actions,
        date: b"1999-12-31".to_vec(),
        now: b"2026-12-25T09:40:03.120544Z".to_vec(),
        migrated: None,
    }
}

fn decl_key(container: &[u8]) -> Key {
    Key::new([b"containers/", container].concat())
}

fn record(container: &[u8], id: &[u8]) -> Key {
    Key::new([container, b"/", id].concat())
}

fn prefix(container: &[u8]) -> Key {
    Key::new([container, b"/"].concat())
}

fn group(keys: Vec<Key>, values: Vec<Option<Vec<u8>>>) -> Ask {
    Ask::Group {
        keys,
        answer: GroupAnswer::Keys(values),
    }
}

fn listed(prefix: Key, keys: Vec<Vec<u8>>) -> Ask {
    Ask::PrefixChecked {
        prefix,
        answer: ListAnswer::Keys(keys),
    }
}

fn with_decl(decl: &[u8]) -> Data {
    Data::with(vec![group(
        vec![decl_key(b"items")],
        vec![Some(decl.to_vec())],
    )])
}

fn planned(d: Decision) -> Plan {
    match d {
        Decision::Planned(p) => p,
        other => panic!("expected a plan, got {other:?}"),
    }
}

fn lacked(d: Decision) -> Lacked {
    match d {
        Decision::Lacked(l) => l,
        other => panic!("expected a lack, got {other:?}"),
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

#[test]
fn delete_names_the_namespace_turn_and_asks_the_declaration_then_the_record() {
    let job = Job::StoreDelete(delete(b"items", b"one"));
    assert_eq!(job.mode(), Mode::Write);
    assert_eq!(job.function(), Function::StoreDelete);
    assert_eq!(job.turn_set(), TurnSet::Namespace(b"store".to_vec()));
    let d = Data::default();
    match lacked(job.decide(&d)) {
        Lacked::Group { keys } => assert_eq!(keys, vec![decl_key(b"items")]),
        other => panic!("expected the declaration's group, got {other:?}"),
    }
    let d = with_decl(&declaration());
    match lacked(job.decide(&d)) {
        Lacked::Group { keys } => assert_eq!(keys, vec![record(b"items", b"one")]),
        other => panic!("expected the record's group, got {other:?}"),
    }
    let mut d = d;
    d.add(group(
        vec![record(b"items", b"one")],
        vec![Some(b"what: \"one\"\n".to_vec())],
    ));
    match lacked(job.decide(&d)) {
        Lacked::Group { keys } => assert_eq!(keys, vec![decl_key(b"items")]),
        other => panic!("expected the declaration's second read, got {other:?}"),
    }
    d.add(group(vec![decl_key(b"items")], vec![Some(declaration())]));
    let plan = planned(job.decide(&d));
    assert_eq!(
        plan.writes,
        vec![
            Write::Delete {
                key: record(b"items", b"one"),
            },
            Write::Put {
                key: decl_key(b"items"),
                value: [
                    "description: \"items\"\nminting: \"given\"\nfields: \"what: required line\"\n",
                    "retired: \"one\"\n",
                ]
                .concat()
                .into_bytes(),
            },
        ]
    );
    match Job::StoreDelete(delete(b"items", b"one")).answer(&d, &plan, &landed()) {
        Some(Answer::StoreDeleted { id }) => assert_eq!(id, b"one".to_vec()),
        other => panic!("expected the deleted answer, got {other:?}"),
    }
}

// SC-109 [store-r4]
#[test]
fn delete_refuses_an_absent_or_dropped_container_a_malformed_id_and_a_missing_record() {
    let job = Job::StoreDelete(delete(b"items", b"one"));
    let mut d = Data::default();
    d.add(group(vec![decl_key(b"items")], vec![None]));
    let r = refused(job.decide(&d));
    assert_eq!(r.code, ERR_SCHEMA_VIOLATION);
    assert_eq!(
        r.kind,
        RefusalKind::StoreWriteContainerAbsent {
            container: b"items".to_vec(),
        }
    );
    let mut d = Data::default();
    d.add(group(
        vec![decl_key(b"items")],
        vec![Some(b"state: \"dropped\"\n".to_vec())],
    ));
    let r = refused(job.decide(&d));
    assert_eq!(
        r.kind,
        RefusalKind::StoreWriteContainerDropped {
            container: b"items".to_vec(),
        }
    );
    let bad = Job::StoreDelete(delete(b"items", b"-bad"));
    let r = refused(bad.decide(&with_decl(&declaration())));
    assert_eq!(r.code, ERR_INVALID_ARGUMENT);
    assert_eq!(
        r.kind,
        RefusalKind::StoreMalformedId {
            id: b"-bad".to_vec(),
        }
    );
    let mut d = with_decl(&declaration());
    d.add(group(vec![record(b"items", b"one")], vec![None]));
    let r = refused(job.decide(&d));
    assert_eq!(r.code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        r.kind,
        RefusalKind::StoreRecordMissing {
            container: b"items".to_vec(),
            id: b"one".to_vec(),
        }
    );
    let mut d = with_decl(b"description: \"items\"\nminting: \"given\"\nretired: \"one\"\n");
    d.add(group(vec![record(b"items", b"one")], vec![None]));
    let r = refused(job.decide(&d));
    assert_eq!(
        r.kind,
        RefusalKind::StoreRecordRetired {
            container: b"items".to_vec(),
            id: b"one".to_vec(),
        }
    );
}

#[test]
fn delete_composes_the_second_declarations_kept_text_as_today() {
    let job = Job::StoreDelete(delete(b"items", b"one"));
    let mut d = with_decl(
        b"description: \"old\"\nminting: \"given\"\nfields: \"what: required line\"\nretired: \"a\"\n",
    );
    d.add(group(
        vec![record(b"items", b"one")],
        vec![Some(b"what: \"one\"\n".to_vec())],
    ));
    d.add(group(
        vec![decl_key(b"items")],
        vec![Some(
            b"description: \"old\"\nminting: \"given\"\nfields: \"what: required line\"\nretired: \"a\"\n"
                .to_vec(),
        )],
    ));
    let plan = planned(job.decide(&d));
    let Some(Write::Put { value, .. }) = plan.writes.last() else {
        panic!("expected the declaration's put");
    };
    assert_eq!(
        value,
        b"description: \"old\"\nminting: \"given\"\nfields: \"what: required line\"\nretired: \"a\"\nretired: \"one\"\n"
    );
}

// SC-34 [store-r8]
// SC-62 [store-r1]
#[test]
fn drop_asks_the_declaration_then_the_keys_and_lands_every_delete_with_the_dropped_state() {
    let job = Job::StoreDelete(delete(b"containers", b"items"));
    let d = Data::default();
    match lacked(job.decide(&d)) {
        Lacked::Group { keys } => assert_eq!(keys, vec![decl_key(b"items")]),
        other => panic!("expected the declaration's group, got {other:?}"),
    }
    let d = with_decl(&declaration());
    match lacked(job.decide(&d)) {
        Lacked::PrefixChecked { prefix: p } => assert_eq!(p, prefix(b"items")),
        other => panic!("expected the keys' listing, got {other:?}"),
    }
    let mut d = d;
    d.add(listed(
        prefix(b"items"),
        vec![b"items/a".to_vec(), b"items/b".to_vec()],
    ));
    let plan = planned(job.decide(&d));
    assert_eq!(
        plan.writes,
        vec![
            Write::Delete {
                key: record(b"items", b"a"),
            },
            Write::Delete {
                key: record(b"items", b"b"),
            },
            Write::Put {
                key: decl_key(b"items"),
                value: [
                    "description: \"items\"\nminting: \"given\"\nfields: \"what: required line\"\n",
                    "retired: \"a\"\nretired: \"b\"\nstate: \"dropped\"\n",
                ]
                .concat()
                .into_bytes(),
            },
        ]
    );
    match Job::StoreDelete(delete(b"containers", b"items")).answer(&d, &plan, &landed()) {
        Some(Answer::StoreDeleted { id }) => assert_eq!(id, b"items".to_vec()),
        other => panic!("expected the deleted answer, got {other:?}"),
    }
}

// SC-32 [store-r8]
#[test]
fn drop_refuses_an_absent_or_dropped_or_owned_container() {
    let job = Job::StoreDelete(delete(b"containers", b"items"));
    let mut d = Data::default();
    d.add(group(vec![decl_key(b"items")], vec![None]));
    let r = refused(job.decide(&d));
    assert_eq!(r.code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        r.kind,
        RefusalKind::StoreContainerAbsent {
            container: b"items".to_vec(),
        }
    );
    let mut d = Data::default();
    d.add(group(
        vec![decl_key(b"items")],
        vec![Some(b"state: \"dropped\"\n".to_vec())],
    ));
    let r = refused(job.decide(&d));
    assert_eq!(
        r.kind,
        RefusalKind::StoreContainerAlreadyDropped {
            container: b"items".to_vec(),
        }
    );
    let mut d = Data::default();
    d.add(group(
        vec![decl_key(b"items")],
        vec![Some(
            b"description: \"items\"\nminting: \"given\"\nowner: \"pkg\"\n".to_vec(),
        )],
    ));
    let r = refused(job.decide(&d));
    assert_eq!(r.code, ERR_SCHEMA_VIOLATION);
    assert_eq!(
        r.kind,
        RefusalKind::StoreContainerOwned {
            container: b"items".to_vec(),
            owner: b"pkg".to_vec(),
            write: StoreOwnedWrite::Delete,
        }
    );
}

// SC-33 [store-r8]
// SC-59 [store-r1]
#[test]
fn declare_composes_a_fresh_or_inherited_declaration() {
    let job = Job::StoreDeclare(declare(
        b"items",
        vec![
            Action::Set(b"description".to_vec(), b"fresh".to_vec()),
            Action::Set(b"minting".to_vec(), b"given".to_vec()),
            Action::Add(b"fields".to_vec(), b"body: optional line".to_vec()),
        ],
    ));
    assert_eq!(job.turn_set(), TurnSet::Namespace(b"store".to_vec()));
    assert_eq!(job.function(), Function::StorePut);
    let d = Data::default();
    match lacked(job.decide(&d)) {
        Lacked::Group { keys } => assert_eq!(keys, vec![decl_key(b"items")]),
        other => panic!("expected the declaration's group, got {other:?}"),
    }
    let mut d = Data::default();
    d.add(group(vec![decl_key(b"items")], vec![None]));
    let plan = planned(job.decide(&d));
    assert_eq!(
        plan.writes,
        vec![Write::Put {
            key: decl_key(b"items"),
            value: b"description: \"fresh\"\nminting: \"given\"\nfields: \"body: optional line\"\n"
                .to_vec(),
        }]
    );
    let mut d = Data::default();
    d.add(group(
        vec![decl_key(b"items")],
        vec![Some(
            b"description: \"old\"\nminting: \"generated\"\nretired: \"b\"\nretired: \"a\"\nstate: \"dropped\"\n"
                .to_vec(),
        )],
    ));
    let plan = planned(job.decide(&d));
    let Some(Write::Put { value, .. }) = plan.writes.first() else {
        panic!("expected the declaration's put");
    };
    assert_eq!(
        value,
        b"description: \"fresh\"\nminting: \"given\"\nfields: \"body: optional line\"\nretired: \"b\"\nretired: \"a\"\n"
    );
    match Job::StoreDeclare(declare(
        b"items",
        vec![Action::Set(b"description".to_vec(), b"fresh".to_vec())],
    ))
    .answer(&d, &plan, &landed())
    {
        Some(Answer::StoreWrote { container, id }) => {
            assert_eq!(container, b"containers".to_vec());
            assert_eq!(id, b"items".to_vec());
        }
        other => panic!("expected the written answer, got {other:?}"),
    }
}

// SC-55 [store-r1]
#[test]
fn declare_refuses_a_live_name_and_the_store_kept_fields() {
    let job = Job::StoreDeclare(declare(
        b"items",
        vec![Action::Set(b"description".to_vec(), b"fresh".to_vec())],
    ));
    let d = with_decl(&declaration());
    let r = refused(job.decide(&d));
    assert_eq!(r.code, ERR_ENTITY_EXISTS);
    assert_eq!(
        r.kind,
        RefusalKind::StoreContainerDeclared {
            container: b"items".to_vec(),
        }
    );
    for field in [&b"retired"[..], &b"state"[..], &b"owner"[..]] {
        let job = Job::StoreDeclare(declare(
            b"items",
            vec![Action::Set(field.to_vec(), b"x".to_vec())],
        ));
        let mut d = Data::default();
        d.add(group(vec![decl_key(b"items")], vec![None]));
        let r = refused(job.decide(&d));
        assert_eq!(r.code, ERR_SCHEMA_VIOLATION);
        assert_eq!(
            r.kind,
            RefusalKind::StoreFieldKept {
                field: field.to_vec(),
            }
        );
    }
    let job = Job::StoreDeclare(declare(
        b"items",
        vec![
            Action::Set(b"description".to_vec(), b"fresh".to_vec()),
            Action::Set(b"minting".to_vec(), b"given".to_vec()),
            Action::Add(b"fields".to_vec(), b"x: optional  line".to_vec()),
        ],
    ));
    let mut d = Data::default();
    d.add(group(vec![decl_key(b"items")], vec![None]));
    let r = refused(job.decide(&d));
    assert_eq!(
        r.kind,
        RefusalKind::StoreGrammar {
            kind: StoreTextKind::FieldDoubledBlank {
                field: b"x".to_vec(),
            },
            line: 1,
        }
    );
}

#[test]
fn change_keeps_the_old_core_and_the_store_kept_lines() {
    let job = Job::StoreChange(change(
        b"items",
        vec![Action::Set(b"description".to_vec(), b"fresh".to_vec())],
    ));
    assert_eq!(job.function(), Function::StoreSet);
    let d = with_decl(
        b"description: \"old\"\nminting: \"given\"\nfields: \"what: required line\"\nretired: \"a\"\n",
    );
    let plan = planned(job.decide(&d));
    assert_eq!(
        plan.writes,
        vec![Write::Put {
            key: decl_key(b"items"),
            value: b"description: \"fresh\"\nminting: \"given\"\nfields: \"what: required line\"\nretired: \"a\"\n"
                .to_vec(),
        }]
    );
    match Job::StoreChange(change(
        b"items",
        vec![Action::Set(b"description".to_vec(), b"fresh".to_vec())],
    ))
    .answer(&d, &plan, &landed())
    {
        Some(Answer::StoreWrote { id, .. }) => assert_eq!(id, b"items".to_vec()),
        other => panic!("expected the written answer, got {other:?}"),
    }
}

// SC-26 [store-r7]
#[test]
fn change_refuses_absent_dropped_and_owned_declarations() {
    let job = Job::StoreChange(change(
        b"items",
        vec![Action::Set(b"description".to_vec(), b"fresh".to_vec())],
    ));
    let mut d = Data::default();
    d.add(group(vec![decl_key(b"items")], vec![None]));
    let r = refused(job.decide(&d));
    assert_eq!(r.code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        r.kind,
        RefusalKind::StoreContainerAbsent {
            container: b"items".to_vec(),
        }
    );
    let mut d = Data::default();
    d.add(group(
        vec![decl_key(b"items")],
        vec![Some(b"description: \"old\"\nstate: \"dropped\"\n".to_vec())],
    ));
    let r = refused(job.decide(&d));
    assert_eq!(
        r.kind,
        RefusalKind::StoreWriteContainerDropped {
            container: b"items".to_vec(),
        }
    );
    let mut d = Data::default();
    d.add(group(
        vec![decl_key(b"items")],
        vec![Some(
            b"description: \"old\"\nminting: \"given\"\nowner: \"pkg\"\n".to_vec(),
        )],
    ));
    let r = refused(job.decide(&d));
    assert_eq!(
        r.kind,
        RefusalKind::StoreContainerOwned {
            container: b"items".to_vec(),
            owner: b"pkg".to_vec(),
            write: StoreOwnedWrite::Change,
        }
    );
    let job = Job::StoreChange(change(
        b"items",
        vec![Action::Set(b"retired".to_vec(), b"a".to_vec())],
    ));
    let d = with_decl(&declaration());
    let r = refused(job.decide(&d));
    assert_eq!(
        r.kind,
        RefusalKind::StoreFieldKept {
            field: b"retired".to_vec(),
        }
    );
    // a changed declaration refuses a malformed field line it would store
    let job = Job::StoreChange(change(
        b"items",
        vec![Action::Add(
            b"fields".to_vec(),
            b"x: optional  line".to_vec(),
        )],
    ));
    let r = refused(job.decide(&d));
    assert_eq!(r.code, ERR_INVALID_ARGUMENT);
    assert!(
        matches!(
            r.kind,
            RefusalKind::StoreGrammar {
                kind: StoreTextKind::FieldDoubledBlank { .. },
                ..
            }
        ),
        "{:?}",
        r.kind
    );
}

fn declare_refusal(actions: Vec<Action>) -> Refusal {
    let mut d = Data::default();
    d.add(group(vec![decl_key(b"items")], vec![None]));
    refused(Job::StoreDeclare(declare(b"items", actions)).decide(&d))
}

fn with_base(mut actions: Vec<Action>) -> Vec<Action> {
    let mut v = vec![
        Action::Set(b"description".to_vec(), b"x".to_vec()),
        Action::Set(b"minting".to_vec(), b"given".to_vec()),
    ];
    v.append(&mut actions);
    v
}

// SC-41 [store-r1, store-r4]
// SC-42 [store-r1, store-r4]
// SC-43 [store-r1, store-r4]
// SC-44 [store-r1, store-r4]
// SC-45 [store-r1, store-r4]
// SC-46 [store-r1, store-r4]
// SC-47 [store-r1, store-r4]
// SC-48 [store-r1, store-r4]
// SC-49 [store-r1, store-r4]
// SC-50 [store-r1, store-r4]
// SC-51 [store-r1, store-r4]
// SC-52 [store-r1, store-r4]
// SC-53 [store-r1, store-r4]
#[test]
fn declare_refuses_every_malformed_or_kept_declaration_form() {
    let field = |line: &[u8]| Action::Add(b"fields".to_vec(), line.to_vec());
    // a clause after one-of
    let r = declare_refusal(with_base(vec![field(b"x: optional line one-of A|B list")]));
    assert_eq!(
        r.kind,
        RefusalKind::StoreGrammar {
            kind: StoreTextKind::FieldClauseAfterOneOf {
                field: b"x".to_vec(),
                word: b"list".to_vec(),
            },
            line: 1,
        }
    );
    // a duplicate field name
    let r = declare_refusal(with_base(vec![
        field(b"x: optional line"),
        field(b"x: required line"),
    ]));
    assert_eq!(
        r.kind,
        RefusalKind::StoreGrammar {
            kind: StoreTextKind::FieldTwice {
                field: b"x".to_vec(),
            },
            line: 2,
        }
    );
    // a malformed field line
    let r = declare_refusal(with_base(vec![field(b"x: optional text")]));
    assert_eq!(
        r.kind,
        RefusalKind::StoreGrammar {
            kind: StoreTextKind::FieldShape {
                field: b"x".to_vec(),
                word: b"text".to_vec(),
            },
            line: 1,
        }
    );
    // a minting outside its set
    let r = declare_refusal(vec![
        Action::Set(b"description".to_vec(), b"x".to_vec()),
        Action::Set(b"minting".to_vec(), b"sometimes".to_vec()),
    ]);
    assert_eq!(r.code, ERR_SCHEMA_VIOLATION);
    assert_eq!(
        r.kind,
        RefusalKind::StoreGrammar {
            kind: StoreTextKind::FieldValueNotInSet {
                field: b"minting".to_vec(),
                value: b"sometimes".to_vec(),
                set: b"given|generated".to_vec(),
            },
            line: 0,
        }
    );
    // a missing description
    let r = declare_refusal(vec![Action::Set(b"minting".to_vec(), b"given".to_vec())]);
    assert_eq!(r.code, ERR_SCHEMA_VIOLATION);
    assert_eq!(
        r.kind,
        RefusalKind::StoreGrammar {
            kind: StoreTextKind::FieldRequiredAbsent {
                field: b"description".to_vec(),
            },
            line: 0,
        }
    );
    // a missing minting
    let r = declare_refusal(vec![Action::Set(b"description".to_vec(), b"x".to_vec())]);
    assert_eq!(
        r.kind,
        RefusalKind::StoreGrammar {
            kind: StoreTextKind::FieldRequiredAbsent {
                field: b"minting".to_vec(),
            },
            line: 0,
        }
    );
    // a newline in the description
    let r = declare_refusal(vec![
        Action::Set(b"description".to_vec(), b"a\nb".to_vec()),
        Action::Set(b"minting".to_vec(), b"given".to_vec()),
    ]);
    assert_eq!(
        r.kind,
        RefusalKind::StoreGrammar {
            kind: StoreTextKind::FieldLineNewline {
                field: b"description".to_vec(),
            },
            line: 0,
        }
    );
    // a reserved prefix stays refused; the old command-line words are ordinary field names now
    let r = declare_refusal(with_base(vec![field(b"add-x: optional line")]));
    assert_eq!(
        r.kind,
        RefusalKind::StoreGrammar {
            kind: StoreTextKind::FieldReserved {
                field: b"add-x".to_vec(),
            },
            line: 1,
        }
    );
    // a trailing blank
    let r = declare_refusal(with_base(vec![field(b"x: optional line ")]));
    assert!(matches!(
        r.kind,
        RefusalKind::StoreGrammar {
            kind: StoreTextKind::FieldTrailingBlank { .. },
            ..
        }
    ));
    // an unknown declaration field, the store kept retired list and state
    for (field_name, expected) in [
        (b"owner".as_slice(), b"owner".as_slice()),
        (b"retired".as_slice(), b"retired".as_slice()),
        (b"state".as_slice(), b"state".as_slice()),
    ] {
        let r = declare_refusal(with_base(vec![Action::Set(
            field_name.to_vec(),
            b"x".to_vec(),
        )]));
        assert_eq!(r.code, ERR_SCHEMA_VIOLATION);
        assert_eq!(
            r.kind,
            RefusalKind::StoreFieldKept {
                field: expected.to_vec(),
            }
        );
    }
}

// SC-54 [store-r1]
#[test]
fn declare_composes_a_declaration_with_no_field_lines() {
    let job = Job::StoreDeclare(declare(
        b"empty",
        vec![
            Action::Set(b"description".to_vec(), b"the empty container".to_vec()),
            Action::Set(b"minting".to_vec(), b"generated".to_vec()),
        ],
    ));
    let mut d = Data::default();
    d.add(group(vec![decl_key(b"empty")], vec![None]));
    let plan = planned(job.decide(&d));
    assert_eq!(
        plan.writes,
        vec![Write::Put {
            key: decl_key(b"empty"),
            value: b"description: \"the empty container\"\nminting: \"generated\"\n".to_vec(),
        }]
    );
    match Job::StoreDeclare(declare(
        b"empty",
        vec![
            Action::Set(b"description".to_vec(), b"the empty container".to_vec()),
            Action::Set(b"minting".to_vec(), b"generated".to_vec()),
        ],
    ))
    .answer(&d, &plan, &landed())
    {
        Some(Answer::StoreWrote { container, id }) => {
            assert_eq!(container, b"containers".to_vec());
            assert_eq!(id, b"empty".to_vec());
        }
        other => panic!("expected the written answer, got {other:?}"),
    }
}

// SC-138 [store-r4, store-r8]
#[test]
fn a_failed_key_listing_refuses_the_drop_with_the_storage_line() {
    let job = Job::StoreDelete(delete(b"containers", b"items"));
    let mut d = with_decl(&declaration());
    d.add(Ask::PrefixChecked {
        prefix: prefix(b"items"),
        answer: ListAnswer::Failed(ReadFailed {
            code: 2,
            line: b"store.list: error: cut\n".to_vec(),
        }),
    });
    let r = refused(job.decide(&d));
    assert_eq!(r.code, ERR_STORAGE_READ);
    assert_eq!(
        r.kind,
        RefusalKind::ReadFailed {
            call: ReadCall::StoreList,
            code: 2,
            line: b"store.list: error: cut\n".to_vec(),
        }
    );
}
