//! The run's rounds: the unit read first, one address per round in value order and deduplicated,
//! the turn's holder handed in and given back before the hooks, the landing, and the hook
//! telling, with no hook told on a landing the storage refused.

#![cfg(test)]

pub mod common;

use std::time::{Duration, Instant};

use ctx_core::contract::{Landed, RefusalKind};
use ctx_core::job::{Add, Caller, Job, Refs};
use ctx_loop::run::{Loop, Outcome};
use ctx_storage::sys::{is_dir, mkdir_p, path_of, q, remove_tree};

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
    common::init_workspace(&root);
    common::declare(
        &root,
        "unit",
        "root: .contexture/units\nsuffix: .md\nkey: <unit...>\n",
    );
    common::plant(&root, b".contexture/units/u/state.md", b"status: ACTIVE\n");
    root
}

fn drawer(name: &str) -> (Vec<u8>, Vec<u8>) {
    let root = scratch(name);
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
        .unwrap_or_default()
        .lines()
        .map(str::to_string)
        .collect()
}

#[test]
fn the_rounds_read_the_unit_then_one_address_each_in_value_order_deduplicated() {
    let (root, bin) = drawer("dedup");
    let run = Loop::new(
        common::store(&root, b"unit"),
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
    // the duplicate has#x is asked once; missing#y follows; no write lands
    assert_eq!(
        calls(&root),
        vec![
            "ctx _owner has".to_string(),
            "ctx has get x".to_string(),
            "ctx _owner missing".to_string(),
        ]
    );
    assert!(!path_of(&q(&[&root, b"/.contexture/units/u/backlog.md"])).exists());
    remove_tree(&root);
}

#[test]
fn a_landed_plan_gives_the_turn_back_and_tells_no_hook_it_does_not_name() {
    let (root, bin) = drawer("landed");
    let run = Loop::new(
        common::store(&root, b"unit"),
        4242,
        bin,
        ctx_storage::LOCK_WAIT,
    );
    let out = run.run(&add(&[b"has#x", b"has#y"]));
    match out {
        Outcome::Answered { landing, tells, .. } => {
            assert_eq!(landing.writes, Landed::All);
            assert!(tells.is_empty());
        }
        other => panic!("expected the answered run, got {other:?}"),
    }
    assert_eq!(
        calls(&root),
        vec![
            "ctx _owner has".to_string(),
            "ctx has get x".to_string(),
            "ctx _owner has".to_string(),
            "ctx has get y".to_string(),
        ]
    );
    let backlog =
        std::fs::read_to_string(path_of(&q(&[&root, b"/.contexture/units/u/backlog.md"])))
            .expect("the landed backlog");
    assert!(backlog.contains("@task t1"), "{backlog}");
    assert!(!path_of(&q(&[&root, b"/.contexture/tmp/locks/unit/u.lock"])).exists());
    remove_tree(&root);
}

#[cfg(unix)]
#[test]
fn a_refused_landing_tells_no_hook() {
    use std::os::unix::fs::PermissionsExt;
    let (root, bin) = drawer("refused");
    let units = q(&[&root, b"/.contexture/units/u"]);
    std::fs::set_permissions(path_of(&units), std::fs::Permissions::from_mode(0o555))
        .expect("the read-only folder");
    let run = Loop::new(
        common::store(&root, b"unit"),
        4242,
        bin,
        ctx_storage::LOCK_WAIT,
    );
    let out = run.run(&add(&[b"has#x"]));
    std::fs::set_permissions(path_of(&units), std::fs::Permissions::from_mode(0o755))
        .expect("restore the folder mode");
    match out {
        Outcome::LandingRefused { refusal, landing } => {
            assert_eq!(refusal.code.as_bytes(), b"ERR_STORAGE_WRITE");
            match &refusal.kind {
                RefusalKind::LandingFailed { line } => {
                    let text = String::from_utf8_lossy(line);
                    assert!(text.starts_with("store.batch: error: action "), "{text}");
                    assert!(text.contains("ERR_STORAGE_WRITE"), "{text}");
                }
                other => panic!("expected a landing failure, got {other:?}"),
            }
            assert!(matches!(landing.writes, Landed::NotAtAll { .. }));
        }
        other => panic!("expected the refused landing, got {other:?}"),
    }
    let lines = calls(&root);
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
        common::store(&root, b"unit"),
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
