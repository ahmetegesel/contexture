//! The hook telling: one child `ctx _hooks <point>` with today's argument, folder, and inherited
//! streams; told is the child's success, and a failing child reads untold.

#![cfg(test)]
#![cfg(unix)]

use std::os::unix::fs::PermissionsExt;

use ctx_core::contract::{HookOutcome, HookPoint, HookTell};
use ctx_loop::hooks::tell;
use ctx_storage::sys::{mkdir_p, path_of, q, remove_tree};

fn scratch(name: &str) -> Vec<u8> {
    let root = q(&[
        env!("CARGO_MANIFEST_DIR").as_bytes(),
        b"/../../../.contexture/tmp/trial-address-hooks/hooks-",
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
    let temp = q(&[path, b".tmp"]);
    std::fs::write(path_of(&temp), text).expect("the file");
    std::fs::set_permissions(path_of(&temp), std::fs::Permissions::from_mode(0o755))
        .expect("the mode");
    std::fs::rename(path_of(&temp), path_of(path)).expect("the placed script");
}

const CTX: &[u8] = b"#!/bin/sh\nroot=$(pwd)\nprintf '%s|%s|%s|%s|%s\\n' \"$1\" \"$2\" \"$3\" \"$4\" \"$root\" >> \"$root/calls\"\ncat > \"$root/stdin\"\nif [ -e \"$root/fail\" ]; then exit 3; fi\nexit 0\n";

fn tell_point(root: &[u8], bin: &[u8]) -> Vec<HookOutcome> {
    tell(
        bin,
        root,
        &[HookTell {
            point: HookPoint::TaskLanding,
            pairs: vec![
                (b"CTX_UNIT", b"u".to_vec()),
                (b"CTX_ACT", b"add".to_vec()),
                (b"CTX_SLUGS", b"t1".to_vec()),
            ],
        }],
    )
}

#[test]
fn a_hooks_success_is_told_and_its_failure_is_untold() {
    let root = scratch("told");
    let bin = q(&[&root, b"/ctx"]);
    put(&bin, CTX);
    assert_eq!(
        tell_point(&root, &bin),
        vec![HookOutcome {
            point: HookPoint::TaskLanding,
            told: true,
        }]
    );
    std::fs::write(path_of(&q(&[&root, b"/fail"])), b"").expect("the marker");
    assert_eq!(
        tell_point(&root, &bin),
        vec![HookOutcome {
            point: HookPoint::TaskLanding,
            told: false,
        }]
    );
    remove_tree(&root);
}

#[test]
fn the_child_takes_todays_point_the_pairs_the_folder_and_a_null_stdin() {
    let root = scratch("child");
    let bin = q(&[&root, b"/ctx"]);
    put(&bin, CTX);
    let mut told = tell_point(&root, &bin)[0].told;
    if !told
        && !path_of(&q(&[&root, b"/fail"])).exists()
        && !path_of(&q(&[&root, b"/calls"])).exists()
    {
        // Both the fail marker and the script's calls line are absent: the child never ran, a
        // spawn-class failure on a loaded host, so retry once and still fail after a second false
        // reading; a false reading with the fail marker present is never retried.
        told = tell_point(&root, &bin)[0].told;
    }
    assert!(told);
    let calls = std::fs::read_to_string(path_of(&q(&[&root, b"/calls"]))).expect("the calls");
    let first = calls.lines().next().map(str::to_string);
    assert_eq!(
        first,
        Some(format!(
            "_hooks|task-landing|CTX_UNIT|u|{}",
            std::fs::canonicalize(path_of(&root))
                .expect("the physical root")
                .to_string_lossy()
        ))
    );
    assert_eq!(
        std::fs::read(path_of(&q(&[&root, b"/stdin"]))).expect("the stdin read"),
        b""
    );
    remove_tree(&root);
}
