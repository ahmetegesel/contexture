//! The landing's bytes: one Put is today's commit line, the plan's order is kept, a delete
//! carries no value, the plan's writes land as the module's one batch even across two units, a
//! refusal lands none of them, and the writes this build has no family for are told apart.

#![cfg(test)]

mod common;

use ctx_core::contract::{Function, Key, Landed, Plan, RefusalKind, TurnSet, Unit, Write};
use ctx_loop::land::{encode, land as loop_land, Stopped};
use ctx_loop::store::Store;
use ctx_loop::Unsupported;
use ctx_storage::sys::{path_of, q, remove_tree};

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
    let c = cond_put(b"u/backlog", b"print", b"a");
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

/// A resolver that records the doorway's two whole-call writes: the conditional write's op, key,
/// and expectation beside its value, and the batch wire whole.
const DOOR_RESOLVER: &str = r##"
use std::fs;
use std::io::Read;
use std::path::PathBuf;

fn main() {
    let root = PathBuf::from(std::env::var_os("CTX_ROOT").expect("CTX_ROOT"));
    let args: Vec<String> = std::env::args().skip(1).collect();
    let method = args.first().map(String::as_str).unwrap_or("");
    if method == "store.cond" {
        let op = args.get(2).map(String::as_str).unwrap_or("");
        let key = args.get(3).map(String::as_str).unwrap_or("");
        let expect = args.get(4).map(String::as_str).unwrap_or("");
        let mut value = Vec::new();
        std::io::stdin().read_to_end(&mut value).expect("the cond value");
        fs::write(root.join("cond"), format!("{op} {key} {expect}\n")).expect("the cond call");
        fs::write(root.join("cond-value"), value).expect("the cond value");
        std::process::exit(0);
    }
    if method == "store.batch" {
        let mut wire = Vec::new();
        std::io::stdin().read_to_end(&mut wire).expect("the batch wire");
        fs::write(root.join("batch"), wire).expect("the batch");
        std::process::exit(0);
    }
    std::process::exit(1);
}
"##;

#[test]
fn a_conditional_write_lands_as_the_doors_one_call() {
    let root = drawer_with("cond", "door", DOOR_RESOLVER);
    let landed = land(
        &Store::open(&root, b"notes"),
        &Plan::write(vec![cond_put(b"n1", b"print", b"a\n")]),
        Function::StoreCond,
        &TurnSet::Door(b"notes".to_vec()),
    )
    .expect("the condition lands");
    assert_eq!(landed, Landed::All);
    assert_eq!(
        std::fs::read_to_string(path_of(&q(&[&root, b"/cond"]))).expect("the call"),
        "put n1 print\n"
    );
    assert_eq!(
        std::fs::read(path_of(&q(&[&root, b"/cond-value"]))).expect("the value"),
        b"a\n"
    );
    remove_tree(&root);
}

/// A resolver that records the record path's conditional batch: its method and its wire.
const RECORD_PATH_RESOLVER: &str = r##"
use std::fs;
use std::io::Read;
use std::path::PathBuf;

fn main() {
    let root = PathBuf::from(std::env::var_os("CTX_ROOT").expect("CTX_ROOT"));
    let method = std::env::args().nth(1).unwrap_or_default();
    if method != "record.batch" {
        std::process::exit(1);
    }
    let mut wire = Vec::new();
    std::io::stdin().read_to_end(&mut wire).expect("the record batch wire");
    fs::write(root.join("record-batch"), wire).expect("the record batch");
    std::process::exit(0);
}
"##;

