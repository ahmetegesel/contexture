//! ctx unit scope: the scope's acts and update. Each subcommand parses its declared flags into a
//! RecordJob, runs it through the shared loop, and prints the core's answer bytes or the refused
//! line.

use ctx_core::job::Job;
use ctx_storage::flags::Flag;

use crate::stream::Output;

use super::records_wire;
use super::wire::{self, cat, line};

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    let Some(sub) = args.first() else {
        return wire::usage(
            &[
                b"usage: ctx unit scope <subcommand> <unit> [args...]",
                b"subcommands: begin, turn-to, park, conclude, drop, reopen, update",
            ],
            sink,
        );
    };
    let rest = &args[1..];
    match sub.as_slice() {
        b"begin" => begin(inputs, rest, sink),
        b"turn-to" => turn_to(inputs, rest, sink),
        b"park" => park(inputs, rest, sink),
        b"conclude" => conclude(inputs, rest, sink),
        b"drop" => drop(inputs, rest, sink),
        b"reopen" => reopen(inputs, rest, sink),
        b"update" => update(inputs, rest, sink),
        other => {
            line(
                &cat(&[
                    b"scope: error: unknown subcommand '",
                    other,
                    b"' (begin, turn-to, park, conclude, drop, reopen, update) (ERR_INVALID_ARGUMENT)",
                ]),
                sink,
            );
            1
        }
    }
}

fn begin(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    const FLAGS: &[Flag] = &[
        records_wire::value(b"objective"),
        records_wire::value(b"criteria"),
        records_wire::value(b"description"),
        records_wire::value(b"details"),
        records_wire::value(b"plan"),
        records_wire::word(b"later"),
        records_wire::value(b"part-of"),
        records_wire::value(b"ref"),
        records_wire::value(b"rhythm"),
    ];
    let parsed = match records_wire::parse(args, FLAGS, b"scope begin", b"scope", sink) {
        Ok(p) => p,
        Err(rc) => return rc,
    };
    if parsed.operands.len() != 2 {
        return usage(
            b"Usage: ctx unit scope begin <unit> <scope> --objective=\"...\" [--criteria=\"...\"] [--description=\"...\"] [--details=\"...\"] [--plan=\"...\"]... [--later] [--part-of=this|none|<unit#<unit>/scope/<scope>>] [--ref=<address>]... [--rhythm=\"<name> <N> <GATE>\"]",
            sink,
        );
    }
    run_job(
        inputs,
        Job::RecordScopeBegin(records_wire::job(inputs, parsed, None, false)),
        sink,
    )
}

fn turn_to(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    const FLAGS: &[Flag] = &[records_wire::value(b"rhythm")];
    let parsed = match records_wire::parse(args, FLAGS, b"scope turn-to", b"scope", sink) {
        Ok(p) => p,
        Err(rc) => return rc,
    };
    if parsed.operands.len() != 2 {
        return usage(
            b"Usage: ctx unit scope turn-to <unit> <scope> [--rhythm=\"<name> <N> <GATE>\"]",
            sink,
        );
    }
    run_job(
        inputs,
        Job::RecordScopeTurnTo(records_wire::job(inputs, parsed, None, false)),
        sink,
    )
}

fn optional_scope(
    inputs: &crate::inputs::Inputs,
    args: &[Vec<u8>],
    flags: &[Flag],
    act: &[u8],
    usage_line: &[u8],
    sink: &mut Output,
    make: fn(ctx_core::job::RecordJob) -> Job,
) -> i32 {
    let parsed = match records_wire::parse(args, flags, act, b"scope", sink) {
        Ok(p) => p,
        Err(rc) => return rc,
    };
    if parsed.operands.is_empty() || parsed.operands.len() > 2 {
        return usage(usage_line, sink);
    }
    run_job(
        inputs,
        make(records_wire::job(inputs, parsed, None, false)),
        sink,
    )
}

fn park(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    const FLAGS: &[Flag] = &[records_wire::value(b"rhythm")];
    optional_scope(
        inputs,
        args,
        FLAGS,
        b"scope park",
        b"Usage: ctx unit scope park <unit> [<scope>] [--rhythm=\"<name> <N> <GATE>\"]",
        sink,
        Job::RecordScopePark,
    )
}

fn conclude(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    const FLAGS: &[Flag] = &[
        records_wire::value(b"outcome"),
        records_wire::value(b"met"),
        records_wire::value(b"digests"),
        records_wire::value(b"rhythm"),
    ];
    optional_scope(
        inputs,
        args,
        FLAGS,
        b"scope conclude",
        b"Usage: ctx unit scope conclude <unit> [<scope>] --outcome=\"...\" [--met=\"...\"] [--digests=<address>...] [--rhythm=\"<name> <N> <GATE>\"]",
        sink,
        Job::RecordScopeConclude,
    )
}

fn drop(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    const FLAGS: &[Flag] = &[records_wire::value(b"why"), records_wire::value(b"rhythm")];
    optional_scope(
        inputs,
        args,
        FLAGS,
        b"scope drop",
        b"Usage: ctx unit scope drop <unit> [<scope>] --why=\"...\" [--rhythm=\"<name> <N> <GATE>\"]",
        sink,
        Job::RecordScopeDrop,
    )
}

fn reopen(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    const FLAGS: &[Flag] = &[
        records_wire::value(b"changed"),
        records_wire::value(b"wrong"),
        records_wire::value(b"rhythm"),
    ];
    optional_scope(
        inputs,
        args,
        FLAGS,
        b"scope reopen",
        b"Usage: ctx unit scope reopen <unit> [<scope>] (--changed=\"<why>\" | --wrong=\"<why>\") [--rhythm=\"<name> <N> <GATE>\"]",
        sink,
        Job::RecordScopeReopen,
    )
}

fn update(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    const FLAGS: &[Flag] = &[
        records_wire::value(b"part"),
        records_wire::value(b"line"),
        records_wire::value(b"replace"),
        records_wire::value(b"with"),
        records_wire::value(b"add"),
        records_wire::value(b"set"),
        records_wire::value(b"changed"),
        records_wire::value(b"wrong"),
        records_wire::value(b"rhythm"),
    ];
    optional_scope(
        inputs,
        args,
        FLAGS,
        b"scope update",
        b"Usage: ctx unit scope update <unit> [<scope>] --part=<part> [--line=<N>] (--replace=<old> --with=<new> | --add=<text> | --set=<value>) (--changed=\"<why>\" | --wrong=\"<why>\") (set-only parts take --set alone: part_of) [--rhythm=\"<name> <N> <GATE>\"]",
        sink,
        Job::RecordScopeUpdate,
    )
}

fn run_job(inputs: &crate::inputs::Inputs, job: Job, sink: &mut Output) -> i32 {
    let run = records_wire::run(inputs, &job);
    records_wire::finish(run, inputs, sink)
}

fn usage(line_bytes: &[u8], sink: &mut Output) -> i32 {
    wire::usage(&[line_bytes, b"help: ctx unit help"], sink)
}
