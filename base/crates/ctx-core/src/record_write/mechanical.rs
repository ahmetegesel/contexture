//! The mechanical fields every record carries and the pure rules that fill them: `_born`,
//! `_changed`, `_change`, and `_version`. A record is born with one version and the clock's one
//! reading; a write that changes it keeps its birth, raises the change time and the version, and
//! records how it changed. Equality is judged on the declared fields and the built-in `ref` lines
//! alone before any mechanical field is rewritten: a write whose content is equal lands nothing
//! whatever how it names, so the stored bytes, the version, and the record's mark stand and no
//! trace is left. The stored order is the declaration's fields,
//! then the built-in `ref` lines, then the four mechanical fields in their fixed order; an
//! unknown migrated time is omitted from the stored text and never invented.

use crate::store_text::{Field, Record, Shape};

/// The birth time field.
pub const BORN: &[u8] = b"_born";
/// The last change time field.
pub const CHANGED: &[u8] = b"_changed";
/// The last change's how field.
pub const CHANGE: &[u8] = b"_change";
/// The record's version field.
pub const VERSION: &[u8] = b"_version";
/// The built-in reference list's field name.
pub const REF: &[u8] = b"ref";
/// The four mechanical fields in their stored order.
pub const MECHANICAL: [&[u8]; 4] = [BORN, CHANGED, CHANGE, VERSION];

/// How a write changed a record: a correction that is right, a correction that was wrong, or a
/// write that said nothing about how.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Changed,
    Wrong,
    NotSaid,
}

impl Change {
    /// The field's stored word.
    pub fn as_bytes(self) -> &'static [u8] {
        match self {
            Change::Changed => b"changed",
            Change::Wrong => b"wrong",
            Change::NotSaid => b"not_said",
        }
    }

    /// The change a stored `_change` value names, none when the value is not one of the three.
    pub fn parse(v: &[u8]) -> Option<Change> {
        match v {
            b"changed" => Some(Change::Changed),
            b"wrong" => Some(Change::Wrong),
            b"not_said" => Some(Change::NotSaid),
            _ => None,
        }
    }
}

/// Whether a record field name is one of the four mechanical names, the only underscore-leading
/// names the record grammar admits.
pub fn is_mechanical(name: &[u8]) -> bool {
    MECHANICAL.contains(&name)
}

/// The stored field order: the declaration's field names, then the built-in `ref` line, then the
/// four mechanical fields in their fixed order. A name already present is not repeated.
pub fn stored_order(declared: &[Vec<u8>]) -> Vec<Vec<u8>> {
    let mut out = declared.to_vec();
    if !out.iter().any(|n| n == REF) {
        out.push(REF.to_vec());
    }
    for name in MECHANICAL {
        if !out.iter().any(|n| n == name) {
            out.push(name.to_vec());
        }
    }
    out
}

/// The record emitted in its stored order.
pub fn emit(record: &Record, declared: &[Vec<u8>]) -> Vec<u8> {
    let ref_declared = declared.iter().any(|n| n == REF);
    record.emit_stored(declared, ref_declared)
}

fn set_line(record: &mut Record, name: &[u8], value: &[u8]) {
    match record.field_mut(name) {
        Some(f) => {
            f.shape = Shape::Line;
            f.values = vec![value.to_vec()];
            f.body.clear();
        }
        None => record.fields.push(Field::line(name, vec![value.to_vec()])),
    }
}

fn strip_mechanical(record: &mut Record) {
    record.fields.retain(|f| !is_mechanical(&f.name));
}

/// The record's version, the decimal number it carries; a record with no version yet reads as
/// version one, the version a migrated record carries when its old text had none.
pub fn version_of(record: &Record) -> u64 {
    let raw = record.value(VERSION);
    std::str::from_utf8(&raw)
        .ok()
        .and_then(|s| s.parse::<u64>().ok())
        .filter(|n| *n >= 1)
        .unwrap_or(1)
}

/// The record's current `_change`, when it carries one of the three words.
pub fn current_change(record: &Record) -> Option<Change> {
    Change::parse(&record.value(CHANGE))
}

/// Fill a new record's mechanical fields from the clock's one reading: born and changed at the
/// same instant, `_change` not said, version one. Any mechanical field already present is
/// replaced.
pub fn fill_birth(record: &mut Record, now: &[u8]) {
    fill_birth_at(record, now, 1);
}

/// Fill a new record's mechanical fields with the version the name's history continues at: a
/// freed name written again is born at the version after its last one, so its earlier traces
/// stay and none is overwritten. The birth and change times are the clock's one reading and
/// `_change` is `not_said`.
pub fn fill_birth_at(record: &mut Record, now: &[u8], version: u64) {
    strip_mechanical(record);
    set_line(record, BORN, now);
    set_line(record, CHANGED, now);
    set_line(record, CHANGE, Change::NotSaid.as_bytes());
    set_line(record, VERSION, version.to_string().as_bytes());
}

/// Fill a migrated record's mechanical fields: an unknown birth and change time are omitted,
/// `_change` is `not_said`, and `_version` is one, with no invented clock reading.
pub fn fill_migrated(record: &mut Record) {
    strip_mechanical(record);
    set_line(record, CHANGE, Change::NotSaid.as_bytes());
    set_line(record, VERSION, b"1");
}

/// Fill a changed record's mechanical fields: born is kept (and stays omitted when it was
/// unknown), changed takes the clock's reading, change takes how, and the version rises by one.
pub fn fill_change(record: &mut Record, now: &[u8], how: Change) {
    set_line(record, CHANGED, now);
    set_line(record, CHANGE, how.as_bytes());
    let next = version_of(record).saturating_add(1);
    set_line(record, VERSION, next.to_string().as_bytes());
}

fn same_field(a: &Field, b: &Field) -> bool {
    a.name == b.name && a.shape == b.shape && a.values == b.values && a.body == b.body
}

fn content_fields(record: &Record) -> Vec<&Field> {
    record
        .fields
        .iter()
        .filter(|f| !is_mechanical(&f.name))
        .collect()
}

/// Whether the proposed record equals the old record's content before any mechanical field is
/// rewritten: the declared fields and the built-in `ref` lines must match. An explicit how never
/// makes equal content a change: a write that would move only the record's mark is no change.
pub fn content_equal(old: &Record, new: &Record, _how: Option<Change>) -> bool {
    let a = content_fields(old);
    let b = content_fields(new);
    if a.len() != b.len() {
        return false;
    }
    a.iter().all(|f| b.iter().any(|g| same_field(f, g)))
}

/// The result of a change: none when the content is equal (the old bytes stand, the record's mark
/// is not moved, the version does not rise, and no trace is left), otherwise the proposed content
/// with its mechanical fields filled: the old birth kept or omitted when unknown, the change time
/// and how set, and the version raised from the old record's version.
pub fn changed(old: &Record, new: &Record, how: Option<Change>, now: &[u8]) -> Option<Record> {
    if content_equal(old, new, how) {
        return None;
    }
    let mut out = new.clone();
    strip_mechanical(&mut out);
    if let Some(born) = old.field(BORN) {
        out.fields.push(born.clone());
    }
    set_line(&mut out, VERSION, version_of(old).to_string().as_bytes());
    fill_change(&mut out, now, how.unwrap_or(Change::NotSaid));
    Some(out)
}
