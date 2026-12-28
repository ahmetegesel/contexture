//! The reference route: the loop answers a retired spelling's full-address question through the
//! docs owner's own index read (its `query --index` child), and a plain full address starts no
//! child. The fake ctx is a rustc-compiled Rust program that logs every launch, so the tests run
//! on every platform with no shell and no unix file modes.

#![cfg(test)]

pub mod common;

use ctx_core::contract::{Ask, RefAnswer};
use ctx_core::refs::suggestion_value;
use ctx_loop::reference::{answer, full};
use ctx_storage::sys::{mkdir_p, path_of, q, remove_tree};

const REF_CTX: &str = r##"use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let root = PathBuf::from(std::env::var("CTX_ROOT").unwrap_or_default());
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(root.join("calls")) {
        let _ = f.write_all(format!("ctx {}\n", args.join(" ")).as_bytes());
    }
    if root.join("docs-absent").exists() {
        std::process::exit(3);
    }
    if args.len() >= 3 && args[0] == "docs" && args[1] == "query" && args[2] == "--index" {
        println!("workspace the-record structural the doc");
        println!("index complete: 1 entries");
        std::process::exit(0);
    }
    std::process::exit(1);
}
"##;

fn scratch(name: &str) -> Vec<u8> {
    let root = q(&[
        env!("CARGO_MANIFEST_DIR").as_bytes(),
        b"/../../../.contexture/tmp/loop-tests-waits-and-route/route-",
        name.as_bytes(),
        b"-",
        std::process::id().to_string().as_bytes(),
    ]);
    remove_tree(&root);
    mkdir_p(&root);
    root
}

fn drawer(name: &str) -> (Vec<u8>, Vec<u8>) {
    let root = scratch(name);
    let bin = q(&[
        &root,
        b"/.contexture/ctx",
        std::env::consts::EXE_SUFFIX.as_bytes(),
    ]);
    common::place_at(&bin, "refctx", REF_CTX);
    (root, bin)
}

fn calls(root: &[u8]) -> Vec<String> {
    match std::fs::read_to_string(path_of(&q(&[root, b"/calls"]))) {
        Ok(text) => text.lines().map(str::to_string).collect(),
        Err(_) => Vec::new(),
    }
}

fn clear_calls(root: &[u8]) {
    let p = path_of(&q(&[root, b"/calls"]));
    if p.exists() {
        std::fs::remove_file(p).expect("the old calls");
    }
}

fn one_child(root: &[u8]) {
    assert_eq!(calls(root), vec!["ctx docs query --index".to_string()]);
}

fn show(v: &[u8]) -> String {
    String::from_utf8_lossy(v).into_owned()
}

#[test]
fn a_plain_ref_starts_no_docs_index_child_and_a_docs_path_starts_one() {
    // RC-83 [the-record-r2] a plain ref starts no docs index child, a docs path starts one
    let (root, bin) = drawer("plain");
    for value in [
        b"unit#u/entry/x".as_slice(),
        b"store#notes/n1",
        b"file#./README.md",
        b"has#x",
    ] {
        assert_eq!(
            full(&root, &bin, value),
            RefAnswer::NotOurs,
            "{}",
            show(value)
        );
        assert!(calls(&root).is_empty(), "{}", show(value));
    }
    assert_eq!(
        full(&root, &bin, b"docs/workspace/the-record.md"),
        RefAnswer::Full(b"docs#workspace/the-record/header".to_vec())
    );
    one_child(&root);
    remove_tree(&root);
}

#[test]
fn malformed_values_with_no_docs_owner_fall_through_with_no_child() {
    let (root, bin) = drawer("malformed");
    for value in [
        b"".as_slice(),
        b"docs",
        b"journal x",
        b"base/x.sh",
        b"@e3/entry/x",
        b"U/entry/x",
    ] {
        assert_eq!(
            full(&root, &bin, value),
            RefAnswer::NotOurs,
            "{}",
            show(value)
        );
        assert!(calls(&root).is_empty(), "{}", show(value));
    }
    remove_tree(&root);
}

#[test]
fn an_absent_docs_module_answers_not_ours_after_its_index_child() {
    // RC-54 [the-record-r18] the docs module not installed answers NotOurs, the path a file address
    let (root, bin) = drawer("absent");
    std::fs::write(path_of(&q(&[&root, b"/docs-absent"])), b"").expect("the marker");
    assert_eq!(
        full(&root, &bin, b"docs/workspace/the-record.md"),
        RefAnswer::NotOurs
    );
    one_child(&root);
    remove_tree(&root);
}

