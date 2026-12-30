//! The loop's data call mapping: a module's root read maps to the driver's storage.place with
//! the namespace prepended, the driver's bytes travel unread, and a failed call keeps the
//! driver's exit code and line.

#![cfg(test)]

pub mod common;

use ctx_core::contract::{
    Answer, DataAnswer, DataCall, Function, ReadCall, RefusalKind, ERR_STORAGE_READ,
};
use ctx_core::job::{Caller, DataJob, DataOp, Job};
use ctx_loop::run::{Loop, Outcome};
use ctx_storage::sys::{mkdir_p, q, remove_tree};

const REFUSAL: &[u8] = b"driver-resolver: ERROR: storage driver 'ghost' is neither the core posix driver nor an installed driver package (ERR_DRIVER_NOT_FOUND)\n";

fn scratch(name: &str) -> Vec<u8> {
    let root = q(&[
        env!("CARGO_MANIFEST_DIR").as_bytes(),
        b"/../../../.contexture/tmp/core-engine-place/loop-",
        name.as_bytes(),
        b"-",
        std::process::id().to_string().as_bytes(),
    ]);
    remove_tree(&root);
    mkdir_p(&root);
    common::init_workspace(&root);
    common::declare(&root, "kb", "root: .contexture/kb\nkey: <id>\n");
    root
}

fn set_driver(root: &[u8], driver: &str) {
    std::fs::write(
        ctx_storage::sys::path_of(&q(&[root, b"/.contexture/config"])),
        format!("record.format: 2\nstorage.driver: {driver}\n"),
    )
    .expect("the config");
}

fn root_job() -> Job {
    Job::Data(DataJob {
        caller: Caller::default(),
        namespace: b"kb".to_vec(),
        op: DataOp::Root,
    })
}

#[test]
fn store_data_maps_place_to_storage_place_with_the_namespace() {
    let root = scratch("mapping");
    let store = common::store(&root, b"kb");
    let bytes = store.data(&DataCall::Place).expect("the place answer");
    assert_eq!(
        bytes,
        b"{\"namespace\":\"kb\",\"root\":\".contexture/kb\"}\n"
    );
    remove_tree(&root);
}

#[test]
fn store_data_keeps_a_failed_place_calls_code_and_line() {
    let root = scratch("failed");
    set_driver(&root, "ghost");
    let store = common::store(&root, b"kb");
    let fail = store.data(&DataCall::Place).expect_err("the refusal");
    assert_eq!(fail.rc, 2);
    assert_eq!(fail.stderr, REFUSAL);
    remove_tree(&root);
}

#[test]
fn the_loop_answers_root_with_the_driver_bytes_unread() {
    let root = scratch("unread");
    let run = Loop::door(common::store(&root, b"kb"), 4242, ctx_storage::LOCK_WAIT);
    let outcome = run.run(&root_job());
    match outcome {
        Outcome::Answered {
            answer: Answer::Data(DataAnswer::Bytes(bytes)),
            ..
        } => assert_eq!(
            bytes,
            b"{\"namespace\":\"kb\",\"root\":\".contexture/kb\"}\n"
        ),
        other => panic!("expected the driver's bytes unread, got {other:?}"),
    }
    remove_tree(&root);
}

#[test]
fn the_loop_carries_a_failed_place_read_as_a_storage_refusal() {
    let root = scratch("failure");
    set_driver(&root, "ghost");
    let run = Loop::door(common::store(&root, b"kb"), 4242, ctx_storage::LOCK_WAIT);
    match run.run(&root_job()) {
        Outcome::Refused(r) => {
            assert_eq!(r.function, Function::StoragePlace);
            assert_eq!(r.code, ERR_STORAGE_READ);
            assert_eq!(
                r.kind,
                RefusalKind::ReadFailed {
                    call: ReadCall::Place,
                    code: 2,
                    line: REFUSAL.to_vec(),
                }
            );
        }
        other => panic!("expected a storage refusal, got {other:?}"),
    }
    remove_tree(&root);
}
