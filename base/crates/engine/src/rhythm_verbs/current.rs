//! ctx rhythm current: the line naming the rhythm in force in a unit and its next gate, read
//! from the unit's last stamped entry in record order.

use std::collections::HashMap;
use std::io::Write;

use crate::rhythm;
use crate::unit_verbs::wire::{self, line, out};

pub fn run(inputs: &crate::inputs::Inputs, args: &[Vec<u8>]) -> i32 {
    let root = &inputs.root[..];
    let [unit] = args else {
        line(b"Usage: ctx rhythm current <unit>");
        line(b"help: ctx rhythm help");
        return 1;
    };
    if !wire::slug_ok(unit) {
        line(&wire::cat(&[
            b"rhythm current: error: malformed unit '",
            unit,
            b"' (ERR_INVALID_ARGUMENT)",
        ]));
        return 1;
    }
    let job = ctx_core::job::Job::EntryList(ctx_core::job::EntryList {
        caller: ctx_core::job::Caller::default(),
        unit: unit.clone(),
        filters: Vec::new(),
    });
    let a = crate::unit_verbs::entry::call(inputs, &job);
    if a.rc != 0 {
        return wire::through(&a);
    }
    let (slug, stamp) = last_stamp(&a.out);
    let text = if slug.is_empty() {
        rhythm::state(root, unit, None)
    } else {
        rhythm::state(root, unit, Some((&slug, &stamp)))
    };
    out(&text);
    let _ = std::io::stderr().write_all(&a.err);
    0
}

/// The slug and rhythm stamp of the last entry carrying a rhythm, as the script read them from
/// the entry listing.
fn last_stamp(answer: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let Ok(flat) = ctx_storage::json::flatten(answer) else {
        return (Vec::new(), Vec::new());
    };
    let mut slugs: HashMap<usize, Vec<u8>> = HashMap::new();
    let mut stamps: HashMap<usize, Vec<u8>> = HashMap::new();
    for line in flat.split(|&c| c == b'\n') {
        let Some(eq) = line.iter().position(|&c| c == b'=') else {
            continue;
        };
        let Some(rest) = line[..eq].strip_prefix(b"entries.") else {
            continue;
        };
        let Some(dot) = rest.iter().position(|&c| c == b'.') else {
            continue;
        };
        let Ok(i) = String::from_utf8_lossy(&rest[..dot]).parse::<usize>() else {
            continue;
        };
        let value = ctx_storage::records::unesc(&line[eq + 1..]);
        match &rest[dot + 1..] {
            b"slug" => {
                slugs.insert(i, value);
            }
            b"rhythm" => {
                stamps.insert(i, value);
            }
            _ => {}
        }
    }
    let Some(last) = stamps.keys().max().copied() else {
        return (Vec::new(), Vec::new());
    };
    (
        slugs.get(&last).cloned().unwrap_or_default(),
        stamps.get(&last).cloned().unwrap_or_default(),
    )
}
