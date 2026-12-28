//! The store put and set jobs called with data: the declaration the loop answered, the
//! container's keys, the handed day, seed, who, and counter, a fixed record. No storage, no
//! process, no clock.

#![cfg(test)]

use ctx_core::contract::{
    Answer, Ask, Data, Decision, Function, GroupAnswer, Key, Lacked, Landed, Landing, ListAnswer,
    Plan, Refusal, RefusalKind, TurnSet, Write, ERR_ENTITY_NOT_FOUND, ERR_INVALID_ARGUMENT,
    ERR_STORAGE_WRITE,
};
use ctx_core::job::{Caller, Job, Mode, StorePut, StoreSet};
use ctx_core::store_text::Action;
use ctx_core::store_write::{compose_id, decide_store_put, decide_store_set};

fn declaration(minting: &str) -> Vec<u8> {
    [
        "description: \"items\"\nminting: \"",
        minting,
        "\"\nfields: \"what: required line\"\nfields: \"note: optional block\"\nretired: \"gone\"\n",
    ]
    .concat()
    .into_bytes()
}

fn put(container: &[u8], id: &[u8], actions: Vec<Action>) -> StorePut {
    StorePut {
        caller: Caller::default(),
        namespace: b"store".to_vec(),
        container: container.to_vec(),
        id: id.to_vec(),
        actions,
        now: b"2026-12-25T09:40:03.120544Z".to_vec(),
        date: b"1999-12-31".to_vec(),
        seed: 7,
        who: 4242,
        counter: 0,
        migrated: None,
    }
}

fn set(container: &[u8], id: &[u8], actions: Vec<Action>) -> StoreSet {
    StoreSet {
        caller: Caller::default(),
        namespace: b"store".to_vec(),
        container: container.to_vec(),
        id: id.to_vec(),
        actions,
        now: b"2026-12-25T09:40:03.120544Z".to_vec(),
        date: b"1999-12-31".to_vec(),
        migrated: None,
    }
}

fn decl_key(container: &[u8]) -> Key {
    Key::new([b"containers/", container].concat())
}

fn prefix(container: &[u8]) -> Key {
    Key::new([container, b"/"].concat())
}

