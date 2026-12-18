//! ctx lane report: the subagent lane's report written whole from `--body` or stdin, or read
//! back when neither names a body. A body that normalizes to nothing is refused, never written
//! and never read in its place, and a body must hold the sections its lane's recipe names; only
//! a stdin that yields no bytes at all keeps the read.

use std::io::{IsTerminal, Read};

use ctx_core::contract::Answer;
use ctx_core::job::{Caller, Job, LaneGet, LaneWriteReport};
use ctx_storage::{flags, records};

use crate::stream::Output;
use crate::unit_verbs::wire::{self, cat, line};
use crate::views::Inputs;

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    let lbl = b"lane report".to_vec();
    if args.len() < 2 {
        line(
            b"usage: ctx lane report <unit> <lane-slug> [--body=\"...\" | stdin] [--json]",
            sink,
        );
        return 1;
    }
    let unit = args[0].clone();
    if !wire::slug_ok(&unit) {
        line(
            &cat(&[
                b"lane report: error: malformed unit '",
                &unit,
                b"' (ERR_INVALID_ARGUMENT)",
            ]),
            sink,
        );
        return 1;
    }
    let lane = args[1].clone();
    if !wire::slug_ok(&lane) {
        line(
            &cat(&[
                b"lane report: error: malformed lane '",
                &lane,
                b"' (ERR_INVALID_ARGUMENT)",
            ]),
            sink,
        );
        return 1;
    }
    let mut body: Vec<u8> = Vec::new();
    // whether a body source named the report: a given --body (even empty) hands the body in to
    // the core's rule, and so does a stdin that yields at least one byte; only a stdin of no
    // bytes at all leaves the read
    let mut given = false;
    let mut json = false;
    const FLAGS: &[flags::Flag] = &[flags::word(b"json"), flags::value(b"body")];
    let mut rd = flags::Reader::new(FLAGS, &args[2..]);
    while let Some(item) = rd.next_item() {
        match item {
            Ok(flags::Item::Flag {
                name: b"json",
                value: None,
                ..
            }) => json = true,
            Ok(flags::Item::Short(b"-b")) => {
                if let Some(v) = rd.raw() {
                    body = v.to_vec();
                    given = true;
                }
            }
            Ok(flags::Item::Flag {
                name: b"body",
                value: Some(v),
                ..
            }) => {
                body = v.to_vec();
                given = true;
            }
            Ok(flags::Item::Short(s)) => return wire::unknown(&lbl, s, sink),
            Ok(flags::Item::Word(w)) => return wire::unknown(&lbl, w, sink),
            Ok(flags::Item::Flag { raw, .. }) => return wire::unknown(&lbl, raw, sink),
            Err(raw) => return wire::unknown(&lbl, raw, sink),
        }
    }
    if !given && !std::io::stdin().is_terminal() {
        let mut raw = Vec::new();
        if std::io::stdin().read_to_end(&mut raw).is_err() {
            line(b"lane report: error: cannot read the report on stdin", sink);
            return 2;
        }
        given = !raw.is_empty();
        body = raw;
    }
    if given {
        if body.contains(&0) {
            line(
                b"lane report: error: the report holds a NUL byte (ERR_INVALID_ARGUMENT)",
                sink,
            );
            return 1;
        }
        if !records::utf8_ok(&body) {
            line(
                b"lane report: error: the report is not valid UTF-8 (ERR_INVALID_ARGUMENT)",
                sink,
            );
            return 1;
        }
        while body.last() == Some(&b'\n') {
            body.pop();
        }
    }
    if given {
        if !body.is_empty() {
            body.push(b'\n');
        }
        let job = Job::LaneWriteReport(LaneWriteReport {
            caller: Caller::default(),
            unit: unit.clone(),
            lane: lane.clone(),
            body,
        });
        match wire::job(inputs, &job) {
            wire::Ran::Answered { answer, notice } => {
                if json {
                    let wire = answer.wire();
                    wire::out(&wire, sink);
                    if !wire.ends_with(b"\n") {
                        wire::out(b"\n", sink);
                    }
                } else {
                    let bytes = match &*answer {
                        Answer::LaneReported { bytes, .. } => bytes.clone(),
                        _ => return breach(sink),
                    };
                    wire::out(
                        &cat(&[
                            b"lane report written: ",
                            &lane,
                            b" in ",
                            &unit,
                            b" (",
                            &bytes,
                            b" bytes)\n",
                        ]),
                        sink,
                    );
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
    } else {
        let job = Job::LaneGet(LaneGet {
            caller: Caller::default(),
            unit: unit.clone(),
            lane: lane.clone(),
            art: b"report".to_vec(),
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
                    let inp = Inputs {
                        view: b"lane_doc".to_vec(),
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
}

fn breach(sink: &mut Output) -> i32 {
    line(b"lane.write_report: error: the shared loop left no answer for this verb (ERR_CAPABILITY_UNSUPPORTED)", sink);
    2
}
