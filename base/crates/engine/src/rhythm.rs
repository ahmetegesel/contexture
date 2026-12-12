//! The rhythm rule in process: the line naming the rhythm in force that the board prints and the
//! list's select line. The rhythm verbs themselves answer from the pure core and the shared loop;
//! the reader the board's line still reads lives in the shared loop, the one place that reads a
//! workspace file, and this module re-exports it here.

pub use ctx_loop::rhythm::{locate, name_ok, parse, present, read};

use ctx_core::contract::{RhythmCurrent, RhythmStep};
use ctx_storage::sys::q;

pub const SELECT_LINE: &[u8] = b"select: match the request against each use when; a propose match is proposed and waits for the human's confirm, an auto match applies and says so; no match runs the design loop (@rhythms default); read a rhythm with ctx rhythm show <name>";

/// The line naming the rhythm in force in a unit, from its last stamped entry, as
/// `ctx rhythm current` and the board print it.
pub fn state(root: &[u8], unit: &[u8], last: Option<(&[u8], &[u8])>) -> Vec<u8> {
    if !present(root) {
        return Vec::new();
    }
    let Some((slug, stamp)) = last else {
        return q(&[
            b"rhythm none in force in ",
            unit,
            b": the design loop runs until the human confirms a rhythm (ctx rhythm list)\n",
        ]);
    };
    let words: Vec<&[u8]> = stamp
        .split(|&c| matches!(c, b' ' | b'\t' | b'\n'))
        .filter(|w| !w.is_empty())
        .collect();
    let first = words.first().copied().unwrap_or_default();
    if words.len() == 3 && name_ok(words[0]) {
        if let Some((source, _, _)) = locate(root, words[0]) {
            if let Some(text) = read(&source) {
                let p = parse(&text, words[0]);
                let want: u64 = String::from_utf8_lossy(words[1]).parse().unwrap_or(0);
                if let Some(i) = p.steps.iter().position(|(k, _, _)| *k == want) {
                    if p.steps[i].1 == words[2] {
                        if i + 1 == p.steps.len() {
                            return q(&[
                                b"rhythm completed: ",
                                words[0],
                                b" at its last gate ",
                                words[1],
                                b" ",
                                words[2],
                                b" (entry ",
                                slug,
                                b")\n",
                            ]);
                        }
                        let mut line = q(&[
                            b"rhythm in force: ",
                            words[0],
                            b" at ",
                            words[1],
                            b" ",
                            words[2],
                            b" (entry ",
                            slug,
                            b"); next gate: ",
                            p.steps[i + 1].0.to_string().as_bytes(),
                            b" ",
                            &p.steps[i + 1].1,
                        ]);
                        if !p.steps[i + 1].2.is_empty() {
                            line.extend_from_slice(&q(&[b": ", &p.steps[i + 1].2]));
                        }
                        line.push(b'\n');
                        return line;
                    }
                }
            }
        }
    }
    q(&[
        b"rhythm stale: ",
        stamp,
        b" (entry ",
        slug,
        b") matches no step of the effective rhythm; read it: ctx rhythm show ",
        first,
        b"\n",
    ])
}

/// The same line over the pure core's answer as data: what `ctx rhythm current` prints once the
/// loop has read the journal and the named rhythm.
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
            b") matches no step of the effective rhythm; read it: ctx rhythm show ",
            first,
            b"\n",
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
    fn the_state_line_reads_a_missing_stamp() {
        assert!(state(b"/nonexistent", b"u", None).is_empty());
    }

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
