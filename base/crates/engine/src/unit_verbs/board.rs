//! ctx unit board: the live journal with complete bodies, the open tasks, the open threads, and
//! the rhythm in force line.

use std::collections::HashMap;
use std::io::Write;

use ctx_record::views::{Flat, Inputs};

use super::wire::{self, line};

/// The board's stdout, its view warnings, the record's held warning, and its rc.
pub struct Board {
    pub out: Vec<u8>,
    pub err: Vec<u8>,
    pub relay: Vec<u8>,
    pub rc: i32,
}

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>]) -> i32 {
    let root = &inputs.root[..];
    let [unit] = args else { return usage() };
    match body(root, unit) {
        Ok(b) => {
            wire::out(&b.out);
            let _ = std::io::stderr().write_all(&b.err);
            if b.rc == 0 {
                let _ = std::io::stderr().write_all(&b.relay);
            }
            b.rc
        }
        Err(rc) => rc,
    }
}

pub fn usage() -> i32 {
    wire::usage(&[b"Usage: ctx unit board <unit>", b"help: ctx unit help"])
}

/// The live board's answer, or its refusal.
///
/// # Errors
///
/// The refusal's exit code: a malformed unit slug, or the record layer's own board refusal.
pub fn body(root: &[u8], unit: &[u8]) -> Result<Board, i32> {
    if !wire::slug_ok(unit) {
        return Err(usage());
    }
    let a = wire::call(root, b"session.board", unit, &[], HashMap::new());
    if a.rc != 0 {
        if a.rc == 1
            && (wire::err_has(&a, b"artifact 'journal' not found")
                || wire::err_has(&a, b"unit '") && wire::err_has(&a, b"' not found"))
        {
            line(&wire::cat(&[b"ERROR: missing journal: unit ", unit]));
            return Err(1);
        }
        return Err(wire::through(&a));
    }
    let inp = Inputs {
        view: b"board".to_vec(),
        compress: true,
        ..Inputs::default()
    };
    let r = wire::view(&a.out, &inp)?;
    let mut out = r.out;
    if r.rc == 0 {
        let flat = ctx_storage::json::flatten(&a.out).unwrap_or_default();
        let f = Flat::new(&flat);
        let slug = f.field(b"rhythm.slug");
        let line = if slug.is_empty() {
            crate::rhythm::state(root, unit, None)
        } else {
            crate::rhythm::state(root, unit, Some((&slug, &f.field(b"rhythm.stamp"))))
        };
        out.extend_from_slice(&line);
    }
    Ok(Board {
        out,
        err: r.err,
        relay: a.err,
        rc: r.rc,
    })
}
