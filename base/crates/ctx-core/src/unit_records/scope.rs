//! Family one stubs: the scope's begin, turn-to, park, conclude, drop, reopen, and update, filled
//! by F1-core.

use crate::contract::{Answer, Decision, Function};
use crate::unit_records::not_built;

/// Decide `ctx unit scope begin`.
pub fn decide_scope_begin() -> Decision {
    not_built(Function::RecordScopeBegin)
}

/// Answer `ctx unit scope begin` after its landing.
pub fn answer_scope_begin() -> Option<Answer> {
    None
}

/// Decide `ctx unit scope turn-to`.
pub fn decide_scope_turn_to() -> Decision {
    not_built(Function::RecordScopeTurnTo)
}

/// Answer `ctx unit scope turn-to` after its landing.
pub fn answer_scope_turn_to() -> Option<Answer> {
    None
}

/// Decide `ctx unit scope park`.
pub fn decide_scope_park() -> Decision {
    not_built(Function::RecordScopePark)
}

/// Answer `ctx unit scope park` after its landing.
pub fn answer_scope_park() -> Option<Answer> {
    None
}

/// Decide `ctx unit scope conclude`.
pub fn decide_scope_conclude() -> Decision {
    not_built(Function::RecordScopeConclude)
}

/// Answer `ctx unit scope conclude` after its landing.
pub fn answer_scope_conclude() -> Option<Answer> {
    None
}

/// Decide `ctx unit scope drop`.
pub fn decide_scope_drop() -> Decision {
    not_built(Function::RecordScopeDrop)
}

/// Answer `ctx unit scope drop` after its landing.
pub fn answer_scope_drop() -> Option<Answer> {
    None
}

/// Decide `ctx unit scope reopen`.
pub fn decide_scope_reopen() -> Decision {
    not_built(Function::RecordScopeReopen)
}

/// Answer `ctx unit scope reopen` after its landing.
pub fn answer_scope_reopen() -> Option<Answer> {
    None
}

/// Decide `ctx unit scope update`.
pub fn decide_scope_update() -> Decision {
    not_built(Function::RecordScopeUpdate)
}

/// Answer `ctx unit scope update` after its landing.
pub fn answer_scope_update() -> Option<Answer> {
    None
}
