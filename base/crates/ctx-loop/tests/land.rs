//! The landing's bytes: one Put is today's commit line, the plan's order is kept, a delete
//! carries no value, the plan's writes land as the module's one batch even across two units, a
//! refusal lands none of them, and the writes this build has no family for are told apart.

#![cfg(test)]

pub mod common;

use ctx_core::contract::{Function, Key, Landed, Plan, RefusalKind, TurnSet, Unit, Write};
use ctx_loop::land::{encode, land as loop_land, Stopped};
use ctx_loop::store::Store;
use ctx_loop::Unsupported;
use ctx_storage::sys::{is_file, mkdir_p, path_of, q, remove_tree};

/// The test's landing over one fixed holder, the turn's id the loop hands the writer.
fn land(store: &Store, plan: &Plan, function: Function, set: &TurnSet) -> Result<Landed, Stopped> {
    loop_land(store, plan, function, set, 4242)
}

fn put(key: &[u8], value: &[u8]) -> Write {
    Write::Put {
        key: Key::new(key.to_vec()),
        value: value.to_vec(),
    }
}

#[test]
fn a_put_encodes_todays_commit_bytes() {
    let w = put(b"u/backlog", b"a\n");
    let batch = encode(&[&w]).expect("a put is encodable");
    assert_eq!(batch, b"action=put\nkey=u/backlog\nvalue_b64=YQo=\n");
}

#[test]
fn a_key_is_escaped_and_a_delete_carries_no_value() {
    let d = Write::Delete {
        key: Key::new(b"u/a\\b\nc".to_vec()),
    };
    let batch = encode(&[&d]).expect("a delete is encodable");
    assert_eq!(batch, b"action=delete\nkey=u/a\\\\b\\nc\n");
}

#[test]
fn a_promotion_or_a_mixed_plan_is_not_this_builds() {
    let p = Write::Promote {
        prefix: Key::new(b"u/".to_vec()),
    };
    assert!(matches!(encode(&[&p]), Err(Unsupported::Write)));
    let c = cond_put(b"u/backlog", b"absent", b"a");
    let put = put(b"u/journal", b"b");
    assert!(matches!(encode(&[&c, &put]), Err(Unsupported::Write)));
}

/// One conditional put as the doorway's write plans it.
fn cond_put(key: &[u8], expect: &[u8], value: &[u8]) -> Write {
    Write::Cond {
        key: Key::new(key.to_vec()),
        expect: ctx_core::contract::Fingerprint::new(expect.to_vec()),
        op: ctx_core::contract::CondOp::Put,
        value: value.to_vec(),
    }
}

fn scratch(name: &str) -> Vec<u8> {
    let root = q(&[
        env!("CARGO_MANIFEST_DIR").as_bytes(),
        b"/../../../.contexture/tmp/recut-proof-suite-plants/land-",
        name.as_bytes(),
        b"-",
        std::process::id().to_string().as_bytes(),
    ]);
    remove_tree(&root);
    mkdir_p(&root);
    common::init_workspace(&root);
    common::declare(&root, "notes", "root: .contexture/notes\nkey: <id>\n");
    common::declare(
        &root,
        "unit",
        "root: .contexture/units\nsuffix: .md\nkey: <unit...>\n",
    );
    common::declare(
        &root,
        "store",
        "root: .contexture/store\nkey: <container>/<id>\n",
    );
    root
}

#[test]
fn a_conditional_write_lands_as_the_doors_one_call() {
    let root = scratch("cond");
    let store = common::store(&root, b"notes");
    let landed = land(
        &store,
        &Plan::write(vec![cond_put(b"n1", b"absent", b"a\n")]),
        Function::StoreCond,
        &TurnSet::Door(b"notes".to_vec()),
    )
    .expect("the condition lands");
    assert_eq!(landed, Landed::All);
    assert_eq!(store.get(b"n1").expect("the read"), Some(b"a\n".to_vec()));
    remove_tree(&root);
}

