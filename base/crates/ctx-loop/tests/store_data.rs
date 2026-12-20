//! The loop's data call mapping: a module's root read maps to the resolver's storage.place with
//! the namespace prepended, the driver's bytes travel unread, and a failed call keeps the
//! resolver's exit code and line.

#![cfg(test)]

mod common;

use ctx_core::contract::{
    Answer, DataAnswer, DataCall, Function, ReadCall, RefusalKind, ERR_STORAGE_READ,
};
use ctx_core::job::{Caller, DataJob, DataOp, Job};
use ctx_loop::run::{Loop, Outcome};
use ctx_loop::store::Store;
use ctx_storage::sys::{mkdir_p, path_of, q, remove_tree};

const RESOLVER: &str = r##"
use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;

fn log(root: &PathBuf, line: &str) {
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(root.join("calls")) {
        let _ = f.write_all(line.as_bytes());
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let method = args.get(0).map(String::as_str).unwrap_or("");
    let ns = args.get(1).map(String::as_str).unwrap_or("");
    let root = PathBuf::from(std::env::var("CTX_ROOT").unwrap_or_default());
    log(&root, &args.join(" "));
    if method != "storage.place" {
        eprintln!("driver-resolver: ERROR: unexpected call");
        std::process::exit(2);
    }
    if root.join("refuse-place").exists() {
        eprintln!("driver-resolver: ERROR: storage driver 'ghost' is neither the core posix driver nor an installed driver package (ERR_DRIVER_NOT_FOUND)");
        std::process::exit(2);
    }
    if root.join("malformed-place").exists() {
        print!("not json\n");
        return;
    }
    println!("{{\"namespace\":\"{}\",\"root\":\"kb\"}}", ns);
}
"##;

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
    root
}

fn drawer(name: &str) -> Vec<u8> {
    let root = scratch(name);
    common::place(&root, "place", RESOLVER);
    root
}

fn calls(root: &[u8]) -> Vec<String> {
    std::fs::read_to_string(path_of(&q(&[root, b"/calls"])))
        .expect("the calls")
        .lines()
        .map(str::to_string)
        .collect()
}

fn mark(root: &[u8], name: &str) {
    std::fs::write(path_of(&q(&[root, b"/", name.as_bytes()])), b"").expect("the marker");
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
    let root = drawer("mapping");
    let store = Store::open(&root, b"kb");
    let bytes = store.data(&DataCall::Place).expect("the place answer");
    assert_eq!(bytes, b"{\"namespace\":\"kb\",\"root\":\"kb\"}\n");
    assert_eq!(calls(&root), vec!["storage.place kb".to_string()]);
}

#[test]
fn store_data_keeps_a_failed_place_calls_code_and_line() {
    let root = drawer("failed");
    mark(&root, "refuse-place");
    let store = Store::open(&root, b"kb");
    let fail = store.data(&DataCall::Place).expect_err("the refusal");
    assert_eq!(fail.rc, 2);
    assert_eq!(fail.stderr, REFUSAL);
}

#[test]
fn the_loop_answers_root_with_the_driver_bytes_unread() {
    let root = drawer("unread");
    mark(&root, "malformed-place");
    let run = Loop::door(Store::open(&root, b"kb"), 4242, ctx_storage::LOCK_WAIT);
    let outcome = run.run(&root_job());
    match outcome {
        Outcome::Answered {
            answer: Answer::Data(DataAnswer::Bytes(bytes)),
            ..
        } => assert_eq!(bytes, b"not json\n"),
        other => panic!("expected the driver's bytes unread, got {other:?}"),
    }
    assert_eq!(calls(&root), vec!["storage.place kb".to_string()]);
}

#[test]
fn the_loop_carries_a_failed_place_read_as_a_storage_refusal() {
    let root = drawer("failure");
    mark(&root, "refuse-place");
    let run = Loop::door(Store::open(&root, b"kb"), 4242, ctx_storage::LOCK_WAIT);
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
    assert_eq!(calls(&root), vec!["storage.place kb".to_string()]);
}
