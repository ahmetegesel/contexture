//! ctx unit note: the note's add, let-go, and update. Each subcommand parses its declared flags
//! into a RecordJob, runs it through the shared loop, and prints the core's answer bytes or the
//! refused line.

use ctx_core::job::Job;
use ctx_storage::flags::Flag;

use crate::stream::Output;

use super::records_wire;
use super::wire::{self, cat, line};

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    let Some(sub) = args.first() else {
        return wire::usage(
            &[
                b"usage: ctx unit note <subcommand> <unit> [args...]",
                b"subcommands: add, let-go, update",
            ],
            sink,
        );
    };
    let rest = &args[1..];
    match sub.as_slice() {
        b"add" => add(inputs, rest, sink),
        b"let-go" => let_go(inputs, rest, sink),
        b"update" => update(inputs, rest, sink),
        other => {
            line(
                &cat(&[
                    b"note: error: unknown subcommand '",
                    other,
                    b"' (add, let-go, update) (ERR_INVALID_ARGUMENT)",
                ]),
                sink,
            );
            1
        }
    }
}

fn add(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    const FLAGS: &[Flag] = &[
        records_wire::value(b"what"),
        records_wire::value(b"said-by"),
        records_wire::value(b"about"),
        records_wire::value(b"puts-right"),
        records_wire::value(b"ref"),
        records_wire::value(b"rhythm"),
    ];
    let parsed = match records_wire::parse(args, FLAGS, b"note add", b"note", sink) {
        Ok(p) => p,
        Err(rc) => return rc,
    };
    if parsed.operands.len() != 1 {
        return usage(
            b"Usage: ctx unit note add <unit> --what=\"...\" [--said-by=human|<name>] [--about=<scope>[,<scope>...]|none] [--puts-right=<unit#<unit>/note/<note>>] [--ref=<address>]... [--rhythm=\"<name> <N> <GATE>\"]",
            sink,
        );
    }
    run_job(
        inputs,
        Job::RecordNoteAdd(records_wire::job(inputs, parsed, None, false)),
        sink,
    )
}

fn let_go(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    const FLAGS: &[Flag] = &[records_wire::value(b"why"), records_wire::value(b"rhythm")];
    let parsed = match records_wire::parse(args, FLAGS, b"note let-go", b"note", sink) {
        Ok(p) => p,
        Err(rc) => return rc,
    };
    if parsed.operands.len() != 2 {
        return usage(
            b"Usage: ctx unit note let-go <unit> <note|address> --why=\"...\" [--rhythm=\"<name> <N> <GATE>\"]",
            sink,
        );
    }
    run_job(
        inputs,
        Job::RecordNoteLetGo(records_wire::job(inputs, parsed, None, false)),
        sink,
    )
}

fn update(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    const FLAGS: &[Flag] = &[
        records_wire::value(b"part"),
        records_wire::value(b"replace"),
        records_wire::value(b"with"),
        records_wire::value(b"add"),
        records_wire::value(b"set"),
        records_wire::value(b"changed"),
        records_wire::value(b"wrong"),
        records_wire::value(b"rhythm"),
    ];
    let parsed = match records_wire::parse(args, FLAGS, b"note update", b"note", sink) {
        Ok(p) => p,
        Err(rc) => return rc,
    };
    if parsed.operands.len() != 2 {
        return usage(
            b"Usage: ctx unit note update <unit> <note|address> --part=about --set=<scope>[,<scope>...]|none (--changed=\"<why>\" | --wrong=\"<why>\") (set-only parts take --set alone: about) [--rhythm=\"<name> <N> <GATE>\"]",
            sink,
        );
    }
    run_job(
        inputs,
        Job::RecordNoteUpdate(records_wire::job(inputs, parsed, None, false)),
        sink,
    )
}

fn run_job(inputs: &crate::inputs::Inputs, job: Job, sink: &mut Output) -> i32 {
    let run = records_wire::run(inputs, &job);
    records_wire::finish(run, inputs, sink)
}

fn usage(line_bytes: &[u8], sink: &mut Output) -> i32 {
    wire::usage(&[line_bytes, b"help: ctx unit help"], sink)
}
