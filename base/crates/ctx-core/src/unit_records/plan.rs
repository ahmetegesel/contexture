//! Family one stubs: `ctx unit plan add` and `ctx unit plan tick`, filled by F1-core.

use crate::contract::{Answer, Decision, Function};
use crate::unit_records::not_built;

/// Decide `ctx unit plan add`.
pub fn decide_plan_add() -> Decision {
    not_built(Function::RecordPlanAdd)
}

/// Answer `ctx unit plan add` after its landing.
pub fn answer_plan_add() -> Option<Answer> {
    None
}

/// Decide `ctx unit plan tick`.
pub fn decide_plan_tick() -> Decision {
    not_built(Function::RecordPlanTick)
}

/// Answer `ctx unit plan tick` after its landing.
pub fn answer_plan_tick() -> Option<Answer> {
    None
}
