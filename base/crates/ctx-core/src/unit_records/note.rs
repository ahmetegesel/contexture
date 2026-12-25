//! Family three stubs: the note's add, let-go, and update, filled by F3-core.

use crate::contract::{Answer, Decision, Function};
use crate::unit_records::not_built;

/// Decide `ctx unit note add`.
pub fn decide_note_add() -> Decision {
    not_built(Function::RecordNoteAdd)
}

/// Answer `ctx unit note add` after its landing.
pub fn answer_note_add() -> Option<Answer> {
    None
}

/// Decide `ctx unit note let-go`.
pub fn decide_note_let_go() -> Decision {
    not_built(Function::RecordNoteLetGo)
}

/// Answer `ctx unit note let-go` after its landing.
pub fn answer_note_let_go() -> Option<Answer> {
    None
}

/// Decide `ctx unit note update`.
pub fn decide_note_update() -> Decision {
    not_built(Function::RecordNoteUpdate)
}

/// Answer `ctx unit note update` after its landing.
pub fn answer_note_update() -> Option<Answer> {
    None
}
