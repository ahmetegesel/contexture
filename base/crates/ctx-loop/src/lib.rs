//! The shared loop of the native ctx: the one place a pure core's decision is carried out. It
//! keeps the placed resolver's storage client, takes the turn, fetches what a decision lacks,
//! lands a plan's writes one batch per module, and reports what happened. It makes no text,
//! chooses no exit code, and starts no hook.

pub mod fetch;
pub mod land;
pub mod run;
pub mod store;
pub mod turn;

pub use run::{Loop, Outcome, Unsupported};
