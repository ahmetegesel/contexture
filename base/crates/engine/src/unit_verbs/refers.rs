//! ctx unit refers: what refers to one address, across the active units or every unit.

use ctx_core::job::{Caller, Job, RecordJob};
use ctx_storage::flags::Flag;

use crate::stream::Output;

use super::records_wire;
use super::wire;

const USAGE: &[u8] = b"Usage: ctx unit refers <address> [--all] [--json]";

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    const FLAGS: &[Flag] = &[records_wire::word(b"all"), records_wire::word(b"json")];
    let parsed = match records_wire::parse(args, FLAGS, b"refers", b"refers", sink) {
        Ok(p) => p,
        Err(rc) => return rc,
    };
    if parsed.operands.len() != 1 {
        return wire::usage(&[USAGE, b"help: ctx unit help"], sink);
    }
    let json = parsed.flags.iter().any(|f| f.name.as_slice() == b"json");
    let job = Job::RecordRefers(RecordJob {
        caller: Caller::default(),
        operands: parsed.operands,
        flags: parsed.flags,
        stdin: Vec::new(),
        now: inputs.now.clone(),
        today: inputs.date.clone(),
        lane: None,
        json,
    });
    let run = records_wire::run(inputs, &job);
    records_wire::finish(run, inputs, sink)
}
