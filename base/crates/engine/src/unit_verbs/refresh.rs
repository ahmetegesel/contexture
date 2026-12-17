//! ctx unit refresh: the live board, then the audit (its rc is the verb's rc), then the refresh
//! hooks; a failing block hook fails the verb when the audit was clean. Each read runs the same
//! core and shared loop as its own verb, and this file composes their two answers as today.

use std::io::Write;
use std::process::{Command, Stdio};

use ctx_storage::sys::path_of;

use super::audit;
use super::board;
use super::wire;

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>]) -> i32 {
    let root = &inputs.root[..];
    let [slug] = args else {
        wire::line(b"usage: ctx unit refresh <slug>");
        return 1;
    };
    if !wire::slug_ok(slug) {
        wire::line(b"usage: ctx unit refresh <slug>");
        return 1;
    }
    let mut relay: Vec<u8> = Vec::new();
    if let Ok(b) = board::body(inputs, slug) {
        wire::out(&b.out);
        let _ = std::io::stderr().write_all(&b.err);
        relay.extend_from_slice(&b.relay);
    }
    let mut rrc;
    match audit::body(inputs, slug) {
        Ok(a) => {
            wire::out(&a.out);
            let _ = std::io::stderr().write_all(&a.err);
            relay.extend_from_slice(&a.relay);
            rrc = a.rc;
        }
        Err(rc) => rrc = rc,
    }
    let bin = ctx_storage::drawer::engine_bin(&[root, b"/.contexture"].concat());
    let mut c = Command::new(path_of(&bin));
    ctx_storage::entry::child(&mut c);
    let ok = c
        .arg("_hooks")
        .arg("refresh")
        .arg("CTX_UNIT")
        .arg(String::from_utf8_lossy(slug).as_ref())
        .current_dir(path_of(root))
        .stdin(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if !ok && rrc == 0 {
        rrc = 1;
    }
    if rrc == 0 {
        let _ = std::io::stderr().write_all(&dedupe(&relay));
    }
    rrc
}

/// The relay printed once per line, the shell's `awk '!seen[$0]++'`.
fn dedupe(relay: &[u8]) -> Vec<u8> {
    let mut seen: Vec<&[u8]> = Vec::new();
    let mut o = Vec::new();
    for l in relay.split(|&c| c == b'\n').filter(|l| !l.is_empty()) {
        if seen.contains(&l) {
            continue;
        }
        seen.push(l);
        o.extend_from_slice(&wire::cat(&[l, b"\n"]));
    }
    o
}
