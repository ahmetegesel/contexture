//! The text the core writes into the record's entries: a receipt's WHAT, the default reason a
//! dropped task carries, and a fresh unit's anchor attention. Stored text, the same in every app;
//! one of the core's three named homes for composed bytes, beside the document model and the wire.

use crate::text::q_join;

/// A completed task's receipt: `backlog/<slug>: DONE (<evidence>)`.
pub fn completed_what(slug: &[u8], evidence: &[u8]) -> Vec<u8> {
    q_join(&[b"backlog/", slug, b": DONE (", evidence, b")"])
}

/// A dropped task's receipt: `backlog/<slug>: DROPPED (<reason>)`.
pub fn dropped_what(slug: &[u8], reason: &[u8]) -> Vec<u8> {
    q_join(&[b"backlog/", slug, b": DROPPED (", reason, b")"])
}

/// The reason a drop carries when the job names none.
pub fn default_drop_reason() -> Vec<u8> {
    b"task dropped".to_vec()
}

/// A fresh unit's A1 attention: the objective and the version-control branch line.
pub fn fresh_unit_attention(objective: &[u8], branch: &[u8]) -> Vec<u8> {
    q_join(&[b"fresh unit; objective: ", objective, b"; git: ", branch])
}
