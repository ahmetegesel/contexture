//! ctx unit history: the traces of one thing in place, in order of time.

use ctx_core::job::Job;
use ctx_storage::flags::Flag;

use crate::stream::Output;

use super::records_wire;
use super::wire;

const USAGE: &[u8] = b"Usage: ctx unit history <address>";

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    const FLAGS: &[Flag] = &[];
    let parsed = match records_wire::parse(args, FLAGS, b"history", b"history", sink) {
        Ok(p) => p,
        Err(rc) => return rc,
    };
    if parsed.operands.len() != 1 {
        return wire::usage(&[USAGE, b"help: ctx unit help"], sink);
    }
    let job = Job::RecordHistory(records_wire::address_job(inputs, parsed, None, false));
    let run = records_wire::run(inputs, &job);
    records_wire::finish(run, inputs, sink)
}
