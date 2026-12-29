//! ctx unit wait: the wait's on, arrived, let-go, and update. The arrived command also takes the
//! joined `+ finding settle` form, which lands the wait arrival and the finding settle as one
//! write. Each subcommand parses its declared flags into a RecordJob, runs it through the shared
//! loop, and prints the core's answer bytes or the refused line.

use ctx_core::job::{Caller, Job, RecordJob};
use ctx_storage::flags::Flag;

use crate::stream::Output;

use super::records_wire::{self, Parsed};
use super::wire::{self, cat, line};

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    let Some(sub) = args.first() else {
        return wire::usage(
            &[
                b"usage: ctx unit wait <subcommand> <unit> [args...]",
                b"subcommands: on, arrived, let-go, update",
            ],
            sink,
        );
    };
    let rest = &args[1..];
    match sub.as_slice() {
        b"on" => on(inputs, rest, sink),
        b"arrived" => arrived(inputs, rest, sink),
        b"let-go" => let_go(inputs, rest, sink),
        b"update" => update(inputs, rest, sink),
        other => {
            line(
                &cat(&[
                    b"wait: error: unknown subcommand '",
                    other,
                    b"' (on, arrived, let-go, update) (ERR_INVALID_ARGUMENT)",
                ]),
                sink,
            );
            1
        }
    }
}

fn on(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    const FLAGS: &[Flag] = &[
        records_wire::value(b"on"),
        records_wire::value(b"for"),
        records_wire::value(b"about"),
        records_wire::value(b"child"),
        records_wire::value(b"rhythm"),
    ];
    let parsed = match records_wire::parse(args, FLAGS, b"wait on", b"wait", sink) {
        Ok(p) => p,
        Err(rc) => return rc,
    };
    if parsed.operands.len() != 1 {
        return usage(
            b"Usage: ctx unit wait on <unit> --on=human|<name> --for=\"...\" --about=<scope>[,<scope>...]|none [--child=<lane>] [--rhythm=\"<name> <N> <GATE>\"]",
            sink,
        );
    }
    run_job(
        inputs,
        Job::RecordWaitOn(records_wire::job(inputs, parsed, None, false)),
        sink,
    )
}

fn arrived(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    let split: Vec<usize> = args
        .iter()
        .enumerate()
        .filter(|(_, a)| a.as_slice() == b"+")
        .map(|(i, _)| i)
        .collect();
    if split.len() != 1 {
        return arrived_plain(inputs, args, sink);
    }
    let at = split[0];
    let left = &args[..at];
    let right = &args[at + 1..];
    if right.len() < 2 || right[0].as_slice() != b"finding" || right[1].as_slice() != b"settle" {
        return bad_join(sink);
    }
    const ARRIVED_FLAGS: &[Flag] = &[
        records_wire::value(b"what"),
        records_wire::value(b"read-at"),
        records_wire::value(b"rhythm"),
    ];
    const SETTLE_FLAGS: &[Flag] = &[
        records_wire::value(b"statement"),
        records_wire::value(b"reason"),
        records_wire::value(b"ruled-out"),
        records_wire::value(b"details"),
        records_wire::value(b"said-by"),
        records_wire::value(b"in"),
        records_wire::value(b"digests"),
        records_wire::value(b"ref"),
        records_wire::value(b"rhythm"),
    ];
    let left_parsed = match records_wire::parse(left, ARRIVED_FLAGS, b"wait arrived", b"wait", sink)
    {
        Ok(p) => p,
        Err(rc) => return rc,
    };
    if left_parsed.operands.len() != 2 {
        return usage(ARRIVED_USAGE, sink);
    }
    let right_parsed = match records_wire::parse(
        &right[2..],
        SETTLE_FLAGS,
        b"finding settle",
        b"finding",
        sink,
    ) {
        Ok(p) => p,
        Err(rc) => return rc,
    };
    if right_parsed.operands.len() != 2 {
        return usage(
            b"Usage: ctx unit wait arrived <unit> <wait> + finding settle <unit> <NAME> --statement=\"...\" [--reason=\"<why>\"] [--ruled-out=\"...\"] [--details=\"...\"] [--said-by=human|<name>] [--in=<scope>] [--digests=<note|address>...] [--ref=<address>]... [--rhythm=\"<name> <N> <GATE>\"]",
            sink,
        );
    }
    if right_parsed.operands[0] != left_parsed.operands[0] {
        return bad_join(sink);
    }
    let mut operands = vec![
        left_parsed.operands[0].clone(),
        left_parsed.operands[1].clone(),
        right_parsed.operands[1].clone(),
    ];
    let mut flags = left_parsed.flags;
    flags.extend(right_parsed.flags);
    let job = Job::RecordWaitArrived(RecordJob {
        caller: Caller::default(),
        operands: std::mem::take(&mut operands),
        flags,
        stdin: Vec::new(),
        now: inputs.now.clone(),
        today: inputs.date.clone(),
        lane: None,
        json: false,
    });
    run_job(inputs, job, sink)
}

const ARRIVED_USAGE: &[u8] = b"Usage: ctx unit wait arrived <unit> <wait> [--what=\"...\"] [--read-at=<address>] [--rhythm=\"<name> <N> <GATE>\"]";

fn arrived_plain(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    const FLAGS: &[Flag] = &[
        records_wire::value(b"what"),
        records_wire::value(b"read-at"),
        records_wire::value(b"rhythm"),
    ];
    let parsed: Parsed = match records_wire::parse(args, FLAGS, b"wait arrived", b"wait", sink) {
        Ok(p) => p,
        Err(rc) => return rc,
    };
    if parsed.operands.len() != 2 {
        return usage(ARRIVED_USAGE, sink);
    }
    run_job(
        inputs,
        Job::RecordWaitArrived(records_wire::job(inputs, parsed, None, false)),
        sink,
    )
}

fn bad_join(sink: &mut Output) -> i32 {
    line(
        b"refused: wait arrived: the joined act is only finding settle (ctx unit wait arrived <unit> <wait> + finding settle <unit> <NAME> --statement=\"...\" ...)",
        sink,
    );
    1
}

fn let_go(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    const FLAGS: &[Flag] = &[records_wire::value(b"why"), records_wire::value(b"rhythm")];
    let parsed = match records_wire::parse(args, FLAGS, b"wait let-go", b"wait", sink) {
        Ok(p) => p,
        Err(rc) => return rc,
    };
    if parsed.operands.len() != 2 {
        return usage(
            b"Usage: ctx unit wait let-go <unit> <wait> --why=\"...\" [--rhythm=\"<name> <N> <GATE>\"]",
            sink,
        );
    }
    run_job(
        inputs,
        Job::RecordWaitLetGo(records_wire::job(inputs, parsed, None, false)),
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
    let parsed = match records_wire::parse(args, FLAGS, b"wait update", b"wait", sink) {
        Ok(p) => p,
        Err(rc) => return rc,
    };
    if parsed.operands.len() != 2 {
        return usage(
            b"Usage: ctx unit wait update <unit> <wait> --part=<part> (--replace=<old> --with=<new> | --add=<text> | --set=<value>) (--changed=\"<why>\" | --wrong=\"<why>\") (set-only parts take --set alone: on, about, read_at, finding) [--rhythm=\"<name> <N> <GATE>\"]",
            sink,
        );
    }
    run_job(
        inputs,
        Job::RecordWaitUpdate(records_wire::job(inputs, parsed, None, false)),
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
