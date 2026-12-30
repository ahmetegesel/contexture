//! The extension owners of the address walk: the handed ctx value starts `_owner <owner>` and
//! `<owner> get <path>` with today's folder, root, locale, and arguments; its classes map to the
//! four outcomes, a failed class falls back to the get probe, failure bytes are ignored, and an
//! empty ctx value fails like a failed child without ever using the running program.

#![cfg(test)]

pub mod common;

use ctx_core::contract::{AddressOutcome, Ask, Ref};
use ctx_loop::address::answer;
use ctx_storage::sys::{mkdir_p, path_of, q, remove_tree};

static ENV: std::sync::Mutex<()> = std::sync::Mutex::new(());

const EXT_CTX: &str = r##"use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cwd = std::fs::canonicalize(".").expect("the folder");
    let root = std::env::var("CTX_ROOT").unwrap_or_default();
    let lc = std::env::var("LC_ALL").unwrap_or_default();
    if let Ok(log) = std::env::var("CTX_FAKE_CTX_LOG") {
        if !log.is_empty() {
            if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(PathBuf::from(log)) {
                let _ = writeln!(f, "{}|{}|{}|{}", args.join(" "), cwd.display(), root, lc);
            }
        }
    }
    let one = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
    match one(0) {
        "_owner" => match one(1) {
            "has" | "docs" => println!("has"),
            "noget" => println!("noget"),
            "none" => println!("none"),
            "shaky" => std::process::exit(2),
            "weird" => println!("maybe"),
            _ => println!("none"),
        },
        "has" => {
            if one(2) == "nope" {
                eprintln!("get failed loudly");
                std::process::exit(1);
            }
        }
        "docs" => {
            if one(2) != "ok" {
                eprintln!("get failed loudly");
                std::process::exit(1);
            }
        }
        "shaky" | "weird" => {
            if one(2) != "good" {
                eprintln!("get failed loudly");
                std::process::exit(1);
            }
        }
        _ => std::process::exit(1),
    }
}
"##;

fn scratch(name: &str) -> Vec<u8> {
    let root = q(&[
        env!("CARGO_MANIFEST_DIR").as_bytes(),
        b"/../../../.contexture/tmp/reference-extension-ctx-value/",
        name.as_bytes(),
        b"-",
        std::process::id().to_string().as_bytes(),
    ]);
    remove_tree(&root);
    mkdir_p(&root);
    common::init_workspace(&root);
    root
}

fn placed_ctx(root: &[u8]) -> Vec<u8> {
    let bin = q(&[root, b"/fake-ctx", std::env::consts::EXE_SUFFIX.as_bytes()]);
    common::place_at(&bin, "extctx", EXT_CTX);
    bin
}

fn outcome(root: &[u8], bin: &[u8], value: &[u8]) -> AddressOutcome {
    let store = common::store(root, b"unit");
    let r = Ref::new(value).expect("the ref");
    match answer(&store, bin, &r) {
        Ask::Address { address, answer } => {
            assert_eq!(address, r);
            answer.expect("the probe answers")
        }
        other => panic!("expected an address answer, got {other:?}"),
    }
}

fn clear_log(log: &[u8]) {
    let _ = std::fs::remove_file(path_of(log));
}

fn log_lines(log: &[u8]) -> Vec<String> {
    std::fs::read_to_string(path_of(log))
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .collect()
}

#[test]
fn extension_owners_take_todays_arguments_folder_and_environment() {
    let _serial = ENV.lock().unwrap_or_else(|e| e.into_inner());
    let root = scratch("children");
    let bin = placed_ctx(&root);
    let log = q(&[&root, b"/fake.log"]);
    let log_text = String::from_utf8_lossy(&log).into_owned();
    std::env::set_var("CTX_FAKE_CTX_LOG", &log_text);
    assert_eq!(outcome(&root, &bin, b"docs#ok"), AddressOutcome::Seen);
    let cwd = std::fs::canonicalize(path_of(&root)).expect("the physical root");
    let cwd = cwd.to_string_lossy();
    let raw = String::from_utf8_lossy(&root);
    assert_eq!(
        log_lines(&log),
        vec![
            format!("_owner docs|{cwd}|{raw}|C"),
            format!("docs get ok|{cwd}|{raw}|C"),
        ]
    );
    clear_log(&log);
    assert_eq!(outcome(&root, &bin, b"noget#x"), AddressOutcome::NoGetVerb);
    assert_eq!(log_lines(&log), vec![format!("_owner noget|{cwd}|{raw}|C")]);
    std::env::remove_var("CTX_FAKE_CTX_LOG");
    remove_tree(&root);
}

