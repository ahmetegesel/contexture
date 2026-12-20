//! The lane functions' door: create, record, write_report, and the get verb's lane artifact
//! answered from the same pure core and shared loop as the command line. The door keeps today's
//! argument reading and the answer bytes, and tells no hook because the data program never did;
//! the loop's door policy lands a caller-supplied address unchecked, so lane create stores its
//! recipe byte for byte and lane record's raw refs list is shape-checked but never asked of an
//! owner.

use std::collections::HashMap;

use ctx_core::contract::{ident_valid, Function, RefusalKind, ERR_INVALID_ARGUMENT};
use ctx_core::job::{
    Caller, Job, LaneCreate, LaneGet, LaneRecord, LaneSource, LaneWriteReport, Listed, Refs,
};
use ctx_loop::run::Loop;
use ctx_loop::store::{Fail, Store};

use crate::door;

pub use crate::door::Answered;

/// lane.create's answer, or the refusal today's record engine printed.
///
/// # Errors
///
/// Returns [`Fail`] for an argument check of the door, a refusal of the core, a storage read or
/// the turn failing, or a landing the storage refused; its stderr bytes are the caller's contract.
pub fn create_call(
    store: Store,
    unit: &[u8],
    args: &[Vec<u8>],
    doc: &[u8],
) -> Result<Answered, Fail> {
    // today's dispatch: the unit and two arguments at most, the extra refused first
    if args.len() >= 3 {
        return Err(door::refuse(
            Function::LaneCreate,
            ERR_INVALID_ARGUMENT,
            RefusalKind::UnexpectedArgument {
                argument: args[2].clone(),
            },
        ));
    }
    if unit.is_empty() {
        return Err(door::refuse(
            Function::LaneCreate,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MissingUnit,
        ));
    }
    let lane = args.first().cloned().unwrap_or_default();
    if lane.is_empty() {
        return Err(door::refuse(
            Function::LaneCreate,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MissingLane,
        ));
    }
    if !ident_valid(&lane) {
        return Err(door::refuse(
            Function::LaneCreate,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MalformedLane { lane },
        ));
    }
    let replace = match args.get(1) {
        None => false,
        Some(mode) if mode.as_slice() == b"replace" => true,
        Some(mode) => {
            return Err(door::refuse(
                Function::LaneCreate,
                ERR_INVALID_ARGUMENT,
                RefusalKind::LaneCreateMode {
                    argument: mode.clone(),
                },
            ))
        }
    };
    let job = Job::LaneCreate(LaneCreate {
        caller: Caller::default(),
        unit: unit.to_vec(),
        lane,
        source: LaneSource::Stored(doc.to_vec()),
        replace,
    });
    door::arm();
    let outcome = Loop::door(store, std::process::id(), ctx_storage::LOCK_WAIT).run(&job);
    door::result(outcome, b"lane.create")
}

/// lane.record's answer, or the refusal today's record engine printed.
///
/// # Errors
///
/// Returns [`Fail`] as [`create_call`].
pub fn record_call(
    store: Store,
    unit: &[u8],
    args: &[Vec<u8>],
    payload: &HashMap<Vec<u8>, Vec<u8>>,
) -> Result<Answered, Fail> {
    // today's dispatch: the unit and one argument at most, the second refused first
    if let Some(extra) = args.get(1) {
        return Err(door::refuse(
            Function::LaneRecord,
            ERR_INVALID_ARGUMENT,
            RefusalKind::UnexpectedArgument {
                argument: extra.clone(),
            },
        ));
    }
    if unit.is_empty() {
        return Err(door::refuse(
            Function::LaneRecord,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MissingUnit,
        ));
    }
    let lane = args.first().cloned().unwrap_or_default();
    if lane.is_empty() {
        return Err(door::refuse(
            Function::LaneRecord,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MissingLane,
        ));
    }
    if !ident_valid(&lane) {
        return Err(door::refuse(
            Function::LaneRecord,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MalformedLane { lane },
        ));
    }
    let job = Job::LaneRecord(LaneRecord {
        caller: Caller::default(),
        unit: unit.to_vec(),
        lane,
        what: payload.get(b"what".as_slice()).cloned(),
        thread: payload.get(b"thread".as_slice()).cloned(),
        refs: door_refs(payload),
        slug: payload.get(b"slug".as_slice()).cloned(),
        date: payload.get(b"date".as_slice()).cloned(),
        epoch: payload.get(b"epoch".as_slice()).cloned(),
    });
    door::arm();
    let outcome = Loop::door(store, std::process::id(), ctx_storage::LOCK_WAIT).run(&job);
    door::result(outcome, b"lane.record")
}

/// Today's payload list left for the core to read at its point: the `<key>.count` line and the
/// elements the payload holds before the first it lacks. An absent count is no list at all.
fn door_refs(payload: &HashMap<Vec<u8>, Vec<u8>>) -> Option<Refs> {
    let count = payload.get(b"refs.count".as_slice())?.clone();
    let mut items = Vec::new();
    if !count.is_empty() && count.iter().all(u8::is_ascii_digit) {
        let n: usize = String::from_utf8_lossy(&count).parse().unwrap_or(0);
        for i in 1..=n {
            let key = format!("refs.{i}");
            let Some(x) = payload.get(key.as_bytes()) else {
                break;
            };
            items.push(x.clone());
        }
    }
    Some(Refs::Listed(Listed { count, items }))
}

/// lane.write_report's answer, or the refusal today's record engine printed.
///
/// # Errors
///
/// Returns [`Fail`] as [`create_call`]; its one extra argument is refused before the unit, as
/// today's dispatch read it.
pub fn write_report_call(
    store: Store,
    unit: &[u8],
    args: &[Vec<u8>],
    doc: &[u8],
) -> Result<Answered, Fail> {
    // today's dispatch: the unit and one argument at most, the second refused first
    if let Some(extra) = args.get(1) {
        return Err(door::refuse(
            Function::LaneWriteReport,
            ERR_INVALID_ARGUMENT,
            RefusalKind::UnexpectedArgument {
                argument: extra.clone(),
            },
        ));
    }
    if unit.is_empty() {
        return Err(door::refuse(
            Function::LaneWriteReport,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MissingUnit,
        ));
    }
    let lane = args.first().cloned().unwrap_or_default();
    if lane.is_empty() {
        return Err(door::refuse(
            Function::LaneWriteReport,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MissingLane,
        ));
    }
    if !ident_valid(&lane) {
        return Err(door::refuse(
            Function::LaneWriteReport,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MalformedLane { lane },
        ));
    }
    let job = Job::LaneWriteReport(LaneWriteReport {
        caller: Caller::default(),
        unit: unit.to_vec(),
        lane,
        body: doc.to_vec(),
    });
    door::arm();
    let outcome = Loop::door(store, std::process::id(), ctx_storage::LOCK_WAIT).run(&job);
    door::result(outcome, b"lane.write_report")
}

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
    let outcome = Loop::door(store, std::process::id(), ctx_storage::LOCK_WAIT).run(&job);
    door::result(outcome, b"lane.get")
}
