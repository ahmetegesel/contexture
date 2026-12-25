//! Family three stubs: the reads load, get, history, refers, events, search, and check, filled by
//! F1-load-core and F3-core.

use crate::contract::{Answer, Decision, Function};
use crate::unit_records::not_built;

/// Decide `ctx unit load`.
pub fn decide_load() -> Decision {
    not_built(Function::RecordLoad)
}

/// Answer `ctx unit load` after its landing.
pub fn answer_load() -> Option<Answer> {
    None
}

/// Decide `ctx unit get`.
pub fn decide_get() -> Decision {
    not_built(Function::RecordGet)
}

/// Answer `ctx unit get` after its landing.
pub fn answer_get() -> Option<Answer> {
    None
}

/// Decide `ctx unit history`.
pub fn decide_history() -> Decision {
    not_built(Function::RecordHistory)
}

/// Answer `ctx unit history` after its landing.
pub fn answer_history() -> Option<Answer> {
    None
}

/// Decide `ctx unit refers`.
pub fn decide_refers() -> Decision {
    not_built(Function::RecordRefers)
}

/// Answer `ctx unit refers` after its landing.
pub fn answer_refers() -> Option<Answer> {
    None
}

/// Decide `ctx unit events`.
pub fn decide_events() -> Decision {
    not_built(Function::RecordEvents)
}

/// Answer `ctx unit events` after its landing.
pub fn answer_events() -> Option<Answer> {
    None
}

/// Decide `ctx unit search`.
pub fn decide_search() -> Decision {
    not_built(Function::RecordSearch)
}

/// Answer `ctx unit search` after its landing.
pub fn answer_search() -> Option<Answer> {
    None
}

/// Decide `ctx unit check`.
pub fn decide_check() -> Decision {
    not_built(Function::RecordCheck)
}

/// Answer `ctx unit check` after its landing.
pub fn answer_check() -> Option<Answer> {
    None
}
