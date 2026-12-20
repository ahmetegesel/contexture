//! The unit module's own search door: `search.query` answers from the same pure core and shared
//! loop as the verbs, over the unit's artifacts the loop fetches, with today's flag grammar,
//! argument lines, answer bytes, and exit codes. The door keeps today's flag reading; the core
//! decides the mode, the unit's existence, the reads, and the empty query; the loop fetches and
//! the core answers the data protocol's bytes.

use std::collections::HashMap;

use ctx_core::contract::{Function, RefusalKind, ERR_INVALID_ARGUMENT};
use ctx_core::job::{Caller, Job, OwnerQuery};
use ctx_loop::run::Loop;
use ctx_loop::store::{Fail, Store};
use ctx_storage::flags;

use crate::door;

pub use crate::door::Answered;

/// `search.query`'s answer, or the refusal today's record engine printed.
///
/// # Errors
///
/// Returns [`Fail`] for an argument check of the door, a refusal of the core, a storage read or
/// the turn failing, or a landing the storage refused; its stderr bytes are the caller's
/// contract.
pub fn query_call(
    store: Store,
    unit: &[u8],
    args: &[Vec<u8>],
    payload: &HashMap<Vec<u8>, Vec<u8>>,
) -> Result<Answered, Fail> {
    // today's dispatch: search.query needs the unit before it reads a flag
    if unit.is_empty() {
        return Err(door::refuse(
            Function::SearchQuery,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MissingUnit,
        ));
    }
    let mut limit = 20usize;
    let mut entity = b"all".to_vec();
    let mut mode = b"exact".to_vec();
    const FLAGS: &[flags::Flag] = &[
        flags::value(b"limit"),
        flags::value(b"entity"),
        flags::value(b"mode"),
    ];
    let mut rd = flags::Reader::new(FLAGS, args);
    while let Some(item) = rd.next_item() {
        match item {
            Ok(flags::Item::Flag {
                name: b"limit",
                value: Some(v),
                ..
            }) => {
                if v.is_empty() || !v.iter().all(u8::is_ascii_digit) {
                    return Err(door::refuse(
                        Function::SearchQuery,
                        ERR_INVALID_ARGUMENT,
                        RefusalKind::SearchLimit { value: v.to_vec() },
                    ));
                }
                limit = String::from_utf8_lossy(v).parse().unwrap_or(0);
            }
            Ok(flags::Item::Flag {
                name: b"entity",
                value: Some(v),
                ..
            }) => {
                if !matches!(
                    v,
                    b"all" | b"session" | b"task" | b"entry" | b"finding" | b"lane" | b"lane_entry"
                ) {
                    return Err(door::refuse(
                        Function::SearchQuery,
                        ERR_INVALID_ARGUMENT,
                        RefusalKind::SearchEntity { value: v.to_vec() },
                    ));
                }
                entity = v.to_vec();
            }
            Ok(flags::Item::Flag {
                name: b"mode",
                value: Some(v),
                ..
            }) => {
                if !v.is_empty()
                    && (!v[0].is_ascii_lowercase()
                        || !v.iter().all(|&c| {
                            c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, b'_' | b'-')
                        }))
                {
                    return Err(door::refuse(
                        Function::SearchQuery,
                        ERR_INVALID_ARGUMENT,
                        RefusalKind::SearchModeMalformed { value: v.to_vec() },
                    ));
                }
                mode = v.to_vec();
            }
            Ok(flags::Item::Short(s)) => {
                return Err(door::refuse(
                    Function::SearchQuery,
                    ERR_INVALID_ARGUMENT,
                    RefusalKind::UnknownOption {
                        argument: s.to_vec(),
                    },
                ));
            }
            Ok(flags::Item::Word(w)) => {
                return Err(door::refuse(
                    Function::SearchQuery,
                    ERR_INVALID_ARGUMENT,
                    RefusalKind::UnknownOption {
                        argument: w.to_vec(),
                    },
                ));
            }
            Ok(flags::Item::Flag { raw, .. }) | Err(raw) => {
                return Err(door::refuse(
                    Function::SearchQuery,
                    ERR_INVALID_ARGUMENT,
                    RefusalKind::UnknownOption {
                        argument: raw.to_vec(),
                    },
                ));
            }
        }
    }
    let job = Job::OwnerQuery(OwnerQuery {
        caller: Caller::default(),
        unit: unit.to_vec(),
        query: payload
            .get(b"query".as_slice())
            .cloned()
            .unwrap_or_default(),
        entity,
        mode,
        limit,
    });
    door::arm();
    let outcome = Loop::door(store, std::process::id(), ctx_storage::LOCK_WAIT).run(&job);
    door::result(outcome, b"search.query")
}
