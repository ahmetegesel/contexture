//! The run's rounds: the unit read first, one address per round in value order and deduplicated,
//! the turn's holder handed in and given back before the hooks, the landing, and the hook
//! telling, with no hook told on a landing the storage refused.

#![cfg(test)]

mod common;

use std::time::{Duration, Instant};

use ctx_core::contract::{HookOutcome, HookPoint, Landed, RefusalKind};
use ctx_core::job::{Add, Caller, Job, Refs};
use ctx_loop::run::{Loop, Outcome};
use ctx_loop::store::Store;
use ctx_storage::sys::{is_dir, mkdir_p, path_of, q, remove_tree};

const RESOLVER: &str = r##"use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::PathBuf;

fn log(root: &PathBuf, line: &str) {
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(root.join("calls")) {
        let _ = f.write_all(line.as_bytes());
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let method = args.get(0).map(String::as_str).unwrap_or("");
    let root = PathBuf::from(std::env::var("CTX_ROOT").unwrap_or_default());
    log(&root, &format!("storage {}\n", method));
    if method == "store.get" {
        let pid = root.join(".contexture/tmp/locks/unit/u.lock/pid");
        let holder = match fs::read_to_string(&pid) {
            Ok(text) => format!("holder={}\n", text.trim_end_matches('\n')),
            Err(_) => "holder=gone\n".to_string(),
        };
        log(&root, &holder);
        let mut items = Vec::new();
        for key in args.iter().skip(2) {
            if key == "u/state" {
                items.push("{\"key\":\"u/state\",\"value\":\"status: ACTIVE\\n\"}".to_string());
            } else {
                items.push(format!("{{\"key\":\"{}\",\"missing\":true}}", key));
            }
        }
        println!("{{\"namespace\":\"unit\",\"items\":[{}]}}", items.join(","));
        std::process::exit(0);
    }
    if method == "store.batch" {
        let mut sink = Vec::new();
        let _ = std::io::stdin().read_to_end(&mut sink);
        if root.join("refuse-batch").exists() {
            eprintln!("store.batch: error: the batch refused (ERR_STORAGE_WRITE)");
            std::process::exit(2);
        }
        std::process::exit(0);
    }
    std::process::exit(1);
}
"##;

const CTX: &str = r##"use std::fs::OpenOptions;
use std::io::Write;
use std::path::PathBuf;

fn log(path: &PathBuf, line: &str) {
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = f.write_all(line.as_bytes());
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cwd = std::env::current_dir().expect("the folder");
    let calls = cwd.join("calls");
    log(&calls, &format!("ctx {}\n", args.join(" ")));
    match args.get(0).map(String::as_str) {
        Some("_owner") => {
            let answer = match args.get(1).map(String::as_str) {
                Some("has") => "has",
                Some("noget") => "noget",
                _ => "none",
            };
            println!("{}", answer);
        }
        Some("has") => {}
        Some("_hooks") => {
            let held = cwd.join(".contexture/tmp/locks/unit/u.lock").exists();
            log(&calls, if held { "lock present\n" } else { "lock gone\n" });
        }
        _ => std::process::exit(1),
    }
}
"##;

fn scratch(name: &str) -> Vec<u8> {
    let root = q(&[
        env!("CARGO_MANIFEST_DIR").as_bytes(),
        b"/../../../.contexture/tmp/trial-address-hooks/run-",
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
    common::place(&root, "resolver", RESOLVER);
    let bin = q(&[
        &root,
        b"/.contexture/ctx",
        std::env::consts::EXE_SUFFIX.as_bytes(),
    ]);
    common::place_at(&bin, "ctx", CTX);
    (root, bin)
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

fn calls(root: &[u8]) -> Vec<String> {
    std::fs::read_to_string(path_of(&q(&[root, b"/calls"])))
        .expect("the calls")
        .lines()
        .map(str::to_string)
        .collect()
}

#[test]
fn the_rounds_read_the_unit_then_one_address_each_in_value_order_deduplicated() {
    let (root, bin) = drawer("dedup");
    let run = Loop::new(
        Store::open(&root, b"unit"),
        4242,
        bin,
        ctx_storage::LOCK_WAIT,
    );
    let out = run.run(&add(&[b"has#x", b"has#x", b"missing#y"]));
    match out {
        Outcome::Refused(r) => {
            assert_eq!(r.code.as_bytes(), b"ERR_ENTITY_NOT_FOUND");
            assert_eq!(
                r.kind,
                RefusalKind::RefOwnerNotInstalled {
                    reference: b"missing#y".to_vec(),
                    owner: b"missing".to_vec(),
                }
            );
        }
        other => panic!("expected the address refusal, got {other:?}"),
    }
    // the turn is taken before the first read with the who handed in; the unit read comes first;
    // the duplicate has#x is asked once; missing#y follows; no write and no hook after the refusal
    assert_eq!(
        calls(&root),
        vec![
            "storage store.get",
            "holder=4242",
            "ctx _owner has",
            "ctx has get x",
            "ctx _owner missing",
        ]
    );
    remove_tree(&root);
}

#[test]
fn a_landed_plan_gives_the_turn_back_then_tells_the_hook() {
    let (root, bin) = drawer("landed");
    let run = Loop::new(
        Store::open(&root, b"unit"),
        4242,
        bin.clone(),
        ctx_storage::LOCK_WAIT,
    );
    let out = run.run(&add(&[b"has#x", b"has#y"]));
    match out {
        Outcome::Answered { landing, tells, .. } => {
            assert_eq!(landing.writes, Landed::All);
            assert_eq!(tells.len(), 1);
            assert_eq!(
                ctx_loop::hooks::tell(&bin, &root, &tells),
                vec![HookOutcome {
                    point: HookPoint::TaskLanding,
                    told: true,
                }]
            );
        }
        other => panic!("expected the answered run, got {other:?}"),
    }
    assert_eq!(
        calls(&root),
        vec![
            "storage store.get",
            "holder=4242",
            "ctx _owner has",
            "ctx has get x",
            "ctx _owner has",
            "ctx has get y",
            "storage store.batch",
            "ctx _hooks task-landing CTX_UNIT u CTX_ACT add CTX_SLUGS t1",
            "lock gone",
        ]
    );
    remove_tree(&root);
}

#[test]
fn a_refused_landing_tells_no_hook() {
    let (root, bin) = drawer("refused");
    // the marker is not a program: the resolver reads its presence, never runs it
    std::fs::write(path_of(&q(&[&root, b"/refuse-batch"])), b"").expect("the marker");
    let run = Loop::new(
        Store::open(&root, b"unit"),
        4242,
        bin,
        ctx_storage::LOCK_WAIT,
    );
    let out = run.run(&add(&[b"has#x"]));
    match out {
        Outcome::LandingRefused { refusal, landing } => {
            assert_eq!(refusal.code.as_bytes(), b"ERR_STORAGE_WRITE");
            assert_eq!(
                refusal.kind,
                RefusalKind::LandingFailed {
                    line: b"store.batch: error: the batch refused (ERR_STORAGE_WRITE)\n".to_vec(),
                }
            );
            assert_eq!(
                landing.writes,
                Landed::NotAtAll {
                    refusal: refusal.clone()
                }
            );
        }
        other => panic!("expected the refused landing, got {other:?}"),
    }
    let lines = calls(&root);
    assert!(lines.iter().any(|l| l == "storage store.batch"));
    assert!(!lines.iter().any(|l| l.starts_with("ctx _hooks")));
    remove_tree(&root);
}

#[test]
fn the_loop_hands_a_short_wait_to_a_write_jobs_turn() {
    let root = scratch("loop-short-wait");
    let dir = q(&[&root, b"/.contexture/tmp/locks/unit"]);
    mkdir_p(&dir);
    let at = q(&[&dir, b"/u.lock"]);
    std::fs::create_dir(path_of(&at)).expect("the holder lock folder");
    let holder = format!("{}\n", std::process::id()).into_bytes();
    std::fs::write(path_of(&q(&[&at, b"/pid"])), &holder).expect("the holder");
    let run = Loop::new(
        Store::open(&root, b"unit"),
        4242,
        Vec::new(),
        Duration::from_millis(150),
    );
    let started = Instant::now();
    let out = run.run(&add(&[]));
    let elapsed = started.elapsed();
    match out {
        Outcome::TurnFailed(f) => {
            assert_eq!(f.rc, 2);
            assert_eq!(
                f.stderr,
                b"unit: error: the unit lock of 'u' is held (60 s timeout) (ERR_STORAGE_LOCKED)\n"
            );
            assert!(
                elapsed >= Duration::from_millis(100),
                "the short wait was spent: {elapsed:?}"
            );
            assert!(
                elapsed < Duration::from_secs(5),
                "the short wait bounded the turn failure: {elapsed:?}"
            );
            assert!(is_dir(&at), "the live holder's lock folder is kept");
            assert_eq!(
                std::fs::read(path_of(&q(&[&at, b"/pid"]))).expect("the holder"),
                holder
            );
        }
        other => panic!("expected the turn failure, got {other:?}"),
    }
    remove_tree(&root);
}
