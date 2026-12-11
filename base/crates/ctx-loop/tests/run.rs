//! The run's rounds: the unit read first, one address per round in value order and deduplicated,
//! the turn's holder handed in and given back before the hooks, the landing, and the hook
//! telling, with no hook told on a landing the storage refused.

#![cfg(test)]
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;

use ctx_core::contract::{HookOutcome, HookPoint, Landed, RefusalKind};
use ctx_core::job::{Add, Caller, Job, Refs};
use ctx_loop::run::{Loop, Outcome};
use ctx_loop::store::Store;
use ctx_storage::sys::{mkdir_p, path_of, q, remove_tree};

const RESOLVER: &[u8] = b"#!/bin/sh\nprintf 'storage %s\\n' \"$1\" >> \"$CTX_ROOT/calls\"\nif [ \"$1\" = store.get ]; then\n  if [ -f \"$CTX_ROOT/.contexture/tmp/locks/unit/u.lock/pid\" ]; then\n    printf 'holder=%s\\n' \"$(cat \"$CTX_ROOT/.contexture/tmp/locks/unit/u.lock/pid\")\" >> \"$CTX_ROOT/calls\"\n  else\n    printf 'holder=gone\\n' >> \"$CTX_ROOT/calls\"\n  fi\n  shift 2\n  printf '{\"namespace\":\"unit\",\"items\":['\n  first=1\n  for k in \"$@\"; do\n    if [ \"$first\" = 0 ]; then printf ','; fi\n    first=0\n    if [ \"$k\" = u/state ]; then\n      printf '{\"key\":\"%s\",\"value\":\"status: ACTIVE\\\\n\"}' \"$k\"\n    else\n      printf '{\"key\":\"%s\",\"missing\":true}' \"$k\"\n    fi\n  done\n  printf ']}\\n'\n  exit 0\nfi\nif [ \"$1\" = store.batch ]; then\n  cat >/dev/null\n  if [ -f \"$CTX_ROOT/refuse-batch\" ]; then\n    printf 'store.batch: error: the batch refused (ERR_STORAGE_WRITE)\\n' >&2\n    exit 2\n  fi\n  exit 0\nfi\nexit 1\n";

const CTX: &[u8] = b"#!/bin/sh\nroot=$(pwd)\nprintf 'ctx %s\\n' \"$*\" >> \"$root/calls\"\ncase \"$1\" in\n  _owner)\n    case \"$2\" in\n      has) echo has ;;\n      noget) echo noget ;;\n      *) echo none ;;\n    esac\n    exit 0 ;;\n  has) exit 0 ;;\n  _hooks)\n    if [ -e \"$root/.contexture/tmp/locks/unit/u.lock\" ]; then echo 'lock present' >> \"$root/calls\"; else echo 'lock gone' >> \"$root/calls\"; fi\n    exit 0 ;;\nesac\nexit 1\n";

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

fn put(path: &[u8], text: &[u8]) {
    if let Some(slash) = path.iter().rposition(|&c| c == b'/') {
        mkdir_p(&path[..slash]);
    }
    std::fs::write(path_of(path), text).expect("the file");
    std::fs::set_permissions(path_of(path), std::fs::Permissions::from_mode(0o755))
        .expect("the mode");
}

fn drawer(name: &str) -> (Vec<u8>, Vec<u8>) {
    let root = scratch(name);
    put(
        &q(&[&root, b"/.contexture/storage/scripts/driver-resolver"]),
        RESOLVER,
    );
    let bin = q(&[&root, b"/.contexture/ctx"]);
    put(&bin, CTX);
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
    let run = Loop::new(Store::open(&root, b"unit"), 4242, bin);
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
    let run = Loop::new(Store::open(&root, b"unit"), 4242, bin.clone());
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
    let run = Loop::new(Store::open(&root, b"unit"), 4242, bin);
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
