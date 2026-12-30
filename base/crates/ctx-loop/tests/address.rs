//! The address walk: the four outcomes, a file path inside and outside the workspace, and the
//! child's program, arguments, folder, and environment.

#![cfg(test)]

pub mod common;

use std::sync::Arc;

use ctx_core::contract::{AddressOutcome, Ask, ReadCall, Ref};
use ctx_loop::address::answer;
use ctx_storage::front::{DriverCall, DriverSeam, DriverValue};
use ctx_storage::posix::Answer as PosixAnswer;
use ctx_storage::sys::{mkdir_p, path_of, q, remove_tree};

fn scratch(name: &str) -> Vec<u8> {
    let root = q(&[
        env!("CARGO_MANIFEST_DIR").as_bytes(),
        b"/../../../.contexture/tmp/trial-address-hooks/address-",
        name.as_bytes(),
        b"-",
        std::process::id().to_string().as_bytes(),
    ]);
    remove_tree(&root);
    mkdir_p(&root);
    root
}

fn write_file(path: &[u8], text: &[u8]) {
    if let Some(slash) = path.iter().rposition(|&c| c == b'/') {
        mkdir_p(&path[..slash]);
    }
    std::fs::write(path_of(path), text).expect("the file");
}

const CTX: &str = r##"use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cwd = std::fs::canonicalize(".").expect("the folder");
    let root = std::env::var("CTX_ROOT").unwrap_or_default();
    let lc = std::env::var("LC_ALL").unwrap_or_default();
    let one = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
    let line = format!("{}|{}|{}|{}|{}|{}\n", one(0), one(1), one(2), cwd.display(), root, lc);
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(PathBuf::from(&root).join("calls")) {
        let _ = f.write_all(line.as_bytes());
    }
    match one(0) {
        "_owner" => match one(1) {
            "has" => println!("has"),
            "noget" => println!("noget"),
            _ => println!("none"),
        },
        "has" => {
            if one(2) == "nope" {
                std::process::exit(1);
            }
        }
        _ => std::process::exit(1),
    }
}
"##;

const CTX_FALLBACK: &str = r##"fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let one = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
    match one(0) {
        "_owner" => std::process::exit(2),
        "has" => {
            if one(2) == "nope" {
                std::process::exit(1);
            }
        }
        _ => std::process::exit(1),
    }
}
"##;

fn placed_ctx(root: &[u8], label: &str, source: &str) -> Vec<u8> {
    let bin = q(&[root, b"/ctx", std::env::consts::EXE_SUFFIX.as_bytes()]);
    common::place_at(&bin, label, source);
    bin
}

fn ref_to(v: &[u8]) -> Ref {
    Ref::new(v).expect("the ref")
}

fn outcome(root: &[u8], bin: &[u8], v: &[u8]) -> AddressOutcome {
    match answer(&common::store(root, b"unit"), bin, &ref_to(v)) {
        Ask::Address { address, answer } => {
            assert_eq!(address, ref_to(v));
            answer.expect("the probe answers")
        }
        other => panic!("expected an address answer, got {other:?}"),
    }
}

#[test]
fn the_four_outcomes_and_a_file_path() {
    let root = scratch("outcomes");
    let bin = placed_ctx(&root, "ctx", CTX);
    write_file(&q(&[&root, b"/README.md"]), b"present\n");

    assert_eq!(outcome(&root, &bin, b"has#./x"), AddressOutcome::Seen);
    assert_eq!(outcome(&root, &bin, b"has#nope"), AddressOutcome::Missing);
    assert_eq!(outcome(&root, &bin, b"noget#x"), AddressOutcome::NoGetVerb);
    assert_eq!(
        outcome(&root, &bin, b"nothing#x"),
        AddressOutcome::NoSuchOwner
    );
    assert_eq!(
        outcome(&root, &bin, b"file#./README.md"),
        AddressOutcome::Seen
    );
    assert_eq!(
        outcome(&root, &bin, b"file#./absent.md"),
        AddressOutcome::Missing
    );
    // outside the workspace the shape alone counts, as today: an absolute path above the root
    // and a relative one climbing out are never read
    assert_eq!(
        outcome(&root, &bin, b"file#/no/such/file.md"),
        AddressOutcome::Seen
    );
    assert_eq!(
        outcome(&root, &bin, b"file#../above.md"),
        AddressOutcome::Seen
    );
    // a symbol after a further hash never reaches the path
    assert_eq!(
        outcome(&root, &bin, b"file#./README.md#fn"),
        AddressOutcome::Seen
    );
    remove_tree(&root);
}

#[test]
fn the_children_take_todays_arguments_folder_and_environment() {
    let root = scratch("children");
    let bin = placed_ctx(&root, "ctx", CTX);
    assert_eq!(outcome(&root, &bin, b"has#./x"), AddressOutcome::Seen);
    let calls = std::fs::read_to_string(path_of(&q(&[&root, b"/calls"]))).expect("the calls");
    let lines: Vec<&str> = calls.lines().collect();
    let cwd = std::fs::canonicalize(path_of(&root)).expect("the physical root");
    let cwd = cwd.to_string_lossy();
    let raw = String::from_utf8_lossy(&root);
    let want = |owner: &str, sub: &str, path: &str| format!("{owner}|{sub}|{path}|{cwd}|{raw}|C");
    assert_eq!(
        lines,
        vec![want("_owner", "has", ""), want("has", "get", "./x")]
    );
    remove_tree(&root);
}

#[test]
fn a_door_that_does_not_answer_falls_back_to_the_get_probe() {
    let root = scratch("fallback");
    // the owner class refuses; the get probe itself decides, as today's failed owner get read
    let bin = placed_ctx(&root, "ctx-fallback", CTX_FALLBACK);
    assert_eq!(outcome(&root, &bin, b"has#./x"), AddressOutcome::Seen);
    assert_eq!(outcome(&root, &bin, b"has#nope"), AddressOutcome::Missing);
    remove_tree(&root);
}

struct FailingDriver;

impl DriverValue for FailingDriver {
    fn call(&self, call: DriverCall<'_>) -> PosixAnswer {
        let method = call.args.first().cloned().unwrap_or_default();
        let mut stderr = method;
        stderr.extend_from_slice(b": error: driver refused (ERR_STORAGE_READ)\n");
        PosixAnswer {
            rc: 2,
            stdout: Vec::new(),
            stderr,
        }
    }
}

#[test]
fn a_failed_probe_carries_its_read_failure() {
    let root = scratch("failing-probe");
    common::init_workspace(&root);
    let data = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../.contexture/modules/unit/data"
    ))
    .expect("the unit data declaration");
    common::declare(&root, "unit", &data);
    let (opened, mut edge) = common::opened(&root);
    edge.driver = Some(DriverSeam(Arc::new(FailingDriver)));
    let store = ctx_loop::store::Store::open(&opened, &edge, b"unit");
    let rf = ref_to(b"unit#u/task/t");
    match answer(&store, b"", &rf) {
        Ask::Address {
            address,
            answer: Err(f),
        } => {
            assert_eq!(address, rf);
            assert_eq!(f.call, ReadCall::List);
            assert_eq!(f.failed.code, 2);
            assert_eq!(
                f.failed.line,
                b"store.list: error: driver refused (ERR_STORAGE_READ)\n".to_vec()
            );
        }
        other => panic!("expected the failed probe answer, got {other:?}"),
    }
    remove_tree(&root);
}
