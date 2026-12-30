//! ctx unit refresh: the live board, then the audit (its rc is the verb's rc), then the refresh
//! hooks; a failing block hook fails the verb when the audit was clean. Each read runs the same
//! core and shared loop as its own verb, and this file composes their two answers as today.

use crate::stream::Output;

use super::audit;
use super::board;
use super::wire;

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    if super::records_wire::record_world(inputs) {
        let unit = args
            .iter()
            .find(|a| wire::slug_ok(a))
            .map(Vec::as_slice)
            .unwrap_or(b"<unit>");
        wire::out(
            &wire::cat(&[
                b"ctx unit refresh is gone: no refresh sweep; a conclusion's answer is the last look and the plan is tidied before a context ends; carry on (ctx unit load ",
                unit,
                b")\n",
            ]),
            sink,
        );
        return 0;
    }
    let [slug] = args else {
        wire::line(b"usage: ctx unit refresh <slug>", sink);
        return 1;
    };
    if !wire::slug_ok(slug) {
        wire::line(b"usage: ctx unit refresh <slug>", sink);
        return 1;
    }
    let mut relay: Vec<u8> = Vec::new();
    if let Ok(b) = board::body(inputs, slug, sink) {
        wire::out(&b.out, sink);
        sink.err(&b.err);
        relay.extend_from_slice(&b.relay);
    }
    let mut rrc;
    match audit::body(inputs, slug, sink) {
        Ok(a) => {
            wire::out(&a.out, sink);
            sink.err(&a.err);
            relay.extend_from_slice(&a.relay);
            rrc = a.rc;
        }
        Err(rc) => rrc = rc,
    }
    let d = crate::listing::Drawer {
        dir: inputs.drawer.clone(),
        root: inputs.root.clone(),
    };
    let ok = crate::hooks::run_point(&d, b"refresh", &[(b"CTX_UNIT", slug)], sink) == 0;
    if !ok && rrc == 0 {
        rrc = 1;
    }
    if rrc == 0 {
        sink.err(&dedupe(&relay));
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
