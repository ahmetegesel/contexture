//! The store verbs over a migrated `_decl/<container>` declaration and its format-2 records,
//! decided from handed data with no storage, no process, and no clock: get's removal check,
//! put's mechanical birth, set's trace and version, delete's trace and removal record, the
//! declaration's forward change, and check's mechanical-field stripping.

#![cfg(test)]

use ctx_core::contract::{
    Answer, Ask, Data, Decision, Function, GroupAnswer, Key, Lacked, Landed, Landing, ListAnswer,
    Plan, Refusal, RefusalKind, StoreCheckRow, TurnSet, Write, ERR_ENTITY_NOT_FOUND,
};
use ctx_core::job::{
    Caller, Job, StoreChange, StoreCheckContainer, StoreDelete, StoreGet, StorePut, StoreSet,
};
use ctx_core::record_write::declaration::DeclarationRecord;
use ctx_core::store_text::{parse, Action};
use ctx_core::store_write::decide_store_put;

const DECL: &[u8] = b"module: \"store\"\nparent: \"\"\nname: \"items\"\ndescription: \"items\"\nminting: \"given\"\nfields: \"what: required line\"\n_born: \"2026-12-25T09:40:03.120544Z\"\n_changed: \"2026-12-25T09:40:03.120544Z\"\n_change: \"not_said\"\n_version: \"1\"\n";
const NOW: &[u8] = b"2026-12-26T10:00:00.000000Z";

