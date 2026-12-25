//! Family four stubs: the lane's delegate, record, and report, filled by F4-core-lane; the pinned
//! stored-form encodings of its brief and report live in `unit_records` mod.rs.

use crate::contract::{Answer, Decision, Function};
use crate::unit_records::not_built;

/// Decide `ctx unit lane delegate`.
pub fn decide_lane_delegate() -> Decision {
    not_built(Function::RecordLaneDelegate)
}

/// Answer `ctx unit lane delegate` after its landing.
pub fn answer_lane_delegate() -> Option<Answer> {
    None
}

/// Decide `ctx unit lane record`.
pub fn decide_lane_record() -> Decision {
    not_built(Function::RecordLaneRecord)
}

/// Answer `ctx unit lane record` after its landing.
pub fn answer_lane_record() -> Option<Answer> {
    None
}

/// Decide `ctx unit lane report`.
pub fn decide_lane_report() -> Decision {
    not_built(Function::RecordLaneReport)
}

/// Answer `ctx unit lane report` after its landing.
pub fn answer_lane_report() -> Option<Answer> {
    None
}
