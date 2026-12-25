//! Family four stubs: the rhythm module's write and remove, filled by R0 and F4-rhythm-engine;
//! the rhythm declaration constructor lives in `unit_records::declarations`.

use crate::contract::{Answer, Decision, Function};
use crate::unit_records::not_built;

/// Decide `ctx rhythm write`.
pub fn decide_rhythm_write() -> Decision {
    not_built(Function::RecordRhythmWrite)
}

/// Answer `ctx rhythm write` after its landing.
pub fn answer_rhythm_write() -> Option<Answer> {
    None
}

/// Decide `ctx rhythm remove`.
pub fn decide_rhythm_remove() -> Decision {
    not_built(Function::RecordRhythmRemove)
}

/// Answer `ctx rhythm remove` after its landing.
pub fn answer_rhythm_remove() -> Option<Answer> {
    None
}
