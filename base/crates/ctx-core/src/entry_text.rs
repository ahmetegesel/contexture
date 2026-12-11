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

/// An objective's receipt: `objective reworded from "<old>" to "<new>"`.
pub fn objective_what(previous: &[u8], objective: &[u8]) -> Vec<u8> {
    q_join(&[OBJECTIVE_RECEIPT, previous, b"\" to \"", objective, b"\""])
}

/// The opening of an objective's receipt, the test a live one is found by.
pub const OBJECTIVE_RECEIPT: &[u8] = b"objective reworded from \"";

/// The reason a later rewording closes an earlier objective receipt with.
pub fn reworded_again() -> Vec<u8> {
    b"reworded again".to_vec()
}

/// A fresh unit's A1 attention: the objective and the version-control branch line.
pub fn fresh_unit_attention(objective: &[u8], branch: &[u8]) -> Vec<u8> {
    q_join(&[b"fresh unit; objective: ", objective, b"; git: ", branch])
}

/// A transfer pointer's WHAT: `moved to unit <target>: <the selector parts, joined by '; '>`.
pub fn transfer_what(target: &[u8], parts: &[Vec<u8>]) -> Vec<u8> {
    q_join(&[
        b"moved to unit ",
        target,
        b": ",
        &crate::model::c_join(parts, b"; "),
    ])
}

/// A transfer pointer's closer reason: `moved to unit <target>`.
pub fn transfer_reason(target: &[u8]) -> Vec<u8> {
    q_join(&[b"moved to unit ", target])
}
