//! ctx unit update: change one labelled part of a unit by one granular form, saying changed or
//! wrong with why; the pure core decides, traces, and answers the bytes, with the rhythm stamp
//! when the act carries one.

use ctx_core::job::Job;
use ctx_storage::flags::Flag;

use crate::stream::Output;

use super::records_wire::{self, Parsed};
use super::wire;

const USAGE: &[u8] = b"Usage: ctx unit update <unit> --part=<part> (--replace=<old> --with=<new> | --add=<text> | --set=<value>) (--changed=\"<why>\" | --wrong=\"<why>\") (set-only parts take --set alone: repos, part_of, ref_units) [--rhythm=\"<name> <N> <GATE>\"]";

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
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
    let parsed: Parsed = match records_wire::parse(args, FLAGS, b"update", b"update", sink) {
        Ok(p) => p,
        Err(rc) => return rc,
    };
    if parsed.operands.len() != 1 {
        return usage(sink);
    }
    let job = Job::RecordUnitUpdate(records_wire::job(inputs, parsed, None, false));
    let run = records_wire::run(inputs, &job);
    records_wire::finish(run, inputs, sink)
}

fn usage(sink: &mut Output) -> i32 {
    wire::usage(&[USAGE, b"help: ctx unit help"], sink)
}
