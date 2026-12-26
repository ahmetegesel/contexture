//! ctx unit check: the unit's records against their declarations, whole or one container.

use ctx_core::job::Job;
use ctx_storage::flags::Flag;

use crate::stream::Output;

use super::records_wire;
use super::wire;

const USAGE: &[u8] = b"Usage: ctx unit check <unit> [<container>]";

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    const FLAGS: &[Flag] = &[];
    let parsed = match records_wire::parse(args, FLAGS, b"check", b"check", sink) {
        Ok(p) => p,
        Err(rc) => return rc,
    };
    if parsed.operands.is_empty() || parsed.operands.len() > 2 {
        return wire::usage(&[USAGE, b"help: ctx unit help"], sink);
    }
    let job = Job::RecordCheck(records_wire::address_job(inputs, parsed, None, false));
    let run = records_wire::run(inputs, &job);
    records_wire::finish(run, inputs, sink)
}
