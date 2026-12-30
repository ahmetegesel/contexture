//! ctx unit board: the live journal with complete bodies, the open tasks, the open threads, and
//! the rhythm in force line. The pure core decides the read over the unit's state, backlog, and
//! journal; the views make today's words from its answer, and this file prints them.

use crate::stream::Output;
use crate::views::Inputs;
use ctx_core::contract::Answer;
use ctx_core::job::{Board as BoardJob, Caller, Job};

use super::wire::{self, line, unknown};

/// The board's stdout, its view warnings, the record's held warning, and its rc.
pub struct Board {
    pub out: Vec<u8>,
    pub err: Vec<u8>,
    pub relay: Vec<u8>,
    pub rc: i32,
}

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    let Some(unit) = args.first() else {
        return usage(sink);
    };
    if unit.first() == Some(&b'-') {
        return unknown(b"board", &super::alias::flag_name(unit), sink);
    }
    if let Some(extra) = args.get(1) {
        return unknown(b"board", extra, sink);
    }
    if let Ok(Some(bytes)) = super::records_wire::read_unit_record(inputs, unit) {
        return super::load::run_record(inputs, std::slice::from_ref(unit), sink, Some(bytes));
    }
    if super::records_wire::unit_takes_records(inputs, unit) {
        return super::load::run(inputs, std::slice::from_ref(unit), sink);
    }
    match body(inputs, unit, sink) {
        Ok(b) => {
            wire::out(&b.out, sink);
            sink.err(&b.err);
            if b.rc == 0 {
                sink.err(&b.relay);
            }
            b.rc
        }
        Err(rc) => rc,
    }
}

pub fn usage(sink: &mut Output) -> i32 {
    wire::usage(
        &[b"Usage: ctx unit board <unit>", b"help: ctx unit help"],
        sink,
    )
}

/// The live board's answer, or its refusal.
///
/// # Errors
///
/// The refusal's exit code: a malformed unit slug, or the core's refusal, the unit's absence and
/// its absent journal printed as today's missing-journal line.
pub fn body(inputs: &crate::inputs::Inputs, unit: &[u8], sink: &mut Output) -> Result<Board, i32> {
    if !wire::slug_ok(unit) {
        return Err(usage(sink));
    }
    let job = Job::Board(BoardJob {
        caller: Caller::default(),
        unit: unit.to_vec(),
    });
    let (answer, notice) = match wire::job(inputs, &job) {
        wire::Ran::Answered { answer, notice } => (answer, notice),
        wire::Ran::Refused(r) => {
            return Err(wire::missing_journal(&r, sink).unwrap_or_else(|| wire::refused(&r, sink)))
        }
        wire::Ran::Failed { rc, err } => {
            sink.err(&err);
            return Err(rc);
        }
    };
    let Answer::Boarded {
        wire: bytes,
        rhythm,
        ..
    } = answer.as_ref()
    else {
        line(b"unit board: error: the shared loop left no answer for this verb (ERR_CAPABILITY_UNSUPPORTED)", sink);
        return Err(2);
    };
    let inp = Inputs {
        view: b"board".to_vec(),
        compress: true,
        ..Inputs::default()
    };
    let r = wire::view(bytes, &inp, sink)?;
    let mut out = r.out;
    if r.rc == 0 {
        out.extend_from_slice(&crate::rhythm::current_line(unit, rhythm));
    }
    Ok(Board {
        out,
        err: r.err,
        relay: wire::warning(notice),
        rc: r.rc,
    })
}
