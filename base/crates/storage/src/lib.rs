//! The storage core of the native ctx: each module answers one piece of the shell storage
//! core byte for byte, the shell engine being the parity target.
//!
//! One refusal carrier crosses the crate: [`fail::Refusal`], holding the exit code, the
//! contract code, the message and the mover's detail, with `Display` and `std::error::Error`;
//! each tool prints its `render(label)` and the cross-crate `Result` functions document their
//! error bytes. A lock's step outcome is not a refusal and stays [`lockdir::Fail`].

use std::time::Duration;

/// The one wait the product hands in at every lock and turn: the storage layer's own namespace
/// wait, the configuration and loop turns, and the freeze drain take it as a value from their
/// caller. Tests hand in short waits; no setting or switch changes it.
pub const LOCK_WAIT: Duration = Duration::from_secs(60);

/// The test stops' hold: 120 s of wall clock from the moment the stop point is reached,
/// whatever a sleep stretches to; no setting or switch changes it.
pub const TEST_STOP_HOLD: Duration = Duration::from_secs(120);

/// The freeze drain's product values beside the wait: how many quiet rounds in a row stop the
/// drain and how long each round waits after its probes, the product handing both in from the
/// move's drain. Tests hand in short values; no setting or switch changes them.
pub const FREEZE_QUIET_ROUNDS: usize = 20;
pub const FREEZE_POLL_MS: u64 = 100;

/// How many polls of `poll_ms` the wait handed in allows: the whole wait rounded up to one
/// poll, so the product's 60 s wait is 600 polls of 0.1 s.
pub(crate) fn polls(wait: Duration, poll_ms: u64) -> usize {
    let step = u128::from(poll_ms.max(1)) * 1_000_000;
    usize::try_from(wait.as_nanos().div_ceil(step)).unwrap_or(usize::MAX)
}

pub mod behavior;
pub mod clear;
pub mod conf;
mod count;
pub mod datafile;
pub mod drawer;
pub mod entry;
pub mod fail;
pub mod fields;
pub mod flags;
pub mod front;
pub mod json;
pub mod keyrule;
mod lock;
pub mod lockdir;
pub mod mover;
pub mod posix;
pub mod records;
pub mod registry;
pub mod resolver;
pub mod sha256;
pub mod stop;
pub mod store_data;
pub mod sys;
pub mod text;
mod tool;
