//! ctx unit objective: an ACTIVE unit's objective reworded, its receipt of the old and new
//! wording appended, and the new wording printed.

use super::wire::{self, cat, out};
use super::write_wire::{self, Payload};

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>]) -> i32 {
    let root = &inputs.root[..];
    let [unit, objective] = args else {
        return usage();
    };
    if !wire::slug_ok(unit) {
        return usage();
    }
    if let Some(rc) = write_wire::want_objective(objective) {
        return rc;
    }
    let mut p = Payload::new(b"objective");
    if let Err(rc) = p
        .kv(root, b"objective", objective)
        .and_then(|_| p.kv(root, b"date", &write_wire::today()))
    {
        return rc;
    }
    let a = wire::call(root, b"session.objective", unit, &[], p.into_map());
    if a.rc == 1 && wire::err_has(&a, &cat(&[b"unit '", unit, b"' not found"])) {
        wire::line(&cat(&[b"ERROR: missing state: unit ", unit]));
        return 1;
    }
    if a.rc != 0 {
        return wire::through(&a);
    }
    let asked = write_wire::field(&a.out, b"objective");
    out(&cat(&[b"objective: \"", &asked, b"\"\n"]));
    let _ = std::io::Write::write_all(&mut std::io::stderr(), &a.err);
    0
}

fn usage() -> i32 {
    wire::usage(&[
        b"Usage: ctx unit objective <unit> \"<objective>\"",
        b"help: ctx unit help",
    ])
}
