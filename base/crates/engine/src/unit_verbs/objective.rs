//! ctx unit objective: an ACTIVE unit's objective reworded, its receipt of the old and new
//! wording appended, and the new wording printed. The app parses today's arguments and its four
//! own pre-call refusals, the core decides and answers, the shared loop fetches, takes the turn,
//! lands, and gives it back; this file makes today's bytes and exit codes.

use ctx_core::contract::{Answer, RefusalKind, ERR_ENTITY_NOT_FOUND};
use ctx_core::job::{Caller, Job, Objective};
use ctx_loop::store::Store;
use ctx_loop::{Loop, Outcome};
use ctx_record::refusal::{self, Form};

use crate::stream::Output;

use super::records_wire;
use super::wire::{self, cat, out};
use super::write_wire;

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    if let Some(flag) = super::alias::positional_flag(args) {
        return super::alias::refuse_positional_flag(
            b"objective",
            &flag,
            b"write the objective by place: ctx unit objective <unit> \"<objective>\"",
            sink,
        );
    }
    let word = args.first().map(Vec::as_slice).unwrap_or(b"");
    if records_wire::unit_takes_records(inputs, word) {
        return record_run(inputs, args, sink);
    }
    let root = &inputs.root[..];
    let [unit, objective] = args else {
        return usage(sink);
    };
    if !wire::slug_ok(unit) {
        return usage(sink);
    }
    if let Some(rc) = write_wire::want_objective(objective, sink) {
        return rc;
    }
    // today's payload made the verb's scratch on its first key and held both UTF-8 checks
    let mut p = write_wire::Payload::new(b"objective");
    if let Err(rc) = p
        .kv(root, b"objective", objective, sink)
        .and_then(|_| p.kv(root, b"date", &inputs.date, sink))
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
    match Loop::new(store, inputs.who, bin, ctx_storage::LOCK_WAIT).run(&job) {
        Outcome::Answered {
            answer, landing, ..
        } => {
            match answer {
                Answer::Objective { objective, .. } => {
                    out(&cat(&[b"objective: \"", &objective, b"\"\n"]), sink);
                }
                _ => return breach(sink),
            }
            if landing.notice.is_some() {
                sink.err(wire::DEPRECATED_WARNING);
            }
            0
        }
        Outcome::Refused(r) => {
            // today's rewrite of the record's miss, the one refusal the verb words
            if let RefusalKind::UnitNotFound { .. } = &r.kind {
                if r.code == ERR_ENTITY_NOT_FOUND {
                    sink.err(&cat(&[b"ERROR: missing state: unit ", unit, b"\n"]));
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
        Outcome::TurnFailed(f) => {
            let msg = f.stderr.strip_prefix(b"unit: error: ").unwrap_or(&f.stderr);
            sink.err(&cat(&[job.function().name(), b": error: ", msg]));
            f.rc
        }
        Outcome::Unsupported(_) | Outcome::Unanswered(_) => breach(sink),
    }
}

/// The quiet alias on a record-shaped drawer: `ctx unit update <unit> --part=objective
/// --set="<objective>"` with changed or wrong recorded as not_said.
fn record_run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    let [unit, objective] = args else {
        return usage(sink);
    };
    if !wire::slug_ok(unit) {
        return usage(sink);
    }
    if let Some(rc) = write_wire::want_objective(objective, sink) {
        return rc;
    }
    let flags = vec![
        super::alias::value_flag(b"part", b"objective"),
        super::alias::value_flag(b"set", objective),
        super::alias::not_said_flag(),
    ];
    let job = Job::RecordUnitUpdate(super::alias::job(inputs, vec![unit.clone()], flags, false));
    super::alias::run(inputs, &job, sink)
}

fn usage(sink: &mut Output) -> i32 {
    wire::usage(
        &[
            b"Usage: ctx unit objective <unit> \"<objective>\"",
            b"help: ctx unit help",
        ],
        sink,
    )
}

fn breach(sink: &mut Output) -> i32 {
    wire::line(b"session.objective: error: the shared loop left no answer for this verb (ERR_CAPABILITY_UNSUPPORTED)", sink);
    2
}
