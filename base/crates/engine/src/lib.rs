//! The engine of the native ctx: each module answers one piece of the shell engine byte for
//! byte, the shell engine being the parity target.

pub mod builtin;
pub mod children;
pub mod compose;
pub mod config;
pub mod ctx;
pub mod discovery;
pub mod ere;
pub mod help;
pub mod helphook;
pub mod hooks;
pub mod lane_verbs;
pub mod listing;
pub mod package;
pub mod private;
pub mod rhythm;
pub mod rhythm_verbs;
pub mod run;
pub mod run_filters;
pub mod store_verbs;
pub mod unit_verbs;
pub mod search;

use std::ffi::OsString;
use std::io::Write;

/// The private engine entry: the piece named first, its arguments after it, for the builtin
/// modules' shell scripts that still reach the configuration owner by its placed name (the
/// store module's config verb, the unit module's diagnose). Out of help and the laws.
pub fn main(argv0: &OsString, args: &[OsString]) -> i32 {
    let Some((piece, rest)) = args.split_first() else { return usage() };
    match piece.to_str().unwrap_or_default() {
        "config" => config::main(argv0, rest),
        _ => usage(),
    }
}

fn usage() -> i32 {
    let _ = std::io::stderr().write_all(b"engine: usage: engine <piece> [<argument>...] (the pieces: config)\n");
    1
}
