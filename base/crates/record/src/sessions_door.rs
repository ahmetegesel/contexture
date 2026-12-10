//! session.create's door: the record's data protocol for the unit's first write, answered from
//! the same pure core and shared loop as the command line. The door keeps today's argument and
//! payload reading and the answer bytes; the core composes the A1 attention from the
//! version-control branch line, which the loop answers by git's status, and the door tells no
//! hook because the function has none.

use std::collections::HashMap;

use ctx_core::job::{Attention, Bootstrap, Caller, Job, Listed, Repos};
use ctx_core::text::q_join;
use ctx_loop::run::Loop;
use ctx_loop::store::{Fail, Store};

use crate::door;

pub use crate::door::Answered;

/// session.create's answer, or the refusal today's record engine printed.
///
/// # Errors
///
/// Returns [`Fail`] for an argument check of the door, a refusal of the core, a storage read or
/// the turn failing, or a landing the storage refused; its stderr bytes are the caller's contract.
pub fn create_call(
    store: Store,
    unit: &[u8],
    args: &[Vec<u8>],
    payload: &HashMap<Vec<u8>, Vec<u8>>,
) -> Result<Answered, Fail> {
    // today's dispatch: session.create takes no argument after the unit, which it needs
    if let Some(a) = args.first() {
        return Err(Fail::refuse(
            b"session.create",
            1,
            b"ERR_INVALID_ARGUMENT",
            &q_join(&[b"unexpected argument '", a, b"'"]),
        ));
    }
    if unit.is_empty() {
        return Err(Fail::refuse(
            b"session.create",
            1,
            b"ERR_INVALID_ARGUMENT",
            b"missing the unit",
        ));
    }
    let job = Job::Bootstrap(Bootstrap {
        caller: Caller::default(),
        unit: unit.to_vec(),
        objective: payload.get(b"objective".as_slice()).cloned(),
        attention: Attention::Given(payload.get(b"attention".as_slice()).cloned()),
        repos: door_repos(payload),
    });
    door::arm();
    let outcome = Loop::door(store, std::process::id()).run(&job);
    door::result(
        outcome,
        b"session.create",
        b"store.list",
        b"the storage layer list failed (ERR_STORAGE_READ)",
    )
}

/// Today's payload repos list left for the core to read at its point: the `repos.count` line and
/// the elements the payload holds before the first it lacks. An absent count is no list at all,
/// as today's `plist` answered it.
fn door_repos(payload: &HashMap<Vec<u8>, Vec<u8>>) -> Repos {
    let Some(count) = payload.get(b"repos.count".as_slice()).cloned() else {
        return Repos::Handed(Vec::new());
    };
    let mut items = Vec::new();
    if !count.is_empty() && count.iter().all(u8::is_ascii_digit) {
        let n: usize = String::from_utf8_lossy(&count).parse().unwrap_or(0);
        for i in 1..=n {
            let key = q_join(&[b"repos.", i.to_string().as_bytes()]);
            let Some(x) = payload.get(key.as_slice()) else {
                break;
            };
            items.push(x.clone());
        }
    }
    Repos::Listed(Listed { count, items })
}
