//! The migrated record landing through the shared loop's record door: the DataOp::RecordMigrate
//! job runs under the checked, no-hooks record door, lands one conditional batch, answers one JSON
//! line per item as a record-verb answer, writes no hook and no trace, carries the freeze token as
//! a call value alone (never the process environment and never a hook), and answers an identical
//! rerun unchanged with no batch call.

#![cfg(test)]

pub mod common;

use ctx_core::contract::{Answer, Function, Landed, RefusalKind, TurnSet, ERR_ENTITY_EXISTS};
use ctx_core::job::{Caller, DataJob, DataOp, Job, Mode};
use ctx_core::record_write::declaration::DeclarationRecord;
use ctx_loop::run::{Loop, Outcome};
use ctx_storage::sys::{mkdir_p, path_of, q, remove_tree};

const PLAN_BYTES: &[u8] =
    b"title: \"Ship the record\"\nstatus: \"in_hand\"\n_change: \"not_said\"\n_version: \"1\"\n";
const PLAN_FP: &str = "c1b38de5e8cb015878b61120475122af3d4d166b87ca75d3d04edc93e8fcd4ee";

const WIRE_ONE: &[u8] = b"item=record\ncontainer=doc\naddress=acme/ship\ntitle: \"Ship the record\"\nstatus: \"in_hand\"\n";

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
    common::init_workspace(&root);
    common::declare(
        &root,
        "docs",
        "root: .contexture/docs\nkey: <repo>/<slug>\n",
    );
    common::plant(&root, b".contexture/docs/_decl/doc", &doc_decl());
    root
}

fn plant_record(root: &[u8], key: &[u8], bytes: &[u8]) {
    let mut rel = b".contexture/docs/".to_vec();
    rel.extend_from_slice(key);
    common::plant(root, &rel, bytes);
}

fn plant_freeze_marker(root: &[u8], pid: &[u8]) {
    let mark = q(&[root, b"/.contexture/tmp/locks/storage-moving"]);
    mkdir_p(&mark);
    std::fs::write(path_of(&q(&[&mark, b"/pid"])), pid).expect("the pid");
    std::fs::write(path_of(&q(&[&mark, b"/target"])), b"posix\n").expect("the target");
    std::fs::write(path_of(&q(&[&mark, b"/source"])), b"posix\n").expect("the source");
}

fn migrate_job(wire: &[u8]) -> Job {
    Job::Data(DataJob {
        caller: Caller::module(b"docs".to_vec()),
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
    let store = common::store(root, b"docs").with_freeze(freeze.map(<[u8]>::to_vec));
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
fn a_frozen_migrated_landing_passes_the_token_to_its_calls_alone() {
    let root = scratch("create");
    let pid = std::process::id().to_string().into_bytes();
    plant_freeze_marker(&root, &pid);
    assert!(std::env::var_os("CTX_STORAGE_MOVE").is_none());
    match run_bin(&root, WIRE_ONE, Some(&pid)) {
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
        std::fs::read(path_of(&q(&[&root, b"/.contexture/docs/acme/ship"]))).expect("the record"),
        PLAN_BYTES
    );
    remove_tree(&root);
}

#[test]
fn an_unfrozen_migrated_landing_sends_no_token_to_the_resolver_child() {
    let root = scratch("unfrozen");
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
        std::fs::read(path_of(&q(&[&root, b"/.contexture/docs/acme/ship"]))).expect("the record"),
        PLAN_BYTES
    );
    remove_tree(&root);
}

#[test]
fn an_identical_rerun_answers_unchanged_and_calls_no_batch() {
    let root = scratch("rerun");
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
    assert_eq!(
        std::fs::read(path_of(&q(&[&root, b"/.contexture/docs/acme/ship"]))).expect("the record"),
        PLAN_BYTES
    );
    remove_tree(&root);
}

#[test]
fn a_different_standing_record_refuses_entity_exists_before_any_batch() {
    let root = scratch("different");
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
    assert_eq!(
        std::fs::read(path_of(&q(&[&root, b"/.contexture/docs/acme/ship"]))).expect("the record"),
        other
    );
    remove_tree(&root);
}
