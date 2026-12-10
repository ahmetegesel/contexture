//! ctx unit refs-to: the referrers of a unit or a full address, the ref_sessions that name a
//! unit and every REF and REFS value that names it.

use std::collections::HashMap;
use std::io::Write;

use ctx_record::views::Inputs;

use super::wire::{self, unknown};

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>]) -> i32 {
    let root = &inputs.root[..];
    let Some(target) = args.first() else {
        return wire::usage(&[
            b"Usage: ctx unit refs-to <unit>|<full address> [--all] [--json]",
            b"help: ctx unit help refs-to",
        ]);
    };
    let mut json = false;
    let mut all = false;
    for a in &args[1..] {
        match a.as_slice() {
            b"--json" => json = true,
            b"--all" => all = true,
            _ => return unknown(b"refs-to", a),
        }
    }
    let target = target.clone();
    if target.first() == Some(&b'-') {
        return unknown(b"refs-to", &target);
    }
    let has_hash = target.contains(&b'#');
    let compressed = target.starts_with(b"~/") || target.starts_with(b"\"~/");
    if has_hash || compressed {
        if let Some(rc) = super::refs_wire::ok(root, b"refs-to", &target, b"<unit>") {
            return rc;
        }
    } else if !wire::slug_ok(&target) {
        return wire::usage(&[
            b"Usage: ctx unit refs-to <unit>|<full address> [--all] [--json]",
            b"help: ctx unit help refs-to",
        ]);
    }
    let scope: Vec<Vec<u8>> = if all {
        vec![b"all".to_vec()]
    } else {
        Vec::new()
    };
    let a = wire::call(root, b"session.refs_to", &target, &scope, HashMap::new());
    if a.rc != 0 {
        return wire::through(&a);
    }
    if json {
        return wire::ok(&a, &a.out);
    }
    let inp = Inputs {
        view: b"refs_to".to_vec(),
        ..Inputs::default()
    };
    match wire::view(&a.out, &inp) {
        Ok(r) => {
            if r.rc != 0 {
                let _ = std::io::stderr().write_all(&r.err);
                return r.rc;
            }
            wire::ok(&a, &r.out)
        }
        Err(rc) => rc,
    }
}
