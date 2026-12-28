//! The private store reader's own, drop, and count jobs called with data: the declaration the
//! loop answered, the container's keys, and the owner the installer names. No storage, no
//! process, no clock.

#![cfg(test)]

use ctx_core::contract::{
    Answer, Ask, Data, Decision, Function, GroupAnswer, Key, Lacked, Landed, Landing, ListAnswer,
    Plan, Refusal, RefusalKind, TurnSet, Write,
};
use ctx_core::job::{Caller, Job, Mode, StoreCount, StoreDrop, StoreOwn};
use ctx_core::store_text::ERR_SCHEMA_VIOLATION;

fn declaration() -> Vec<u8> {
    b"description: \"items\"\nminting: \"given\"\nfields: \"what: required line\"\n".to_vec()
}

fn own(container: &[u8], owner: &[u8]) -> StoreOwn {
    StoreOwn {
        caller: Caller::default(),
        namespace: b"store".to_vec(),
        container: container.to_vec(),
        owner: owner.to_vec(),
        declaration: declaration(),
    }
}

fn drop(container: &[u8], owner: &[u8]) -> StoreDrop {
    StoreDrop {
        caller: Caller::default(),
        namespace: b"store".to_vec(),
        container: container.to_vec(),
        owner: owner.to_vec(),
        reason: b"test reason".to_vec(),
    }
}

fn count(container: &[u8]) -> StoreCount {
    StoreCount {
        caller: Caller::default(),
        namespace: b"store".to_vec(),
        container: container.to_vec(),
    }
}

fn decl_key(container: &[u8]) -> Key {
    Key::new([b"containers/", container].concat())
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

fn put_value(plan: &Plan, key: &Key) -> Vec<u8> {
    plan.put(key).expect("the declaration's put").to_vec()
}

#[test]
fn own_names_the_namespace_turn_and_asks_the_declaration() {
    let job = Job::StoreOwn(own(b"items", b"pkg"));
    assert_eq!(job.mode(), Mode::Write);
    assert_eq!(job.function(), Function::StoreOwn);
    assert_eq!(job.turn_set(), TurnSet::Namespace(b"store".to_vec()));
    match lacked(job.decide(&Data::default())) {
        Lacked::Group { keys } => assert_eq!(keys, vec![decl_key(b"items")]),
        other => panic!("expected the declaration's group, got {other:?}"),
    }
}

#[test]
fn own_declares_an_absent_name_with_its_owner() {
    let job = Job::StoreOwn(own(b"items", b"pkg"));
    // an absent declaration is answered as a group with no value
    let absent = Data::with(vec![group(vec![decl_key(b"items")], vec![None])]);
    let plan = planned(job.decide(&absent));
    assert_eq!(
        plan.writes,
        vec![Write::Put {
            key: decl_key(b"items"),
            value: declaration()
                .into_iter()
                .chain(b"owner: \"pkg\"\n".iter().copied())
                .collect(),
        }]
    );
    match job.answer(&absent, &plan, &landed()) {
        Some(Answer::StoreWrote { container, id }) => {
            assert_eq!(container, b"containers");
            assert_eq!(id, b"items");
        }
        other => panic!("expected the written name, got {other:?}"),
    }
}

#[test]
fn own_keeps_a_live_declarations_system_lines_for_the_same_owner() {
    let job = Job::StoreOwn(own(b"items", b"pkg"));
    let d = with_decl(
        b"description: \"items\"\nminting: \"given\"\nfields: \"what: required line\"\nowner: \"pkg\"\nretired: \"old\"\n",
    );
    let plan = planned(job.decide(&d));
    let value = put_value(&plan, &decl_key(b"items"));
    assert!(value.ends_with(b"owner: \"pkg\"\nretired: \"old\"\n"));
}

#[test]
fn own_refuses_a_live_declaration_another_owner_holds() {
    let job = Job::StoreOwn(own(b"items", b"pkg"));
    let d = with_decl(b"description: \"items\"\nminting: \"given\"\nowner: \"pkg-notes\"\n");
    let r = refused(job.decide(&d));
    assert_eq!(r.function, Function::StoreOwn);
    assert_eq!(r.code.as_bytes(), ERR_SCHEMA_VIOLATION.as_bytes());
    assert_eq!(
        r.kind,
        RefusalKind::StoreReaderOwned {
            container: b"items".to_vec(),
            owner: b"pkg-notes".to_vec(),
        }
    );
}

#[test]
fn own_inherits_a_dropped_names_retired_ids_and_owner() {
    let job = Job::StoreOwn(own(b"items", b"pkg"));
    let d = with_decl(
        b"description: \"old\"\nminting: \"given\"\nretired: \"a\"\nstate: \"dropped\"\n",
    );
    let plan = planned(job.decide(&d));
    let value = put_value(&plan, &decl_key(b"items"));
    assert!(value.ends_with(b"retired: \"a\"\nowner: \"pkg\"\n"));
}

#[test]
fn drop_names_the_namespace_turn_and_treats_an_absent_or_dropped_name_as_done() {
    let job = Job::StoreDrop(drop(b"items", b"pkg"));
    assert_eq!(job.mode(), Mode::Write);
    assert_eq!(job.function(), Function::StoreDrop);
    assert_eq!(job.turn_set(), TurnSet::Namespace(b"store".to_vec()));
    let absent = Data::with(vec![group(vec![decl_key(b"items")], vec![None])]);
    let empty = planned(job.decide(&absent));
    assert!(empty.writes.is_empty());
    match job.answer(&absent, &empty, &landed()) {
        Some(Answer::StoreWrote { container, id }) => {
            assert_eq!(container, b"containers");
            assert_eq!(id, b"items");
        }
        other => panic!("expected the dropped name, got {other:?}"),
    }
    let dropped = with_decl(b"description: \"old\"\nminting: \"given\"\nstate: \"dropped\"\n");
    assert!(planned(job.decide(&dropped)).writes.is_empty());
}

#[test]
fn drop_refuses_a_live_declaration_another_owner_holds() {
    let job = Job::StoreDrop(drop(b"items", b"pkg"));
    let other = with_decl(b"description: \"items\"\nminting: \"given\"\nowner: \"pkg-notes\"\n");
    let r = refused(job.decide(&other));
    assert_eq!(
        r.kind,
        RefusalKind::StoreReaderNotOwned {
            container: b"items".to_vec(),
            held: b"pkg-notes".to_vec(),
        }
    );
    assert_eq!(r.code.as_bytes(), ERR_SCHEMA_VIOLATION.as_bytes());
    let workspace = with_decl(b"description: \"items\"\nminting: \"given\"\n");
    let r = refused(job.decide(&workspace));
    assert_eq!(
        r.kind,
        RefusalKind::StoreReaderNotOwned {
            container: b"items".to_vec(),
            held: Vec::new(),
        }
    );
}

#[test]
fn drop_asks_the_prefix_then_plans_every_delete_and_the_dropped_declaration() {
    let job = Job::StoreDrop(drop(b"items", b"pkg"));
    let d = with_decl(
        b"description: \"items\"\nminting: \"given\"\nfields: \"what: required line\"\nowner: \"pkg\"\nretired: \"old\"\n",
    );
    match lacked(job.decide(&d)) {
        Lacked::PrefixChecked { prefix: asked } => assert_eq!(asked, prefix(b"items")),
        other => panic!("expected the container's prefix, got {other:?}"),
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
                key: Key::new(b"items/a".to_vec()),
            },
            Write::Delete {
                key: Key::new(b"items/b".to_vec()),
            },
            Write::Put {
                key: decl_key(b"items"),
                value: b"description: \"items\"\nminting: \"given\"\nfields: \"what: required line\"\nretired: \"old\"\nretired: \"a\"\nretired: \"b\"\nowner: \"pkg\"\nstate: \"dropped\"\n".to_vec(),
            },
        ]
    );
}

