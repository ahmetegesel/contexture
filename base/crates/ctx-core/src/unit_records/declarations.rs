//! The declarations of ctx's own unit and rhythm containers as pure constructors: the eight unit
//! module containers (`unit`, `scope`, `note`, `wait`, `finding`, `entry`, `lane`, `journal`),
//! each carrying `remove: "never"`, and the rhythm module's one container `rhythm`. Each
//! declaration is a record with its mechanical fields filled at the birth time handed in.

use crate::record_write::declaration::DeclarationRecord;
use crate::store_text::Field;
use crate::wire::unit_decl;

fn mechanical(now: &[u8]) -> Vec<Field> {
    vec![
        Field::line(b"_born", vec![now.to_vec()]),
        Field::line(b"_changed", vec![now.to_vec()]),
        Field::line(b"_change", vec![b"not_said".to_vec()]),
        Field::line(b"_version", vec![b"1".to_vec()]),
    ]
}

fn record(
    parent: &[u8],
    name: &[u8],
    description: &[u8],
    minting: &[u8],
    fields: Vec<Vec<u8>>,
    moves: Vec<Vec<u8>>,
    now: &[u8],
) -> DeclarationRecord {
    DeclarationRecord::new(b"unit", parent, name, description, minting)
        .with_fields(fields)
        .with_moves(moves)
        .with_remove_never()
        .with_mechanical(mechanical(now))
}

/// The declaration record of the `unit` container (`_decl/unit`).
pub fn unit_declaration(now: &[u8]) -> DeclarationRecord {
    record(
        b"",
        b"unit",
        unit_decl::UNIT_DESCRIPTION,
        b"given",
        unit_decl::unit_fields(),
        unit_decl::unit_moves(),
        now,
    )
}

/// The declaration record of the `scope` container (`_decl/unit/scope`).
pub fn scope_declaration(now: &[u8]) -> DeclarationRecord {
    record(
        b"unit",
        b"scope",
        unit_decl::SCOPE_DESCRIPTION,
        b"given",
        unit_decl::scope_fields(),
        unit_decl::scope_moves(),
        now,
    )
}

/// The declaration record of the `note` container (`_decl/unit/note`).
pub fn note_declaration(now: &[u8]) -> DeclarationRecord {
    record(
        b"unit",
        b"note",
        unit_decl::NOTE_DESCRIPTION,
        b"generated",
        unit_decl::note_fields(),
        unit_decl::note_moves(),
        now,
    )
}

/// The declaration record of the `wait` container (`_decl/unit/wait`).
pub fn wait_declaration(now: &[u8]) -> DeclarationRecord {
    record(
        b"unit",
        b"wait",
        unit_decl::WAIT_DESCRIPTION,
        b"generated",
        unit_decl::wait_fields(),
        unit_decl::wait_moves(),
        now,
    )
}

/// The declaration record of the `finding` container (`_decl/unit/finding`).
pub fn finding_declaration(now: &[u8]) -> DeclarationRecord {
    record(
        b"unit",
        b"finding",
        unit_decl::FINDING_DESCRIPTION,
        b"given",
        unit_decl::finding_fields(),
        unit_decl::finding_moves(),
        now,
    )
}

/// The declaration record of the `entry` container (`_decl/unit/entry`).
pub fn entry_declaration(now: &[u8]) -> DeclarationRecord {
    record(
        b"unit",
        b"entry",
        unit_decl::ENTRY_DESCRIPTION,
        b"given",
        unit_decl::entry_fields(),
        unit_decl::entry_moves(),
        now,
    )
}

/// The declaration record of the `lane` container (`_decl/unit/lane`).
pub fn lane_declaration(now: &[u8]) -> DeclarationRecord {
    record(
        b"unit",
        b"lane",
        unit_decl::LANE_DESCRIPTION,
        b"given",
        unit_decl::lane_fields(),
        Vec::new(),
        now,
    )
}

/// The declaration record of the `journal` container (`_decl/unit/lane/journal`).
pub fn journal_declaration(now: &[u8]) -> DeclarationRecord {
    record(
        b"unit/lane",
        b"journal",
        unit_decl::JOURNAL_DESCRIPTION,
        b"given",
        unit_decl::journal_fields(),
        Vec::new(),
        now,
    )
}

/// The eight unit module container declarations in their stored order, each with `remove: never`.
pub fn unit_declarations(now: &[u8]) -> Vec<DeclarationRecord> {
    vec![
        unit_declaration(now),
        scope_declaration(now),
        note_declaration(now),
        wait_declaration(now),
        finding_declaration(now),
        entry_declaration(now),
        lane_declaration(now),
        journal_declaration(now),
    ]
}

/// The rhythm module's one container declaration (`_decl/rhythm` in the rhythm namespace).
pub fn rhythm_declaration(now: &[u8]) -> DeclarationRecord {
    DeclarationRecord::new(
        b"rhythm",
        b"",
        b"rhythm",
        unit_decl::RHYTHM_DESCRIPTION,
        b"given",
    )
    .with_fields(unit_decl::rhythm_fields())
    .with_moves(unit_decl::rhythm_moves())
    .with_remove_never()
    .with_mechanical(mechanical(now))
}
