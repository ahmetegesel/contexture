//! ctx unit close: the unit marked CLOSED, its audit findings and open tasks warned on stderr,
//! then the close point's hooks. The app parses today's argument, the pure core decides and
//! answers, the shared loop fetches, takes the turn, lands, and gives it back; this file makes
//! today's bytes and order: the view's warnings and the CLOSED line, the point's hooks after the
//! view, and the storage's notice last.

use crate::views::Inputs;
use ctx_core::job::{Caller, Close, Job};
use ctx_loop::hooks;
use ctx_loop::store::Store;
use ctx_loop::{Loop, Outcome};
use ctx_record::refusal::{self, Form};

use crate::stream::Output;

use super::records_wire;
use super::wire::{self, line};
use super::write_wire;

const RECORD_USAGE: &[u8] =
    b"Usage: ctx unit close <unit> --outcome=\"...\" [--rhythm=\"<name> <N> <GATE>\"]";

/// Close a unit: on a record-shaped drawer the step-five record job decides the closing move,
/// its open-scope and open-wait refusals, the handback wait in the master unit, and the unit's
/// rhythm stamp; the old document-shaped drawer keeps today's retired close.
pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    let word = records_wire::first_word(args).unwrap_or(b"");
    if records_wire::unit_takes_records(inputs, word) {
        return record_run(inputs, args, sink);
    }
    legacy_run(inputs, args, sink)
}

fn record_run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    const FLAGS: &[ctx_storage::flags::Flag] = &[
        records_wire::value(b"outcome"),
        records_wire::value(b"rhythm"),
    ];
    let parsed = match records_wire::parse(args, FLAGS, b"close", b"close", sink) {
        Ok(p) => p,
        Err(rc) => return rc,
    };
    if parsed.operands.len() != 1 {
        return wire::usage(&[RECORD_USAGE, b"help: ctx unit help"], sink);
    }
    let mut parsed = parsed;
    if !parsed.flags.iter().any(|f| f.name.as_slice() == b"outcome") {
        // The old call `ctx unit close <slug>` never took an outcome: recorded as not_said.
        parsed.flags.push(super::alias::not_said_flag());
    }
    let job = Job::RecordUnitClose(records_wire::job(inputs, parsed, None, false));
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
    let job = Job::Close(Close {
        caller: Caller::default(),
        unit: unit.clone(),
    });
    // the moved path owns the signal cleanup: the loop registers the turn it holds and this
    // handler removes it before the process ends by the signal, as the record engine's Work did
    crate::signals::arm();
    let store = Store::open(root, b"unit");
    let bin = ctx_storage::drawer::engine_bin(&inputs.drawer);
    match Loop::new(store, inputs.who, bin.clone(), ctx_storage::LOCK_WAIT).run(&job) {
        Outcome::Answered {
            answer,
            landing,
            tells,
        } => {
            // today's order: the view's warnings and the CLOSED line, then the point's hooks,
            // then the notice
            match wire::view(
                &answer.wire(),
                &Inputs {
                    view: b"close".to_vec(),
                    ..Inputs::default()
                },
                sink,
            ) {
                Ok(r) => {
                    wire::out(&r.out, sink);
                    sink.err(&r.err);
                    if r.rc != 0 {
                        return r.rc;
                    }
                }
                Err(rc) => return rc,
            }
            let told = hooks::tell(&bin, root, &tells);
            if told.iter().any(|h| !h.told) {
                line(b"ERROR: close point failed (block hook)", sink);
                return 1;
            }
            if landing.notice.is_some() {
                sink.err(wire::DEPRECATED_WARNING);
            }
            0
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
        &[b"Usage: ctx unit close <unit>", b"help: ctx unit help"],
        sink,
    )
}

/// Today's lock failure: the turn's line under the verb's function, its code kept.
fn turn_fail(job: &Job, f: ctx_loop::store::Fail, sink: &mut Output) -> i32 {
    let msg = f.stderr.strip_prefix(b"unit: error: ").unwrap_or(&f.stderr);
    sink.err(&wire::cat(&[job.function().name(), b": error: ", msg]));
    f.rc
}

/// A run that answers otherwise is a contract breach, not a user's refusal.
fn breach(sink: &mut Output) -> i32 {
    line(b"session.close: error: the shared loop left no answer for this verb (ERR_CAPABILITY_UNSUPPORTED)", sink);
    2
}
