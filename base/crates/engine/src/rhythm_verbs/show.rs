//! ctx rhythm show: the effective copy of one rhythm byte for byte, then the stamp line that
//! advances it. The pure core checks the name and answers the text the shared loop read; this
//! file makes today's bytes, and a copy found but unreadable keeps today's silent rc 2.

use ctx_core::contract::Answer;
use ctx_core::job::{Caller, Job, RhythmShow};

use crate::rhythm;
use crate::stream::Output;
use crate::unit_verbs::wire::{self, cat, line, out};

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    let [name] = args else {
        line(b"Usage: ctx rhythm show <name>", sink);
        line(b"help: ctx rhythm help", sink);
        return 1;
    };
    if !rhythm::name_ok(name) {
        line(
            &cat(&[
                b"rhythm show: error: malformed rhythm name '",
                name,
                b"' (ERR_INVALID_ARGUMENT)",
            ]),
            sink,
        );
        return 1;
    }
    let job = Job::RhythmShow(RhythmShow {
        caller: Caller::default(),
        name: name.clone(),
    });
    match wire::job(inputs, &job) {
        wire::Ran::Answered { answer, .. } => match *answer {
            Answer::RhythmShown { body, .. } => {
                let mut all = body;
                if all.last() != Some(&b'\n') {
                    all.push(b'\n');
                }
                all.extend_from_slice(&cat(&[
                    b"stamp: ctx unit record <unit> --rhythm=\"",
                    name,
                    b" <N> <GATE>\" on each entry that advances this rhythm\n",
                ]));
                out(&all, sink);
                0
            }
            // a copy the reader located and could not read: today's rc 2 with no line
            _ => 2,
        },
        wire::Ran::Refused(r) => wire::refused(&r, sink),
        wire::Ran::Failed { rc, err } => {
            sink.err(&err);
            rc
        }
    }
}