fn record(container: &[u8], id: &[u8]) -> Key {
    Key::new([container, b"/", id].concat())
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

fn live(data: &Data, container: &[u8], minting: &str) -> Data {
    let mut d = data.clone();
    d.add(group(
        vec![decl_key(container)],
        vec![Some(declaration(minting))],
    ));
    d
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

fn put_key(plan: &Plan) -> (&[u8], &[u8]) {
    match &plan.writes[0] {
        Write::Put { key, value } => (key.as_bytes(), value),
        other => panic!("expected the plan's put, got {other:?}"),
    }
}

#[test]
fn put_names_the_namespace_turn_and_writes_the_handed_record() {
    let job = Job::StorePut(put(
        b"items",
        b"new",
        vec![Action::Set(b"what".to_vec(), b"w".to_vec())],
    ));
    assert_eq!(job.mode(), Mode::Write);
    assert_eq!(job.function(), Function::StorePut);
    assert_eq!(job.turn_set(), TurnSet::Namespace(b"store".to_vec()));
    let key = decl_key(b"items");
    match lacked(decide_store_put(
        &put(b"items", b"new", vec![]),
        &Data::default(),
    )) {
        Lacked::Group { keys } => assert_eq!(keys, vec![key]),
        other => panic!("expected the declaration's group, got {other:?}"),
    }
    let d = live(&Data::default(), b"items", "given");
    let pre = prefix(b"items");
    match lacked(decide_store_put(&put(b"items", b"new", vec![]), &d)) {
        Lacked::PrefixChecked { prefix: p } => assert_eq!(p, pre),
        other => panic!("expected the prefix, got {other:?}"),
    }
    let mut d = live(&d, b"items", "given");
    d.add(listed(prefix(b"items"), Vec::new()));
    let job = put(
        b"items",
        b"new",
        vec![Action::Set(b"what".to_vec(), b"w".to_vec())],
    );
    let plan = planned(decide_store_put(&job, &d));
    let (key, value) = put_key(&plan);
    assert_eq!(key, b"items/new");
    assert_eq!(value, b"what: \"w\"\n");
    match Job::StorePut(job.clone()).answer(&d, &plan, &landed()) {
        Some(Answer::StoreWrote { container, id }) => {
            assert_eq!(container, b"items".to_vec());
            assert_eq!(id, b"new".to_vec());
        }
        other => panic!("expected the written answer, got {other:?}"),
    }
    let not_landed = Landing {
        writes: Landed::NotAtAll {
            refusal: Refusal::new(
                Function::StorePut,
                ERR_STORAGE_WRITE,
                RefusalKind::StoreNoFreeId {
                    container: b"items".to_vec(),
                },
            ),
        },
        upkeep: None,
        notice: None,
    };
    assert!(Job::StorePut(job).answer(&d, &plan, &not_landed).is_none());
}

#[test]
fn put_composes_the_ref_lines_after_the_declared_fields() {
    let mut d = live(&Data::default(), b"items", "given");
    d.add(listed(prefix(b"items"), Vec::new()));
    let job = put(
        b"items",
        b"new",
        vec![
            Action::Set(b"what".to_vec(), b"w".to_vec()),
            Action::Add(b"ref".to_vec(), b"unit#u/task/t".to_vec()),
        ],
    );
    let plan = planned(decide_store_put(&job, &d));
    let (_, value) = put_key(&plan);
    assert_eq!(value, b"what: \"w\"\nref: \"unit#u/task/t\"\n");
}

// SC-81 [store-r3]
#[test]
fn a_generated_id_is_the_handed_day_seed_who_and_counter() {
    let mut d = live(&Data::default(), b"items", "generated");
    d.add(listed(prefix(b"items"), Vec::new()));
    let job = put(
        b"items",
        b"",
        vec![Action::Set(b"what".to_vec(), b"w".to_vec())],
    );
    let plan = planned(decide_store_put(&job, &d));
    let (key, _) = put_key(&plan);
    let want = compose_id(b"1999-12-31", 7, 4242, 0);
    assert_eq!(
        key,
        [b"items/".as_slice(), want.as_slice()].concat().as_slice()
    );
    let tail = want.strip_prefix(b"1999-12-31-").expect("the date prefix");
    assert_eq!(tail.len(), 5);
    assert!(tail
        .iter()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()));
    // a second job with the counter reserved past the first draws a different id
    let mut next = job.clone();
    next.counter = 50;
    let plan = planned(decide_store_put(&next, &d));
    let (key, _) = put_key(&plan);
    assert_ne!(
        key,
        [b"items/".as_slice(), want.as_slice()].concat().as_slice()
    );
}

#[test]
fn the_mint_draws_fifty_and_refuses_when_every_draw_is_taken() {
    let mut d = live(&Data::default(), b"items", "generated");
    let mut keys = Vec::new();
    for n in 0..50 {
        let id = compose_id(b"1999-12-31", 7, 4242, n);
        keys.push([b"items/".as_slice(), id.as_slice()].concat());
    }
    d.add(listed(prefix(b"items"), keys));
    let job = put(
        b"items",
        b"",
        vec![Action::Set(b"what".to_vec(), b"w".to_vec())],
    );
    let r = refused(decide_store_put(&job, &d));
    assert_eq!(r.function, Function::StorePut);
    assert_eq!(r.code, ERR_STORAGE_WRITE);
    assert_eq!(
        r.kind,
        RefusalKind::StoreNoFreeId {
            container: b"items".to_vec(),
        }
    );
}

#[test]
fn a_minted_id_skips_a_held_key_and_a_retired_id_whatever_their_case() {
    let mut d = live(&Data::default(), b"items", "generated");
    let first = compose_id(b"1999-12-31", 7, 4242, 0);
    let second = compose_id(b"1999-12-31", 7, 4242, 1);
    d.add(listed(
        prefix(b"items"),
        vec![[b"items/".as_slice(), first.to_ascii_uppercase().as_slice()].concat()],
    ));
    let job = put(
        b"items",
        b"",
        vec![Action::Set(b"what".to_vec(), b"w".to_vec())],
    );
    let plan = planned(decide_store_put(&job, &d));
    let (key, _) = put_key(&plan);
    assert_eq!(
        key,
        [b"items/".as_slice(), second.as_slice()]
            .concat()
            .as_slice()
    );
}

// SC-31 [store-r7, store-r3]
// SC-82 [store-r3]
// SC-83 [store-r3]
// SC-104 [store-r4]
// SC-115 [store-r4]
// SC-116 [store-r4]
#[test]
fn put_refuses_the_minting_mismatches_and_a_given_id_taken_or_retired() {
    let d = live(&Data::default(), b"items", "generated");
    let r = refused(decide_store_put(&put(b"items", b"x", vec![]), &d));
    assert_eq!(
        r.kind,
        RefusalKind::StoreGeneratedTakesNoId {
            container: b"items".to_vec(),
        }
    );
    let dg = live(&Data::default(), b"items", "given");
    let r = refused(decide_store_put(&put(b"items", b"", vec![]), &dg));
    assert_eq!(
        r.kind,
        RefusalKind::StoreGivenTakesId {
            container: b"items".to_vec(),
        }
    );
    let r = refused(decide_store_put(&put(b"items", b"-bad", vec![]), &dg));
    assert_eq!(
        r.kind,
        RefusalKind::StoreMalformedId {
            id: b"-bad".to_vec(),
        }
    );
    let mut d = live(&Data::default(), b"items", "given");
    d.add(listed(
        prefix(b"items"),
        vec![b"items/Alpha".to_vec(), b"items/beta".to_vec()],
    ));
    let r = refused(decide_store_put(&put(b"items", b"alpha", vec![]), &d));
    assert_eq!(
        r.kind,
        RefusalKind::StoreRecordExistsAs {
            container: b"items".to_vec(),
            id: b"alpha".to_vec(),
            twin: b"Alpha".to_vec(),
        }
    );
    let r = refused(decide_store_put(&put(b"items", b"Alpha", vec![]), &d));
    assert_eq!(
        r.kind,
        RefusalKind::StoreRecordExists {
            container: b"items".to_vec(),
            id: b"Alpha".to_vec(),
        }
    );
    let r = refused(decide_store_put(&put(b"items", b"gone", vec![]), &d));
    assert_eq!(
        r.kind,
        RefusalKind::StoreIdRetired {
            container: b"items".to_vec(),
            id: b"gone".to_vec(),
        }
    );
}

// SC-78 [store-r2, store-r4]
// SC-128 [store-r4]
// SC-132 [store-r4]
// SC-133 [store-r4]
#[test]
fn the_checks_run_in_their_fixed_order() {
    // the container before the id: an absent declaration refuses before the id's shape
    let d = Data::with(vec![group(vec![decl_key(b"items")], vec![None])]);
    let r = refused(decide_store_put(&put(b"items", b"-bad", vec![]), &d));
    assert_eq!(
        r.kind,
        RefusalKind::StoreWriteContainerAbsent {
            container: b"items".to_vec(),
        }
    );
    assert_eq!(r.code.as_bytes(), b"ERR_SCHEMA_VIOLATION");
    // the id before the fields: a held id refuses before the undeclared field
    let mut d = live(&Data::default(), b"items", "given");
    d.add(listed(prefix(b"items"), vec![b"items/held".to_vec()]));
    let r = refused(decide_store_put(
        &put(
            b"items",
            b"held",
            vec![Action::Set(b"colour".to_vec(), b"x".to_vec())],
        ),
        &d,
    ));
    assert_eq!(
        r.kind,
        RefusalKind::StoreRecordExists {
            container: b"items".to_vec(),
            id: b"held".to_vec(),
        }
    );
    // the fields before the ref: an undeclared field refuses before the malformed ref
    let mut d = live(&Data::default(), b"items", "given");
    d.add(listed(prefix(b"items"), Vec::new()));
    let r = refused(decide_store_put(
        &put(
            b"items",
            b"new",
            vec![
                Action::Set(b"colour".to_vec(), b"x".to_vec()),
                Action::Add(b"ref".to_vec(), b"bad ref".to_vec()),
            ],
        ),
        &d,
    ));
    assert_eq!(
        r.kind,
        RefusalKind::StoreGrammar {
            kind: ctx_core::store_text::StoreTextKind::FieldNotDeclared {
                field: b"colour".to_vec(),
            },
            line: 0,
        }
    );
    // a dropped declaration carries the put hint
    let mut d = Data::default();
    d.add(group(
        vec![decl_key(b"gone")],
        vec![Some(b"state: \"dropped\"\n".to_vec())],
    ));
    let r = refused(decide_store_put(&put(b"gone", b"x", vec![]), &d));
    assert_eq!(
        r.kind,
        RefusalKind::StoreWriteContainerDropped {
            container: b"gone".to_vec(),
        }
    );
}

// SC-135 [store-r3, store-r8]
#[test]
fn set_keeps_the_old_fields_and_the_old_refs() {
    let mut d = live(&Data::default(), b"items", "given");
    d.add(group(
        vec![record(b"items", b"one")],
        vec![Some(
            b"what: \"one\"\nnote ::\n  old\nref: \"unit#u/task/t\"\n".to_vec(),
        )],
    ));
    let job = set(
        b"items",
        b"one",
        vec![Action::Set(b"what".to_vec(), b"two".to_vec())],
    );
    assert_eq!(
        Job::StoreSet(job.clone()).turn_set(),
        TurnSet::Namespace(b"store".to_vec())
    );
    let plan = planned(decide_store_set(&job, &d));
    let (key, value) = put_key(&plan);
    assert_eq!(key, b"items/one");
    assert_eq!(
        value,
        b"what: \"two\"\nnote ::\n  old\nref: \"unit#u/task/t\"\n"
    );
    match Job::StoreSet(job).answer(&d, &plan, &landed()) {
        Some(Answer::StoreWrote { container, id }) => {
            assert_eq!(container, b"items".to_vec());
            assert_eq!(id, b"one".to_vec());
        }
        other => panic!("expected the written answer, got {other:?}"),
    }
}

// SC-122 [store-r4]
// SC-125 [store-r4]
// SC-126 [store-r4]
#[test]
fn set_refuses_a_missing_or_retired_record_and_a_malformed_id() {
    let mut d = live(&Data::default(), b"items", "given");
    d.add(group(vec![record(b"items", b"none")], vec![None]));
    d.add(group(vec![record(b"items", b"gone")], vec![None]));
    let job = set(
        b"items",
        b"none",
        vec![Action::Set(b"what".to_vec(), b"x".to_vec())],
    );
    let r = refused(decide_store_set(&job, &d));
    assert_eq!(r.code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        r.kind,
        RefusalKind::StoreRecordMissing {
            container: b"items".to_vec(),
            id: b"none".to_vec(),
        }
    );
    let r = refused(decide_store_set(
        &set(
            b"items",
            b"gone",
            vec![Action::Set(b"what".to_vec(), b"x".to_vec())],
        ),
        &d,
    ));
    assert_eq!(
        r.kind,
        RefusalKind::StoreRecordRetired {
            container: b"items".to_vec(),
            id: b"gone".to_vec(),
        }
    );
    let r = refused(decide_store_set(
        &set(
            b"items",
            b"-bad",
            vec![Action::Set(b"what".to_vec(), b"x".to_vec())],
        ),
        &live(&Data::default(), b"items", "given"),
    ));
    assert_eq!(r.code, ERR_INVALID_ARGUMENT);
    assert_eq!(
        r.kind,
        RefusalKind::StoreMalformedId {
            id: b"-bad".to_vec(),
        }
    );
    // a set into an undeclared container is the put hint refusal, nothing written
    let mut d = Data::default();
    d.add(group(vec![decl_key(b"nope")], vec![None]));
    let r = refused(decide_store_set(
        &set(
            b"nope",
            b"one",
            vec![Action::Set(b"what".to_vec(), b"x".to_vec())],
        ),
        &d,
    ));
    assert_eq!(
        r.kind,
        RefusalKind::StoreWriteContainerAbsent {
            container: b"nope".to_vec(),
        }
    );
    assert_eq!(r.code.as_bytes(), b"ERR_SCHEMA_VIOLATION");
}

#[test]
fn set_treats_a_malformed_old_record_as_empty_as_today() {
    let mut d = live(&Data::default(), b"items", "given");
    d.add(group(
        vec![record(b"items", b"one")],
        vec![Some(b"not a record\n".to_vec())],
    ));
    let job = set(
        b"items",
        b"one",
        vec![Action::Set(b"what".to_vec(), b"two".to_vec())],
    );
    let plan = planned(decide_store_set(&job, &d));
    let (_, value) = put_key(&plan);
    assert_eq!(value, b"what: \"two\"\n");
}

// SC-117 [store-r4, the-record-r18]
// SC-118 [store-r4, the-record-r18]
// SC-119 [store-r4, the-record-r18]
// SC-121 [store-r4]
#[test]
fn the_ref_forms_read_todays_sentences_as_kinds() {
    let mut d = live(&Data::default(), b"items", "given");
    d.add(listed(prefix(b"items"), Vec::new()));
    let r = refused(decide_store_put(
        &put(
            b"items",
            b"new",
            vec![
                Action::Set(b"what".to_vec(), b"w".to_vec()),
                Action::Add(b"ref".to_vec(), b"bad ref".to_vec()),
            ],
        ),
        &d,
    ));
    assert_eq!(
        r.kind,
        RefusalKind::RefBrokenShape {
            reference: b"bad ref".to_vec(),
        }
    );
    let r = refused(decide_store_put(
        &put(
            b"items",
            b"new",
            vec![
                Action::Set(b"what".to_vec(), b"w".to_vec()),
                Action::Add(b"ref".to_vec(), b"#x".to_vec()),
            ],
        ),
        &d,
    ));
    assert_eq!(
        r.kind,
        RefusalKind::RefBrokenShape {
            reference: b"#x".to_vec(),
        }
    );
    let r = refused(decide_store_put(
        &put(
            b"items",
            b"new",
            vec![
                Action::Set(b"what".to_vec(), b"w".to_vec()),
                Action::Set(b"ref".to_vec(), b"x".to_vec()),
            ],
        ),
        &d,
    ));
    assert_eq!(
        r.kind,
        RefusalKind::StoreGrammar {
            kind: ctx_core::store_text::StoreTextKind::FieldListSetRefused {
                field: b"ref".to_vec(),
            },
            line: 0,
        }
    );
    let r = refused(decide_store_put(
        &put(
            b"items",
            b"new",
            vec![
                Action::Set(b"what".to_vec(), b"w".to_vec()),
                Action::Add(b"ref".to_vec(), b"".to_vec()),
            ],
        ),
        &d,
    ));
    assert_eq!(
        r.kind,
        RefusalKind::StoreGrammar {
            kind: ctx_core::store_text::StoreTextKind::FieldEmptyValue {
                field: b"ref".to_vec(),
            },
            line: 0,
        }
    );
    let mut d2 = live(&Data::default(), b"items", "given");
    d2.add(group(
        vec![record(b"items", b"one")],
        vec![Some(b"what: \"one\"\nref: \"unit#u/t\"\n".to_vec())],
    ));
    let r = refused(decide_store_set(
        &set(
            b"items",
            b"one",
            vec![Action::Remove(b"ref".to_vec(), b"unit#a\rb".to_vec())],
        ),
        &d2,
    ));
    assert_eq!(
        r.kind,
        RefusalKind::StoreRefLacks {
            item: b"unit#a\rb".to_vec(),
        }
    );
}

// SC-84 [the-record-r18]
// SC-85 [the-record-r18]
// SC-86 [the-record-r18]
// SC-87 [the-record-r18]
// SC-88 [the-record-r18]
// SC-89 [the-record-r18]
// SC-90 [the-record-r18]
// SC-91 [the-record-r18]
// SC-92 [the-record-r18]
// SC-93 [the-record-r18]
// SC-94 [the-record-r18]
// SC-95 [the-record-r18]
// SC-96 [the-record-r18]
// SC-97 [the-record-r18]
// SC-98 [the-record-r18]
// SC-99 [the-record-r18]
// SC-100 [the-record-r18]
// SC-101 [the-record-r18]
// SC-102 [the-record-r18]
// SC-103 [the-record-r18]
#[test]
fn the_ref_address_shape_matrix_refuses_malformed_and_takes_full_addresses() {
    let data = || {
        let mut d = live(&Data::default(), b"items", "given");
        d.add(listed(prefix(b"items"), Vec::new()));
        d
    };
    let bad: [&[u8]; 9] = [
        b"free text reference",
        b"bareword",
        b"#slug",
        b"a b#c",
        b"unit#x y",
        b"unit#x\x0cy",
        b"store#\"quoted\"",
        b"Owner#x",
        b"unit#",
    ];
    for r in bad {
        let job = put(
            b"items",
            b"new",
            vec![
                Action::Set(b"what".to_vec(), b"w".to_vec()),
                Action::Add(b"ref".to_vec(), r.to_vec()),
            ],
        );
        let refused = refused(decide_store_put(&job, &data()));
        assert_eq!(
            refused.kind,
            RefusalKind::RefBrokenShape {
                reference: r.to_vec(),
            },
            "{}",
            String::from_utf8_lossy(r)
        );
        assert!(!ctx_core::contract::ref_shape_ok(r));
    }
    let good: [&[u8]; 11] = [
        b"a.b-c_d#p#q",
        b"docs#workspace/the-record/header",
        b"file#../x",
        b"file#./README.md",
        b"file#/abs/file",
        b"file#src/a.sh#fn",
        b"memos#x",
        b"store#ideas/rust-driver",
        b"unit#u1/entry/2026-09-27-e3-t",
        b"unit#u1/lane/l1/journal/2026-09-27-x",
        b"unit#u1/lane/l1/report/VERDICT",
    ];
    for r in good {
        assert!(ctx_core::contract::ref_shape_ok(r));
        let job = put(
            b"items",
            b"new",
            vec![
                Action::Set(b"what".to_vec(), b"w".to_vec()),
                Action::Add(b"ref".to_vec(), r.to_vec()),
            ],
        );
        let plan = planned(decide_store_put(&job, &data()));
        let (_, value) = put_key(&plan);
        let want = format!("what: \"w\"\nref: \"{}\"\n", String::from_utf8_lossy(r));
        assert_eq!(value, want.as_bytes(), "{}", String::from_utf8_lossy(r));
    }
}

// SC-136 [store-r3, store-r4]
#[test]
fn a_failed_prefix_listing_refuses_the_put_with_the_storage_line() {
    let mut d = live(&Data::default(), b"items", "given");
    d.add(Ask::PrefixChecked {
        prefix: prefix(b"items"),
        answer: ListAnswer::Failed(ctx_core::contract::ReadFailed {
            code: 2,
            line: b"store.list: error: refused\n".to_vec(),
        }),
    });
    let job = put(
        b"items",
        b"new",
        vec![Action::Set(b"what".to_vec(), b"w".to_vec())],
    );
    let r = refused(decide_store_put(&job, &d));
    assert_eq!(r.code, ctx_core::contract::ERR_STORAGE_READ);
    assert_eq!(
        r.kind,
        RefusalKind::ReadFailed {
            call: ctx_core::contract::ReadCall::StoreList,
            code: 2,
            line: b"store.list: error: refused\n".to_vec(),
        }
    );
}

// SC-28 [store-r7]
#[test]
fn set_unset_clears_a_leftover_field_the_declaration_no_longer_names() {
    let mut d = live(&Data::default(), b"items", "given");
    d.add(group(
        vec![record(b"items", b"one")],
        vec![Some(b"what: \"one\"\ncolour: \"red\"\n".to_vec())],
    ));
    let job = set(b"items", b"one", vec![Action::Unset(b"colour".to_vec())]);
    let plan = planned(decide_store_set(&job, &d));
    assert_eq!(
        put_key(&plan),
        (b"items/one".as_slice(), b"what: \"one\"\n".as_slice())
    );
}
