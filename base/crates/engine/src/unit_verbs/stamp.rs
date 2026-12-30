//! ctx unit stamp: the unit's anchor bumped and its anchor line appended, then the stamp point's
//! hooks and the transition printed. The app parses today's arguments, the pure core decides and
//! answers, the shared loop fetches, takes the turn, lands, and gives it back; this file makes
//! today's bytes and order: the hook fires between the landing and both lines, the warning comes
//! before the transition, and a block hook keeps the answer's absence as today.

use ctx_core::contract::{Answer, RefusalKind, ERR_ENTITY_NOT_FOUND};
use ctx_core::job::{Caller, Job, Stamp};
use ctx_loop::store::Store;
use ctx_loop::{Loop, Outcome};
use ctx_record::refusal::{self, Form};

use crate::stream::Output;

use super::wire::{self, cat, line, out};
use super::write_wire;

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    if super::records_wire::record_world(inputs) {
        let unit = args
            .iter()
            .find(|a| wire::slug_ok(a))
            .map(Vec::as_slice)
            .unwrap_or(b"<unit>");
        out(
            &cat(&[
                b"ctx unit stamp is gone: the stamp is the --rhythm flag on an act that writes into the unit, and ctx rhythm current ",
                unit,
                b" names where it stands; carry on (ctx rhythm current ",
                unit,
                b")\n",
            ]),
            sink,
        );
        return 0;
    }
    let root = &inputs.root[..];
    let Some(unit) = args.first() else {
        return usage(sink);
    };
    if !wire::slug_ok(unit) {
        return usage(sink);
    }
    if let Some(extra) = args.get(1) {
        line(
            &cat(&[
                b"stamp: error: stamp takes the unit alone (ctx unit stamp <unit>): the anchor carries its number and date, no receipt text; unexpected argument '",
                extra,
                b"' (ERR_INVALID_ARGUMENT)",
            ]),
            sink,
        );
        return 1;
    }
    // today's payload made the verb's scratch on its first key and held the date's UTF-8 check
    let mut p = write_wire::Payload::new(b"stamp");
    if let Err(rc) = p.kv(root, b"date", &inputs.date, sink) {
        return rc;
    }
    let job = Job::Stamp(Stamp {
        caller: Caller::default(),
        unit: unit.clone(),
        date: p.into_map().get(b"date".as_slice()).cloned(),
    });
    // the moved path owns the signal cleanup: the loop registers the turn it holds and this
    // handler removes it before the process ends by the signal, as the record engine's Work did
    crate::signals::arm();
    let store = Store::open(&inputs.opened, &inputs.edge, b"unit");
    let bin = inputs.ctx_bin.clone();
    match Loop::new(store, inputs.who, bin.clone(), ctx_storage::LOCK_WAIT).run(&job) {
        Outcome::Answered {
            answer,
            landing,
            tells,
        } => {
            // today's order: the landing, then the point's hooks, then the warning, then the line
            let d = crate::listing::Drawer {
                dir: inputs.drawer.clone(),
                root: inputs.root.clone(),
            };
            let told = crate::hooks::tell_in_process(&d, &tells, sink);
            if told.iter().any(|h| !h.told) {
                line(b"ERROR: stamp point failed (block hook)", sink);
                return 1;
            }
            if landing.notice.is_some() {
                sink.err(wire::DEPRECATED_WARNING);
            }
            match answer {
                Answer::Stamped {
                    previous_anchor,
                    current_anchor,
                    ..
                } => {
                    out(
                        &cat(&[
                            b"transition: ",
                            &previous_anchor,
                            b" -> ",
                            &current_anchor,
                            b"\n",
                        ]),
                        sink,
                    );
                    0
                }
                _ => breach(sink),
            }
        }
        Outcome::Refused(r) => {
            // today's rewrite of the record's miss, the one refusal the verb words
            if let RefusalKind::UnitNotFound { .. } = &r.kind {
                if r.code == ERR_ENTITY_NOT_FOUND {
                    line(&cat(&[b"ERROR: missing state: unit ", unit]), sink);
                    return 1;
                }
            }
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
        &[b"Usage: ctx unit stamp <unit>", b"help: ctx unit help"],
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
    line(b"session.stamp: error: the shared loop left no answer for this verb (ERR_CAPABILITY_UNSUPPORTED)", sink);
    2
}
