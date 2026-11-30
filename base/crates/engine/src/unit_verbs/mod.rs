//! The unit module's verbs answered in process: the record's text views over the answers of the
//! record engine, with each verb's arguments, refusals, and exit codes as its script had them.
//! The engine's builtin table runs these when the binary carries them, so a drawer with no
//! scripts answers every read verb.

pub mod audit;
pub mod board;
pub mod entry;
pub mod get;
pub mod list;
pub mod load;
pub mod refs_to;
pub mod refresh;
pub mod search;
pub mod wire;
