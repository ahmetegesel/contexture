//! The four entry functions' door: the journal's record write and its show, list, and closure reads
//! answered from the same pure core and shared loop as the command line. The door keeps today's
//! argument checks and payload reading, its answer bytes, and its refusals; a module's own data
//! program stores a rhythm value as today's data program stored it, unchecked, and lands a
//! caller-supplied address unchecked.

use std::collections::HashMap;

use ctx_core::contract::{Function, RefusalKind, ERR_INVALID_ARGUMENT};
use ctx_core::job::{
    Caller, Closers, EntryClosure, EntryList, EntryShow, Job, Listed, RawCloser, Record, Refs,
    Rhythm,
};
use ctx_loop::run::Loop;
use ctx_loop::store::{Fail, Store};

use crate::door;

pub use crate::door::Answered;

/// entry.get's answer.
///
/// # Errors
///
/// Returns [`Fail`] for an argument check of the door, a refusal of the core, a storage read
/// failing, or a landing the storage refused.
pub fn get_call(store: Store, unit: &[u8], args: &[Vec<u8>]) -> Result<Answered, Fail> {
    one_call(store, Function::EntryGet, unit, args)
}

/// entry.list's answer.
///
/// # Errors
///
/// Returns [`Fail`] as [`get_call`].
pub fn list_call(store: Store, unit: &[u8], args: &[Vec<u8>]) -> Result<Answered, Fail> {
    one_call(store, Function::EntryList, unit, args)
}

/// entry.closure's answer.
///
/// # Errors
///
/// Returns [`Fail`] as [`get_call`].
pub fn closure_call(store: Store, unit: &[u8], args: &[Vec<u8>]) -> Result<Answered, Fail> {
    one_call(store, Function::EntryClosure, unit, args)
}

/// The three reads' one door: today's argument rules (a second argument past the slug refuses,
/// a missing unit refuses, a list takes its filters whole), the job, and the loop's answer. A
/// read takes no turn and the door tells no hook, as the data program never did.
fn one_call(
    store: Store,
    function: Function,
    unit: &[u8],
    args: &[Vec<u8>],
) -> Result<Answered, Fail> {
    if function != Function::EntryList {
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
    }
    let slug = args.first().cloned().unwrap_or_default();
    let job = match function {
        Function::EntryGet => Job::EntryShow(EntryShow {
            caller: Caller::default(),
            unit: unit.to_vec(),
            slug,
        }),
        Function::EntryList => Job::EntryList(EntryList {
            caller: Caller::default(),
            unit: unit.to_vec(),
            filters: args.to_vec(),
        }),
        _ => Job::EntryClosure(EntryClosure {
            caller: Caller::default(),
            unit: unit.to_vec(),
            slug,
        }),
    };
    door::arm();
    let outcome = Loop::door(store, std::process::id(), ctx_storage::LOCK_WAIT).run(&job);
    door::result(outcome, function.name())
}

/// entry.record's answer, or the refusal today's record engine printed.
///
/// # Errors
///
/// Returns [`Fail`] for an argument or payload check of the door, a refusal of the core, a
/// storage read or the turn failing, or a landing the storage refused; its stderr bytes are the
/// caller's contract.
pub fn record_call(
    store: Store,
    unit: &[u8],
    args: &[Vec<u8>],
    payload: &HashMap<Vec<u8>, Vec<u8>>,
) -> Result<Answered, Fail> {
    // today's dispatch took the unit alone and refused any argument past it before a read
    if let Some(extra) = args.first() {
        return Err(door::refuse(
            Function::EntryRecord,
            ERR_INVALID_ARGUMENT,
            RefusalKind::UnexpectedArgument {
                argument: extra.clone(),
            },
        ));
    }
    if unit.is_empty() {
        return Err(door::refuse(
            Function::EntryRecord,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MissingUnit,
        ));
    }
    let job = Job::Record(Record {
        caller: Caller::default(),
        unit: unit.to_vec(),
        what: payload.get(b"what".as_slice()).cloned(),
        group: payload.get(b"group".as_slice()).cloned(),
        thread: payload.get(b"thread".as_slice()).cloned(),
        rhythm: payload
            .get(b"rhythm".as_slice())
            .cloned()
            .map(Rhythm::Stored),
        knowledge: payload.get(b"knowledge".as_slice()).cloned(),
        refs: door_refs(payload),
        closers: door_closers(payload),
        slug: payload.get(b"slug".as_slice()).cloned(),
        date: payload.get(b"date".as_slice()).cloned(),
        epoch: payload.get(b"epoch".as_slice()).cloned(),
    });
    door::arm();
    let outcome = Loop::door(store, std::process::id(), ctx_storage::LOCK_WAIT).run(&job);
    door::result(outcome, b"entry.record")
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
            let key = format!("refs.{i}");
            let Some(x) = payload.get(key.as_bytes()) else {
                break;
            };
            items.push(x.clone());
        }
    }
    Some(Refs::Listed(Listed { count, items }))
}

/// Today's closers payload left for the core to read at its point: the count line, then each
/// closer's fields as the payload holds them.
fn door_closers(payload: &HashMap<Vec<u8>, Vec<u8>>) -> Closers {
    let count = payload.get(b"closers.count".as_slice()).cloned();
    let mut closers = Vec::new();
    if let Some(c) = &count {
        if !c.is_empty() && c.iter().all(u8::is_ascii_digit) {
            let n: usize = String::from_utf8_lossy(c).parse().unwrap_or(0);
            for i in 1..=n {
                let prefix = format!("closers.{i}.");
                if !payload.keys().any(|k| k.starts_with(prefix.as_bytes())) {
                    closers.push(RawCloser::default());
                    break;
                }
                closers.push(raw_closer(payload, i));
            }
        }
    }
    Closers::Payload { count, closers }
}

/// One closer's fields as the payload holds them.
fn raw_closer(payload: &HashMap<Vec<u8>, Vec<u8>>, i: usize) -> RawCloser {
    let key = |k: &str| format!("closers.{i}.{k}");
    let targets = payload
        .get(key("targets.count").as_bytes())
        .cloned()
        .map(|count| {
            let mut items = Vec::new();
            if !count.is_empty() && count.iter().all(u8::is_ascii_digit) {
                let n: usize = String::from_utf8_lossy(&count).parse().unwrap_or(0);
                for j in 1..=n {
                    let Some(x) = payload.get(format!("closers.{i}.targets.{j}").as_bytes()) else {
                        break;
                    };
                    items.push(x.clone());
                }
            }
            Listed { count, items }
        });
    RawCloser {
        kind: payload.get(key("kind").as_bytes()).cloned(),
        targets,
        verdict: payload.get(key("verdict").as_bytes()).cloned(),
        reason: payload.get(key("reason").as_bytes()).cloned(),
    }
}
