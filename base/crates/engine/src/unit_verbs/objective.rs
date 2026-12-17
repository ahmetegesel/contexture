//! ctx unit objective: an ACTIVE unit's objective reworded, its receipt of the old and new
//! wording appended, and the new wording printed. The app parses today's arguments and its four
//! own pre-call refusals, the core decides and answers, the shared loop fetches, takes the turn,
//! lands, and gives it back; this file makes today's bytes and exit codes.

use std::io::Write;

use ctx_core::contract::{Answer, RefusalKind, ERR_ENTITY_NOT_FOUND};
use ctx_core::job::{Caller, Job, Objective};
use ctx_loop::store::Store;
use ctx_loop::{Loop, Outcome};
use ctx_record::refusal::{self, Form};

use super::wire::{self, cat, out};
use super::write_wire;

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>]) -> i32 {
    let root = &inputs.root[..];
    let [unit, objective] = args else {
        return usage();
    };
    if !wire::slug_ok(unit) {
        return usage();
    }
    if let Some(rc) = write_wire::want_objective(objective) {
        return rc;
    }
    // today's payload made the verb's scratch on its first key and held both UTF-8 checks
    let mut p = write_wire::Payload::new(b"objective");
    if let Err(rc) = p
        .kv(root, b"objective", objective)
        .and_then(|_| p.kv(root, b"date", &inputs.date))
    {
        return rc;
    }
    let mut payload = p.into_map();
    let job = Job::Objective(Objective {
        caller: Caller::default(),
        unit: unit.clone(),
        objective: payload.remove(b"objective".as_slice()),
        date: payload.remove(b"date".as_slice()),
    });
    crate::signals::arm();
    let store = Store::open(root, b"unit");
    let bin = ctx_storage::drawer::engine_bin(&inputs.drawer);
    match Loop::new(store, inputs.who, bin).run(&job) {
        Outcome::Answered {
            answer, landing, ..
        } => {
            match answer {
                Answer::Objective { objective, .. } => {
                    out(&cat(&[b"objective: \"", &objective, b"\"\n"]));
                }
                _ => return breach(),
            }
            if landing.notice.is_some() {
                let _ = std::io::stderr().write_all(wire::DEPRECATED_WARNING);
            }
            0
        }
        Outcome::Refused(r) => {
            // today's rewrite of the record's miss, the one refusal the verb words
            if let RefusalKind::UnitNotFound { .. } = &r.kind {
                if r.code == ERR_ENTITY_NOT_FOUND {
                    let _ = std::io::stderr().write_all(&cat(&[
                        b"ERROR: missing state: unit ",
                        unit,
                        b"\n",
                    ]));
                    return 1;
                }
            }
            let _ = std::io::stderr().write_all(&refusal::line(&r, Form::Line));
            refusal::exit_class(&r)
        }
        Outcome::LandingRefused { refusal, .. } => {
            let _ = std::io::stderr().write_all(&refusal::line(&refusal, Form::Line));
            refusal::exit_class(&refusal)
        }
        Outcome::TurnFailed(f) => {
            let msg = f.stderr.strip_prefix(b"unit: error: ").unwrap_or(&f.stderr);
            let _ = std::io::stderr().write_all(&cat(&[job.function().name(), b": error: ", msg]));
            f.rc
        }
        Outcome::Unsupported(_) | Outcome::Unanswered(_) => breach(),
    }
}

fn usage() -> i32 {
    wire::usage(&[
        b"Usage: ctx unit objective <unit> \"<objective>\"",
        b"help: ctx unit help",
    ])
}

fn breach() -> i32 {
    wire::line(b"session.objective: error: the shared loop left no answer for this verb (ERR_CAPABILITY_UNSUPPORTED)");
    2
}
