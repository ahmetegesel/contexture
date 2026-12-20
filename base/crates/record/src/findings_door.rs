//! The six finding functions' door: the knowledge's add, update, supersede, and drop writes and its
//! show and list reads answered from the same pure core and shared loop as the command line. The
//! door keeps today's argument checks and payload reading, its answer bytes, and its refusals; a
//! module's own data program lands a caller-supplied address unchecked, as its finding verbs
//! always did.

use std::collections::HashMap;

use ctx_core::contract::{Function, RefusalKind, ERR_INVALID_ARGUMENT};
use ctx_core::job::{
    Caller, FindingAdd, FindingDrop, FindingList, FindingShow, FindingSupersede, FindingUpdate,
    Job, Listed, Refs,
};
use ctx_loop::run::Loop;
use ctx_loop::store::{Fail, Store};

use crate::door;

pub use crate::door::Answered;

/// finding.add's answer.
///
/// # Errors
///
/// Returns [`Fail`] for an argument check of the door, a refusal of the core, a storage read
/// failing, or a landing the storage refused.
pub fn add_call(
    store: Store,
    unit: &[u8],
    args: &[Vec<u8>],
    payload: &HashMap<Vec<u8>, Vec<u8>>,
) -> Result<Answered, Fail> {
    let (unit, name) = one_name(Function::FindingAdd, unit, args)?;
    let job = Job::FindingAdd(FindingAdd {
        caller: Caller::default(),
        unit,
        name,
        summary: payload.get(b"summary".as_slice()).cloned(),
        supersedes: payload.get(b"supersedes".as_slice()).cloned(),
        supersedes_reason: payload.get(b"supersedes_reason".as_slice()).cloned(),
        refs: door_refs(payload),
    });
    run(store, &job)
}

/// finding.update's answer.
///
/// # Errors
///
/// Returns [`Fail`] as [`add_call`].
pub fn update_call(
    store: Store,
    unit: &[u8],
    args: &[Vec<u8>],
    payload: &HashMap<Vec<u8>, Vec<u8>>,
) -> Result<Answered, Fail> {
    let (unit, name) = one_name(Function::FindingUpdate, unit, args)?;
    let job = Job::FindingUpdate(FindingUpdate {
        caller: Caller::default(),
        unit,
        name,
        summary: payload.get(b"summary".as_slice()).cloned(),
        refs: door_refs(payload),
    });
    run(store, &job)
}

/// finding.supersede's answer.
///
/// # Errors
///
/// Returns [`Fail`] as [`add_call`].
pub fn supersede_call(
    store: Store,
    unit: &[u8],
    args: &[Vec<u8>],
    payload: &HashMap<Vec<u8>, Vec<u8>>,
) -> Result<Answered, Fail> {
    if let Some(extra) = args.get(2) {
        return Err(door::refuse(
            Function::FindingSupersede,
            ERR_INVALID_ARGUMENT,
            RefusalKind::UnexpectedArgument {
                argument: extra.clone(),
            },
        ));
    }
    if unit.is_empty() {
        return Err(door::refuse(
            Function::FindingSupersede,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MissingUnit,
        ));
    }
    let old = args.first().cloned().unwrap_or_default();
    let new = args.get(1).cloned().unwrap_or_default();
    if old.is_empty() || new.is_empty() {
        return Err(door::refuse(
            Function::FindingSupersede,
            ERR_INVALID_ARGUMENT,
            RefusalKind::SupersedeArgs,
        ));
    }
    let job = Job::FindingSupersede(FindingSupersede {
        caller: Caller::default(),
        unit: unit.to_vec(),
        old,
        new,
        summary: payload.get(b"summary".as_slice()).cloned(),
        reason: payload.get(b"reason".as_slice()).cloned(),
        refs: door_refs(payload),
    });
    run(store, &job)
}

/// finding.drop's answer.
///
/// # Errors
///
/// Returns [`Fail`] as [`add_call`].
pub fn drop_call(
    store: Store,
    unit: &[u8],
    args: &[Vec<u8>],
    _payload: &HashMap<Vec<u8>, Vec<u8>>,
) -> Result<Answered, Fail> {
    let (unit, name) = one_name(Function::FindingDrop, unit, args)?;
    let job = Job::FindingDrop(FindingDrop {
        caller: Caller::default(),
        unit,
        name,
    });
    run(store, &job)
}

/// finding.get's answer.
///
/// # Errors
///
/// Returns [`Fail`] for an argument check of the door, a refusal of the core, a storage read
/// failing, or a landing the storage refused.
pub fn get_call(store: Store, unit: &[u8], args: &[Vec<u8>]) -> Result<Answered, Fail> {
    let (unit, name) = one_name(Function::FindingGet, unit, args)?;
    let job = Job::FindingShow(FindingShow {
        caller: Caller::default(),
        unit,
        name,
    });
    run(store, &job)
}

/// finding.list's answer.
///
/// # Errors
///
/// Returns [`Fail`] as [`get_call`].
pub fn list_call(store: Store, unit: &[u8], args: &[Vec<u8>]) -> Result<Answered, Fail> {
    let (unit, which) = one_name(Function::FindingList, unit, args)?;
    let job = Job::FindingList(FindingList {
        caller: Caller::default(),
        unit,
        which,
    });
    run(store, &job)
}

/// Today's dispatch for a one-name finding verb: no argument past the name, a unit, and a
/// non-empty NAME.
fn one_name(function: Function, unit: &[u8], args: &[Vec<u8>]) -> Result<(Vec<u8>, Vec<u8>), Fail> {
    if let Some(extra) = args.get(1) {
        return Err(door::refuse(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::UnexpectedArgument {
                argument: extra.clone(),
            },
        ));
    }
    if unit.is_empty() {
        return Err(door::refuse(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MissingUnit,
        ));
    }
    let name = args.first().cloned().unwrap_or_default();
    if name.is_empty() {
        return Err(door::refuse(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MissingFindingName,
        ));
    }
    Ok((unit.to_vec(), name))
}

/// One job through the door's loop: no address walk and no hook told, as the data program always
/// answered its finding verbs.
fn run(store: Store, job: &Job) -> Result<Answered, Fail> {
    door::arm();
    let outcome = Loop::door(store, std::process::id(), ctx_storage::LOCK_WAIT).run(job);
    door::result(outcome, job.function().name())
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
