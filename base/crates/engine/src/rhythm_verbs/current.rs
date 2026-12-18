//! ctx rhythm current: the line naming the rhythm in force in a unit and its next gate, read
//! from the unit's last stamped entry in record order. The pure core decides the journal's last
//! stamp and the rhythm its owner answers; the shared loop reads both; this file makes the line
//! and relays the storage's notice after it.

use ctx_core::contract::Answer;
use ctx_core::job::{Caller, Job, RhythmCurrent};

use crate::rhythm;
use crate::stream::Output;
use crate::unit_verbs::wire::{self, cat, line, out};

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    let [unit] = args else {
        line(b"Usage: ctx rhythm current <unit>", sink);
        line(b"help: ctx rhythm help", sink);
        return 1;
    };
    if !wire::slug_ok(unit) {
        line(
            &cat(&[
                b"rhythm current: error: malformed unit '",
                unit,
                b"' (ERR_INVALID_ARGUMENT)",
            ]),
            sink,
        );
        return 1;
    }
    let job = Job::RhythmCurrent(RhythmCurrent {
        caller: Caller::default(),
        unit: unit.clone(),
    });
    match wire::job(inputs, &job) {
        wire::Ran::Answered { answer, notice } => {
            let Answer::RhythmCurrent { current } = *answer else {
                line(b"rhythm current: error: the shared loop answered another verb (ERR_CAPABILITY_UNSUPPORTED)", sink);
                return 2;
            };
            out(&rhythm::current_line(unit, &current), sink);
            sink.err(&wire::warning(notice));
            0
        }
        wire::Ran::Refused(r) => wire::refused(&r, sink),
        wire::Ran::Failed { rc, err } => {
            sink.err(&err);
            rc
        }
    }
}
