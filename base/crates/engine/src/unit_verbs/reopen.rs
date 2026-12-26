//! ctx unit reopen: a CLOSED unit marked ACTIVE again, the reverse of close. The app parses
//! today's argument, the pure core decides and answers, the shared loop fetches, takes the turn,
//! lands, and gives it back; this file makes today's bytes and order: the REOPENED line, then the
//! storage's notice. Reopen tells no hook, as today.

use ctx_core::contract::Answer;
use ctx_core::job::{Caller, Job, UnitReopen};
use ctx_loop::store::Store;
use ctx_loop::{Loop, Outcome};
use ctx_record::refusal::{self, Form};

use crate::stream::Output;

use super::records_wire;
use super::wire::{self, cat, line, out};
use super::write_wire;

const RECORD_USAGE: &[u8] = b"Usage: ctx unit reopen <unit> (--changed=\"<why>\" | --wrong=\"<why>\") [--rhythm=\"<name> <N> <GATE>\"]";

/// Reopen a closed unit: on a record-shaped drawer the step-five record job decides the reopening
/// move with its changed or wrong reason and the unit's rhythm stamp; the old document-shaped
/// drawer keeps today's retired reopen.
pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    let word = records_wire::first_word(args).unwrap_or(b"");
    if records_wire::unit_takes_records(inputs, word) {
        return record_run(inputs, args, sink);
    }
    legacy_run(inputs, args, sink)
}

fn record_run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    const FLAGS: &[ctx_storage::flags::Flag] = &[
        records_wire::value(b"changed"),
        records_wire::value(b"wrong"),
        records_wire::value(b"rhythm"),
    ];
    let parsed = match records_wire::parse(args, FLAGS, b"reopen", b"reopen", sink) {
        Ok(p) => p,
        Err(rc) => return rc,
    };
    if parsed.operands.len() != 1 {
        return wire::usage(&[RECORD_USAGE, b"help: ctx unit help"], sink);
    }
    let mut parsed = parsed;
    if !parsed
        .flags
        .iter()
        .any(|f| f.name.as_slice() == b"changed" || f.name.as_slice() == b"wrong")
    {
        // The old call `ctx unit reopen <slug>` never took a reason: recorded as not_said.
        parsed.flags.push(super::alias::not_said_flag());
    }
    let job = Job::RecordUnitReopen(records_wire::job(inputs, parsed, None, false));
    let run = records_wire::run(inputs, &job);
    records_wire::finish(run, inputs, sink)
}

fn legacy_run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    let root = &inputs.root[..];
    let [unit] = args else { return usage(sink) };
    if !wire::slug_ok(unit) {
        return usage(sink);
    }
    if let Some(rc) = write_wire::scratch(root, sink) {
        return rc;
    }
    let job = Job::UnitReopen(UnitReopen {
        caller: Caller::default(),
        unit: unit.clone(),
    });
    // the moved path owns the signal cleanup: the loop registers the turn it holds and this
    // handler removes it before the process ends by the signal, as the record engine's Work did
    crate::signals::arm();
    let store = Store::open(root, b"unit");
    let bin = ctx_storage::drawer::engine_bin(&inputs.drawer);
    match Loop::new(store, inputs.who, bin, ctx_storage::LOCK_WAIT).run(&job) {
        Outcome::Answered {
            answer,
            landing,
            tells,
        } => {
            debug_assert!(tells.is_empty());
            match answer {
                Answer::Reopened { .. } => {
                    out(&cat(&[b"REOPENED: ", unit, b"\n"]), sink);
                    if landing.notice.is_some() {
                        sink.err(wire::DEPRECATED_WARNING);
                    }
                    0
                }
                _ => breach(sink),
            }
        }
        Outcome::Refused(r) => {
            sink.err(&refusal::line(&r, Form::Line));
            refusal::exit_class(&r)
        }
        Outcome::LandingRefused { refusal, .. } => {
            sink.err(&refusal::line(&refusal, Form::Line));
            refusal::exit_class(&refusal)
        }
        Outcome::TurnFailed(f) => turn_fail(&job, f, sink),
        Outcome::Unsupported(_) | Outcome::Unanswered(_) => breach(sink),
    }
}

fn usage(sink: &mut Output) -> i32 {
    wire::usage(
        &[b"Usage: ctx unit reopen <unit>", b"help: ctx unit help"],
        sink,
    )
}

/// Today's lock failure: the turn's line under the verb's function, its code kept.
fn turn_fail(job: &Job, f: ctx_loop::store::Fail, sink: &mut Output) -> i32 {
    let msg = f.stderr.strip_prefix(b"unit: error: ").unwrap_or(&f.stderr);
    sink.err(&cat(&[job.function().name(), b": error: ", msg]));
    f.rc
}

/// A run that answers otherwise is a contract breach, not a user's refusal.
fn breach(sink: &mut Output) -> i32 {
    line(b"session.reopen: error: the shared loop left no answer for this verb (ERR_CAPABILITY_UNSUPPORTED)", sink);
    2
}