#[test]
fn a_conditional_plan_lands_as_the_record_paths_one_batch() {
    let root = scratch("record-path");
    let store = common::store(&root, b"unit");
    let plan = Plan::write(vec![
        Write::PutIf {
            key: Key::new(b"u/note/n1".to_vec()),
            value: b"a".to_vec(),
            expect: ctx_core::contract::Expect::Absent,
        },
        Write::PutIf {
            key: Key::new(b"_trace/u/note/n1/1".to_vec()),
            value: b"t".to_vec(),
            expect: ctx_core::contract::Expect::Absent,
        },
    ]);
    let landed = land(
        &store,
        &plan,
        Function::RecordWrite,
        &TurnSet::Namespace(b"unit".to_vec()),
    )
    .expect("the conditional plan lands");
    assert_eq!(landed, Landed::All);
    assert_eq!(
        store.record_get(b"u/note/n1").expect("the read"),
        Some(b"a".to_vec())
    );
    assert_eq!(
        store.record_get(b"_trace/u/note/n1/1").expect("the read"),
        Some(b"t".to_vec())
    );
    remove_tree(&root);
}

#[test]
fn a_unit_conditional_plan_admits_its_reserved_trace_under_turn_set_units() {
    let root = scratch("unit-record-path");
    let store = common::store(&root, b"unit");
    let plan = Plan::write(vec![
        Write::PutIf {
            key: Key::new(b"u/note/n1".to_vec()),
            value: b"a".to_vec(),
            expect: ctx_core::contract::Expect::Absent,
        },
        Write::PutIf {
            key: Key::new(b"_trace/u/note/n1/1".to_vec()),
            value: b"t".to_vec(),
            expect: ctx_core::contract::Expect::Absent,
        },
    ]);
    let landed = land(&store, &plan, Function::RecordWrite, &unit_set(&[b"u"]))
        .expect("the traced unit record plan lands under its unit's turn");
    assert_eq!(landed, Landed::All);
    assert_eq!(
        store.record_get(b"u/note/n1").expect("the read"),
        Some(b"a".to_vec())
    );
    assert_eq!(
        store.record_get(b"_trace/u/note/n1/1").expect("the read"),
        Some(b"t".to_vec())
    );
    remove_tree(&root);
}

#[test]
fn a_unit_turn_refuses_declaration_keys_and_another_units_trace() {
    let root = scratch("unit-reserved-refused");
    let store = common::store(&root, b"unit");
    for key in [
        b"_decl/idea".as_slice(),
        b"_decl/unit/note".as_slice(),
        b"_trace/_decl/idea/1".as_slice(),
        b"_trace/v/note/n1/1".as_slice(),
    ] {
        let stopped = land(
            &store,
            &Plan::write(vec![put(key, b"a")]),
            Function::RecordWrite,
            &unit_set(&[b"u"]),
        )
        .expect_err("a unit turn refuses the key");
        match stopped {
            Stopped::OutOfTurn(refusal) => {
                assert_eq!(refusal.kind, RefusalKind::OutOfTurn { key: key.to_vec() });
            }
            Stopped::Unsupported(_) => panic!("expected the turn guard's refusal"),
            Stopped::Failed(_) => panic!("expected the guard's refusal, not a writer failure"),
        }
    }
    remove_tree(&root);
}

#[test]
fn a_batch_wire_lands_as_the_doors_one_batch() {
    let root = scratch("wire");
    let store = common::store(&root, b"notes");
    let wire = b"action=put\nkey=b1\nvalue_b64=YQo=\nif-match=absent\n".to_vec();
    let landed = land(
        &store,
        &Plan::write(vec![Write::Batch { wire }]),
        Function::StoreBatch,
        &TurnSet::Door(b"notes".to_vec()),
    )
    .expect("the wire lands");
    assert_eq!(landed, Landed::All);
    assert_eq!(store.get(b"b1").expect("the read"), Some(b"a\n".to_vec()));
    remove_tree(&root);
}

