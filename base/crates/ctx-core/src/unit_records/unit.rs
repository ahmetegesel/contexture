//! Family one stubs: the unit's begin, close, reopen, and update, filled by F1-core.

use crate::contract::{Answer, Decision, Function};
use crate::unit_records::not_built;

/// Decide `ctx unit begin`.
pub fn decide_unit_begin() -> Decision {
    not_built(Function::RecordUnitBegin)
}

/// Answer `ctx unit begin` after its landing.
pub fn answer_unit_begin() -> Option<Answer> {
    None
}

/// Decide `ctx unit close`.
pub fn decide_unit_close() -> Decision {
    not_built(Function::RecordUnitClose)
}

/// Answer `ctx unit close` after its landing.
pub fn answer_unit_close() -> Option<Answer> {
    None
}

/// Decide `ctx unit reopen`.
pub fn decide_unit_reopen() -> Decision {
    not_built(Function::RecordUnitReopen)
}

/// Answer `ctx unit reopen` after its landing.
pub fn answer_unit_reopen() -> Option<Answer> {
    None
}

/// Decide `ctx unit update`.
pub fn decide_unit_update() -> Decision {
    not_built(Function::RecordUnitUpdate)
}

/// Answer `ctx unit update` after its landing.
pub fn answer_unit_update() -> Option<Answer> {
    None
}
