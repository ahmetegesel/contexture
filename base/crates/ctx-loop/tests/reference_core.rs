//! The core owners of the address walk answered in process with zero children: the shared class
//! table's outcomes, the local unit and store existence probes over real opened workspaces, the
//! local file rule, and a write whose references are the core's own starting nothing.

#![cfg(test)]

pub mod common;

use ctx_core::contract::{AddressOutcome, Ask, Ref};
use ctx_core::job::{Add, Caller, Job, Refs};
use ctx_core::record_write::trace::build_removal_record;
use ctx_core::refs::RefCheck;
use ctx_loop::address::answer;
use ctx_loop::run::{Loop, Outcome};
use ctx_storage::sys::{mkdir_p, path_of, q, remove_tree};

const FAKE_CTX: &str = r##"use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let root = PathBuf::from(std::env::var("CTX_ROOT").unwrap_or_default());
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(root.join("calls")) {
        let _ = f.write_all(format!("ctx {}\n", args.join(" ")).as_bytes());
    }
    match args.get(0).map(String::as_str) {
        Some("_owner") => println!("has"),
        Some("get") => {}
        _ => std::process::exit(1),
    }
}
"##;

const NOTES_DECL: &str = "module: \"store\"\nparent: \"\"\nname: \"notes\"\ndescription: \"the notes\"\nminting: \"given\"\nfields: \"what: required line\"\n_born: \"2026-12-25T09:00:00.000000Z\"\n_changed: \"2026-12-25T09:00:00.000000Z\"\n_change: \"not_said\"\n_version: \"1\"\n";

const NOTE_REC: &str = "what: \"hello\"\n_born: \"2026-12-25T09:00:00.000000Z\"\n_changed: \"2026-12-25T09:00:00.000000Z\"\n_change: \"not_said\"\n_version: \"1\"\n";

fn scratch(name: &str) -> Vec<u8> {
    let root = q(&[
        env!("CARGO_MANIFEST_DIR").as_bytes(),
        b"/../../../.contexture/tmp/reference-core-ctx-value/",
        name.as_bytes(),
        b"-",
        std::process::id().to_string().as_bytes(),
    ]);
    remove_tree(&root);
    mkdir_p(&root);
    root
}

