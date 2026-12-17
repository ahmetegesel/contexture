//! ctx unit refs-to: the referrers of a unit or a full address, the ref_sessions that name a
//! unit and every REF and REFS value that names it. The app reads the target and walks a full
//! address through its owner, the core decides the reads, and this file makes today's bytes.

use std::io::Write;

use ctx_core::contract::Answer;
use ctx_core::job::{Caller, Job, RefsTo};

use crate::views::Inputs;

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
    let job = Job::RefsTo(RefsTo {
        caller: Caller::default(),
        target: target.clone(),
        args: if all {
            vec![b"all".to_vec()]
        } else {
            Vec::new()
        },
    });
    let (body, notice) = match wire::job(inputs, &job) {
        wire::Ran::Answered { answer, notice } => {
            let Answer::RefsTo { wire } = *answer else {
                return 2;
            };
            (wire, notice)
        }
        wire::Ran::Refused(r) => return wire::refused(&r),
        wire::Ran::Failed { rc, err } => {
            let _ = std::io::stderr().write_all(&err);
            return rc;
        }
    };
    if json {
        wire::out(&body);
        wire::out(b"\n");
        let _ = std::io::stderr().write_all(&wire::warning(notice));
        return 0;
    }
    let inp = Inputs {
        view: b"refs_to".to_vec(),
        ..Inputs::default()
    };
    match wire::view(&body, &inp) {
        Ok(r) => {
            if r.rc != 0 {
                let _ = std::io::stderr().write_all(&r.err);
                return r.rc;
            }
            wire::out(&r.out);
            let _ = std::io::stderr().write_all(&wire::warning(notice));
            0
        }
        Err(rc) => rc,
    }
}
