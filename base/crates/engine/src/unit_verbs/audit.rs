//! ctx unit audit: the record's grammar, closure, and consistency findings, then the open thread
//! tail when the run is clean; its rc is the audit's.

use std::collections::HashMap;
use std::io::Write;

use ctx_record::views::Inputs;

use super::wire::{self, line};

/// The audit's stdout, its view warnings, the record's held warning, and its rc.
pub struct Audit {
    pub out: Vec<u8>,
    pub err: Vec<u8>,
    pub relay: Vec<u8>,
    pub rc: i32,
}

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>]) -> i32 {
    let root = &inputs.root[..];
    let [unit] = args else { return usage() };
    match body(root, unit) {
        Ok(a) => {
            wire::out(&a.out);
            let _ = std::io::stderr().write_all(&a.err);
            if a.rc == 0 {
                let _ = std::io::stderr().write_all(&a.relay);
            }
            a.rc
        }
        Err(rc) => rc,
    }
}

pub fn usage() -> i32 {
    wire::usage(&[b"Usage: ctx unit audit <unit>", b"help: ctx unit help"])
}

/// The unit audit's answer, or its refusal.
///
/// # Errors
///
/// The refusal's exit code: a malformed unit slug, or the record layer's own audit refusal.
pub fn body(root: &[u8], unit: &[u8]) -> Result<Audit, i32> {
    if !wire::slug_ok(unit) {
        return Err(usage());
    }
    let a = wire::call(root, b"session.audit", unit, &[], HashMap::new());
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
        view: b"audit".to_vec(),
        ..Inputs::default()
    };
    let r = wire::view(&a.out, &inp)?;
    Ok(Audit {
        out: r.out,
        err: r.err,
        relay: a.err,
        rc: r.rc,
    })
}
