//! ctx unit reopen: a CLOSED unit marked ACTIVE again, the reverse of close. The app parses
//! today's argument, the pure core decides and answers, the shared loop fetches, takes the turn,
//! lands, and gives it back; this file makes today's bytes and order: the REOPENED line, then the
//! storage's notice. Reopen tells no hook, as today.

use std::io::Write;

use ctx_core::contract::Answer;
use ctx_core::job::{Caller, Job, UnitReopen};
use ctx_loop::store::Store;
use ctx_loop::{Loop, Outcome};
use ctx_record::refusal::{self, Form};

use super::wire::{self, cat, line, out};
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
    let job = Job::UnitReopen(UnitReopen {
        caller: Caller::default(),
        unit: unit.clone(),
    });
    // the moved path owns the signal cleanup: the loop registers the turn it holds and this
    // handler removes it before the process ends by the signal, as the record engine's Work did
    crate::signals::arm();
    let store = Store::open(root, b"unit");
    let bin = ctx_storage::drawer::engine_bin(&inputs.drawer);
    match Loop::new(store, inputs.who, bin).run(&job) {
        Outcome::Answered {
            answer,
            landing,
            tells,
        } => {
            debug_assert!(tells.is_empty());
            match answer {
                Answer::Reopened { .. } => {
                    out(&cat(&[b"REOPENED: ", unit, b"\n"]));
                    if landing.notice.is_some() {
                        let _ = std::io::stderr().write_all(wire::DEPRECATED_WARNING);
                    }
                    0
                }
                _ => breach(),
            }
        }
        Outcome::Refused(r) => {
            let _ = std::io::stderr().write_all(&refusal::line(&r, Form::Line));
            refusal::exit_class(&r)
        }
        Outcome::LandingRefused { refusal, .. } => {
            let _ = std::io::stderr().write_all(&refusal::line(&refusal, Form::Line));
            refusal::exit_class(&refusal)
        }
        Outcome::TurnFailed(f) => turn_fail(&job, f),
        Outcome::Unsupported(_) | Outcome::Unanswered(_) => breach(),
    }
}

fn usage() -> i32 {
    wire::usage(&[b"Usage: ctx unit reopen <unit>", b"help: ctx unit help"])
}

/// Today's lock failure: the turn's line under the verb's function, its code kept.
fn turn_fail(job: &Job, f: ctx_loop::store::Fail) -> i32 {
    let msg = f.stderr.strip_prefix(b"unit: error: ").unwrap_or(&f.stderr);
    let _ = std::io::stderr().write_all(&cat(&[job.function().name(), b": error: ", msg]));
    f.rc
}

/// A run that answers otherwise is a contract breach, not a user's refusal.
fn breach() -> i32 {
    line(b"session.reopen: error: the shared loop left no answer for this verb (ERR_CAPABILITY_UNSUPPORTED)");
    2
}
