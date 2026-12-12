//! The shared loop of the native ctx: the one place a pure core's decision is carried out. It
//! keeps the placed resolver's storage client, takes the turn, fetches what a decision lacks and
//! walks an address through its owner, lands a plan's writes as the module's one batch, hands the
//! hook points back for the app to tell after its answer through this crate's telling, and reports
//! what happened. It makes no text and chooses no exit code.

pub mod address;
pub mod clean;
pub mod diagnose;
pub mod fetch;
pub mod file;
pub mod hooks;
pub mod land;
pub mod owner_search;
pub mod reference;
pub mod rhythm;
pub mod run;
pub mod store;
pub mod turn;
pub mod upkeep;
pub mod vcs;

pub use run::{Loop, Outcome, Unsupported};
