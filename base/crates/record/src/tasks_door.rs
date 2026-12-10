//! The eight task functions' door: the record's data protocol for them, answered from the same
//! pure core and shared loop as the command line. The door keeps today's argument checks, payload
//! reading, answer bytes, and refusals; a module's own data program lands a caller-supplied
//! address unchecked and tells no hook, as the record engine did before the loop existed.

use std::collections::HashMap;

use ctx_core::job::{Add, Caller, Complete, Drop, Job, List, Listed, Move, Refs, Show, Update};
use ctx_core::text::q_join;
use ctx_loop::run::Loop;
use ctx_loop::store::{Fail, Store};

use crate::door;

pub use crate::door::Answered;

/// The eight task functions' answer, or the refusal today's record engine printed.
///
/// # Errors
///
/// Returns [`Fail`] for an argument or payload check of the door, a refusal of the core, a
/// storage read or the turn failing, or a landing the storage refused; its stderr bytes are the
/// caller's contract.
pub fn task_call(
    store: Store,
    fn_name: &[u8],
    unit: &[u8],
    args: &[Vec<u8>],
    payload: &HashMap<Vec<u8>, Vec<u8>>,
) -> Result<Answered, Fail> {
    argument_checks(fn_name, unit, args)?;
    let job = job(fn_name, unit, args, payload);
    door::arm();
    let outcome = Loop::door(store, std::process::id()).run(&job);
    door::result(
        outcome,
        fn_name,
        b"store.get",
        b"the storage layer read failed (ERR_STORAGE_READ)",
    )
}

/// Today's dispatch checks for the eight: at most one argument, the unit present, its one
/// argument present.
fn argument_checks(fn_name: &[u8], unit: &[u8], args: &[Vec<u8>]) -> Result<(), Fail> {
    if args.len() >= 2 {
        return Err(Fail::refuse(
            fn_name,
            1,
            b"ERR_INVALID_ARGUMENT",
            &q_join(&[b"unexpected argument '", &args[1], b"'"]),
        ));
    }
    if unit.is_empty() {
        return Err(Fail::refuse(
            fn_name,
            1,
            b"ERR_INVALID_ARGUMENT",
            b"missing the unit",
        ));
    }
    if args.first().is_none_or(|a| a.is_empty()) {
        return Err(Fail::refuse(
            fn_name,
            1,
            b"ERR_INVALID_ARGUMENT",
            b"missing the task slug",
        ));
    }
    Ok(())
}

/// The job a function's arguments and payload name. The payload's refs list rides raw: the core
/// reads it where today's record read it, after the unit and field checks, so a malformed list
/// refuses in today's order.
fn job(fn_name: &[u8], unit: &[u8], args: &[Vec<u8>], payload: &HashMap<Vec<u8>, Vec<u8>>) -> Job {
    let slug = args.first().cloned().unwrap_or_default();
    match fn_name {
        b"task.add" => Job::Add(Add {
            caller: Caller::default(),
            unit: unit.to_vec(),
            slug,
            objective: payload.get(b"objective".as_slice()).cloned(),
            description: payload.get(b"desc".as_slice()).cloned(),
            criteria: payload.get(b"criteria".as_slice()).cloned(),
            details: payload.get(b"details".as_slice()).cloned(),
            refs: door_refs(payload),
        }),
        b"task.update" => Job::Update(Update {
            caller: Caller::default(),
            unit: unit.to_vec(),
            slug,
            objective: payload.get(b"objective".as_slice()).cloned(),
            description: payload.get(b"desc".as_slice()).cloned(),
            criteria: payload.get(b"criteria".as_slice()).cloned(),
            details: payload.get(b"details".as_slice()).cloned(),
            refs: door_refs(payload),
        }),
        b"task.start" => Job::Start(Move {
            caller: Caller::default(),
            unit: unit.to_vec(),
            slug,
        }),
        b"task.reopen" => Job::Reopen(Move {
            caller: Caller::default(),
            unit: unit.to_vec(),
            slug,
        }),
        b"task.complete" => Job::Complete(Complete {
            caller: Caller::default(),
            unit: unit.to_vec(),
            slug,
            evidence: payload.get(b"evidence".as_slice()).cloned(),
            date: payload.get(b"date".as_slice()).cloned(),
        }),
        b"task.drop" => Job::Drop(Drop {
            caller: Caller::default(),
            unit: unit.to_vec(),
            slug,
            reason: payload.get(b"reason".as_slice()).cloned(),
            date: payload.get(b"date".as_slice()).cloned(),
        }),
        b"task.list" => Job::List(List {
            caller: Caller::default(),
            unit: unit.to_vec(),
            status: slug,
        }),
        _ => Job::Show(Show {
            caller: Caller::default(),
            unit: unit.to_vec(),
            slug,
        }),
    }
}

/// Today's payload list left for the core to read at its point: the `<key>.count` line and the
/// elements the payload holds before the first it lacks. An absent count is no list at all, as
/// today's `plist` answered it.
fn door_refs(payload: &HashMap<Vec<u8>, Vec<u8>>) -> Option<Refs> {
    let count = payload.get(b"refs.count".as_slice())?.clone();
    let mut items = Vec::new();
    if !count.is_empty() && count.iter().all(u8::is_ascii_digit) {
        let n: usize = String::from_utf8_lossy(&count).parse().unwrap_or(0);
        for i in 1..=n {
            let key = q_join(&[b"refs.", i.to_string().as_bytes()]);
            let Some(x) = payload.get(key.as_slice()) else {
                break;
            };
            items.push(x.clone());
        }
    }
    Some(Refs::Listed(Listed { count, items }))
}

/// Whether a name is one of the eight functions this door answers.
pub fn is_task(f: &[u8]) -> bool {
    matches!(
        f,
        b"task.add"
            | b"task.update"
            | b"task.start"
            | b"task.complete"
            | b"task.reopen"
            | b"task.drop"
            | b"task.list"
            | b"task.get"
    )
}
