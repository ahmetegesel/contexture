//! ctx rhythm remove: the workspace's own rhythm copy marked out of use in place with one trace,
//! keeping the record; a shipped copy under it shows again and a later write brings it back.

use ctx_core::job::{Caller, Job, RecordJob};

use crate::stream::Output;
use crate::unit_verbs::wire::usage;

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    let [name] = args else {
        return usage(
            &[b"Usage: ctx rhythm remove <name>", b"help: ctx rhythm help"],
            sink,
        );
    };
    let job = Job::RecordRhythmRemove(RecordJob {
        caller: Caller::default(),
        operands: vec![name.clone()],
        flags: Vec::new(),
        stdin: Vec::new(),
        now: inputs.now.clone(),
        today: inputs.date.clone(),
        lane: None,
        json: false,
    });
    super::run_record_job(inputs, &job, sink)
}
