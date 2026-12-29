//! ctx unit audit: the record's grammar, closure, and consistency findings, then the open thread
//! tail when the run is clean; its rc is the audit's, chosen from what the core's answer says it
//! found. The pure core decides the read over the unit's state, backlog, and journal; the view
//! makes today's words from its answer, and this file prints them.

use crate::stream::Output;
use crate::views::Inputs;
use ctx_core::contract::Answer;
use ctx_core::job::{Audit as AuditJob, Caller, Job};

use super::wire::{self, line};

/// The audit's stdout, its view warnings, the record's held warning, and its rc.
pub struct Audit {
    pub out: Vec<u8>,
    pub err: Vec<u8>,
    pub relay: Vec<u8>,
    pub rc: i32,
}

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    if super::records_wire::record_world(inputs) {
        let unit = args
            .iter()
            .find(|a| wire::slug_ok(a))
            .map(Vec::as_slice)
            .unwrap_or(b"<unit>");
        wire::out(
            &wire::cat(&[
                b"ctx unit audit is gone: checks live at the command that can put a thing right, and the unit audit is no more; carry on (ctx unit check ",
                unit,
                b")\n",
            ]),
            sink,
        );
        return 0;
    }
    let [unit] = args else { return usage(sink) };
    match body(inputs, unit, sink) {
        Ok(a) => {
            wire::out(&a.out, sink);
            sink.err(&a.err);
            if a.rc == 0 {
                sink.err(&a.relay);
            }
            a.rc
        }
        Err(rc) => rc,
    }
}

pub fn usage(sink: &mut Output) -> i32 {
    wire::usage(
        &[b"Usage: ctx unit audit <unit>", b"help: ctx unit help"],
        sink,
    )
}

/// The unit audit's answer, or its refusal.
///
/// # Errors
///
/// The refusal's exit code: a malformed unit slug, or the core's refusal, the unit's absence and
/// its absent journal printed as today's missing-journal line.
pub fn body(inputs: &crate::inputs::Inputs, unit: &[u8], sink: &mut Output) -> Result<Audit, i32> {
    if !wire::slug_ok(unit) {
        return Err(usage(sink));
    }
    let job = Job::Audit(AuditJob {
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
    let Answer::Audited {
        wire: bytes, clean, ..
    } = answer.as_ref()
    else {
        line(b"unit audit: error: the shared loop left no answer for this verb (ERR_CAPABILITY_UNSUPPORTED)", sink);
        return Err(2);
    };
    let inp = Inputs {
        view: b"audit".to_vec(),
        ..Inputs::default()
    };
    let r = wire::view(bytes, &inp, sink)?;
    // the app's exit code, from what the answer says was found
    let rc = i32::from(!*clean);
    Ok(Audit {
        out: r.out,
        err: r.err,
        relay: wire::warning(notice),
        rc,
    })
}
