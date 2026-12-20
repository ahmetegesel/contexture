//! unit.transfer's data door: the move answered from the same pure core and shared loop as the
//! command line. The door keeps today's argument and payload reading: the source in the unit
//! slot (or `--dry-run` there), the target and an optional `dry` in the arguments, the four
//! selector lists and the date and second in the payload. A move's two units are its turn set;
//! the door reads the process id once at the loop it starts.

use std::collections::HashMap;

use ctx_core::job::{Caller, Job, Listed, SelectorList, Transfer};
use ctx_core::text::q_join;
use ctx_loop::run::Loop;
use ctx_loop::store::{Fail, Store};

use crate::door;

pub use crate::door::Answered;

/// unit.transfer's answer, or the refusal today's record engine printed.
///
/// # Errors
///
/// Returns [`Fail`] for a refusal of the core, a storage read or the turn failing, or a landing
/// the storage refused; its stderr bytes are the caller's contract.
pub fn transfer_call(
    store: Store,
    unit: &[u8],
    args: &[Vec<u8>],
    payload: &HashMap<Vec<u8>, Vec<u8>>,
) -> Result<Answered, Fail> {
    // today's f_transfer: `--dry-run` in the unit slot puts the source and target in the
    // arguments; otherwise the unit is the source and the first argument the target, with today's
    // old `dry` word still accepted in the second slot
    let (source, target, dry, extra) = if unit == b"--dry-run" {
        (
            args.first().cloned().unwrap_or_default(),
            args.get(1).cloned().unwrap_or_default(),
            true,
            args.get(2..).unwrap_or_default().to_vec(),
        )
    } else {
        (
            unit.to_vec(),
            args.first().cloned().unwrap_or_default(),
            args.get(1).is_some_and(|a| a == b"dry"),
            args.get(2..).unwrap_or_default().to_vec(),
        )
    };
    let job = Job::Transfer(Transfer {
        caller: Caller::default(),
        source,
        target,
        dry,
        tasks: door_list(payload, b"tasks"),
        findings: door_list(payload, b"findings"),
        entries: door_list(payload, b"entries"),
        groups: door_list(payload, b"groups"),
        date: payload.get(b"date".as_slice()).cloned(),
        epoch: payload.get(b"epoch".as_slice()).cloned(),
        extra,
    });
    door::arm();
    let outcome = Loop::door(store, std::process::id(), ctx_storage::LOCK_WAIT).run(&job);
    door::result(outcome, b"unit.transfer")
}

/// Today's payload list left for the core to read at its point: the `<key>.count` line and the
/// elements the payload holds before the first it lacks. An absent count is no list at all.
fn door_list(payload: &HashMap<Vec<u8>, Vec<u8>>, key: &[u8]) -> SelectorList {
    let Some(count) = payload.get(q_join(&[key, b".count"]).as_slice()).cloned() else {
        return SelectorList::Handed(Vec::new());
    };
    let mut items = Vec::new();
    if !count.is_empty() && count.iter().all(u8::is_ascii_digit) {
        let n: usize = String::from_utf8_lossy(&count).parse().unwrap_or(0);
        for i in 1..=n {
            let key = q_join(&[key, b".", i.to_string().as_bytes()]);
            let Some(x) = payload.get(key.as_slice()) else {
                break;
            };
            items.push(x.clone());
        }
    }
    SelectorList::Listed(Listed { count, items })
}
