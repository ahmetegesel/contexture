//! Family three stubs: the wait's on, arrived, let-go, and update, filled by F3-core.

use crate::contract::{Answer, Decision, Function};
use crate::unit_records::not_built;

/// Decide `ctx unit wait on`.
pub fn decide_wait_on() -> Decision {
    not_built(Function::RecordWaitOn)
}

/// Answer `ctx unit wait on` after its landing.
pub fn answer_wait_on() -> Option<Answer> {
    None
}

/// Decide `ctx unit wait arrived`.
pub fn decide_wait_arrived() -> Decision {
    not_built(Function::RecordWaitArrived)
}

/// Answer `ctx unit wait arrived` after its landing.
pub fn answer_wait_arrived() -> Option<Answer> {
    None
}

/// Decide `ctx unit wait let-go`.
pub fn decide_wait_let_go() -> Decision {
    not_built(Function::RecordWaitLetGo)
}

/// Answer `ctx unit wait let-go` after its landing.
pub fn answer_wait_let_go() -> Option<Answer> {
    None
}

/// Decide `ctx unit wait update`.
pub fn decide_wait_update() -> Decision {
    not_built(Function::RecordWaitUpdate)
}

/// Answer `ctx unit wait update` after its landing.
pub fn answer_wait_update() -> Option<Answer> {
    None
}
