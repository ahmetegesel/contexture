//! ctx unit begin: create the unit record at status active with its objective, an optional first
//! note about no scope, an optional part-of handback wait in the master unit, and the optional
//! rhythm stamp. The pure core decides and answers the bytes; this runner parses the flags and
//! prints the answer or the refused line.

use ctx_core::job::Job;
use ctx_storage::flags::Flag;

use crate::stream::Output;

use super::records_wire::{self, Parsed};
use super::wire;

const USAGE: &[u8] = b"Usage: ctx unit begin <unit> --objective=\"...\" [--note=\"...\"] [--part-of=<unit#<unit>/scope/<scope>>] [--rhythm=\"<name> <N> <GATE>\"]";

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    const FLAGS: &[Flag] = &[
        records_wire::value(b"objective"),
        records_wire::value(b"note"),
        records_wire::value(b"part-of"),
        records_wire::value(b"rhythm"),
    ];
    let parsed: Parsed = match records_wire::parse(args, FLAGS, b"begin", b"begin", sink) {
        Ok(p) => p,
        Err(rc) => return rc,
    };
    if parsed.operands.len() != 1 {
        return usage(sink);
    }
    let job = Job::RecordUnitBegin(records_wire::job(inputs, parsed, None, false));
    let run = records_wire::run(inputs, &job);
    records_wire::finish(run, inputs, sink)
}

fn usage(sink: &mut Output) -> i32 {
    wire::usage(&[USAGE, b"help: ctx unit help"], sink)
}
