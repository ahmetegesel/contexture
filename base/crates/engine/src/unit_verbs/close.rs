//! ctx unit close: the unit marked CLOSED, its audit findings and open tasks warned on stderr,
//! then the close point's hooks.

use std::collections::HashMap;
use std::io::Write;

use ctx_record::views::Inputs;

use super::wire::{self, line};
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
    let a = wire::call(root, b"session.close", unit, &[], HashMap::new());
    if a.rc != 0 {
        return wire::through(&a);
    }
    match wire::view(
        &a.out,
        &Inputs {
            view: b"close".to_vec(),
            ..Inputs::default()
        },
    ) {
        Ok(r) => {
            wire::out(&r.out);
            let _ = std::io::stderr().write_all(&r.err);
            if r.rc != 0 {
                return r.rc;
            }
        }
        Err(rc) => return rc,
    }
    if !write_wire::point(root, b"close", &[(b"CTX_UNIT", unit)]) {
        line(b"ERROR: close point failed (block hook)");
        return 1;
    }
    let _ = std::io::stderr().write_all(&a.err);
    0
}

fn usage() -> i32 {
    wire::usage(&[b"Usage: ctx unit close <unit>", b"help: ctx unit help"])
}
