//! The rhythm rule in process: the list, the line naming the rhythm in force, and the stamp check
//! the unit and lane writes share. The grammar and the effective copy's reading live in the shared
//! loop, the one place that reads a workspace file; this module is the command line's side of the
//! rule, re-exporting the reader for the rhythm verbs and composing the lines they print.

pub use ctx_loop::rhythm::{
    all, body, builtin_present, extension_present, gate_ok, locate, name_ok, parse, present, read,
    roots, Origin, Parsed, Skips, Source,
};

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

/// vb_rhythm_ok: a RHYTHM value is `<name>` `<N>` `<GATE>`, a step and its gate of the named
/// rhythm; its next gate line, or the refusal printed rc 1.
///
/// # Errors
///
/// The refusal's rc 1, its line printed: a malformed stamp or a step the rhythm does not hold.
pub fn stamp_check(root: &[u8], value: &[u8]) -> Result<Vec<u8>, i32> {
    let fail = |text: Vec<u8>| -> Result<Vec<u8>, i32> {
        crate::emit::put(crate::emit::To::Err, &text);
        crate::emit::put(crate::emit::To::Err, b"\n");
        Err(1)
    };
    let words: Vec<&[u8]> = value
        .split(|&c| matches!(c, b' ' | b'\t' | b'\n'))
        .filter(|w| !w.is_empty())
        .collect();
    if words.len() != 3 {
        return fail(q(&[
            b"ERROR: RHYTHM malformed: ",
            value,
            b" (the shape: <name> <N> <GATE>)",
        ]));
    }
    let (name, step, gate) = (words[0], words[1], words[2]);
    if !name_ok(name) {
        return fail(q(&[b"ERROR: RHYTHM name malformed: ", name]));
    }
    if step.is_empty() || !step.iter().all(u8::is_ascii_digit) || step.iter().all(|&c| c == b'0') {
        return fail(q(&[b"ERROR: RHYTHM step malformed: ", step]));
    }
    if !gate_ok(gate) {
        return fail(q(&[b"ERROR: RHYTHM gate malformed: ", gate]));
    }
    let found = if present(root) {
        locate(root, name)
    } else {
        None
    };
    let Some((source, _, _)) = found else {
        return fail(q(&[
            b"ERROR: no such rhythm: ",
            name,
            b" (ctx rhythm list names them)",
        ]));
    };
    let Some(text) = read(&source) else {
        return fail(q(&[
            b"ERROR: no such rhythm: ",
            name,
            b" (ctx rhythm list names them)",
        ]));
    };
    let p = parse(&text, name);
    if p.declared != name {
        return fail(q(&[
            b"ERROR: RHYTHM ",
            name,
            b" declares @rhythm ",
            &p.declared,
            b"; a rhythm's file name and its @rhythm line must agree",
        ]));
    }
    let want: u64 = String::from_utf8_lossy(step).parse().unwrap_or(0);
    let Some(i) = p.steps.iter().position(|(k, _, _)| *k == want) else {
        return fail(q(&[b"ERROR: RHYTHM step ", step, b" not in ", name]));
    };
    if p.steps[i].1 != gate {
        return fail(q(&[
            b"ERROR: RHYTHM step ",
            step,
            b" of ",
            name,
            b" reads ",
            &p.steps[i].1,
            b", not ",
            gate,
        ]));
    }
    if i + 1 == p.steps.len() {
        return Ok(q(&[
            b"rhythm: ",
            name,
            b" at ",
            step,
            b" ",
            gate,
            b", its last gate",
        ]));
    }
    let next = p.steps[i + 1].0.to_string();
    let mut line = q(&[
        b"rhythm: ",
        name,
        b" at ",
        step,
        b" ",
        gate,
        b"; next gate: ",
        next.as_bytes(),
        b" ",
        &p.steps[i + 1].1,
    ]);
    if !p.steps[i + 1].2.is_empty() {
        line.extend_from_slice(&q(&[b": ", &p.steps[i + 1].2]));
    }
    Ok(line)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_state_line_reads_a_missing_stamp() {
        assert!(state(b"/nonexistent", b"u", None).is_empty());
    }
}