#[test]
fn a_conditional_plan_lands_as_the_record_paths_one_batch() {
    let root = drawer_with("record-path", "record-path", RECORD_PATH_RESOLVER);
    let fp = b"c4b4cd8611e5ab927c2ba2c74e0aa51bb30a7e39ce65452ce76c7c05cfd6826b".to_vec();
    let plan = Plan::write(vec![
        Write::PutIf {
            key: Key::new(b"u/note/n1".to_vec()),
            value: b"a".to_vec(),
            expect: ctx_core::contract::Expect::Fingerprint(ctx_core::contract::Fingerprint::new(
                fp.clone(),
            )),
        },
        Write::PutIf {
            key: Key::new(b"_trace/u/note/n1/1".to_vec()),
            value: b"t".to_vec(),
            expect: ctx_core::contract::Expect::Absent,
        },
    ]);
    let landed = land(
        &Store::open(&root, b"unit"),
        &plan,
        Function::RecordWrite,
        &TurnSet::Namespace(b"unit".to_vec()),
    )
    .expect("the conditional plan lands");
    assert_eq!(landed, Landed::All);
    let wire = std::fs::read(path_of(&q(&[&root, b"/record-batch"]))).expect("the wire");
    let expected = format!(
        "action=put\nkey=u/note/n1\nvalue_b64=YQ==\nif-match={}\n\
         action=put\nkey=_trace/u/note/n1/1\nvalue_b64=dA==\nif-match=absent\n",
        String::from_utf8_lossy(&fp)
    );
    assert_eq!(String::from_utf8(wire).expect("utf8"), expected);
    remove_tree(&root);
}

#[test]
fn a_unit_conditional_plan_admits_its_reserved_trace_under_turn_set_units() {
    let root = drawer_with("unit-record-path", "record-path", RECORD_PATH_RESOLVER);
    let fp = b"c4b4cd8611e5ab927c2ba2c74e0aa51bb30a7e39ce65452ce76c7c05cfd6826b".to_vec();
    let plan = Plan::write(vec![
        Write::PutIf {
            key: Key::new(b"u/note/n1".to_vec()),
            value: b"a".to_vec(),
            expect: ctx_core::contract::Expect::Fingerprint(ctx_core::contract::Fingerprint::new(
                fp.clone(),
            )),
        },
        Write::PutIf {
            key: Key::new(b"_trace/u/note/n1/1".to_vec()),
            value: b"t".to_vec(),
            expect: ctx_core::contract::Expect::Absent,
        },
    ]);
    let landed = land(
        &Store::open(&root, b"unit"),
        &plan,
        Function::RecordWrite,
        &unit_set(&[b"u"]),
    )
    .expect("the traced unit record plan lands under its unit's turn");
    assert_eq!(landed, Landed::All);
    let wire = std::fs::read(path_of(&q(&[&root, b"/record-batch"]))).expect("the wire");
    let expected = format!(
        "action=put\nkey=u/note/n1\nvalue_b64=YQ==\nif-match={}\n\
         action=put\nkey=_trace/u/note/n1/1\nvalue_b64=dA==\nif-match=absent\n",
        String::from_utf8_lossy(&fp)
    );
    assert_eq!(String::from_utf8(wire).expect("utf8"), expected);
    remove_tree(&root);
}

#[test]
fn a_unit_turn_refuses_declaration_keys_and_another_units_trace() {
    let root = drawer_with("unit-reserved-refused", "record-path", RECORD_PATH_RESOLVER);
    let store = Store::open(&root, b"unit");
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
    assert!(!ctx_storage::sys::is_file(&q(&[&root, b"/record-batch"])));
    remove_tree(&root);
}

#[test]
fn a_batch_wire_lands_as_the_doors_one_batch() {
    let root = drawer_with("wire", "door", DOOR_RESOLVER);
    let wire = b"action=put\nkey=b1\nif-match=absent\nvalue_b64=YQo=\n".to_vec();
    let landed = land(
        &Store::open(&root, b"notes"),
        &Plan::write(vec![Write::Batch { wire: wire.clone() }]),
        Function::StoreBatch,
        &TurnSet::Door(b"notes".to_vec()),
    )
    .expect("the wire lands");
    assert_eq!(landed, Landed::All);
    assert_eq!(
        std::fs::read(path_of(&q(&[&root, b"/batch"]))).expect("the wire"),
        wire
    );
    remove_tree(&root);
}

