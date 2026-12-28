//! The store verbs over a migrated `_decl/<container>` declaration and its format-2 records,
//! decided from handed data with no storage, no process, and no clock: get's removal check,
//! put's mechanical birth, set's trace and version, delete's trace and removal record, the
//! declaration's forward change, and check's mechanical-field stripping.

#![cfg(test)]

use ctx_core::contract::{
    Answer, Ask, Data, Decision, Function, GroupAnswer, Key, Lacked, Landed, Landing, ListAnswer,
    Plan, Refusal, RefusalKind, StoreCheckRow, TurnSet, Write, ERR_ENTITY_NOT_FOUND,
    ERR_INVALID_ARGUMENT,
};
use ctx_core::job::{
    Caller, Job, StoreChange, StoreCheckContainer, StoreDeclare, StoreDelete, StoreDrop, StoreGet,
    StorePut, StoreSet,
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
        reason: b"test reason".to_vec(),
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
        Write::PutIf {
            key: k,
            value,
            expect,
        } => {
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
            assert_eq!(expect.as_bytes(), b"absent");
        }
        other => panic!("expected the conditional record put, got {other:?}"),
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
    match &plan.writes[1] {
        Write::PutIf {
            key, value, expect, ..
        } => {
            assert_eq!(key.as_bytes(), b"_trace/items/one/1");
            assert_eq!(expect.as_bytes(), b"absent");
            let text = std::str::from_utf8(value).expect("trace utf8");
            assert!(text.contains("why: \"test reason\"\n"), "{text}");
            assert!(text.contains("change: \"not_said\"\n"), "{text}");
        }
        other => panic!("expected the trace put, got {other:?}"),
    }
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
            assert_eq!(rec.value(b"why"), b"test reason");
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
    assert_eq!(plan.writes.len(), 2);
    match &plan.writes[0] {
        Write::PutIf {
            key: k,
            value,
            expect,
        } => {
            assert_eq!(k.as_bytes(), b"_trace/_decl/items/1");
            assert_eq!(expect.as_bytes(), b"absent");
            let text = std::str::from_utf8(value).expect("trace utf8");
            assert!(text.contains("record: \"store#_decl/items\"\n"), "{text}");
            assert!(text.contains("version: \"1\"\n"), "{text}");
            assert!(
                text.contains(&format!("at: \"{}\"\n", String::from_utf8_lossy(NOW))),
                "{text}"
            );
            assert!(text.contains("fingerprint: \""), "{text}");
            assert!(
                text.contains(&format!(
                    "fingerprint: \"{}\"\n",
                    String::from_utf8_lossy(&ctx_core::sha256::hex(DECL))
                )),
                "{text}"
            );
            assert!(text.contains("whole ::\n  module: \"store\"\n"), "{text}");
            assert!(text.contains("  description: \"items\"\n"), "{text}");
        }
        other => panic!("expected the declaration trace put, got {other:?}"),
    }
    match &plan.writes[1] {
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

#[test]
fn a_migrated_create_and_equal_set_carry_conditions_against_a_concurrent_change() {
    let job = put(b"new", vec![Action::Set(b"what".to_vec(), b"w".to_vec())]);
    let mut d = Data::default();
    d.add(listed(prefix(b"items"), Vec::new()));
    d.add(listed(Key::new(b"_trace/items/".to_vec()), Vec::new()));
    let plan = planned(decide_store_put(&job, &d));
    assert_eq!(plan.writes.len(), 1);
    match &plan.writes[0] {
        Write::PutIf { key: k, expect, .. } => {
            assert_eq!(k.as_bytes(), b"items/new");
            assert_eq!(expect.as_bytes(), b"absent");
        }
        other => panic!("expected the conditional create, got {other:?}"),
    }

    let old = b"what: \"x\"\n_change: \"not_said\"\n_version: \"1\"\n".to_vec();
    let job = set(b"one", vec![Action::Set(b"what".to_vec(), b"x".to_vec())]);
    let mut d = Data::default();
    d.add(group(vec![key(b"items", b"one")], vec![Some(old.clone())]));
    let plan = planned(Job::StoreSet(job).decide(&d));
    assert_eq!(plan.writes.len(), 1);
    match &plan.writes[0] {
        Write::PutIf {
            key: k,
            value,
            expect,
        } => {
            assert_eq!(k.as_bytes(), b"items/one");
            assert_eq!(value.as_slice(), old.as_slice());
            assert_eq!(expect.as_bytes(), ctx_core::sha256::hex(&old).as_slice());
            let changed = b"what: \"y\"\n_changed: \"2026-12-26T10:00:00.000000Z\"\n_change: \"not_said\"\n_version: \"2\"\n";
            assert_ne!(
                expect.as_bytes(),
                ctx_core::sha256::hex(changed).as_slice(),
                "a concurrent change's bytes do not match the equal set's fingerprint"
            );
        }
        other => panic!("expected the conditional equal set, got {other:?}"),
    }
}

#[test]
fn a_migrated_drop_traces_every_record_and_the_declaration_with_conditions() {
    let old_one = b"what: \"one\"\n_change: \"not_said\"\n_version: \"1\"\n".to_vec();
    let old_two = b"what: \"two\"\n_change: \"not_said\"\n_version: \"2\"\n".to_vec();
    let job = Job::StoreDelete(StoreDelete {
        caller: Caller::default(),
        namespace: b"store".to_vec(),
        container: b"containers".to_vec(),
        id: b"items".to_vec(),
        reason: b"test drop reason".to_vec(),
        now: NOW.to_vec(),
        migrated: Some(DECL.to_vec()),
    });
    let mut d = Data::default();
    match lacked(job.decide(&d)) {
        Lacked::PrefixChecked { prefix: p } => assert_eq!(p, prefix(b"items")),
        other => panic!("expected the items listing, got {other:?}"),
    }
    d.add(listed(
        prefix(b"items"),
        vec![b"items/one".to_vec(), b"items/two".to_vec()],
    ));
    let one_key = key(b"items", b"one");
    let two_key = key(b"items", b"two");
    match lacked(job.decide(&d)) {
        Lacked::Group { keys } => assert_eq!(keys, vec![one_key.clone(), two_key.clone()]),
        other => panic!("expected the record group, got {other:?}"),
    }
    d.add(group(
        vec![one_key.clone(), two_key.clone()],
        vec![Some(old_one.clone()), Some(old_two.clone())],
    ));
    let plan = planned(job.decide(&d));
    assert_eq!(plan.writes.len(), 8);
    let expect_delete = |i: usize, k: &[u8], old: &[u8]| match &plan.writes[i] {
        Write::DeleteIf { key, expect } => {
            assert_eq!(key.as_bytes(), k);
            assert_eq!(expect.as_bytes(), ctx_core::sha256::hex(old).as_slice());
        }
        other => panic!("expected the record delete, got {other:?}"),
    };
    expect_delete(0, b"items/one", &old_one);
    match &plan.writes[1] {
        Write::PutIf { key, value, expect } => {
            assert_eq!(key.as_bytes(), b"_trace/items/one/1");
            assert_eq!(expect.as_bytes(), b"absent");
            let text = std::str::from_utf8(value).expect("trace utf8");
            assert!(text.contains("record: \"store#items/one\"\n"), "{text}");
            assert!(text.contains("why: \"test drop reason\"\n"), "{text}");
            assert!(text.contains("whole ::\n  what: \"one\"\n"), "{text}");
            assert!(
                text.contains(&format!(
                    "fingerprint: \"{}\"\n",
                    String::from_utf8_lossy(&ctx_core::sha256::hex(&old_one))
                )),
                "{text}"
            );
        }
        other => panic!("expected the one trace, got {other:?}"),
    }
    match &plan.writes[2] {
        Write::PutIf { key, value, expect } => {
            assert_eq!(key.as_bytes(), b"_trace/items/one/removed");
            assert_eq!(expect.as_bytes(), b"absent");
            let rec = parse(value).expect("removal record parses");
            assert_eq!(rec.value(b"removed"), b"true");
            assert_eq!(rec.value(b"why"), b"test drop reason");
            assert_eq!(rec.value(b"at"), NOW);
        }
        other => panic!("expected the one removal record, got {other:?}"),
    }
    expect_delete(3, b"items/two", &old_two);
    match &plan.writes[4] {
        Write::PutIf { key, value, .. } => {
            assert_eq!(key.as_bytes(), b"_trace/items/two/2");
            let text = std::str::from_utf8(value).expect("trace utf8");
            assert!(text.contains("record: \"store#items/two\"\n"), "{text}");
            assert!(text.contains("version: \"2\"\n"), "{text}");
            assert!(text.contains("whole ::\n  what: \"two\"\n"), "{text}");
        }
        other => panic!("expected the two trace, got {other:?}"),
    }
    match &plan.writes[6] {
        Write::PutIf { key, value, expect } => {
            assert_eq!(key.as_bytes(), b"_trace/_decl/items/1");
            assert_eq!(expect.as_bytes(), b"absent");
            let text = std::str::from_utf8(value).expect("trace utf8");
            assert!(text.contains("record: \"store#_decl/items\"\n"), "{text}");
            assert!(text.contains("why: \"test drop reason\"\n"), "{text}");
            assert!(text.contains("whole ::\n  module: \"store\"\n"), "{text}");
            assert!(
                text.contains(&format!(
                    "fingerprint: \"{}\"\n",
                    String::from_utf8_lossy(&ctx_core::sha256::hex(DECL))
                )),
                "{text}"
            );
        }
        other => panic!("expected the declaration trace, got {other:?}"),
    }
    match &plan.writes[7] {
        Write::PutIf { key, value, expect } => {
            assert_eq!(key.as_bytes(), b"_decl/items");
            assert_eq!(expect.as_bytes(), ctx_core::sha256::hex(DECL).as_slice());
            let dr = DeclarationRecord::parse_at(b"store", b"_decl/items", value)
                .expect("dropped declaration parses");
            assert_eq!(dr.state.as_deref(), Some(&b"dropped"[..]));
            assert_eq!(dr.mechanical[3].values[0], b"2");
        }
        other => panic!("expected the dropped declaration, got {other:?}"),
    }
    let stale = b"what: \"changed\"\n_change: \"not_said\"\n_version: \"2\"\n";
    assert_ne!(
        ctx_core::sha256::hex(&old_one),
        ctx_core::sha256::hex(stale),
        "a record changed between the listing and the batch no longer matches the condition"
    );
}

const DROPPED_ITEMS: &[u8] = b"module: \"store\"\nparent: \"\"\nname: \"items\"\ndescription: \"old\"\nminting: \"given\"\nfields: \"what: required line\"\nstate: \"dropped\"\n_born: \"2026-12-25T09:40:03.120544Z\"\n_changed: \"2026-12-25T09:40:03.120544Z\"\n_change: \"not_said\"\n_version: \"2\"\n";

#[test]
fn a_dropped_migrated_declaration_declared_again_continues_after_its_last_trace_and_a_later_drop_succeeds(
) {
    let job = Job::StoreDeclare(StoreDeclare {
        caller: Caller::default(),
        namespace: b"store".to_vec(),
        container: b"items".to_vec(),
        actions: vec![
            Action::Set(b"description".to_vec(), b"again".to_vec()),
            Action::Set(b"minting".to_vec(), b"given".to_vec()),
            Action::Add(b"fields".to_vec(), b"what: required line".to_vec()),
        ],
        date: b"2026-12-26".to_vec(),
        now: NOW.to_vec(),
        migrated: Some(DROPPED_ITEMS.to_vec()),
    });
    let mut d = Data::default();
    match lacked(job.decide(&d)) {
        Lacked::Prefix { prefix } => assert_eq!(prefix.as_bytes(), b"_trace/_decl/items/"),
        other => panic!("expected the trace prefix listing, got {other:?}"),
    }
    d.add(Ask::Prefix {
        prefix: Key::new(b"_trace/_decl/items/".to_vec()),
        answer: ListAnswer::Keys(vec![
            b"_trace/_decl/items/1".to_vec(),
            b"_trace/_decl/items/4".to_vec(),
            b"_trace/_decl/items/removed".to_vec(),
            b"_trace/_decl/items/odd".to_vec(),
        ]),
    });
    let plan = planned(job.decide(&d));
    assert_eq!(plan.writes.len(), 1);
    let new_bytes = match &plan.writes[0] {
        Write::PutIf { key, value, expect } => {
            assert_eq!(key.as_bytes(), b"_decl/items");
            assert_eq!(
                expect.as_bytes(),
                ctx_core::sha256::hex(DROPPED_ITEMS).as_slice()
            );
            let dr = DeclarationRecord::parse_at(b"store", b"_decl/items", value)
                .expect("re-declared declaration parses at its identity");
            assert_eq!(dr.state, None);
            assert_eq!(dr.description, b"again");
            assert_eq!(dr.mechanical[0].values[0], NOW);
            assert_eq!(dr.mechanical[1].values[0], NOW);
            assert_eq!(dr.mechanical[2].values[0], b"not_said");
            assert_eq!(dr.mechanical[3].values[0], b"5");
            value.clone()
        }
        other => panic!("expected the re-declared declaration put, got {other:?}"),
    };
    // the old traces stay: the plan touches no trace key, it only replaces the dropped record
    let drop_job = Job::StoreDelete(StoreDelete {
        caller: Caller::default(),
        namespace: b"store".to_vec(),
        container: b"containers".to_vec(),
        id: b"items".to_vec(),
        reason: b"test drop reason".to_vec(),
        now: NOW.to_vec(),
        migrated: Some(new_bytes.clone()),
    });
    let mut d2 = Data::default();
    match lacked(drop_job.decide(&d2)) {
        Lacked::PrefixChecked { prefix } => assert_eq!(prefix.as_bytes(), b"items/"),
        other => panic!("expected the items listing, got {other:?}"),
    }
    d2.add(listed(prefix(b"items"), Vec::new()));
    let drop_plan = planned(drop_job.decide(&d2));
    assert!(
        drop_plan.writes.iter().any(
            |w| matches!(w, Write::PutIf { key, .. } if key.as_bytes() == b"_trace/_decl/items/5")
        ),
        "the later drop traces at the continued version"
    );
    assert!(
        !drop_plan.writes.iter().any(
            |w| matches!(w, Write::PutIf { key, .. } if key.as_bytes() == b"_trace/_decl/items/1")
        ),
        "the earlier trace stays untouched"
    );
    match drop_plan.writes.last().expect("declaration put") {
        Write::PutIf { key, value, expect } => {
            assert_eq!(key.as_bytes(), b"_decl/items");
            assert_eq!(
                expect.as_bytes(),
                ctx_core::sha256::hex(&new_bytes).as_slice()
            );
            let dr = DeclarationRecord::parse_at(b"store", b"_decl/items", value)
                .expect("dropped again declaration parses");
            assert_eq!(dr.state.as_deref(), Some(&b"dropped"[..]));
            assert_eq!(dr.mechanical[3].values[0], b"6");
        }
        other => panic!("expected the dropped declaration put, got {other:?}"),
    }
}

#[test]
fn a_new_declaration_on_a_migrated_drawer_is_born_at_decl_with_mechanical_fields() {
    let job = Job::StoreDeclare(StoreDeclare {
        caller: Caller::default(),
        namespace: b"store".to_vec(),
        container: b"fresh".to_vec(),
        actions: vec![
            Action::Set(b"description".to_vec(), b"the fresh container".to_vec()),
            Action::Set(b"minting".to_vec(), b"given".to_vec()),
            Action::Add(b"fields".to_vec(), b"what: required line".to_vec()),
        ],
        date: b"2026-12-26".to_vec(),
        now: NOW.to_vec(),
        migrated: Some(Vec::new()),
    });
    let plan = planned(job.decide(&Data::default()));
    assert_eq!(plan.writes.len(), 1);
    match &plan.writes[0] {
        Write::PutIf { key, value, expect } => {
            assert_eq!(key.as_bytes(), b"_decl/fresh");
            assert_eq!(expect.as_bytes(), b"absent");
            let dr = DeclarationRecord::parse_at(b"store", b"_decl/fresh", value)
                .expect("new declaration parses at its identity");
            assert_eq!(dr.module, b"store");
            assert_eq!(dr.parent, b"");
            assert_eq!(dr.name, b"fresh");
            assert_eq!(dr.description, b"the fresh container");
            assert_eq!(dr.minting, b"given");
            assert_eq!(dr.fields, vec![b"what: required line".to_vec()]);
            assert_eq!(dr.mechanical[0].values[0], NOW);
            assert_eq!(dr.mechanical[1].values[0], NOW);
            assert_eq!(dr.mechanical[2].values[0], b"not_said");
            assert_eq!(dr.mechanical[3].values[0], b"1");
        }
        other => panic!("expected the new declaration record, got {other:?}"),
    }
}

#[test]
fn a_store_delete_and_drop_refuse_an_empty_reason_before_reading() {
    let mut job = delete(b"one");
    job.reason = Vec::new();
    let r = refused(Job::StoreDelete(job).decide(&Data::default()));
    assert_eq!(r.code, ERR_INVALID_ARGUMENT);
    assert_eq!(r.kind, RefusalKind::RecordRemovalNoReason);
    let mut job = delete(b"one");
    job.container = b"containers".to_vec();
    job.id = b"items".to_vec();
    job.reason = Vec::new();
    let r = refused(Job::StoreDelete(job).decide(&Data::default()));
    assert_eq!(r.code, ERR_INVALID_ARGUMENT);
    assert_eq!(r.kind, RefusalKind::RecordRemovalNoReason);
    let private = Job::StoreDrop(StoreDrop {
        caller: Caller::default(),
        namespace: b"store".to_vec(),
        container: b"items".to_vec(),
        owner: b"pkg".to_vec(),
        reason: Vec::new(),
    });
    let r = refused(private.decide(&Data::default()));
    assert_eq!(r.code, ERR_INVALID_ARGUMENT);
    assert_eq!(r.kind, RefusalKind::RecordRemovalNoReason);
}

#[test]
fn removed_store_answer_reads_the_removal_record_and_the_legacy_retired_list() {
    let record =
        b"removed: \"true\"\nwhy: \"the memo was let go\"\nat: \"2026-12-26T10:00:00.000000Z\"\n";
    let ans = ctx_core::store_decl::removed_store_answer(Some(DECL), Some(record), b"one")
        .expect("a removal record answers");
    assert_eq!(ans.why, b"the memo was let go".to_vec());
    assert_eq!(ans.at, NOW.to_vec());
    let migrated = b"removed: \"true\"\nwhy: \"retired before the migration\"\nat: \"2026-12-26T10:00:00.000000Z\"\n";
    let ans = ctx_core::store_decl::removed_store_answer(Some(DECL), Some(migrated), b"gone")
        .expect("a migrated retired id answers");
    assert_eq!(ans.why, ctx_core::wire::RETIRED_BEFORE_MIGRATION.to_vec());
    assert_eq!(ans.at, NOW.to_vec());
    let legacy = b"description: \"items\"\nminting: \"given\"\nretired: \"Gone\"\n";
    let ans = ctx_core::store_decl::removed_store_answer(Some(legacy), None, b"gone")
        .expect("a legacy retired id answers");
    assert_eq!(ans.why, ctx_core::wire::RETIRED_BEFORE_MIGRATION.to_vec());
    assert!(ans.at.is_empty());
    assert!(ctx_core::store_decl::removed_store_answer(Some(DECL), None, b"gone").is_none());
    let malformed = b"removed: \"false\"\nwhy: \"x\"\nat: \"t\"\n";
    assert!(
        ctx_core::store_decl::removed_store_answer(Some(DECL), Some(malformed), b"gone").is_none()
    );
}

#[test]
fn a_migrated_set_and_delete_trace_carries_the_handed_caller() {
    let old = b"what: \"old\"\n_change: \"not_said\"\n_version: \"1\"\n".to_vec();
    let mut job = set(b"one", vec![Action::Set(b"what".to_vec(), b"new".to_vec())]);
    job.caller = Caller::harness(b"ses_01".to_vec());
    let mut d = Data::default();
    d.add(group(vec![key(b"items", b"one")], vec![Some(old.clone())]));
    let plan = planned(Job::StoreSet(job).decide(&d));
    let trace = match &plan.writes[1] {
        Write::PutIf { value, .. } => String::from_utf8(value.clone()).expect("trace utf8"),
        other => panic!("expected the trace put, got {other:?}"),
    };
    assert!(
        trace.starts_with(
            "record: \"store#items/one\"\nversion: \"1\"\nat: \"2026-12-26T10:00:00.000000Z\"\nchange: \"not_said\"\ncaller: \"harness:ses_01\"\nfingerprint: \""
        ),
        "{trace}"
    );

    let mut job = delete(b"one");
    job.caller = Caller::harness(b"ses_01".to_vec());
    let mut d = Data::default();
    d.add(group(vec![key(b"items", b"one")], vec![Some(old)]));
    let plan = planned(Job::StoreDelete(job).decide(&d));
    let trace = match &plan.writes[1] {
        Write::PutIf { value, .. } => String::from_utf8(value.clone()).expect("trace utf8"),
        other => panic!("expected the trace put, got {other:?}"),
    };
    assert!(
        trace.starts_with(
            "record: \"store#items/one\"\nversion: \"1\"\nat: \"2026-12-26T10:00:00.000000Z\"\nchange: \"not_said\"\nwhy: \"test reason\"\ncaller: \"harness:ses_01\"\nfingerprint: \""
        ),
        "{trace}"
    );
    let fixed = match &plan.writes[2] {
        Write::PutIf { value, .. } => String::from_utf8(value.clone()).expect("removal utf8"),
        other => panic!("expected the fixed removal record put, got {other:?}"),
    };
    assert!(!fixed.contains("caller"), "{fixed}");
    assert!(fixed.starts_with("removed: \"true\"\nwhy: \"test reason\"\nat: \""));
}

#[test]
fn a_migrated_declaration_change_and_drop_carry_the_handed_caller() {
    let change_job = Job::StoreChange(StoreChange {
        caller: Caller::harness(b"ses_01".to_vec()),
        namespace: b"store".to_vec(),
        container: b"items".to_vec(),
        actions: vec![Action::Set(b"description".to_vec(), b"renamed".to_vec())],
        date: b"2026-12-26".to_vec(),
        now: NOW.to_vec(),
        migrated: Some(DECL.to_vec()),
    });
    let plan = planned(change_job.decide(&Data::default()));
    let trace = match &plan.writes[0] {
        Write::PutIf { value, .. } => String::from_utf8(value.clone()).expect("trace utf8"),
        other => panic!("expected the declaration trace put, got {other:?}"),
    };
    assert!(
        trace.starts_with(
            "record: \"store#_decl/items\"\nversion: \"1\"\nat: \"2026-12-26T10:00:00.000000Z\"\nchange: \"not_said\"\ncaller: \"harness:ses_01\"\nfingerprint: \""
        ),
        "{trace}"
    );

    let old_one = b"what: \"one\"\n_change: \"not_said\"\n_version: \"1\"\n".to_vec();
    let drop_job = Job::StoreDelete(StoreDelete {
        caller: Caller::harness(b"ses_01".to_vec()),
        namespace: b"store".to_vec(),
        container: b"containers".to_vec(),
        id: b"items".to_vec(),
        reason: b"test drop reason".to_vec(),
        now: NOW.to_vec(),
        migrated: Some(DECL.to_vec()),
    });
    let mut d = Data::default();
    match lacked(drop_job.decide(&d)) {
        Lacked::PrefixChecked { prefix: p } => assert_eq!(p, prefix(b"items")),
        other => panic!("expected the items listing, got {other:?}"),
    }
    d.add(listed(prefix(b"items"), vec![b"items/one".to_vec()]));
    let one_key = key(b"items", b"one");
    match lacked(drop_job.decide(&d)) {
        Lacked::Group { keys } => assert_eq!(keys, vec![one_key.clone()]),
        other => panic!("expected the record group, got {other:?}"),
    }
    d.add(group(vec![one_key], vec![Some(old_one)]));
    let plan = planned(drop_job.decide(&d));
    assert_eq!(plan.writes.len(), 5);
    for index in [1usize, 3] {
        let trace = match &plan.writes[index] {
            Write::PutIf { value, .. } => String::from_utf8(value.clone()).expect("trace utf8"),
            other => panic!("expected a trace put, got {other:?}"),
        };
        assert!(
            trace.contains(
                "\nwhy: \"test drop reason\"\ncaller: \"harness:ses_01\"\nfingerprint: \""
            ),
            "{trace}"
        );
    }
    let fixed = match &plan.writes[2] {
        Write::PutIf { value, .. } => String::from_utf8(value.clone()).expect("removal utf8"),
        other => panic!("expected the fixed removal record put, got {other:?}"),
    };
    assert!(fixed.starts_with("removed: \"true\"\nwhy: \"test drop reason\"\nat: \""));
    assert!(!fixed.contains("caller"), "{fixed}");
}
