//! The unit module's verbs answered in process: the record's text views over the answers of the
//! record engine, with each verb's arguments, refusals, and exit codes as its script had them.
//! The engine's builtin table runs these when the binary carries them, so a drawer with no
//! scripts answers every verb.

pub mod alias;
pub mod audit;
pub mod begin;
pub mod board;
pub mod bootstrap;
pub mod check;
pub mod close;
pub mod diagnose;
pub mod entry;
pub mod events;
pub mod finding;
pub mod get;
pub mod history;
pub mod lane;
pub mod list;
pub mod load;
pub mod migrate;
pub mod note;
pub mod objective;
pub mod plan;
pub mod record;
pub mod records_wire;
pub mod refers;
pub mod refresh;
pub mod refs;
pub mod refs_to;
pub mod refs_wire;
pub mod reopen;
pub mod scope;
pub mod search;
pub mod stamp;
pub mod task;
pub mod transfer;
pub mod update;
pub mod wait;
pub mod wire;
pub mod write_wire;
