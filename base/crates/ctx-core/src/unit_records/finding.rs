//! Family three stubs: the finding's settle, replace, withdraw, and update, filled by F3-core.

use crate::contract::{Answer, Decision, Function};
use crate::unit_records::not_built;

/// Decide `ctx unit finding settle`.
pub fn decide_finding_settle() -> Decision {
    not_built(Function::RecordFindingSettle)
}

/// Answer `ctx unit finding settle` after its landing.
pub fn answer_finding_settle() -> Option<Answer> {
    None
}

/// Decide `ctx unit finding replace`.
pub fn decide_finding_replace() -> Decision {
    not_built(Function::RecordFindingReplace)
}

/// Answer `ctx unit finding replace` after its landing.
pub fn answer_finding_replace() -> Option<Answer> {
    None
}

/// Decide `ctx unit finding withdraw`.
pub fn decide_finding_withdraw() -> Decision {
    not_built(Function::RecordFindingWithdraw)
}

/// Answer `ctx unit finding withdraw` after its landing.
pub fn answer_finding_withdraw() -> Option<Answer> {
    None
}

/// Decide `ctx unit finding update`.
pub fn decide_finding_update() -> Decision {
    not_built(Function::RecordFindingUpdate)
}

/// Answer `ctx unit finding update` after its landing.
pub fn answer_finding_update() -> Option<Answer> {
    None
}
