//! The lane functions' door: the get verb's lane artifact answered from the same pure core and
//! shared loop as the command line. The door keeps today's argument reading and the answer
//! bytes, and tells no hook because the data program never did; the loop's door policy lands a
//! caller-supplied address unchecked.

use ctx_core::contract::{Function, RefusalKind, ERR_INVALID_ARGUMENT};
use ctx_core::job::{Caller, Job, LaneGet};
use ctx_loop::run::Loop;
use ctx_loop::store::{Fail, Store};

use crate::door;

pub use crate::door::Answered;

/// lane.get's answer, or the refusal today's record engine printed.
///
/// # Errors
///
/// Returns [`Fail`] for an argument check of the door, a refusal of the core, a storage read or
/// the turn failing, or a landing the storage refused; its stderr bytes are the caller's contract.
pub fn get_call(store: Store, unit: &[u8], args: &[Vec<u8>]) -> Result<Answered, Fail> {
    // today's dispatch: lane.get takes the unit, the lane, and one argument, at most
    if args.len() >= 3 {
        return Err(door::refuse(
            Function::LaneGet,
            ERR_INVALID_ARGUMENT,
            RefusalKind::UnexpectedArgument {
                argument: args[2].clone(),
            },
        ));
    }
    if unit.is_empty() {
        return Err(door::refuse(
            Function::LaneGet,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MissingUnit,
        ));
    }
    let lane = args.first().cloned().unwrap_or_default();
    if lane.is_empty() {
        return Err(door::refuse(
            Function::LaneGet,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MissingLane,
        ));
    }
    let art = args.get(1).cloned().unwrap_or_default();
    let job = Job::LaneGet(LaneGet {
        caller: Caller::default(),
        unit: unit.to_vec(),
        lane,
        art,
    });
    door::arm();
    let outcome = Loop::door(store, std::process::id()).run(&job);
    door::result(outcome, b"lane.get")
}
