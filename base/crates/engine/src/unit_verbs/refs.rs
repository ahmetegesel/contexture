//! ctx unit refs: the read-only reference units, zero units clearing the list. The app checks
//! today's argument shapes and its three own refusals, the core decides and answers, the shared
//! loop lists the namespace and reads each unit's state in the store contract's words, takes the
//! turn, lands, and gives it back; this file makes today's bytes and exit code.

use ctx_core::contract::{Answer, RefusalKind, ERR_ENTITY_NOT_FOUND};
use ctx_core::job::{Caller, Job, SetRefs};
use ctx_loop::store::Store;
use ctx_loop::{Loop, Outcome};
use ctx_record::refusal::{self, Form};

use crate::stream::Output;

use super::records_wire;
use super::wire::{self, cat, line, out};
use super::write_wire;

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    if let Some(flag) = super::alias::positional_flag(args) {
        return super::alias::refuse_positional_flag(
            b"refs",
            &flag,
            b"name units by place: ctx unit refs <unit> [<unit> ...]",
            sink,
        );
    }
    let word = args.first().map(Vec::as_slice).unwrap_or(b"");
    if records_wire::unit_takes_records(inputs, word) {
        return record_run(inputs, args, sink);
    }
    let root = &inputs.root[..];
    let Some(unit) = args.first() else {
        return usage(sink);
    };
    if !wire::slug_ok(unit) {
        return usage(sink);
    }
    let refs = &args[1..];
    let mut seen: Vec<&[u8]> = Vec::new();
    for r in refs {
        if !wire::slug_ok(r) {
            line(&cat(&[b"ERROR: ref unit malformed: ", r]), sink);
            return 1;
        }
        if r == unit {
            line(
                &cat(&[b"ERROR: the unit cannot reference itself: ", unit]),
                sink,
            );
            return 1;
        }
        if seen.contains(&r.as_slice()) {
            line(&cat(&[b"ERROR: duplicate ref unit: ", r]), sink);
            return 1;
        }
        seen.push(r);
    }
    if let Some(rc) = write_wire::scratch(root, sink) {
        return rc;
    }
    let job = Job::Refs(SetRefs {
        caller: Caller::default(),
        unit: unit.clone(),
        units: refs.to_vec(),
    });
    crate::signals::arm();
    let store = Store::open(root, b"unit");
    let bin = ctx_storage::drawer::engine_bin(&inputs.drawer);
    match Loop::new(store, inputs.who, bin, ctx_storage::LOCK_WAIT).run(&job) {
        Outcome::Answered {
            answer, landing, ..
        } => {
            let mut list: Vec<u8> = Vec::new();
            match answer {
                Answer::Refs { ref_sessions, .. } => {
                    for (i, r) in ref_sessions.iter().enumerate() {
                        if i > 0 {
                            list.extend_from_slice(b", ");
                        }
                        list.extend_from_slice(r);
                    }
                }
                _ => return breach(sink),
            }
            out(&cat(&[b"ref_sessions: [", &list, b"]\n"]), sink);
            if landing.notice.is_some() {
                sink.err(wire::DEPRECATED_WARNING);
            }
            0
        }
        Outcome::Refused(r) => {
            // today's rewrite of the record's miss, the one refusal the verb words
            if let RefusalKind::UnitNotFound { unit: missing } = &r.kind {
                if r.code == ERR_ENTITY_NOT_FOUND {
                    line(&cat(&[b"ERROR: no such unit: ", missing]), sink);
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

/// The quiet alias on a record-shaped drawer: `ctx unit update <unit> --part=ref_units
/// --set="<units>"`, each name as its `unit#<name>` address, zero units clearing with `none`,
/// changed or wrong recorded as not_said.
fn record_run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    let Some(unit) = args.first() else {
        return usage(sink);
    };
    if !wire::slug_ok(unit) {
        return usage(sink);
    }
    let refs = &args[1..];
    let mut seen: Vec<&[u8]> = Vec::new();
    for r in refs {
        if !wire::slug_ok(r) {
            line(&cat(&[b"ERROR: ref unit malformed: ", r]), sink);
            return 1;
        }
        if r == unit {
            line(
                &cat(&[b"ERROR: the unit cannot reference itself: ", unit]),
                sink,
            );
            return 1;
        }
        if seen.contains(&r.as_slice()) {
            line(&cat(&[b"ERROR: duplicate ref unit: ", r]), sink);
            return 1;
        }
        seen.push(r);
    }
    let set: Vec<u8> = if refs.is_empty() {
        b"none".to_vec()
    } else {
        let mut v = Vec::new();
        for (i, r) in refs.iter().enumerate() {
            if i > 0 {
                v.push(b',');
            }
            v.extend_from_slice(b"unit#");
            v.extend_from_slice(r);
        }
        v
    };
    let flags = vec![
        super::alias::value_flag(b"part", b"ref_units"),
        super::alias::value_flag(b"set", &set),
        super::alias::not_said_flag(),
    ];
    let job = Job::RecordUnitUpdate(super::alias::job(inputs, vec![unit.clone()], flags, false));
    super::alias::run(inputs, &job, sink)
}

fn usage(sink: &mut Output) -> i32 {
    wire::usage(
        &[
            b"Usage: ctx unit refs <unit> [<unit> ...]",
            b"help: ctx unit help",
        ],
        sink,
    )
}

fn breach(sink: &mut Output) -> i32 {
    line(b"session.refs: error: the shared loop left no answer for this verb (ERR_CAPABILITY_UNSUPPORTED)", sink);
    2
}
