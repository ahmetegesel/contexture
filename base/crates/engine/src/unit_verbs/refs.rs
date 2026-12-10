//! ctx unit refs: the read-only reference units, zero units clearing the list.

use std::collections::HashMap;

use super::wire::{self, cat, line, out};
use super::write_wire;

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>]) -> i32 {
    let root = &inputs.root[..];
    let Some(unit) = args.first() else {
        return usage();
    };
    if !wire::slug_ok(unit) {
        return usage();
    }
    let refs = &args[1..];
    let mut seen: Vec<&[u8]> = Vec::new();
    for r in refs {
        if !wire::slug_ok(r) {
            line(&cat(&[b"ERROR: ref unit malformed: ", r]));
            return 1;
        }
        if r == unit {
            line(&cat(&[b"ERROR: the unit cannot reference itself: ", unit]));
            return 1;
        }
        if seen.contains(&r.as_slice()) {
            line(&cat(&[b"ERROR: duplicate ref unit: ", r]));
            return 1;
        }
        seen.push(r);
    }
    if let Some(rc) = write_wire::scratch(root) {
        return rc;
    }
    let a = wire::call(root, b"session.refs", unit, refs, HashMap::new());
    if a.rc == 1 {
        for r in refs {
            if wire::err_has(&a, &cat(&[b"unit '", r, b"' not found"])) {
                line(&cat(&[b"ERROR: no such unit: ", r]));
                return 1;
            }
        }
    }
    if a.rc != 0 {
        return wire::through(&a);
    }
    let mut list: Vec<u8> = Vec::new();
    for (i, r) in refs.iter().enumerate() {
        if i > 0 {
            list.extend_from_slice(b", ");
        }
        list.extend_from_slice(r);
    }
    out(&cat(&[b"ref_sessions: [", &list, b"]\n"]));
    let _ = std::io::Write::write_all(&mut std::io::stderr(), &a.err);
    0
}

fn usage() -> i32 {
    wire::usage(&[
        b"Usage: ctx unit refs <unit> [<unit> ...]",
        b"help: ctx unit help",
    ])
}