#[test]
fn count_asks_the_prefix_and_answers_its_key_count() {
    let job = Job::StoreCount(count(b"items"));
    assert_eq!(job.mode(), Mode::Read);
    assert_eq!(job.function(), Function::StoreCount);
    match lacked(job.decide(&Data::default())) {
        Lacked::PrefixChecked { prefix: asked } => assert_eq!(asked, prefix(b"items")),
        other => panic!("expected the container's prefix, got {other:?}"),
    }
    let d = Data::with(vec![listed(
        prefix(b"items"),
        vec![b"items/a".to_vec(), b"items/b".to_vec()],
    )]);
    let plan = planned(job.decide(&d));
    assert!(plan.writes.is_empty());
    match job.answer(&d, &plan, &landed()) {
        Some(Answer::StoreCounted { count }) => assert_eq!(count, 2),
        other => panic!("expected the count, got {other:?}"),
    }
}

#[test]
fn a_failed_declaration_read_is_never_read_as_absent() {
    let job = Job::StoreOwn(own(b"items", b"pkg"));
    let failed = Data::with(vec![Ask::Group {
        keys: vec![decl_key(b"items")],
        answer: GroupAnswer::Failed(ctx_core::contract::ReadFailed {
            code: 2,
            line: b"store.get: error: the store cannot be read (ERR_STORAGE_READ)\n".to_vec(),
        }),
    }]);
    let r = refused(job.decide(&failed));
    assert_eq!(
        r.kind,
        RefusalKind::ReadFailed {
            call: ctx_core::contract::ReadCall::StoreGet,
            code: 2,
            line: b"store.get: error: the store cannot be read (ERR_STORAGE_READ)\n".to_vec(),
        }
    );
}
