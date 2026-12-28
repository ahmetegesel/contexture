//! The migrated record landing through the shared loop's record door: the DataOp::RecordMigrate
//! job runs under the checked, no-hooks record door, lands one conditional batch, answers one JSON
//! line per item as a record-verb answer, writes no hook and no trace, leaves the freeze token to
//! the resolver child alone (never the process environment and never a hook), and answers an
//! identical rerun unchanged with no batch call.

#![cfg(test)]

mod common;

use ctx_core::contract::{Answer, Function, Landed, RefusalKind, TurnSet, ERR_ENTITY_EXISTS};
use ctx_core::job::{Caller, DataJob, DataOp, Job, Mode};
use ctx_core::record_write::declaration::DeclarationRecord;
use ctx_core::text::b64;
use ctx_loop::run::{Loop, Outcome};
use ctx_loop::store::Store;
use ctx_storage::sys::{mkdir_p, path_of, q, remove_tree};

const PLAN_BYTES: &[u8] =
    b"title: \"Ship the record\"\nstatus: \"in_hand\"\n_change: \"not_said\"\n_version: \"1\"\n";
const PLAN_FP: &str = "c1b38de5e8cb015878b61120475122af3d4d166b87ca75d3d04edc93e8fcd4ee";

const WIRE_ONE: &[u8] = b"item=record\ncontainer=doc\naddress=acme/ship\ntitle: \"Ship the record\"\nstatus: \"in_hand\"\n";

const RESOLVER: &str = r##"
use std::fs;
use std::io::{Read, Write};
use std::path::PathBuf;

fn esc(b: &[u8]) -> String {
    let mut out = String::new();
    for &c in b {
        match c {
            b'"' => out.push_str("\\\""),
            b'\\' => out.push_str("\\\\"),
            b'\n' => out.push_str("\\n"),
            b'\r' => out.push_str("\\r"),
            b'\t' => out.push_str("\\t"),
            c if c < 0x20 => out.push_str(&format!("\\u{:04x}", c)),
            c => out.push(c as char),
        }
    }
    out
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let method = args.first().cloned().unwrap_or_default();
    let root = PathBuf::from(std::env::var_os("CTX_ROOT").expect("CTX_ROOT"));
    let mv = std::env::var("CTX_STORAGE_MOVE").unwrap_or_else(|_| "unset".to_string());
    let mut log = fs::read_to_string(root.join("calls")).unwrap_or_default();
    log.push_str(&format!("{}|{}\n", args.join(" "), mv));
    fs::write(root.join("calls"), log).expect("calls");
    match method.as_str() {
        "record.get" => {
            if args.len() == 3 {
                match fs::read(root.join("records").join(&args[2])) {
                    Ok(v) => {
                        std::io::stdout().write_all(&v).expect("stdout");
                    }
                    Err(_) => std::process::exit(1),
                }
            } else {
                let ns = args.get(1).cloned().unwrap_or_default();
                let mut out = format!("{{\"namespace\":\"{}\",\"items\":[", esc(ns.as_bytes()));
                for (i, k) in args.iter().skip(2).enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    match fs::read(root.join("records").join(k)) {
                        Ok(v) => out.push_str(&format!(
                            "{{\"key\":\"{}\",\"value\":\"{}\"}}",
                            esc(k.as_bytes()),
                            esc(&v)
                        )),
                        Err(_) => out.push_str(&format!(
                            "{{\"key\":\"{}\",\"missing\":true}}",
                            esc(k.as_bytes())
                        )),
                    }
                }
                out.push_str("]}\n");
                print!("{}", out);
            }
        }
        "record.batch" => {
            let mut wire = Vec::new();
            std::io::stdin().read_to_end(&mut wire).expect("wire");
            fs::write(root.join("record-batch"), wire).expect("batch");
        }
        _ => {
            eprintln!("driver-resolver: ERROR: unexpected call");
            std::process::exit(2);
        }
    }
}
"##;

