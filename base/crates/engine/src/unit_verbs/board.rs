//! ctx unit board: the live journal with complete bodies, the open tasks, the open threads, and
//! the rhythm in force line. The pure core decides the read over the unit's state, backlog, and
//! journal; the views make today's words from its answer, and this file prints them.

use std::io::Write;

use crate::views::{Flat, Inputs};
use ctx_core::contract::Answer;
use ctx_core::job::{Board as BoardJob, Caller, Job};

use super::wire::{self, line};

/// The board's stdout, its view warnings, the record's held warning, and its rc.
pub struct Board {
    pub out: Vec<u8>,
    pub err: Vec<u8>,
    pub relay: Vec<u8>,
    pub rc: i32,
}

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>]) -> i32 {
    let [unit] = args else { return usage() };
    match body(inputs, unit) {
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
/// The refusal's exit code: a malformed unit slug, or the core's refusal, the unit's absence and
/// its absent journal printed as today's missing-journal line.
pub fn body(inputs: &crate::inputs::Inputs, unit: &[u8]) -> Result<Board, i32> {
    if !wire::slug_ok(unit) {
        return Err(usage());
    }
    let job = Job::Board(BoardJob {
        caller: Caller::default(),
        unit: unit.to_vec(),
    });
    let (answer, notice) = match wire::job(inputs, &job) {
        wire::Ran::Answered { answer, notice } => (answer, notice),
        wire::Ran::Refused(r) => {
            return Err(wire::missing_journal(&r).unwrap_or_else(|| wire::refused(&r)))
        }
        wire::Ran::Failed { rc, err } => {
            let _ = std::io::stderr().write_all(&err);
            return Err(rc);
        }
    };
    let Answer::Boarded { wire: bytes, .. } = answer.as_ref() else {
        line(b"unit board: error: the shared loop left no answer for this verb (ERR_CAPABILITY_UNSUPPORTED)");
        return Err(2);
    };
    let inp = Inputs {
        view: b"board".to_vec(),
        compress: true,
        ..Inputs::default()
    };
    let r = wire::view(bytes, &inp)?;
    let mut out = r.out;
    if r.rc == 0 {
        let flat = ctx_storage::json::flatten(bytes).unwrap_or_default();
        let f = Flat::new(&flat);
        let slug = f.field(b"rhythm.slug");
        let line = if slug.is_empty() {
            crate::rhythm::state(&inputs.root, unit, None)
        } else {
            crate::rhythm::state(&inputs.root, unit, Some((&slug, &f.field(b"rhythm.stamp"))))
        };
        out.extend_from_slice(&line);
    }
    Ok(Board {
        out,
        err: r.err,
        relay: wire::warning(notice),
        rc: r.rc,
    })
}
