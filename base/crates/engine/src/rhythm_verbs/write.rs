//! ctx rhythm write: the workspace's own rhythm copy written whole on standard input in the show
//! layout, made or replaced (or brought back from out of use) through the shared record write
//! plan.

use std::io::Read;

use ctx_core::job::{Caller, Job, RecordJob};

use crate::stream::Output;
use crate::unit_verbs::wire::{line, usage};

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    let mut stdin = std::io::stdin().lock();
    run_reader(inputs, args, sink, &mut stdin)
}

/// Validate the arguments before reading any standard input, then read the rhythm text whole and
/// run the write; the bad argument shape prints the usage without touching the reader.
fn run_reader<R: Read>(
    inputs: &crate::inputs::Inputs,
    args: &[Vec<u8>],
    sink: &mut Output,
    reader: &mut R,
) -> i32 {
    if !matches!(args, [_]) {
        return usage(
            &[
                b"Usage: ctx rhythm write <name> < rhythm.txt",
                b"help: ctx rhythm help",
            ],
            sink,
        );
    }
    let mut stdin = Vec::new();
    if reader.read_to_end(&mut stdin).is_err() {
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

#[cfg(test)]
mod tests {
    use super::*;

    struct ProbeReader {
        was_read: std::cell::Cell<bool>,
    }

    impl Read for ProbeReader {
        fn read(&mut self, _buf: &mut [u8]) -> std::io::Result<usize> {
            self.was_read.set(true);
            Ok(0)
        }
    }

    #[test]
    fn bad_argument_count_prints_usage_without_reading_stdin() {
        let d = crate::listing::Drawer {
            dir: b"/nonexistent/.contexture".to_vec(),
            root: b"/nonexistent".to_vec(),
        };
        let app = crate::inputs::app(&d);
        let inputs = crate::inputs::gather(&app);
        for args in [Vec::new(), vec![b"a".to_vec(), b"b".to_vec()]] {
            let mut out = Output::capture();
            let mut reader = ProbeReader {
                was_read: std::cell::Cell::new(false),
            };
            let rc = run_reader(&inputs, &args, &mut out, &mut reader);
            assert!(
                !reader.was_read.get(),
                "stdin was read before the arguments"
            );
            assert_eq!(rc, 1);
            assert!(out.out_text().is_empty());
            assert_eq!(
                out.err_text(),
                b"Usage: ctx rhythm write <name> < rhythm.txt\nhelp: ctx rhythm help\n"
            );
        }
    }
}
