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
#[cfg(unix)]
pub mod init;
#[cfg(not(unix))]
pub mod init {
    //! ctx init's Windows refusal: the machine initializer and ctx migrate land in v0.91.0.

    /// The refusal line Windows answers until the machine initializer lands there.
    pub fn main(_argv0: &std::ffi::OsString, _args: &[Vec<u8>]) -> i32 {
        crate::emit::err(b"ctx init: error: ctx init on Windows lands in v0.91.0; use the release archive's in-drawer ctx until then (ERR_CAPABILITY_UNSUPPORTED)\n");
        1
    }
}
mod install_state;
pub mod lane_verbs;
pub mod listing;
mod migrate;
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
