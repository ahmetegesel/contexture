//! The rhythm rule in process: the line naming the rhythm in force that `ctx rhythm current` and
//! the board print, and the list's select line. The rhythm verbs themselves answer from the pure
//! core and the shared loop; the loop's reader is the one place that reads a rhythm file, and the
//! core's answer is the line's data.

pub use ctx_loop::rhythm::name_ok;

use ctx_core::contract::{RhythmCurrent, RhythmStep};
use ctx_storage::sys::q;

pub const SELECT_LINE: &[u8] = b"select: match the request against each use when; a propose match is proposed and waits for the human's confirm, an auto match applies and says so; no match runs the design loop (@rhythms default); read a rhythm with ctx rhythm show <name>";

/// The line naming the rhythm in force in a unit over the pure core's answer as data: what
/// `ctx rhythm current` and the board print once the loop has read the journal and the named
/// rhythm.
pub fn current_line(unit: &[u8], current: &RhythmCurrent) -> Vec<u8> {
    match current {
        RhythmCurrent::Absent => Vec::new(),
        RhythmCurrent::None => q(&[
            b"rhythm none in force in ",
            unit,
            b": the design loop runs until the human confirms a rhythm (ctx rhythm list)\n",
        ]),
        RhythmCurrent::At {
            name,
            step,
            gate,
            entry,
            next: Some(next),
        } => next_line(name, step, gate, entry, next),
        RhythmCurrent::At {
            name,
            step,
            gate,
            entry,
            next: None,
        } => q(&[
            b"rhythm completed: ",
            name,
            b" at its last gate ",
            step,
            b" ",
            gate,
            b" (entry ",
            entry,
            b")\n",
        ]),
        RhythmCurrent::Stale {
            stamp,
            entry,
            first,
        } => q(&[
            b"rhythm stale: ",
            stamp,
            b" (entry ",
            entry,
            b") matches no step of the effective rhythm; write it again if no copy is in effect (ctx rhythm write ",
            first,
            b")\n",
        ]),
    }
}

/// An in-force line: the stamp's own step and gate, then the next gate and its outcome.
fn next_line(name: &[u8], step: &[u8], gate: &[u8], entry: &[u8], next: &RhythmStep) -> Vec<u8> {
    let mut line = q(&[
        b"rhythm in force: ",
        name,
        b" at ",
        step,
        b" ",
        gate,
        b" (entry ",
        entry,
        b"); next gate: ",
        next.step.to_string().as_bytes(),
        b" ",
        &next.gate,
    ]);
    if !next.outcome.is_empty() {
        line.extend_from_slice(&q(&[b": ", &next.outcome]));
    }
    line.push(b'\n');
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_current_lines_read_the_cores_data() {
        let at = RhythmCurrent::At {
            name: b"probe".to_vec(),
            step: b"2".to_vec(),
            gate: b"CLOSE".to_vec(),
            entry: b"2026-01-01-x".to_vec(),
            next: Some(RhythmStep {
                step: 3,
                gate: b"LAND".to_vec(),
                outcome: b"the land gate".to_vec(),
            }),
        };
        assert_eq!(
            current_line(b"u", &at),
            b"rhythm in force: probe at 2 CLOSE (entry 2026-01-01-x); next gate: 3 LAND: the land gate\n".to_vec()
        );
        let done = RhythmCurrent::At {
            name: b"probe".to_vec(),
            step: b"3".to_vec(),
            gate: b"LAND".to_vec(),
            entry: b"2026-01-01-x".to_vec(),
            next: None,
        };
        assert_eq!(
            current_line(b"u", &done),
            b"rhythm completed: probe at its last gate 3 LAND (entry 2026-01-01-x)\n".to_vec()
        );
        assert!(current_line(b"u", &RhythmCurrent::Absent).is_empty());
        assert_eq!(
            current_line(b"u", &RhythmCurrent::None),
            b"rhythm none in force in u: the design loop runs until the human confirms a rhythm (ctx rhythm list)\n".to_vec()
        );
    }
}
