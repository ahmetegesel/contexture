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
    //! ctx init's Windows refusal: the workspace half is the follow-up after v0.91.0.

    pub(crate) use crate::lf::seed_lf;

    /// The refusal line Windows answers until the machine initializer lands there.
    pub fn main(_argv0: &std::ffi::OsString, _args: &[Vec<u8>]) -> i32 {
        crate::emit::err(b"ctx init: error: ctx init on Windows is the Windows workspace follow-up after v0.91.0; v0.91.0 ships the machine installer and the hosted suite (ERR_CAPABILITY_UNSUPPORTED)\n");
        1
    }

    /// The machine loader the format 0 step would write; the Windows step refuses before it.
    pub(crate) fn machine_loader() -> &'static [u8] {
        include_bytes!("../../../AGENTS.md")
    }

    /// The machine payload reseed; the Unix link layout is not the Windows one yet.
    pub(crate) fn reseed(_drawer: &[u8]) -> Result<(), i32> {
        Err(2)
    }

    /// The runtime anchor write; a Windows drawer takes it with v0.91.0's init and migrate.
    pub(crate) fn anchor_payload(_drawer: &[u8]) -> Result<(), i32> {
        Err(2)
    }

    /// Whether a drawer is in the anchor shape; the Windows plan never reads one to normalize.
    pub(crate) fn anchored(_drawer: &[u8]) -> bool {
        false
    }

    /// Whether a drawer carries a link layout; never on Windows, so the step is never planned.
    pub(crate) fn link_shaped(_drawer: &[u8]) -> bool {
        false
    }

    /// The runtime anchor's repair refusal; the Windows plan refuses at the format 0 gate first.
    pub(crate) fn anchor_repair_line(_drawer: &[u8]) -> Option<Vec<u8>> {
        None
    }
}
mod install_state;
pub mod lane_verbs;
mod lf;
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
