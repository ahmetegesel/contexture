//! The rhythm's reader: the rhythm module's namespace holds one record for each copy (workspace
//! key `<name>`, extension key `<extension>/<name>`), and the compiled builtin authoring copy is
//! the fallback. The reader opens the rhythm namespace, decodes the records, resolves the
//! effective copy of a name (workspace in use above extension copies in extension name byte order
//! above the builtin), and answers the core's rhythm questions as data. The pure record shape,
//! text grammar, and resolution live in `ctx_core::rhythm_records`; this file is the store read
//! and the show-layout rendering.

use ctx_core::contract::{
    RhythmAnswer, RhythmCatalog, RhythmInForce, RhythmLine, RhythmOrigin as ContractRhythmOrigin,
    RhythmStep, RhythmText,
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
/// (`<extension>/<name>`).
pub fn records(store: &Store) -> Vec<RhythmRecord> {
    let rhythm = Store::open(
        store.opened(),
        store.edge(),
        ctx_core::rhythm_records::RHYTHM_NS,
    );
    let Ok(keys) = rhythm.list_checked(b"") else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for key in keys {
        let Ok(Some(bytes)) = rhythm.record_get(&key) else {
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
pub fn present(store: &Store) -> bool {
    module_present(store.root()) || !records(store).is_empty()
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
pub fn effective(store: &Store, name: &[u8]) -> Option<RhythmRecord> {
    let all = records(store);
    let builtin = builtin_record(name);
    effective_copy(&all, builtin.as_ref(), name)
}

/// The effective copy's show text: the workspace in use, else an extension copy in extension name
/// byte order, else the builtin authoring copy; absent when no copy of the name is in effect.
pub fn text(store: &Store, name: &[u8]) -> RhythmText {
    match effective(store, name) {
        Some(rec) => RhythmText::Text(show_text(&rec)),
        None => RhythmText::Missing,
    }
}

/// The loop's answer to the core's rhythm-in-force question: whether the workspace holds a rhythm
/// source at all, and, when a name is asked, that rhythm's declared name and steps or that the
/// name is not in force.
pub fn in_force(store: &Store, name: Option<&[u8]>) -> RhythmInForce {
    if !present(store) {
        return RhythmInForce::Absent;
    }
    let Some(name) = name else {
        return RhythmInForce::Present;
    };
    match steps(store, name) {
        RhythmAnswer::Steps { declared, steps } => RhythmInForce::Steps { declared, steps },
        RhythmAnswer::Missing => RhythmInForce::Missing,
    }
}

/// The loop's answer to the core's rhythm question: the effective rhythm's declared name and
/// steps numbered from one, or that no rhythm of that name is in force.
pub fn steps(store: &Store, name: &[u8]) -> RhythmAnswer {
    if !present(store) {
        return RhythmAnswer::Missing;
    }
    let all = records(store);
    let builtin = builtin_record(name);
    let Some(rec) = effective_copy(&all, builtin.as_ref(), name) else {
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
pub fn catalog(store: &Store) -> RhythmCatalog {
    let all = records(store);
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
    RhythmCatalog { rhythms }
}
