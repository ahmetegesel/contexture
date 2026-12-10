//! ctx unit stamp: the unit's anchor bumped and its anchor line appended, then the stamp point's
//! hooks and the transition printed.

use super::wire::{self, cat, line, out};
use super::write_wire::{self, Payload};

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>]) -> i32 {
    let root = &inputs.root[..];
    let Some(unit) = args.first() else {
        return usage();
    };
    if !wire::slug_ok(unit) {
        return usage();
    }
    if let Some(extra) = args.get(1) {
        line(&cat(&[
            b"stamp: error: stamp takes the unit alone (ctx unit stamp <unit>): the anchor carries its number and date, no receipt text; unexpected argument '",
            extra,
            b"' (ERR_INVALID_ARGUMENT)",
        ]));
        return 1;
    }
    let mut p = Payload::new(b"stamp");
    if let Err(rc) = p.kv(root, b"date", &write_wire::today()) {
        return rc;
    }
    let a = wire::call(root, b"session.stamp", unit, &[], p.into_map());
    if a.rc == 1 && wire::err_has(&a, &cat(&[b"unit '", unit, b"' not found"])) {
        line(&cat(&[b"ERROR: missing state: unit ", unit]));
        return 1;
    }
    if a.rc != 0 {
        return wire::through(&a);
    }
    let cur = write_wire::field(&a.out, b"current_anchor");
    let prev = write_wire::field(&a.out, b"previous_anchor");
    if !write_wire::point(
        root,
        b"stamp",
        &[(b"CTX_UNIT", unit), (b"CTX_ANCHOR", &cur)],
    ) {
        line(b"ERROR: stamp point failed (block hook)");
        return 1;
    }
    let _ = std::io::Write::write_all(&mut std::io::stderr(), &a.err);
    out(&cat(&[b"transition: ", &prev, b" -> ", &cur, b"\n"]));
    0
}

fn usage() -> i32 {
    wire::usage(&[b"Usage: ctx unit stamp <unit>", b"help: ctx unit help"])
}
