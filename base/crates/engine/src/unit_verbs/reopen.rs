//! ctx unit reopen: a CLOSED unit marked ACTIVE again, the reverse of close.

use std::collections::HashMap;

use super::wire::{self, cat, out};
use super::write_wire;

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>]) -> i32 {
    let root = &inputs.root[..];
    let [unit] = args else { return usage() };
    if !wire::slug_ok(unit) {
        return usage();
    }
    if let Some(rc) = write_wire::scratch(root) {
        return rc;
    }
    let a = wire::call(root, b"session.reopen", unit, &[], HashMap::new());
    if a.rc != 0 {
        return wire::through(&a);
    }
    out(&cat(&[b"REOPENED: ", unit, b"\n"]));
    let _ = std::io::Write::write_all(&mut std::io::stderr(), &a.err);
    0
}

fn usage() -> i32 {
    wire::usage(&[b"Usage: ctx unit reopen <unit>", b"help: ctx unit help"])
}