fn key(container: &[u8], id: &[u8]) -> Key {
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

fn put(id: &[u8], actions: Vec<Action>) -> StorePut {
    StorePut {
        caller: Caller::default(),
        namespace: b"store".to_vec(),
        container: b"items".to_vec(),
        id: id.to_vec(),
        actions,
        now: NOW.to_vec(),
        date: b"2026-12-26".to_vec(),
        seed: 7,
        who: 4242,
        counter: 0,
        migrated: Some(DECL.to_vec()),
    }
}

fn set(id: &[u8], actions: Vec<Action>) -> StoreSet {
    StoreSet {
        caller: Caller::default(),
        namespace: b"store".to_vec(),
        container: b"items".to_vec(),
        id: id.to_vec(),
        actions,
        now: NOW.to_vec(),
        date: b"2026-12-26".to_vec(),
        migrated: Some(DECL.to_vec()),
    }
}

fn delete(id: &[u8]) -> StoreDelete {
    StoreDelete {
        caller: Caller::default(),
        namespace: b"store".to_vec(),
        container: b"items".to_vec(),
        id: id.to_vec(),
        now: NOW.to_vec(),
        migrated: Some(DECL.to_vec()),
    }
}

#[test]
fn a_migrated_put_reads_the_keys_and_fixed_removal_records_then_births_the_record() {
    let job = put(b"new", vec![Action::Set(b"what".to_vec(), b"w".to_vec())]);
    let wrapped = Job::StorePut(job.clone());
    assert_eq!(wrapped.function(), Function::StorePut);
    assert_eq!(wrapped.turn_set(), TurnSet::Namespace(b"store".to_vec()));
    let mut d = Data::default();
    match lacked(decide_store_put(&job, &d)) {
        Lacked::PrefixChecked { prefix: p } => assert_eq!(p, prefix(b"items")),
        other => panic!("expected the items listing, got {other:?}"),
    }
    d.add(listed(prefix(b"items"), Vec::new()));
    match lacked(decide_store_put(&job, &d)) {
        Lacked::PrefixChecked { prefix: p } => assert_eq!(p, Key::new(b"_trace/items/".to_vec())),
        other => panic!("expected the trace listing, got {other:?}"),
    }
    d.add(listed(
        Key::new(b"_trace/items/".to_vec()),
        vec![b"_trace/items/gone/removed".to_vec()],
    ));
    let retired = refused(decide_store_put(&put(b"gone", vec![]), &d));
    assert_eq!(retired.code, ctx_core::contract::ERR_ENTITY_EXISTS);
    let plan = planned(decide_store_put(&job, &d));
    assert_eq!(plan.writes.len(), 1);
    match &plan.writes[0] {
        Write::Put { key: k, value } => {
            assert_eq!(k.as_bytes(), b"items/new");
            assert_eq!(
                value.as_slice(),
                [
                    "what: \"w\"\n",
                    "_born: \"2026-12-26T10:00:00.000000Z\"\n",
                    "_changed: \"2026-12-26T10:00:00.000000Z\"\n",
                    "_change: \"not_said\"\n",
                    "_version: \"1\"\n",
                ]
                .concat()
                .as_bytes()
            );
        }
        other => panic!("expected the record put, got {other:?}"),
    }
}

#[test]
fn a_migrated_set_writes_the_changed_record_with_its_trace_conditioned_on_the_old_bytes() {
    let old = b"what: \"old\"\n_change: \"not_said\"\n_version: \"1\"\n".to_vec();
    let job = set(b"one", vec![Action::Set(b"what".to_vec(), b"new".to_vec())]);
    let mut d = Data::default();
    match lacked(Job::StoreSet(job.clone()).decide(&d)) {
        Lacked::Group { keys } => assert_eq!(keys, vec![key(b"items", b"one")]),
        other => panic!("expected the record group, got {other:?}"),
    }
    d.add(group(vec![key(b"items", b"one")], vec![Some(old.clone())]));
    let plan = planned(Job::StoreSet(job).decide(&d));
    assert_eq!(plan.writes.len(), 2);
    match &plan.writes[0] {
        Write::PutIf {
            key: k,
            value,
            expect,
        } => {
            assert_eq!(k.as_bytes(), b"items/one");
            assert_eq!(
                value.as_slice(),
                b"what: \"new\"\n_changed: \"2026-12-26T10:00:00.000000Z\"\n_change: \"not_said\"\n_version: \"2\"\n"
            );
            assert_eq!(expect.as_bytes().len(), 64);
        }
        other => panic!("expected the conditional record put, got {other:?}"),
    }
    match &plan.writes[1] {
        Write::PutIf {
            key: k,
            value,
            expect,
            ..
        } => {
            assert_eq!(k.as_bytes(), b"_trace/items/one/1");
            assert!(std::str::from_utf8(value)
                .unwrap()
                .starts_with("record: \"store#items/one\"\nversion: \"1\"\n"));
            assert_eq!(expect.as_bytes(), b"absent");
        }
        other => panic!("expected the trace put, got {other:?}"),
    }
}

#[test]
fn a_migrated_delete_removes_with_a_version_trace_and_a_fixed_removal_record() {
    let old = b"what: \"x\"\n_change: \"not_said\"\n_version: \"1\"\n".to_vec();
    let job = delete(b"one");
    let mut d = Data::default();
    match lacked(Job::StoreDelete(job.clone()).decide(&d)) {
        Lacked::Group { keys } => assert_eq!(keys, vec![key(b"items", b"one")]),
        other => panic!("expected the record group, got {other:?}"),
    }
    d.add(group(vec![key(b"items", b"one")], vec![Some(old)]));
    let plan = planned(Job::StoreDelete(job.clone()).decide(&d));
    assert_eq!(plan.writes.len(), 3);
    assert!(
        matches!(&plan.writes[0], Write::DeleteIf { key, .. } if key.as_bytes() == b"items/one")
    );
    assert!(
        matches!(&plan.writes[1], Write::PutIf { key, .. } if key.as_bytes() == b"_trace/items/one/1")
    );
    match &plan.writes[2] {
        Write::PutIf {
            key: k,
            value,
            expect,
            ..
        } => {
            assert_eq!(k.as_bytes(), b"_trace/items/one/removed");
            assert_eq!(expect.as_bytes(), b"absent");
            let rec = parse(value).expect("removal record parses");
            assert_eq!(rec.value(b"removed"), b"true");
            assert_eq!(rec.value(b"why"), b"removed");
            assert_eq!(rec.value(b"at"), NOW);
        }
        other => panic!("expected the removal record put, got {other:?}"),
    }
    match Job::StoreDelete(job).answer(&d, &plan, &landed()) {
        Some(Answer::StoreDeleted { id }) => assert_eq!(id, b"one".to_vec()),
        other => panic!("expected the deleted answer, got {other:?}"),
    }
}

#[test]
fn a_migrated_missing_record_checks_the_fixed_removal_record_for_retirement() {
    let job = Job::StoreGet(StoreGet {
        caller: Caller::default(),
        container: b"items".to_vec(),
        id: b"gone".to_vec(),
        declaration: Some(DECL.to_vec()),
    });
    let mut d = Data::default();
    d.add(group(vec![key(b"items", b"gone")], vec![None]));
    match job.decide(&d) {
        Decision::Lacked(l) => match l {
            Lacked::Group { keys } => {
                assert_eq!(keys, vec![Key::new(b"_trace/items/gone/removed".to_vec())]);
            }
            other => panic!("expected the removal group, got {other:?}"),
        },
        other => panic!("expected a lack, got {other:?}"),
    }
    d.add(group(
        vec![Key::new(b"_trace/items/gone/removed".to_vec())],
        vec![Some(
            b"removed: \"true\"\nwhy: \"removed\"\nat: \"2026-12-26T10:00:00.000000Z\"\n".to_vec(),
        )],
    ));
    let r = refused(job.decide(&d));
    assert_eq!(r.code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        r.kind,
        RefusalKind::StoreRecordRetired {
            container: b"items".to_vec(),
            id: b"gone".to_vec(),
        }
    );
}

#[test]
fn a_migrated_declaration_changes_forward_with_its_mechanical_fields() {
    let job = Job::StoreChange(StoreChange {
        caller: Caller::default(),
        namespace: b"store".to_vec(),
        container: b"items".to_vec(),
        actions: vec![Action::Set(b"description".to_vec(), b"renamed".to_vec())],
        date: b"2026-12-26".to_vec(),
        now: NOW.to_vec(),
        migrated: Some(DECL.to_vec()),
    });
    let plan = planned(job.decide(&Data::default()));
    assert_eq!(plan.writes.len(), 1);
    match &plan.writes[0] {
        Write::PutIf { key: k, value, .. } => {
            assert_eq!(k.as_bytes(), b"_decl/items");
            let dr = DeclarationRecord::parse_at(b"store", b"_decl/items", value)
                .expect("changed declaration parses");
            assert_eq!(dr.description, b"renamed");
            assert_eq!(dr.mechanical[3].values[0], b"2");
            assert_eq!(dr.mechanical[1].values[0], NOW);
        }
        other => panic!("expected the declaration put, got {other:?}"),
    }
}

#[test]
fn a_migrated_check_strips_the_mechanical_fields_before_conformance() {
    let job = StoreCheckContainer {
        caller: Caller::default(),
        container: b"items".to_vec(),
        declaration: Some(DECL.to_vec()),
        declaration_file: None,
    };
    let mut d = Data::default();
    d.add(listed(prefix(b"items"), vec![b"items/one".to_vec()]));
    d.add(group(
        vec![key(b"items", b"one")],
        vec![Some(
            b"what: \"x\"\n_change: \"not_said\"\n_version: \"1\"\n".to_vec(),
        )],
    ));
    let job = Job::StoreCheckContainer(job);
    planned(job.decide(&d));
    match job.answer(&d, &Plan::read(), &landed()) {
        Some(Answer::StoreChecked { rows, .. }) => {
            assert_eq!(rows, Vec::<StoreCheckRow>::new());
        }
        other => panic!("expected the checked answer, got {other:?}"),
    }
}