fn workspace(name: &str) -> (Vec<u8>, Vec<u8>) {
    let root = scratch(name);
    common::init_workspace(&root);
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
    let bin = q(&[
        &root,
        b"/.contexture/ctx",
        std::env::consts::EXE_SUFFIX.as_bytes(),
    ]);
    common::place_at(&bin, "corefake", FAKE_CTX);
    (root, bin)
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

fn calls(root: &[u8]) -> Vec<String> {
    match std::fs::read_to_string(path_of(&q(&[root, b"/calls"]))) {
        Ok(text) => text.lines().map(str::to_string).collect(),
        Err(_) => Vec::new(),
    }
}

fn notes_fixture(root: &[u8]) {
    common::plant(
        root,
        b".contexture/store/_decl/notes",
        NOTES_DECL.as_bytes(),
    );
    common::plant(root, b".contexture/store/notes/n1", NOTE_REC.as_bytes());
}

#[test]
fn the_core_owners_answer_the_walk_classes_with_zero_children() {
    let (root, bin) = workspace("classes");
    // lane, rhythm, run carry no get verb; every other reserved word is no owner; file is local
    for value in [b"lane#x".as_slice(), b"rhythm#x", b"run#x"] {
        assert_eq!(
            outcome(&root, &bin, value),
            AddressOutcome::NoGetVerb,
            "{value:?}"
        );
    }
    for value in [
        b"compose#x".as_slice(),
        b"task#x",
        b"audit#x",
        b"board#x",
        b"config#x",
        b"search#x",
        b"help#x",
        b"query#x",
        b"drop#x",
        b"refresh#x",
    ] {
        assert_eq!(
            outcome(&root, &bin, value),
            AddressOutcome::NoSuchOwner,
            "{value:?}"
        );
    }
    assert_eq!(
        outcome(&root, &bin, b"file#./absent.md"),
        AddressOutcome::Missing
    );
    assert!(calls(&root).is_empty(), "core owners started a ctx child");
    remove_tree(&root);
}

#[test]
fn the_unit_owner_answers_through_record_get_in_process() {
    let (root, bin) = workspace("unit");
    common::plant(
        &root,
        b".contexture/units/u.md",
        b"objective: \"the probe unit\"\nstatus: \"active\"\n",
    );
    common::plant(
        &root,
        b".contexture/units/u/entry/e1.md",
        b"what: \"an entry\"\n",
    );
    common::plant(
        &root,
        b".contexture/units/u/scope/t1.md",
        b"objective: \"a scope\"\n",
    );
    for value in [
        b"unit#u".as_slice(),
        b"unit#u/entry/e1",
        b"unit#u/task/t1",
        b"unit#u/scope/t1",
    ] {
        assert_eq!(
            outcome(&root, &bin, value),
            AddressOutcome::Seen,
            "{value:?}"
        );
    }
    for value in [
        b"unit#nope".as_slice(),
        b"unit#u/entry/nope",
        b"unit#u/scope/nope",
        b"unit#--help",
        b"unit#-x/task/t1",
    ] {
        assert_eq!(
            outcome(&root, &bin, value),
            AddressOutcome::Missing,
            "{value:?}"
        );
    }
    assert!(
        calls(&root).is_empty(),
        "the unit probe started a ctx child"
    );
    remove_tree(&root);
}

#[test]
fn the_store_owner_answers_live_removed_retired_and_refuses_the_rest_in_process() {
    let (root, bin) = workspace("store");
    notes_fixture(&root);
    // a standing removal record answers removed
    common::plant(
        &root,
        b".contexture/store/_trace/notes/gone/removed",
        &build_removal_record(b"gone", b"2026-12-25T09:00:00.000000Z"),
    );
    // a legacy declaration's retired list answers retired
    common::plant(
        &root,
        b".contexture/store/containers/legacy",
        b"description: \"the legacy\"\nminting: \"given\"\nfields: \"what: required line\"\nretired: \"r1\"\n",
    );
    // a record that breaks its declaration's required field is not a store get success
    common::plant(
        &root,
        b".contexture/store/_decl/strict",
        NOTES_DECL.replace("\"notes\"", "\"strict\"").as_bytes(),
    );
    common::plant(&root, b".contexture/store/strict/s1", b"broken line\n");
    // a live file under an undeclared container names nothing
    common::plant(&root, b".contexture/store/ghost/g1", NOTE_REC.as_bytes());
    // a malformed declaration names nothing
    common::plant(&root, b".contexture/store/_decl/bad", b"not a record\n");
    let seen = [
        b"store#notes/n1".as_slice(),
        b"store#notes/gone",
        b"store#legacy/r1",
        b"store#containers/notes",
    ];
    let missing = [
        b"store#notes/nope".as_slice(),
        b"store#notes/n1/extra",
        b"store#notes/",
        b"store#/notes/n1",
        b"store#containers",
        b"store#containers/nope",
        b"store#containers/bad!",
        b"store#ghost/g1",
        b"store#bad/x",
        b"store#strict/s1",
        b"store#--help",
    ];
    for value in seen {
        assert_eq!(
            outcome(&root, &bin, value),
            AddressOutcome::Seen,
            "{value:?}"
        );
    }
    for value in missing {
        assert_eq!(
            outcome(&root, &bin, value),
            AddressOutcome::Missing,
            "{value:?}"
        );
    }
    assert!(
        calls(&root).is_empty(),
        "the store probe started a ctx child"
    );
    remove_tree(&root);
}

fn add(refs: &[&[u8]]) -> Job {
    Job::Add(Add {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        slug: b"t1".to_vec(),
        objective: Some(b"the objective".to_vec()),
        description: None,
        criteria: None,
        details: None,
        refs: Some(Refs::Handed(refs.iter().map(|r| r.to_vec()).collect())),
    })
}

#[test]
fn a_write_whose_refs_are_core_owners_starts_zero_children() {
    let (root, bin) = workspace("write-core-refs");
    common::plant(
        &root,
        b".contexture/units/u.md",
        b"objective: \"the probe unit\"\nstatus: \"active\"\n",
    );
    common::plant(&root, b".contexture/units/u/state.md", b"status: ACTIVE\n");
    notes_fixture(&root);
    let run = Loop::new(
        common::store(&root, b"unit"),
        4242,
        bin.clone(),
        ctx_storage::LOCK_WAIT,
    );
    let refs: &[&[u8]] = &[b"unit#u", b"store#notes/n1"];
    let out = run.run(&add(refs));
    assert!(
        matches!(out, Outcome::Answered { .. }),
        "core refs answer the write: {out:?}"
    );
    assert!(
        calls(&root).is_empty(),
        "a write whose refs are core owners started a ctx child: {:?}",
        calls(&root)
    );
    // the same through the shape and walk reference check, which asks the retired spelling too
    let check = Job::RefCheck(RefCheck {
        label: b"task".to_vec(),
        unit: b"u".to_vec(),
        values: vec![b"unit#u".to_vec(), b"store#notes/n1".to_vec()],
        shape: true,
        walk: true,
    });
    let out = Loop::new(
        common::store(&root, b"unit"),
        4242,
        bin,
        ctx_storage::LOCK_WAIT,
    )
    .run(&check);
    assert!(
        matches!(out, Outcome::Answered { .. }),
        "core refs answer the reference check: {out:?}"
    );
    assert!(
        calls(&root).is_empty(),
        "a core-only reference check started a ctx child: {:?}",
        calls(&root)
    );
    remove_tree(&root);
}
