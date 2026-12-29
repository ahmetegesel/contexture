//! The rhythm's reader: the rhythm module's namespace holds one record for each copy (workspace
//! key `<name>`, extension key `<extension>/<name>`), and the compiled builtin authoring copy is
//! the fallback. The reader opens the rhythm namespace, decodes the records, resolves the
//! effective copy of a name (workspace in use above extension copies in extension name byte order
//! above the builtin), and answers the core's rhythm questions as data. The pure record shape,
//! text grammar, and resolution live in `ctx_core::rhythm_records`; this file is the store read
//! and the show-layout rendering.

use ctx_core::contract::{
    ReadCall, ReadFailed, ReadFailure, RhythmAnswer, RhythmCatalog, RhythmInForce, RhythmLine,
    RhythmOrigin as ContractRhythmOrigin, RhythmStep, RhythmText,
};
use ctx_core::rhythm_records::{
    effective_copies, effective_copy, key_matches, name_ok as core_name_ok, parse_rhythm_record,
    parse_rhythm_text, RhythmRecord,
};
use ctx_storage::sys::q;

use crate::store::Store;

const BUILTIN: &[(&[u8], &[u8])] = &[(
    b"authoring",
    include_bytes!("builtin_data/rhythm/authoring"),
)];

/// Whether a rhythm name is a letter or digit, then letters, digits, underscore, or dash.
pub fn name_ok(v: &[u8]) -> bool {
    core_name_ok(v)
}

/// Whether a gate is an uppercase letter, then uppercase letters, underscores, or plus.
pub fn gate_ok(g: &[u8]) -> bool {
    ctx_core::rhythm_records::gate_ok(g)
}

fn builtin_record(name: &[u8]) -> Option<RhythmRecord> {
    let (_, body) = BUILTIN.iter().find(|(n, _)| *n == name)?;
    let draft = parse_rhythm_text(body, name).ok()?;
    Some(RhythmRecord::from_draft(
        draft,
        ctx_core::rhythm_records::RhythmOrigin::Builtin,
        None,
    ))
}

fn module_present(root: &[u8]) -> bool {
    [
        b"/.contexture/modules/rhythm/module".as_slice(),
        b"/base/.contexture/modules/rhythm/module",
    ]
    .into_iter()
    .any(|p| ctx_storage::sys::is_file(&q(&[root, p])))
}

/// Every decoded rhythm record the rhythm namespace holds, sorted by key: a key the store lacks,
/// a malformed record, and a key that does not match its stored name are passed over; the key
/// itself says whether the copy is the workspace's (`<name>`) or an extension's
/// (`<extension>/<name>`). A failed listing or read is carried as its call and failure.
pub fn records(store: &Store) -> Result<Vec<RhythmRecord>, ReadFailure> {
    let rhythm = Store::open(
        store.opened(),
        store.edge(),
        ctx_core::rhythm_records::RHYTHM_NS,
    );
    let keys = match rhythm.list_checked(b"") {
        Ok(keys) => keys,
        // an absent rhythm module declares no namespace, so there are no rhythm records to read
        Err(f)
            if f.rc == 1
                && f.stderr
                    .windows(b"namespace 'rhythm' is declared by no module data file".len())
                    .any(|w| w == b"namespace 'rhythm' is declared by no module data file") =>
        {
            Vec::new()
        }
        Err(f) => {
            return Err(ReadFailure {
                call: ReadCall::List,
                failed: ReadFailed {
                    code: f.rc,
                    line: f.stderr,
                },
            })
        }
    };
    let refs: Vec<&[u8]> = keys.iter().map(Vec::as_slice).collect();
    let values = match rhythm.record_get_many(&refs) {
        Ok(values) => values,
        Err(f) => {
            return Err(ReadFailure {
                call: ReadCall::Get,
                failed: ReadFailed {
                    code: f.rc,
                    line: f.stderr,
                },
            })
        }
    };
    Ok(decode_records(keys, values))
}