#[test]
fn the_doors_guard_holds_its_writes_inside_the_one_namespace() {
    let root = scratch("door-outside");
    let stopped = land(
        &common::store(&root, b"notes"),
        &Plan::write(vec![put(b"n1", b"a")]),
        Function::StoreBatch,
        &TurnSet::Door(b"other".to_vec()),
    )
    .expect_err("the guard refuses the plan");
    match stopped {
        Stopped::OutOfTurn(refusal) => assert_eq!(
            refusal.kind,
            RefusalKind::OutOfNamespace {
                namespace: b"notes".to_vec(),
            }
        ),
        Stopped::Unsupported(_) => panic!("expected the namespace guard's refusal"),
        Stopped::Failed(_) => panic!("expected the guard's refusal, not a writer failure"),
    }
    assert!(!is_file(&q(&[&root, b"/.contexture/notes/n1"])));
    remove_tree(&root);
}

/// A write plan over the units it names: the transfer shape's two units in one plan.
fn two_units() -> Plan {
    Plan {
        writes: vec![put(b"a/backlog", b"one"), put(b"b/backlog", b"two")],
        ..Plan::default()
    }
}

/// The shape the task verbs plan: the backlog, then the journal, one plan.
fn two_writes() -> Plan {
    Plan {
        writes: vec![put(b"u/backlog", b"one"), put(b"u/journal", b"two")],
        ..Plan::default()
    }
}

fn units(names: &[&[u8]]) -> Vec<Unit> {
    names
        .iter()
        .map(|n| Unit::new(n).expect("the unit"))
        .collect()
}

/// The unit set the record's jobs name.
fn unit_set(names: &[&[u8]]) -> TurnSet {
    TurnSet::Units(units(names))
}

#[test]
fn a_plan_over_two_units_lands_the_modules_one_batch() {
    let root = scratch("two-units");
    let store = common::store(&root, b"unit");
    let landed = land(
        &store,
        &two_units(),
        Function::TaskAdd,
        &unit_set(&[b"a", b"b"]),
    )
    .expect("a put lands");
    assert_eq!(landed, Landed::All);
    assert_eq!(
        store.record_get(b"a/backlog").expect("the read"),
        Some(b"one".to_vec())
    );
    assert_eq!(
        store.record_get(b"b/backlog").expect("the read"),
        Some(b"two".to_vec())
    );
    remove_tree(&root);
}

#[test]
fn a_refused_batch_lands_none_and_reads_the_modules_one_batch() {
    let root = scratch("refused");
    let blocker = q(&[&root, b"/.contexture/units/a/backlog.md"]);
    mkdir_p(&blocker);
    let store = common::store(&root, b"unit");
    let landed = land(
        &store,
        &two_units(),
        Function::TaskAdd,
        &unit_set(&[b"a", b"b"]),
    )
    .expect("a put lands");
    match landed {
        Landed::NotAtAll { refusal } => match refusal.kind {
            RefusalKind::LandingFailed { line } => {
                let text = String::from_utf8_lossy(&line);
                assert!(
                    text.starts_with("store.batch: error: action 1 (put 'a/backlog'):"),
                    "{text}"
                );
                assert!(text.contains("ERR_STORAGE_WRITE"), "{text}");
            }
            other => panic!("expected a landing failure, got {other:?}"),
        },
        other => panic!("expected the refused landing, got {other:?}"),
    }
    assert_eq!(
        store.record_get(b"b/backlog").expect("the read"),
        None,
        "the second action never landed"
    );
    remove_tree(&root);
}

