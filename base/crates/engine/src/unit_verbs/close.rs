//! ctx unit close: the unit marked CLOSED, its audit findings and open tasks warned on stderr,
//! then the close point's hooks. The app parses today's argument, the pure core decides and
//! answers, the shared loop fetches, takes the turn, lands, and gives it back; this file makes
//! today's bytes and order: the view's warnings and the CLOSED line, the point's hooks after the
//! view, and the storage's notice last.

use std::io::Write;

use ctx_core::job::{Caller, Close, Job};
use ctx_loop::hooks;
use ctx_loop::store::Store;
use ctx_loop::{Loop, Outcome};
use ctx_record::refusal::{self, Form};
use ctx_record::views::Inputs;

use super::wire::{self, line};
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
    let job = Job::Close(Close {
        caller: Caller::default(),
        unit: unit.clone(),
    });
    // the moved path owns the signal cleanup: the loop registers the turn it holds and this
    // handler removes it before the process ends by the signal, as the record engine's Work did
    crate::signals::arm();
    let store = Store::open(root, b"unit");
    let bin = ctx_storage::drawer::engine_bin(&inputs.drawer);
    match Loop::new(store, inputs.who, bin.clone()).run(&job) {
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
            ) {
                Ok(r) => {
                    wire::out(&r.out);
                    let _ = std::io::stderr().write_all(&r.err);
                    if r.rc != 0 {
                        return r.rc;
                    }
                }
                Err(rc) => return rc,
            }
            let told = hooks::tell(&bin, root, &tells);
            if told.iter().any(|h| !h.told) {
                line(b"ERROR: close point failed (block hook)");
                return 1;
            }
            if landing.notice.is_some() {
                let _ = std::io::stderr().write_all(wire::DEPRECATED_WARNING);
            }
            0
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
    wire::usage(&[b"Usage: ctx unit close <unit>", b"help: ctx unit help"])
}

/// Today's lock failure: the turn's line under the verb's function, its code kept.
fn turn_fail(job: &Job, f: ctx_loop::store::Fail) -> i32 {
    let msg = f.stderr.strip_prefix(b"unit: error: ").unwrap_or(&f.stderr);
    let _ = std::io::stderr().write_all(&wire::cat(&[job.function().name(), b": error: ", msg]));
    f.rc
}

/// A run that answers otherwise is a contract breach, not a user's refusal.
fn breach() -> i32 {
    line(b"session.close: error: the shared loop left no answer for this verb (ERR_CAPABILITY_UNSUPPORTED)");
    2
}