/// Decode the listed keys' batched values in listed key order: a missing value, a malformed
/// record, and a key that does not match its stored name are passed over; the surviving records
/// are sorted by key.
fn decode_records(keys: Vec<Vec<u8>>, values: Vec<Option<Vec<u8>>>) -> Vec<RhythmRecord> {
    let mut out = Vec::new();
    for (key, value) in keys.into_iter().zip(values) {
        let Some(bytes) = value else {
            continue;
        };
        let Ok(rec) = parse_rhythm_record(&key, &bytes) else {
            continue;
        };
        if key_matches(&key, &rec) {
            out.push(rec);
        }
    }
    out.sort_by_key(|a| a.key());
    out
}

/// Whether the workspace has a rhythm source at all: its rhythm module manifest, or at least one
/// rhythm record in the rhythm namespace.
pub fn present(store: &Store) -> Result<bool, ReadFailure> {
    if module_present(store.root()) {
        return Ok(true);
    }
    Ok(!records(store)?.is_empty())
}

/// The show layout of one copy: today's text printed from its fields, then the generated stamp
/// hint line in the stamp flag's wording. Trailing newline included.
pub fn show_text(rec: &RhythmRecord) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"@rhythm ");
    out.extend_from_slice(&rec.name);
    out.push(b'\n');
    out.extend_from_slice(b"  use when: ");
    out.extend_from_slice(&rec.use_when);
    out.push(b'\n');
    out.extend_from_slice(b"  activation: ");
    out.extend_from_slice(rec.activation.as_bytes());
    out.push(b'\n');
    for (i, s) in rec.steps.iter().enumerate() {
        out.extend_from_slice(b"  ");
        out.extend_from_slice((i + 1).to_string().as_bytes());
        out.extend_from_slice(b". ");
        out.extend_from_slice(&s.gate);
        out.extend_from_slice(b": ");
        out.extend_from_slice(&s.outcome);
        out.push(b'\n');
    }
    for l in &rec.lines {
        out.extend_from_slice(b"  ");
        out.extend_from_slice(&l.name);
        out.extend_from_slice(b": ");
        out.extend_from_slice(&l.text);
        out.push(b'\n');
    }
    out.extend_from_slice(b"stamp: pass --rhythm=\"");
    out.extend_from_slice(&rec.name);
    out.extend_from_slice(
        b" <N> <GATE>\" on an act that writes into the unit (ctx rhythm current <unit> names the next gate)\n",
    );
    out
}

/// The effective copy of one name as a decoded record, none when no copy of the name is in
/// effect: the workspace in-use copy above an extension copy above the builtin.
pub fn effective(store: &Store, name: &[u8]) -> Result<Option<RhythmRecord>, ReadFailure> {
    let all = records(store)?;
    let builtin = builtin_record(name);
    Ok(effective_copy(&all, builtin.as_ref(), name))
}

/// The effective copy's show text: the workspace in use, else an extension copy in extension name
/// byte order, else the builtin authoring copy; absent when no copy of the name is in effect.
pub fn text(store: &Store, name: &[u8]) -> Result<RhythmText, ReadFailure> {
    match effective(store, name)? {
        Some(rec) => Ok(RhythmText::Text(show_text(&rec))),
        None => Ok(RhythmText::Missing),
    }
}

/// The loop's answer to the core's rhythm-in-force question: whether the workspace holds a rhythm
/// source at all, and, when a name is asked, that rhythm's declared name and steps or that the
/// name is not in force.
pub fn in_force(store: &Store, name: Option<&[u8]>) -> Result<RhythmInForce, ReadFailure> {
    let manifest = module_present(store.root());
    let Some(name) = name else {
        if manifest {
            return Ok(RhythmInForce::Present);
        }
        return Ok(if records(store)?.is_empty() {
            RhythmInForce::Absent
        } else {
            RhythmInForce::Present
        });
    };
    let all = records(store)?;
    if !manifest && all.is_empty() {
        return Ok(RhythmInForce::Absent);
    }
    Ok(match steps_in(&all, name) {
        RhythmAnswer::Steps { declared, steps } => RhythmInForce::Steps { declared, steps },
        RhythmAnswer::Missing => RhythmInForce::Missing,
    })
}