#[test]
fn a_plans_second_write_refused_lands_none_of_the_first() {
    let root = scratch("second-refused");
    let blocker = q(&[&root, b"/.contexture/units/u/journal.md"]);
    mkdir_p(&blocker);
    let store = common::store(&root, b"unit");
    let landed = land(
        &store,
        &two_writes(),
        Function::TaskComplete,
        &unit_set(&[b"u"]),
    )
    .expect("a put lands");
    match landed {
        Landed::NotAtAll { refusal } => match refusal.kind {
            RefusalKind::LandingFailed { line } => {
                let text = String::from_utf8_lossy(&line);
                assert!(
                    text.starts_with("store.batch: error: action 2 (put 'u/journal'):"),
                    "{text}"
                );
                assert!(text.contains("ERR_STORAGE_WRITE"), "{text}");
            }
            other => panic!("expected a landing failure, got {other:?}"),
        },
        other => panic!("expected the refused landing, got {other:?}"),
    }
    assert_eq!(
        store.record_get(b"u/backlog").expect("the read"),
        None,
        "the first write never landed on its own"
    );
    remove_tree(&root);
}

#[test]
fn a_plan_writing_outside_the_turn_set_is_refused_with_nothing_landed() {
    let root = scratch("outside");
    let plan = Plan {
        writes: vec![put(b"a/backlog", b"one"), put(b"b/backlog", b"two")],
        ..Plan::default()
    };
    let stopped = land(
        &common::store(&root, b"unit"),
        &plan,
        Function::TaskAdd,
        &unit_set(&[b"a"]),
    )
    .expect_err("the guard refuses the plan");
    match stopped {
        Stopped::OutOfTurn(refusal) => {
            assert_eq!(refusal.code.as_bytes(), b"ERR_CAPABILITY_UNSUPPORTED");
            assert_eq!(
                refusal.kind,
                RefusalKind::OutOfTurn {
                    key: b"b/backlog".to_vec(),
                }
            );
            assert_eq!(refusal.function, Function::TaskAdd);
        }
        Stopped::Unsupported(_) => panic!("expected the turn guard's refusal"),
        Stopped::Failed(_) => panic!("expected the guard's refusal, not a writer failure"),
    }
    assert!(!path_of(&q(&[&root, b"/.contexture/units/b/backlog.md"])).exists());
    remove_tree(&root);
}

#[test]
fn a_namespace_plan_lands_in_the_store_handles_one_batch() {
    let root = scratch("namespace");
    let store = common::store(&root, b"store");
    let plan = Plan {
        writes: vec![put(b"items/one", b"a\n")],
        ..Plan::default()
    };
    let landed = land(
        &store,
        &plan,
        Function::StorePut,
        &TurnSet::Namespace(b"store".to_vec()),
    )
    .expect("the put lands");
    assert_eq!(landed, Landed::All);
    assert_eq!(
        store.get(b"items/one").expect("the read"),
        Some(b"a\n".to_vec())
    );
    remove_tree(&root);
}

#[test]
fn a_namespace_plan_against_another_namespace_is_the_guards_refusal() {
    let root = scratch("namespace-other");
    let plan = Plan {
        writes: vec![put(b"items/one", b"a\n")],
        ..Plan::default()
    };
    let stopped = land(
        &common::store(&root, b"store"),
        &plan,
        Function::StorePut,
        &TurnSet::Namespace(b"unit".to_vec()),
    )
    .expect_err("the guard refuses the plan");
    match stopped {
        Stopped::OutOfTurn(refusal) => {
            assert_eq!(
                refusal.kind,
                RefusalKind::OutOfNamespace {
                    namespace: b"store".to_vec(),
                }
            );
            assert_eq!(refusal.function, Function::StorePut);
        }
        Stopped::Unsupported(_) => panic!("expected the namespace guard's refusal"),
        Stopped::Failed(_) => panic!("expected the guard's refusal, not a writer failure"),
    }
    assert!(!path_of(&q(&[&root, b"/.contexture/store/items/one"])).exists());
    remove_tree(&root);
}