#[test]
fn extension_owner_classes_and_get_success_map_to_the_four_outcomes() {
    let _serial = ENV.lock().unwrap_or_else(|e| e.into_inner());
    let root = scratch("classes");
    let bin = placed_ctx(&root);
    let log = q(&[&root, b"/fake.log"]);
    let log_text = String::from_utf8_lossy(&log).into_owned();
    std::env::set_var("CTX_FAKE_CTX_LOG", &log_text);
    let cases: &[(&[u8], AddressOutcome, &[&str])] = &[
        (b"noget#x", AddressOutcome::NoGetVerb, &["_owner noget"]),
        (b"none#x", AddressOutcome::NoSuchOwner, &["_owner none"]),
        (
            b"has#seen",
            AddressOutcome::Seen,
            &["_owner has", "has get seen"],
        ),
        (
            b"has#nope",
            AddressOutcome::Missing,
            &["_owner has", "has get nope"],
        ),
        (
            b"docs#ok",
            AddressOutcome::Seen,
            &["_owner docs", "docs get ok"],
        ),
        (
            b"docs#no",
            AddressOutcome::Missing,
            &["_owner docs", "docs get no"],
        ),
        (
            b"shaky#good",
            AddressOutcome::Seen,
            &["_owner shaky", "shaky get good"],
        ),
        (
            b"shaky#bad",
            AddressOutcome::Missing,
            &["_owner shaky", "shaky get bad"],
        ),
        (
            b"weird#good",
            AddressOutcome::Seen,
            &["_owner weird", "weird get good"],
        ),
        (
            b"weird#bad",
            AddressOutcome::Missing,
            &["_owner weird", "weird get bad"],
        ),
    ];
    for (value, want, calls) in cases {
        clear_log(&log);
        assert_eq!(outcome(&root, &bin, value), *want, "{value:?}");
        let got: Vec<String> = log_lines(&log)
            .into_iter()
            .map(|l| l.split('|').next().unwrap_or("").to_string())
            .collect();
        assert_eq!(got, calls.to_vec(), "{value:?}");
    }
    std::env::remove_var("CTX_FAKE_CTX_LOG");
    remove_tree(&root);
}

#[test]
fn an_empty_ctx_value_fails_like_a_failed_child_and_never_uses_the_running_program() {
    let root = scratch("empty-bin");
    assert_eq!(outcome(&root, b"", b"has#seen"), AddressOutcome::Missing);
    assert_eq!(outcome(&root, b"", b"docs#ok"), AddressOutcome::Missing);
    assert_eq!(outcome(&root, b"", b"none#x"), AddressOutcome::Missing);
    remove_tree(&root);
}

#[test]
fn the_reference_walk_paths_name_no_environment_and_no_running_program() {
    let manifest = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    for file in ["src/address.rs", "src/reference.rs"] {
        let src = std::fs::read_to_string(manifest.join(file)).expect("source read");
        for banned in [
            "current_exe",
            "std::env",
            "env_bytes",
            "shell_pwd",
            "CTX_STORE_RESOLVER",
        ] {
            assert!(!src.contains(banned), "{file} names {banned}");
        }
    }
    let address = std::fs::read_to_string(manifest.join("src/address.rs")).expect("address.rs");
    assert_eq!(address.matches("Command::new").count(), 2);
    let core_at = address
        .find("if let Some(class) = core_owner(owner)")
        .expect("the core table branch");
    let owner_at = address
        .find("match owner_class(root, bin, owner)")
        .expect("the extension owner branch");
    assert!(
        core_at < owner_at,
        "the core table answers before any child"
    );
}
