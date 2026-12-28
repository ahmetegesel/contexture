//! ctx unit plan: append lines to a scope's plan and tick lines done. Each subcommand parses its
//! flags into a RecordJob, runs it through the shared loop, and prints the core's answer bytes or
//! the refused line.

use ctx_core::job::Job;
use ctx_storage::flags::Flag;

use crate::stream::Output;

use super::records_wire;
use super::wire::{self, cat, line};

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    let Some(sub) = args.first() else {
        return wire::usage(
            &[
                b"usage: ctx unit plan <subcommand> <unit> [args...]",
                b"subcommands: add, tick",
            ],
            sink,
        );
    };
    let rest = &args[1..];
    match sub.as_slice() {
        b"add" => add(inputs, rest, sink),
        b"tick" => tick(inputs, rest, sink),
        other => {
            line(
                &cat(&[
                    b"plan: error: unknown subcommand '",
                    other,
                    b"' (add, tick) (ERR_INVALID_ARGUMENT)",
                ]),
                sink,
            );
            1
        }
    }
}

fn add(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    const FLAGS: &[Flag] = &[records_wire::value(b"line"), records_wire::value(b"rhythm")];
    let parsed = match records_wire::parse(args, FLAGS, b"plan add", b"plan", sink) {
        Ok(p) => p,
        Err(rc) => return rc,
    };
    if parsed.operands.is_empty() || parsed.operands.len() > 2 {
        return usage(
            b"Usage: ctx unit plan add <unit> [<scope>] --line=\"...\"... [--rhythm=\"<name> <N> <GATE>\"]",
            sink,
        );
    }
    let job = Job::RecordPlanAdd(records_wire::job(inputs, parsed, None, false));
    let run = records_wire::run(inputs, &job);
    records_wire::finish(run, inputs, sink)
}

fn tick(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    const FLAGS: &[Flag] = &[records_wire::value(b"line"), records_wire::value(b"rhythm")];
    let parsed = match records_wire::parse(args, FLAGS, b"plan tick", b"plan", sink) {
        Ok(p) => p,
        Err(rc) => return rc,
    };
    if parsed.operands.is_empty() || parsed.operands.len() > 2 {
        return usage(
            b"Usage: ctx unit plan tick <unit> [<scope>] --line=<N>[,<N>...] [--rhythm=\"<name> <N> <GATE>\"]",
            sink,
        );
    }
    let job = Job::RecordPlanTick(records_wire::job(inputs, parsed, None, false));
    let run = records_wire::run(inputs, &job);
    records_wire::finish(run, inputs, sink)
}

fn usage(line_bytes: &[u8], sink: &mut Output) -> i32 {
    wire::usage(&[line_bytes, b"help: ctx unit help"], sink)
}
