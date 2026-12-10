//! The shared loop of the native ctx: the one place a pure core's decision is carried out. It
//! keeps the placed resolver's storage client, takes the turn, fetches what a decision lacks and
//! walks an address through its owner, lands a plan's writes one batch per module, tells the
//! hooks after the turn is given back, and reports what happened. It makes no text and chooses
//! no exit code.

pub mod address;
pub mod clean;
pub mod fetch;
pub mod hooks;
pub mod land;
pub mod run;
pub mod store;
pub mod turn;

pub use run::{Loop, Outcome, Unsupported};