fn mech() -> Vec<ctx_core::store_text::Field> {
    vec![
        ctx_core::store_text::Field::line(b"_born", vec![b"2026-12-25T09:00:00.000001Z".to_vec()]),
        ctx_core::store_text::Field::line(
            b"_changed",
            vec![b"2026-12-25T09:00:00.000001Z".to_vec()],
        ),
        ctx_core::store_text::Field::line(b"_change", vec![b"not_said".to_vec()]),
        ctx_core::store_text::Field::line(b"_version", vec![b"1".to_vec()]),
    ]
}

fn doc_decl() -> Vec<u8> {
    DeclarationRecord::new(b"docs", b"", b"doc", b"a test container", b"given")
        .with_fields(vec![
            b"title: required line".to_vec(),
            b"status: optional line".to_vec(),
        ])
        .with_moves(Vec::new())
        .with_mechanical(mech())
        .with_remove_never()
        .emit()
}

fn scratch(name: &str) -> Vec<u8> {
    let root = q(&[
        env!("CARGO_MANIFEST_DIR").as_bytes(),
        b"/../../../.contexture/tmp/migrated-landing-core/loop-",
        name.as_bytes(),
        b"-",
        std::process::id().to_string().as_bytes(),
    ]);
    remove_tree(&root);
    mkdir_p(&root);
    root
}

fn drawer(name: &str) -> Vec<u8> {
    let root = scratch(name);
    common::place(&root, "record-migrate-resolver", RESOLVER);
    root
}

fn put_file(path: &[u8], bytes: &[u8]) {
    if let Some(slash) = path.iter().rposition(|&c| c == b'/') {
        mkdir_p(&path[..slash]);
    }
    std::fs::write(path_of(path), bytes).expect("the file");
}

fn plant_decl(root: &[u8]) {
    put_file(&q(&[root, b"/records/_decl/doc"]), &doc_decl());
}

fn plant_record(root: &[u8], key: &[u8], bytes: &[u8]) {
    put_file(&q(&[root, b"/records/", key]), bytes);
}

fn calls(root: &[u8]) -> Vec<String> {
    std::fs::read_to_string(path_of(&q(&[root, b"/calls"])))
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .collect()
}

fn batch_bytes(root: &[u8]) -> Option<Vec<u8>> {
    std::fs::read(path_of(&q(&[root, b"/record-batch"]))).ok()
}

fn migrate_job(wire: &[u8]) -> Job {
    Job::Data(DataJob {
        caller: Caller::given(b"docs".to_vec()),
        namespace: b"docs".to_vec(),
        op: DataOp::RecordMigrate {
            wire: wire.to_vec(),
        },
    })
}

fn created_line() -> String {
    format!(
        "{{\"key\":\"acme/ship\",\"state\":\"created\",\"version\":1,\"fingerprint\":\"{PLAN_FP}\",\"trace\":\"\"}}\n"
    )
}

fn unchanged_line() -> String {
    format!(
        "{{\"key\":\"acme/ship\",\"state\":\"unchanged\",\"version\":1,\"fingerprint\":\"{PLAN_FP}\",\"trace\":\"\"}}\n"
    )
}

fn run_bin(root: &[u8], wire: &[u8], freeze: Option<&[u8]>) -> Outcome {
    let store = Store::open(root, b"docs").with_freeze(freeze.map(<[u8]>::to_vec));
    let run = Loop::record_door(store, 4242, Vec::new(), ctx_storage::LOCK_WAIT);
    run.run(&migrate_job(wire))
}

#[test]
fn the_migrated_job_is_a_write_naming_its_namespace_door_turn() {
    let job = migrate_job(WIRE_ONE);
    assert_eq!(job.function(), Function::RecordMigrate);
    assert_eq!(job.mode(), Mode::Write);
    assert_eq!(job.turn_set(), TurnSet::Door(b"docs".to_vec()));
}

