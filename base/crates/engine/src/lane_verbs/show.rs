//! ctx lane show: a lane's recipe, journal, or report as stored, the journal as its preamble
//! and every item's span, answered by the pure core and the shared loop.

use ctx_core::job::{Caller, Job, LaneGet};
use ctx_storage::flags;

use crate::stream::Output;
use crate::unit_verbs::wire::{self, cat, line};
use crate::views::Inputs;

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    let lbl = b"lane show".to_vec();
    if args.len() < 2 {
        line(
            b"usage: ctx lane show <unit> <lane-slug> [recipe|journal|report] [--json]",
            sink,
        );
        return 1;
    }
    let unit = args[0].clone();
    if unit.first() == Some(&b'-') {
        return wire::unknown(&lbl, &crate::unit_verbs::alias::flag_name(&unit), sink);
    }
    if !wire::slug_ok(&unit) {
        line(
            &cat(&[
                b"lane show: error: malformed unit '",
                &unit,
                b"' (ERR_INVALID_ARGUMENT)",
            ]),
            sink,
        );
        return 1;
    }
    let lane = args[1].clone();
    if lane.first() == Some(&b'-') {
        return wire::unknown(&lbl, &crate::unit_verbs::alias::flag_name(&lane), sink);
    }
    if !wire::slug_ok(&lane) {
        line(
            &cat(&[
                b"lane show: error: malformed lane '",
                &lane,
                b"' (ERR_INVALID_ARGUMENT)",
            ]),
            sink,
        );
        return 1;
    }
    let mut artifact: &[u8] = b"report";
    let mut json = false;
    for a in &args[2..] {
        match flags::classify(a) {
            flags::Kind::Flag {
                name: b"json",
                value: None,
            } => json = true,
            flags::Kind::Word(w) if w.starts_with(b"recipe") => artifact = b"recipe",
            flags::Kind::Word(w) if w.starts_with(b"journal") => artifact = b"journal",
            flags::Kind::Word(w) if w.starts_with(b"report") => artifact = b"report",
            _ => return wire::unknown(&lbl, a, sink),
        }
    }
    if crate::unit_verbs::records_wire::unit_takes_records(inputs, &unit) {
        let mapped: &[u8] = if artifact == b"recipe" {
            b"brief"
        } else {
            artifact
        };
        let address = cat(&[b"unit#", &unit, b"/lane/", &lane, b"/", mapped]);
        let f = if json {
            vec![crate::unit_verbs::alias::word_flag(b"json")]
        } else {
            Vec::new()
        };
        let job = Job::RecordGet(crate::unit_verbs::alias::job(
            inputs,
            vec![address],
            f,
            json,
        ));
        return crate::unit_verbs::alias::run(inputs, &job, sink);
    }
    let job = Job::LaneGet(LaneGet {
        caller: Caller::default(),
        unit: unit.clone(),
        lane: lane.clone(),
        art: artifact.to_vec(),
    });
    match wire::job(inputs, &job) {
        wire::Ran::Answered { answer, notice } => {
            let wire = answer.wire();
            if json {
                wire::out(&wire, sink);
                if !wire.ends_with(b"\n") {
                    wire::out(b"\n", sink);
                }
            } else {
                let view: &[u8] = if artifact == b"journal" {
                    b"lane_journal"
                } else {
                    b"lane_doc"
                };
                let inp = Inputs {
                    view: view.to_vec(),
                    ..Inputs::default()
                };
                match wire::view(&wire, &inp, sink) {
                    Ok(r) => wire::out(&r.out, sink),
                    Err(rc) => return rc,
                }
            }
            sink.err(&wire::warning(notice));
            0
        }
        wire::Ran::Refused(r) => wire::refused(&r, sink),
        wire::Ran::Failed { rc, err } => {
            sink.err(&err);
            rc
        }
    }
}
