//! The engine of the native ctx: each module answers one piece of the shell engine byte for
//! byte, the shell engine being the parity target.

pub mod builtin;
pub mod children;
pub mod compose;
pub mod config;
pub mod ctx;
pub mod data;
pub mod discovery;
pub mod emit;
pub mod ere;
pub mod fail;
pub use fail::Fail;
pub mod filter_rules;
pub mod help;
pub mod help_texts;
pub mod helphook;
pub mod hooks;
mod install_state;
pub mod lane_verbs;
pub mod listing;
pub mod native;
pub mod package;
pub mod private;
pub mod program;
pub mod refuse;
pub mod reserved;
pub mod rhythm;
pub mod rhythm_verbs;
pub mod root;
pub mod run;
pub mod run_filters;
pub mod search;
pub mod store_verbs;
pub mod unit_verbs;