#[test]
fn the_doors_guard_holds_its_writes_inside_the_one_namespace() {
    let root = drawer_with("door-outside", "door", DOOR_RESOLVER);
    let stopped = land(
        &Store::open(&root, b"notes"),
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
    assert!(!ctx_storage::sys::is_file(&q(&[&root, b"/batch"])));
    remove_tree(&root);
}

/// A resolver that records each batch it receives by its ordinal and its bytes, and refuses every
/// batch while the marker stands: the landing's call count and its one batch are read from here.
const RESOLVER: &str = r##"
use std::fs;
use std::io::Read;
use std::path::PathBuf;

fn main() {
    let root = PathBuf::from(std::env::var_os("CTX_ROOT").expect("CTX_ROOT"));
    let method = std::env::args().nth(1).unwrap_or_default();
    if method != "store.batch" {
        std::process::exit(1);
    }
    let mut wire = Vec::new();
    std::io::stdin().read_to_end(&mut wire).expect("the batch wire");
    let count = fs::read_to_string(root.join("batches"))
        .ok()
        .and_then(|s| s.trim().parse::<u64>().ok())
        .unwrap_or(0)
        + 1;
    fs::write(root.join("batches"), format!("{count}\n")).expect("the batch count");
    fs::write(root.join(format!("batch-{count}")), wire).expect("the batch bytes");
    if root.join("refuse-batch").exists() {
        eprintln!("store.batch: error: the batch refused (ERR_STORAGE_WRITE)");
        std::process::exit(2);
    }
    std::process::exit(0);
}
"##;

/// A resolver that refuses a batch carrying the plan's second write, as the storage refuses the
/// action whose write fails, and accepts a batch carrying only the first: the number of accepted
/// batches is the number of landings the storage made.
const SECOND_REFUSED: &str = r##"
use std::fs;
use std::io::Read;
use std::path::PathBuf;

fn main() {
    let root = PathBuf::from(std::env::var_os("CTX_ROOT").expect("CTX_ROOT"));
    let method = std::env::args().nth(1).unwrap_or_default();
    if method != "store.batch" {
        std::process::exit(1);
    }
    let mut wire = Vec::new();
    std::io::stdin().read_to_end(&mut wire).expect("the batch wire");
    let count = fs::read_to_string(root.join("batches"))
        .ok()
        .and_then(|s| s.trim().parse::<u64>().ok())
        .unwrap_or(0)
        + 1;
    fs::write(root.join("batches"), format!("{count}\n")).expect("the batch count");
    fs::write(root.join(format!("batch-{count}")), &wire).expect("the batch bytes");
    if wire.split(|&b| b == b'\n').any(|line| line == b"key=u/journal") {
        eprintln!("store.batch: error: action 2 (put 'u/journal'): the storage write of key 'u/journal' failed (ERR_STORAGE_WRITE)");
        std::process::exit(2);
    }
    let mut accepted = fs::read_to_string(root.join("accepted")).unwrap_or_default();
    accepted.push_str(&format!("{count}\n"));
    fs::write(root.join("accepted"), accepted).expect("the accepted batch");
    std::process::exit(0);
}
"##;

/// A scratch root with the recording resolver placed where the store finds it.
fn drawer(name: &str) -> Vec<u8> {
    drawer_with(name, "batch", RESOLVER)
}

/// A scratch root with the resolver handed in placed where the store finds it.
fn drawer_with(name: &str, label: &str, resolver: &str) -> Vec<u8> {
    let root = q(&[
        env!("CARGO_MANIFEST_DIR").as_bytes(),
        b"/../../../.contexture/tmp/recut-proof-suite-plants/land-",
        name.as_bytes(),
        b"-",
        std::process::id().to_string().as_bytes(),
    ]);
    remove_tree(&root);
    common::place(&root, label, resolver);
    root
}

/// The batches the resolver received, in its own order.
fn batches(root: &[u8]) -> Vec<String> {
    let n: usize = std::fs::read_to_string(path_of(&q(&[root, b"/batches"])))
        .expect("the batch count")
        .trim()
        .parse()
        .expect("a count");
    (1..=n)
        .map(|i| {
            std::fs::read_to_string(path_of(&q(&[root, b"/batch-", i.to_string().as_bytes()])))
                .expect("the batch bytes")
        })
        .collect()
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

/// The batches the resolver accepted: one per landing it made.
fn accepted(root: &[u8]) -> usize {
    std::fs::read_to_string(path_of(&q(&[root, b"/accepted"])))
        .map(|s| s.lines().filter(|l| !l.is_empty()).count())
        .unwrap_or(0)
}

#[test]
fn a_plan_over_two_units_lands_the_modules_one_batch() {
    let root = drawer("two-units");
    let landed = land(
        &Store::open(&root, b"unit"),
        &two_units(),
        Function::TaskAdd,
        &unit_set(&[b"a", b"b"]),
    )
    .expect("a put lands");
    assert_eq!(landed, Landed::All);
    let seen = batches(&root);
    assert_eq!(seen.len(), 1, "one batch for the module: {seen:?}");
    assert_eq!(
        seen[0],
        "action=put\nkey=a/backlog\nvalue_b64=b25l\naction=put\nkey=b/backlog\nvalue_b64=dHdv\n"
    );
    remove_tree(&root);
}

#[test]
fn a_refused_batch_lands_none_and_reads_the_modules_one_batch() {
    let root = drawer("refused");
    std::fs::write(path_of(&q(&[&root, b"/refuse-batch"])), b"").expect("the marker");
    let landed = land(
        &Store::open(&root, b"unit"),
        &two_units(),
        Function::TaskAdd,
        &unit_set(&[b"a", b"b"]),
    )
    .expect("a put lands");
    match landed {
        Landed::NotAtAll { refusal } => {
            assert_eq!(
                refusal.kind,
                RefusalKind::LandingFailed {
                    line: b"store.batch: error: the batch refused (ERR_STORAGE_WRITE)\n".to_vec(),
                }
            );
        }
        other => panic!("expected the refused landing, got {other:?}"),
    }
    // the module's one batch was attempted whole and refused whole: no second batch follows it
    assert_eq!(batches(&root).len(), 1, "one attempt, none landed");
    remove_tree(&root);
}

#[test]
fn a_plans_second_write_refused_lands_none_of_the_first() {
    let root = drawer_with("second-refused", "second-refused", SECOND_REFUSED);
    let landed = land(
        &Store::open(&root, b"unit"),
        &two_writes(),
        Function::TaskComplete,
        &unit_set(&[b"u"]),
    )
    .expect("a put lands");
    match landed {
        Landed::NotAtAll { refusal } => {
            assert_eq!(
                refusal.kind,
                RefusalKind::LandingFailed {
                    line: b"store.batch: error: action 2 (put 'u/journal'): the storage write of key 'u/journal' failed (ERR_STORAGE_WRITE)\n".to_vec(),
                }
            );
        }
        other => panic!("expected the refused landing, got {other:?}"),
    }
    // the plan reached the storage as the module's one batch, holding both writes, and the storage
    // refused it on the second: the first was never landed on its own, so nothing of the plan landed
    assert_eq!(
        accepted(&root),
        0,
        "the first write never landed on its own"
    );
    let seen = batches(&root);
    assert_eq!(seen.len(), 1, "one attempt, none landed: {seen:?}");
    assert!(seen[0].contains("key=u/backlog"));
    assert!(seen[0].contains("key=u/journal"));
    remove_tree(&root);
}

#[test]
fn a_plan_writing_outside_the_turn_set_is_refused_with_nothing_landed() {
    let root = drawer("outside");
    let plan = Plan {
        writes: vec![put(b"a/backlog", b"one"), put(b"b/backlog", b"two")],
        ..Plan::default()
    };
    let stopped = land(
        &Store::open(&root, b"unit"),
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
    // the guard stands before the batch: the resolver received no call at all
    assert!(!ctx_storage::sys::is_file(&q(&[&root, b"/batches"])));
    remove_tree(&root);
}

#[test]
fn a_namespace_plan_lands_in_the_store_handles_one_batch() {
    let root = drawer("namespace");
    let plan = Plan {
        writes: vec![put(b"items/one", b"a\n")],
        ..Plan::default()
    };
    let landed = land(
        &Store::open(&root, b"store"),
        &plan,
        Function::StorePut,
        &TurnSet::Namespace(b"store".to_vec()),
    )
    .expect("the put lands");
    assert_eq!(landed, Landed::All);
    let seen = batches(&root);
    assert_eq!(seen.len(), 1, "the namespace's one batch: {seen:?}");
    assert_eq!(seen[0], "action=put\nkey=items/one\nvalue_b64=YQo=\n");
    remove_tree(&root);
}

#[test]
fn a_namespace_plan_against_another_namespace_is_the_guards_refusal() {
    let root = drawer("namespace-other");
    let plan = Plan {
        writes: vec![put(b"items/one", b"a\n")],
        ..Plan::default()
    };
    let stopped = land(
        &Store::open(&root, b"store"),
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
    assert!(!ctx_storage::sys::is_file(&q(&[&root, b"/batches"])));
    remove_tree(&root);
}
