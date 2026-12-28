//! ctx unit lane: the lane's delegate, record, and report. Each subcommand parses its declared
//! flags into a RecordJob, runs it through the shared loop, and prints the core's answer bytes or
//! the refused line. The report reads the whole report body from standard input.

use std::io::Read;

use ctx_core::job::Job;
use ctx_storage::flags::Flag;

use crate::stream::Output;

use super::records_wire::{self, Parsed};
use super::wire::{self, cat, line};

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    dispatch(inputs, args, sink, None)
}

/// Run one lane command with the report body handed in directly rather than read from standard
/// input; the in-process census calls this for `ctx unit lane report`.
pub fn run_with_stdin(
    inputs: &crate::inputs::Inputs,
    args: &[Vec<u8>],
    sink: &mut Output,
    stdin: &[u8],
) -> i32 {
    dispatch(inputs, args, sink, Some(stdin))
}

fn dispatch(
    inputs: &crate::inputs::Inputs,
    args: &[Vec<u8>],
    sink: &mut Output,
    stdin: Option<&[u8]>,
) -> i32 {
    let Some(sub) = args.first() else {
        return wire::usage(
            &[
                b"usage: ctx unit lane <subcommand> <unit> <lane> [args...]",
                b"subcommands: delegate, record, report",
            ],
            sink,
        );
    };
    let rest = &args[1..];
    match sub.as_slice() {
        b"delegate" => delegate(inputs, rest, sink),
        b"record" => record(inputs, rest, sink),
        b"report" => report(inputs, rest, sink, stdin),
        other => {
            line(
                &cat(&[
                    b"lane: error: unknown subcommand '",
                    other,
                    b"' (delegate, record, report) (ERR_INVALID_ARGUMENT)",
                ]),
                sink,
            );
            1
        }
    }
}

const DELEGATE_USAGE: &[u8] = b"Usage: ctx unit lane delegate <unit> <lane> --goal=\"...\" --branch=\"...\" --writes=\"...\" --scope=\"...\"... --report=\"...\"... [--part-of=<scope>] [--ref=<address>]... [--task=<unit#<unit>/scope/<slug>>]... [--decision=<address>]... [--rhythm=\"<name> <N> <GATE>\"] [--fact=\"...\"]... [--substrate=\"...\"] [--replace]";
const RECORD_USAGE: &[u8] = b"Usage: ctx unit lane record <unit> <lane> --what=\"...\" [--slug=<slug>] [--thread=\"<what it awaits>\"] [--ref=<address>]...";
const REPORT_USAGE: &[u8] = b"Usage: ctx unit lane report <unit> <lane> < report.txt";

fn delegate(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    const FLAGS: &[Flag] = &[
        records_wire::value(b"goal"),
        records_wire::value(b"branch"),
        records_wire::value(b"writes"),
        records_wire::value(b"scope"),
        records_wire::value(b"report"),
        records_wire::value(b"part-of"),
        records_wire::value(b"ref"),
        records_wire::value(b"task"),
        records_wire::value(b"decision"),
        records_wire::value(b"rhythm"),
        records_wire::value(b"fact"),
        records_wire::value(b"substrate"),
        records_wire::word(b"replace"),
    ];
    let parsed = match records_wire::parse(args, FLAGS, b"lane delegate", b"lane", sink) {
        Ok(p) => p,
        Err(rc) => return rc,
    };
    let parsed = lane_operands(parsed);
    if parsed.operands.len() != 2 {
        return usage(DELEGATE_USAGE, sink);
    }
    run_job(
        inputs,
        Job::RecordLaneDelegate(records_wire::job(inputs, parsed, None, false)),
        sink,
    )
}

fn record(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    const FLAGS: &[Flag] = &[
        records_wire::value(b"what"),
        records_wire::value(b"slug"),
        records_wire::value(b"thread"),
        records_wire::value(b"ref"),
    ];
    let parsed = match records_wire::parse(args, FLAGS, b"lane record", b"lane", sink) {
        Ok(p) => p,
        Err(rc) => return rc,
    };
    let parsed = lane_operands(parsed);
    if parsed.operands.len() != 2 {
        return usage(RECORD_USAGE, sink);
    }
    run_job(
        inputs,
        Job::RecordLaneRecord(records_wire::job(inputs, parsed, None, false)),
        sink,
    )
}

fn report(
    inputs: &crate::inputs::Inputs,
    args: &[Vec<u8>],
    sink: &mut Output,
    stdin: Option<&[u8]>,
) -> i32 {
    let parsed = match records_wire::parse(args, &[], b"lane report", b"lane", sink) {
        Ok(p) => p,
        Err(rc) => return rc,
    };
    let parsed = lane_operands(parsed);
    if parsed.operands.len() != 2 {
        return usage(REPORT_USAGE, sink);
    }
    let body = match stdin {
        Some(bytes) => bytes.to_vec(),
        None => {
            let mut body = Vec::new();
            if std::io::stdin().read_to_end(&mut body).is_err() {
                line(b"lane report: error: cannot read the report on stdin", sink);
                return 2;
            }
            body
        }
    };
    let mut job = records_wire::job(inputs, parsed, None, false);
    job.stdin = body;
    run_job(inputs, Job::RecordLaneReport(job), sink)
}

/// Accept a lane address where the operand pair is expected: a single
/// `unit#<unit>/lane/<lane>` operand is split into `<unit>` and `<lane>`, and a lane address
/// second operand matching the first unit is reduced to the lane name.
fn lane_operands(mut parsed: Parsed) -> Parsed {
    if parsed.operands.len() == 1 {
        if let Some(rest) = parsed.operands[0].strip_prefix(b"unit#") {
            if let Some(at) = rest.windows(6).position(|w| w == b"/lane/") {
                let unit = rest[..at].to_vec();
                let lane = rest[at + 6..].to_vec();
                if !unit.is_empty()
                    && !lane.is_empty()
                    && !unit.contains(&b'/')
                    && !lane.contains(&b'/')
                {
                    parsed.operands = vec![unit, lane];
                }
            }
        }
    } else if parsed.operands.len() == 2 {
        if let Some(addr) = parsed.operands[1].strip_prefix(b"unit#") {
            let head = parsed.operands[0]
                .strip_prefix(b"unit#")
                .unwrap_or(&parsed.operands[0])
                .to_vec();
            if let Some(at) = addr.windows(6).position(|w| w == b"/lane/") {
                let unit = &addr[..at];
                let lane = &addr[at + 6..];
                if unit == head.as_slice() && !lane.is_empty() && !lane.contains(&b'/') {
                    parsed.operands = vec![head, lane.to_vec()];
                }
            }
        }
    }
    parsed
}

fn run_job(inputs: &crate::inputs::Inputs, job: Job, sink: &mut Output) -> i32 {
    let run = records_wire::run(inputs, &job);
    records_wire::finish(run, inputs, sink)
}

fn usage(line_bytes: &[u8], sink: &mut Output) -> i32 {
    wire::usage(&[line_bytes, b"help: ctx unit help"], sink)
}