#[test]
fn the_docs_old_spellings_answer_their_full_address_not_ours_or_rejected() {
    let (root, bin) = drawer("spellings");
    // RC-55 [the-record-r18] the quoted spelling is unquoted before the route asks, then starts one child
    let quoted = suggestion_value(b"\"docs/workspace/the-record.md\"");
    assert_eq!(quoted, b"docs/workspace/the-record.md".as_slice());
    assert_eq!(
        full(&root, &bin, quoted),
        RefAnswer::Full(b"docs#workspace/the-record/header".to_vec())
    );
    one_child(&root);

    let cases: &[(&[u8], RefAnswer)] = &[
        // RC-56 [the-record-r18] ./docs/workspace/the-record.md suggests the full header address
        (
            b"./docs/workspace/the-record.md",
            RefAnswer::Full(b"docs#workspace/the-record/header".to_vec()),
        ),
        // RC-57 [the-record-r18] docs/other/the-record.md is another repo, not ours
        (b"docs/other/the-record.md", RefAnswer::NotOurs),
        // RC-58 [the-record-r18] docs/workspace/nope.md spells a new slug under the listed repo
        (
            b"docs/workspace/nope.md",
            RefAnswer::Full(b"docs#workspace/nope/header".to_vec()),
        ),
        // RC-59 [the-record-r18] docs/workspace/the-record has no .md, not ours
        (b"docs/workspace/the-record", RefAnswer::NotOurs),
        // RC-60 [the-record-r18] docs/workspace/the-record.md suggests the full header address
        (
            b"docs/workspace/the-record.md",
            RefAnswer::Full(b"docs#workspace/the-record/header".to_vec()),
        ),
        // RC-61 [the-record-r18] docs/workspace/the-record.md# has an empty anchor, not ours
        (b"docs/workspace/the-record.md#", RefAnswer::NotOurs),
        // RC-62 [the-record-r18] the id a_b-c.d spells its own entity address
        (
            b"docs/workspace/the-record.md#a_b-c.d",
            RefAnswer::Full(b"docs#workspace/the-record/a_b-c.d".to_vec()),
        ),
        // RC-63 [the-record-r18] #head spells the head entity address
        (
            b"docs/workspace/the-record.md#head",
            RefAnswer::Full(b"docs#workspace/the-record/head".to_vec()),
        ),
        // RC-64 [the-record-r18] :3 is a line anchor, the header entity
        (
            b"docs/workspace/the-record.md:3",
            RefAnswer::Full(b"docs#workspace/the-record/header".to_vec()),
        ),
        // RC-65 [the-record-r18] :3,4 is a line anchor, the header entity
        (
            b"docs/workspace/the-record.md:3,4",
            RefAnswer::Full(b"docs#workspace/the-record/header".to_vec()),
        ),
        // RC-66 [the-record-r18] :3/4 is a line anchor, the header entity
        (
            b"docs/workspace/the-record.md:3/4",
            RefAnswer::Full(b"docs#workspace/the-record/header".to_vec()),
        ),
        // RC-67 [the-record-r18] :3x starts numeric, the header entity
        (
            b"docs/workspace/the-record.md:3x",
            RefAnswer::Full(b"docs#workspace/the-record/header".to_vec()),
        ),
        // RC-68 [the-record-r18] :3zz starts numeric, the header entity
        (
            b"docs/workspace/the-record.md:3zz",
            RefAnswer::Full(b"docs#workspace/the-record/header".to_vec()),
        ),
        // RC-69 [the-record-r18] :zz does not start numeric, not ours
        (b"docs/workspace/the-record.md:zz", RefAnswer::NotOurs),
        // RC-70 [the-record-r18] a .txt path is no docs spelling, not ours
        (b"docs/workspace/the-record.txt", RefAnswer::NotOurs),
        // RC-71 [the-record-r18] a slug word with a space is no docs spelling, not ours
        (b"docs/workspace/x y.md", RefAnswer::NotOurs),
        // RC-72 [the-record-r18] #%20 is an entity the owner's address form rejects
        (b"docs/workspace/the-record.md#%20", RefAnswer::Rejected),
        // RC-73 [the-record-r18] #a b is an entity the owner's address form rejects
        (b"docs/workspace/the-record.md#a b", RefAnswer::Rejected),
        // RC-74 [the-record-r18] #head/x splits into four segments, rejected
        (b"docs/workspace/the-record.md#head/x", RefAnswer::Rejected),
    ];
    for (value, expected) in cases {
        clear_calls(&root);
        assert_eq!(full(&root, &bin, value), *expected, "{}", show(value));
        one_child(&root);
    }
    remove_tree(&root);
}

#[test]
fn an_empty_ctx_value_answers_not_ours_and_starts_no_child() {
    let (root, _bin) = drawer("empty-bin");
    for value in [
        b"docs/workspace/the-record.md".as_slice(),
        b"unit#u/entry/x",
        b"store#notes/n1",
        b"file#./README.md",
    ] {
        assert_eq!(full(&root, b"", value), RefAnswer::NotOurs, "{value:?}");
        assert!(calls(&root).is_empty(), "{value:?}");
    }
    remove_tree(&root);
}

#[test]
fn answer_records_exactly_the_value_asked_and_the_route_answer() {
    let (root, bin) = drawer("answer");
    let store = common::store(&root, b"unit");
    assert_eq!(
        answer(&store, &bin, b"unit#u/entry/x"),
        Ask::RefFull {
            value: b"unit#u/entry/x".to_vec(),
            answer: RefAnswer::NotOurs,
        }
    );
    assert!(calls(&root).is_empty());
    assert_eq!(
        answer(&store, &bin, b"docs/workspace/the-record.md"),
        Ask::RefFull {
            value: b"docs/workspace/the-record.md".to_vec(),
            answer: RefAnswer::Full(b"docs#workspace/the-record/header".to_vec()),
        }
    );
    one_child(&root);
    remove_tree(&root);
}