#[test]
fn a_frozen_migrated_landing_passes_the_token_to_the_resolver_child_alone() {
    let root = drawer("create");
    plant_decl(&root);
    assert!(std::env::var_os("CTX_STORAGE_MOVE").is_none());
    match run_bin(&root, WIRE_ONE, Some(b"tok-123")) {
        Outcome::Answered {
            answer,
            landing,
            tells,
        } => {
            assert_eq!(landing.writes, Landed::All);
            assert!(tells.is_empty(), "the record door tells no hook: {tells:?}");
            match answer {
                Answer::RecordVerb { function, out, err } => {
                    assert_eq!(function, Function::RecordMigrate);
                    assert!(err.is_empty());
                    assert_eq!(String::from_utf8(out).expect("utf8"), created_line());
                }
                other => panic!("expected the record-verb answer, got {other:?}"),
            }
        }
        other => panic!("expected the answered landing, got {other:?}"),
    }
    assert!(
        std::env::var_os("CTX_STORAGE_MOVE").is_none(),
        "the token never enters the process environment"
    );
    assert_eq!(
        calls(&root),
        vec![
            "record.get docs _decl/doc acme/ship|tok-123".to_string(),
            "record.batch docs|tok-123".to_string(),
        ]
    );
    let batch_raw = batch_bytes(&root).expect("the batch wire");
    let batch = std::str::from_utf8(&batch_raw).expect("utf8");
    assert_eq!(
        batch,
        format!(
            "action=put\nkey=acme/ship\nvalue_b64={}\nif-match=absent\n",
            String::from_utf8(b64(PLAN_BYTES)).expect("b64")
        )
    );
    remove_tree(&root);
}

#[test]
fn an_unfrozen_migrated_landing_sends_no_token_to_the_resolver_child() {
    let root = drawer("unfrozen");
    plant_decl(&root);
    match run_bin(&root, WIRE_ONE, None) {
        Outcome::Answered { answer, .. } => match answer {
            Answer::RecordVerb { out, .. } => {
                assert_eq!(String::from_utf8(out).expect("utf8"), created_line());
            }
            other => panic!("expected the record-verb answer, got {other:?}"),
        },
        other => panic!("expected the answered landing, got {other:?}"),
    }
    assert_eq!(
        calls(&root),
        vec![
            "record.get docs _decl/doc acme/ship|unset".to_string(),
            "record.batch docs|unset".to_string(),
        ]
    );
    remove_tree(&root);
}

#[test]
fn an_identical_rerun_answers_unchanged_and_calls_no_batch() {
    let root = drawer("rerun");
    plant_decl(&root);
    plant_record(&root, b"acme/ship", PLAN_BYTES);
    match run_bin(&root, WIRE_ONE, None) {
        Outcome::Answered {
            answer,
            landing,
            tells,
        } => {
            assert_eq!(landing.writes, Landed::All);
            assert!(tells.is_empty());
            match answer {
                Answer::RecordVerb { function, out, err } => {
                    assert_eq!(function, Function::RecordMigrate);
                    assert!(err.is_empty());
                    assert_eq!(String::from_utf8(out).expect("utf8"), unchanged_line());
                }
                other => panic!("expected the record-verb answer, got {other:?}"),
            }
        }
        other => panic!("expected the answered landing, got {other:?}"),
    }
    assert!(
        batch_bytes(&root).is_none(),
        "an identical rerun lands no action and calls no batch"
    );
    assert_eq!(
        calls(&root),
        vec!["record.get docs _decl/doc acme/ship|unset".to_string()]
    );
    remove_tree(&root);
}

#[test]
fn a_different_standing_record_refuses_entity_exists_before_any_batch() {
    let root = drawer("different");
    plant_decl(&root);
    let other = b"title: \"Taken\"\nstatus: \"in_hand\"\n_change: \"not_said\"\n_version: \"2\"\n";
    plant_record(&root, b"acme/ship", other);
    match run_bin(&root, WIRE_ONE, None) {
        Outcome::Refused(r) => {
            assert_eq!(r.function, Function::RecordMigrate);
            assert_eq!(r.code, ERR_ENTITY_EXISTS);
            assert_eq!(
                r.kind,
                RefusalKind::RecordAlreadyExists {
                    record: b"acme/ship".to_vec(),
                    version: 2,
                }
            );
        }
        other => panic!("expected the refusal, got {other:?}"),
    }
    assert!(batch_bytes(&root).is_none(), "a refusal lands nothing");
    assert_eq!(
        calls(&root),
        vec!["record.get docs _decl/doc acme/ship|unset".to_string()]
    );
    remove_tree(&root);
}