/// The loop's answer to the core's rhythm question: the effective rhythm's declared name and
/// steps numbered from one, or that no rhythm of that name is in force.
pub fn steps(store: &Store, name: &[u8]) -> Result<RhythmAnswer, ReadFailure> {
    let all = records(store)?;
    if !module_present(store.root()) && all.is_empty() {
        return Ok(RhythmAnswer::Missing);
    }
    Ok(steps_in(&all, name))
}

fn steps_in(all: &[RhythmRecord], name: &[u8]) -> RhythmAnswer {
    let builtin = builtin_record(name);
    let Some(rec) = effective_copy(all, builtin.as_ref(), name) else {
        return RhythmAnswer::Missing;
    };
    RhythmAnswer::Steps {
        declared: rec.name.clone(),
        steps: rec
            .steps
            .iter()
            .enumerate()
            .map(|(i, s)| RhythmStep {
                step: (i + 1) as u64,
                gate: s.gate.clone(),
                outcome: s.outcome.clone(),
            })
            .collect(),
    }
}

/// The list's catalog: every effective rhythm in list order with its origin, whether an
/// extension copy or the builtin copy sits under it, its `use when` and activation values.
pub fn catalog(store: &Store) -> Result<RhythmCatalog, ReadFailure> {
    let all = records(store)?;
    let builtin = builtin_record(b"authoring");
    let rhythms = effective_copies(&all, builtin.as_ref())
        .into_iter()
        .map(|c| {
            let origin = match c.record.origin {
                ctx_core::rhythm_records::RhythmOrigin::Workspace => {
                    ContractRhythmOrigin::Workspace
                }
                ctx_core::rhythm_records::RhythmOrigin::Extension => {
                    ContractRhythmOrigin::Extension
                }
                ctx_core::rhythm_records::RhythmOrigin::Builtin => ContractRhythmOrigin::Builtin,
            };
            RhythmLine {
                name: c.record.name.clone(),
                origin,
                extension_copy: c.extension_copy,
                builtin_copy: c.builtin_copy,
                use_when: c.record.use_when.clone(),
                activation: c.record.activation.as_bytes().to_vec(),
                defects: Vec::new(),
            }
        })
        .collect();
    Ok(RhythmCatalog { rhythms })
}

#[cfg(test)]
mod tests {
    use super::decode_records;
    use ctx_core::rhythm_records::{
        emit_rhythm_record, RhythmActivation, RhythmDraft, RhythmOrigin, RhythmRecord,
        RhythmStandingLine, RhythmStepDef,
    };

    fn record(name: &[u8], origin: RhythmOrigin, ext: Option<&[u8]>) -> Vec<u8> {
        let draft = RhythmDraft {
            name: name.to_vec(),
            use_when: b"a test trigger".to_vec(),
            activation: RhythmActivation::Propose,
            steps: vec![RhythmStepDef {
                gate: b"OPEN".to_vec(),
                outcome: b"open it".to_vec(),
            }],
            lines: vec![RhythmStandingLine {
                name: b"ground".to_vec(),
                text: b"the rules".to_vec(),
            }],
        };
        emit_rhythm_record(&RhythmRecord::from_draft(draft, origin, ext.map(Vec::from)))
            .expect("storable record")
    }

    #[test]
    fn decode_records_reads_listed_order_and_skips_missing_malformed_and_mismatched() {
        let weak = record(b"work", RhythmOrigin::Workspace, None);
        let extension = record(b"work", RhythmOrigin::Extension, Some(b"ext"));
        let other = record(b"other", RhythmOrigin::Workspace, None);
        let keys = vec![
            b"work".to_vec(),
            b"bad".to_vec(),
            b"ext/work".to_vec(),
            b"gone".to_vec(),
            b"renamed".to_vec(),
            b"other".to_vec(),
        ];
        let values = vec![
            Some(weak),
            Some(b"not a record\n".to_vec()),
            Some(extension),
            None,
            Some(record(b"other", RhythmOrigin::Workspace, None)),
            Some(other),
        ];
        let out = decode_records(keys, values);
        let got: Vec<Vec<u8>> = out.iter().map(|r| r.key()).collect();
        assert_eq!(
            got,
            vec![b"ext/work".to_vec(), b"other".to_vec(), b"work".to_vec()],
            "records are sorted by key and missing, malformed, and mismatched keys skipped"
        );
    }
}
