//! The address walk: the public core decision asks each distinct address once in first-occurrence
//! order, finishes every address question before refusing, and the loop's owner answers map to the
//! three reference check kinds. The fake ctx is a rustc-compiled Rust program that logs every
//! launch, so the tests run on every platform with no shell and no unix file modes.

#![cfg(test)]

pub mod common;

use ctx_core::contract::{Data, Decision, Lacked, RefusalKind};
use ctx_core::refs::{decide_ref_check, RefCheck};
use ctx_loop::address::answer;
use ctx_loop::store::Store;
use ctx_storage::sys::{mkdir_p, path_of, q, remove_tree};

const WALK_CTX: &str = r##"use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let root = PathBuf::from(std::env::var("CTX_ROOT").unwrap_or_default());
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(root.join("calls")) {
        let _ = f.write_all(format!("ctx {}\n", args.join(" ")).as_bytes());
    }
    let one = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
    match one(0) {
        "_owner" => {
            let answer = match one(1) {
                "has" | "docs" | "store" | "unit" => "has",
                "noget" | "rhythm" | "run" => "noget",
                _ => "none",
            };
            println!("{}", answer);
        }
        "has" | "compose" | "docs" | "store" | "unit" => {
            if one(2) != "seen" && one(2) != "there" {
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
        b"/../../../.contexture/tmp/loop-tests-waits-and-route/walk-",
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
    common::place_at(&bin, "walkctx", WALK_CTX);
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

fn job(values: &[&[u8]]) -> RefCheck {
    RefCheck {
        label: b"record".to_vec(),
        unit: b"u".to_vec(),
        values: values.iter().map(|v| v.to_vec()).collect(),
        shape: false,
        walk: true,
    }
}

/// Drive the public seam: each address the decision lacks is answered by the loop's walk and
/// handed back; the ordered asks and the final decision are returned.
fn walk(job: &RefCheck, store: &Store, bin: &[u8]) -> (Vec<Vec<u8>>, Decision) {
    let mut data = Data::new();
    let mut asked = Vec::new();
    loop {
        match decide_ref_check(job, &data) {
            Decision::Lacked(Lacked::Address { address }) => {
                asked.push(address.as_bytes().to_vec());
                data.add(answer(store, bin, &address));
            }
            other => return (asked, other),
        }
    }
}

#[test]
fn the_walk_asks_each_distinct_address_once_in_order_and_asks_all_before_refusing() {
    // RC-40 [the-record-r-hxgfj] each distinct address is asked once in first-occurrence order; a repeated ref is checked once
    let (root, bin) = drawer("dedupe");
    let store = common::store(&root, b"unit");
    let values: &[&[u8]] = &[
        b"unit#u/entry/alpha",
        b"noget#x",
        b"unit#u/entry/alpha",
        b"has#seen",
        b"memos#x",
    ];
    let (asked, decision) = walk(&job(values), &store, &bin);
    assert_eq!(
        asked,
        vec![
            b"unit#u/entry/alpha".to_vec(),
            b"noget#x".to_vec(),
            b"has#seen".to_vec(),
            b"memos#x".to_vec(),
        ],
        "every distinct address is asked once in first-occurrence order before any refusal"
    );
    match decision {
        Decision::Refused(r) => assert_eq!(
            r.kind,
            RefusalKind::RefCheckMissing {
                label: b"record".to_vec(),
                reference: b"unit#u/entry/alpha".to_vec(),
            }
        ),
        other => panic!("expected the first missing reference refused, got {other:?}"),
    }
    assert_eq!(
        calls(&root),
        vec![
            "ctx _owner noget".to_string(),
            "ctx _owner has".to_string(),
            "ctx has get seen".to_string(),
            "ctx _owner memos".to_string(),
        ],
        "the core owner unit answers in process with no fake ctx call"
    );
    remove_tree(&root);
}

#[test]
fn a_module_with_no_get_verb_refuses_naming_the_owner() {
    // RC-40 [the-record-r-hxgfj] a module with no get verb refuses naming that owner, after every address is asked
    let (root, bin) = drawer("noget");
    let store = common::store(&root, b"unit");
    let (asked, decision) = walk(&job(&[b"noget#x", b"has#seen", b"noget#x"]), &store, &bin);
    assert_eq!(asked, vec![b"noget#x".to_vec(), b"has#seen".to_vec()]);
    match decision {
        Decision::Refused(r) => assert_eq!(
            r.kind,
            RefusalKind::RefCheckOwnerNoGetVerb {
                label: b"record".to_vec(),
                reference: b"noget#x".to_vec(),
                owner: b"noget".to_vec(),
            }
        ),
        other => panic!("expected the no get verb refusal, got {other:?}"),
    }
    assert_eq!(
        calls(&root),
        vec![
            "ctx _owner noget".to_string(),
            "ctx _owner has".to_string(),
            "ctx has get seen".to_string(),
        ]
    );
    remove_tree(&root);
}

#[test]
fn the_owner_answers_map_to_the_three_ref_check_kinds() {
    enum Want {
        Missing,
        NotInstalled(&'static [u8]),
        NoGet(&'static [u8]),
    }
    let cases: &[(&[u8], Want)] = &[
        // RC-41 [the-record-r9] compose#x: owner not installed (RefCheckOwnerNotInstalled)
        (b"compose#x", Want::NotInstalled(b"compose")),
        // RC-42 [the-record-r9] docs#workspace/the-record/the-record-r999: target not found
        (b"docs#workspace/the-record/the-record-r999", Want::Missing),
        // RC-43 [the-record-r9] file#no/such/file.sh: target not found, read locally with no child
        (b"file#no/such/file.sh", Want::Missing),
        // RC-44 [the-record-r9] lane-owner#x: owner not installed
        (b"lane-owner#x", Want::NotInstalled(b"lane-owner")),
        // RC-45 [the-record-r9] memos#x/y: owner not installed
        (b"memos#x/y", Want::NotInstalled(b"memos")),
        // RC-46 [the-record-r9] rhythm#x: owner has no get verb
        (b"rhythm#x", Want::NoGet(b"rhythm")),
        // RC-47 [the-record-r9] run#x: owner has no get verb
        (b"run#x", Want::NoGet(b"run")),
        // RC-48 [the-record-r9] store#--help: a dash path is missing without an owner get
        (b"store#--help", Want::Missing),
        // RC-49 [the-record-r9] store#notes/n9: target not found
        (b"store#notes/n9", Want::Missing),
        // RC-50 [the-record-r9] unit#--help: a dash path is missing without an owner get
        (b"unit#--help", Want::Missing),
        // RC-51 [the-record-r9] unit#-e3-unit/task/e3-task: a dash path is missing without an owner get
        (b"unit#-e3-unit/task/e3-task", Want::Missing),
        // RC-52 [the-record-r9] unit#e3-unit/entry/2026-09-27-nope: target not found
        (b"unit#e3-unit/entry/2026-09-27-nope", Want::Missing),
        // RC-53 [the-record-r9] unit#e3-unit/lane/e3-lane/report/NOPE: target not found
        (b"unit#e3-unit/lane/e3-lane/report/NOPE", Want::Missing),
    ];
    let (root, bin) = drawer("kinds");
    let store = common::store(&root, b"unit");
    for (value, want) in cases {
        clear_calls(&root);
        let (asked, decision) = walk(&job(&[value]), &store, &bin);
        assert_eq!(
            asked,
            vec![value.to_vec()],
            "{}",
            String::from_utf8_lossy(value)
        );
        let expected = match want {
            Want::Missing => RefusalKind::RefCheckMissing {
                label: b"record".to_vec(),
                reference: value.to_vec(),
            },
            Want::NotInstalled(owner) => RefusalKind::RefCheckOwnerNotInstalled {
                label: b"record".to_vec(),
                reference: value.to_vec(),
                owner: owner.to_vec(),
            },
            Want::NoGet(owner) => RefusalKind::RefCheckOwnerNoGetVerb {
                label: b"record".to_vec(),
                reference: value.to_vec(),
                owner: owner.to_vec(),
            },
        };
        match decision {
            Decision::Refused(r) => {
                assert_eq!(r.kind, expected, "{}", String::from_utf8_lossy(value))
            }
            other => panic!(
                "expected the refusal for {}, got {other:?}",
                String::from_utf8_lossy(value)
            ),
        }
        let lines = calls(&root);
        let end = value.iter().position(|&c| c == b'#').unwrap_or(value.len());
        let owner = &value[..end];
        let extension = matches!(owner, b"docs" | b"lane-owner" | b"memos");
        if !extension {
            assert!(
                lines.is_empty(),
                "{}: a core or file address is answered locally with no child: {lines:?}",
                String::from_utf8_lossy(value)
            );
        } else {
            let owner_line = format!("ctx _owner {}", String::from_utf8_lossy(owner));
            assert_eq!(
                lines
                    .iter()
                    .filter(|l| l.starts_with("ctx _owner "))
                    .count(),
                1,
                "{}",
                String::from_utf8_lossy(value)
            );
            assert_eq!(lines[0], owner_line, "{}", String::from_utf8_lossy(value));
            if matches!(want, Want::NotInstalled(_) | Want::NoGet(_)) {
                assert_eq!(
                    lines.len(),
                    1,
                    "{}: no owner get child for that owner class",
                    String::from_utf8_lossy(value)
                );
            } else if owner == b"docs" {
                assert_eq!(
                    lines.len(),
                    2,
                    "{}: the extension's get child follows its class",
                    String::from_utf8_lossy(value)
                );
            }
        }
    }
    remove_tree(&root);
}
