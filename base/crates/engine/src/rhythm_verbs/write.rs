//! ctx rhythm write: the workspace's own rhythm copy written whole on standard input in the show
//! layout, made or replaced (or brought back from out of use) through the shared record write
//! plan.

use std::io::Read;

use ctx_core::job::{Caller, Job, RecordJob};

use crate::stream::Output;
use crate::unit_verbs::wire::{line, usage};

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    let mut stdin = Vec::new();
    if std::io::stdin().read_to_end(&mut stdin).is_err() {
        line(
            b"rhythm write: error: cannot read the rhythm on stdin",
            sink,
        );
        return 2;
    }
    run_with_stdin(inputs, args, sink, stdin)
}

/// The same write with its standard-input text handed in directly, for the in-process census.
pub fn run_with_stdin(
    inputs: &crate::inputs::Inputs,
    args: &[Vec<u8>],
    sink: &mut Output,
    stdin: Vec<u8>,
) -> i32 {
    let [name] = args else {
        return usage(
            &[
                b"Usage: ctx rhythm write <name> < rhythm.txt",
                b"help: ctx rhythm help",
            ],
            sink,
        );
    };
    let job = Job::RecordRhythmWrite(RecordJob {
        caller: Caller::default(),
        operands: vec![name.clone()],
        flags: Vec::new(),
        stdin,
        now: inputs.now.clone(),
        today: inputs.date.clone(),
        lane: None,
        json: false,
    });
    super::run_record_job(inputs, &job, sink)
}
