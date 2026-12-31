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

#[derive(Clone, Copy)]
enum StdinSource<'a> {
    Process,
    Given(&'a [u8]),
}

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    run_with_source(inputs, args, sink, StdinSource::Process)
}

/// The same command with its standard input handed in directly rather than read from the process
/// standard input; the in-process tests call this so a lane report view never waits on a pipe.
pub fn run_with_stdin(
    inputs: &crate::inputs::Inputs,
    args: &[Vec<u8>],
    sink: &mut Output,
    stdin: &[u8],
) -> i32 {
    run_with_source(inputs, args, sink, StdinSource::Given(stdin))
}

fn run_with_source(
    inputs: &crate::inputs::Inputs,
    args: &[Vec<u8>],
    sink: &mut Output,
    source: StdinSource<'_>,
) -> i32 {
    let lbl = b"lane report".to_vec();
    if args.len() < 2 {
        line(
            b"usage: ctx lane report <unit> <lane-slug> [--body=\"...\" | stdin] [--json]",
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
                b"lane report: error: malformed unit '",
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
                b"lane report: error: malformed lane '",
                &lane,
                b"' (ERR_INVALID_ARGUMENT)",
            ]),
            sink,
        );
        return 1;
    }
    if crate::unit_verbs::records_wire::unit_takes_records(inputs, &unit) {
        return alias_report(inputs, &unit, &lane, &args[2..], sink, source);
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
    if let Err(rc) = take_stdin(source, &mut given, &mut body, sink) {
        return rc;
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

/// The quiet alias on a record-shaped drawer: a write (`--body` or stdin) is the whole report act
/// `ctx unit lane report`; a view (no body or terminal stdin) is `ctx unit get` of the lane's
/// report, its `--json` passed through.
fn alias_report(
    inputs: &crate::inputs::Inputs,
    unit: &[u8],
    lane: &[u8],
    rest: &[Vec<u8>],
    sink: &mut Output,
    source: StdinSource<'_>,
) -> i32 {
    let lbl = b"lane report".to_vec();
    let mut body: Vec<u8> = Vec::new();
    let mut given = false;
    let mut json = false;
    const FLAGS: &[flags::Flag] = &[flags::word(b"json"), flags::value(b"body")];
    let mut rd = flags::Reader::new(FLAGS, rest);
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
    if let Err(rc) = take_stdin(source, &mut given, &mut body, sink) {
        return rc;
    }
    if given {
        if json {
            let mut job = crate::unit_verbs::alias::job(
                inputs,
                vec![unit.to_vec(), lane.to_vec()],
                Vec::new(),
                false,
            );
            job.stdin = body.clone();
            let hit = crate::unit_verbs::records_wire::run(inputs, &Job::RecordLaneReport(job));
            let body_json = match &hit {
                crate::unit_verbs::records_wire::Run::Answered { .. } => Some(
                    crate::unit_verbs::alias::lane_report_json(unit, lane, body.len()),
                ),
                _ => None,
            };
            return crate::unit_verbs::records_wire::finish_with(
                hit, inputs, sink, body_json, false,
            );
        }
        return crate::unit_verbs::lane::run_with_stdin(
            inputs,
            &[b"report".to_vec(), unit.to_vec(), lane.to_vec()],
            sink,
            &body,
        );
    }
    let address = cat(&[b"unit#", unit, b"/lane/", lane, b"/report"]);
    let flags = if json {
        vec![crate::unit_verbs::alias::word_flag(b"json")]
    } else {
        Vec::new()
    };
    let job = Job::RecordGet(crate::unit_verbs::alias::job(
        inputs,
        vec![address],
        flags,
        json,
    ));
    crate::unit_verbs::alias::run(inputs, &job, sink)
}

/// Fill `body` from the command's standard input when `--body` did not name it: process stdin is
/// read only when it is not a terminal, and handed-in bytes treat empty exactly as an empty read.
fn take_stdin(
    source: StdinSource<'_>,
    given: &mut bool,
    body: &mut Vec<u8>,
    sink: &mut Output,
) -> Result<(), i32> {
    if *given {
        return Ok(());
    }
    match source {
        StdinSource::Process => {
            if std::io::stdin().is_terminal() {
                return Ok(());
            }
            let mut raw = Vec::new();
            if std::io::stdin().read_to_end(&mut raw).is_err() {
                line(b"lane report: error: cannot read the report on stdin", sink);
                return Err(2);
            }
            *given = !raw.is_empty();
            *body = raw;
        }
        StdinSource::Given(bytes) => {
            *given = !bytes.is_empty();
            *body = bytes.to_vec();
        }
    }
    Ok(())
}

fn breach(sink: &mut Output) -> i32 {
    line(b"lane.write_report: error: the shared loop left no answer for this verb (ERR_CAPABILITY_UNSUPPORTED)", sink);
    2
}
