//! The engine of the native ctx: each module answers one piece of the shell engine byte for
//! byte, the shell engine being the parity target.

pub mod children;
pub mod compose;
pub mod config;
pub mod discovery;
pub mod ere;
pub mod helphook;
pub mod hooks;
pub mod listing;
pub mod package;
pub mod private;
pub mod run;
pub mod search;

use std::ffi::OsString;
use std::io::Write;

/// The private engine entry: the piece named first, its arguments after it, so the shell engine
/// reaches each native piece through one placed name until the binary is ctx itself. Out of
/// help and the laws.
pub fn main(argv0: &OsString, args: &[OsString]) -> i32 {
    let Some((piece, rest)) = args.split_first() else { return usage() };
    match piece.to_str().unwrap_or_default() {
        "config" => config::main(argv0, rest),
        "package" => package::main(argv0, rest),
        "run" => run::main(argv0, rest),
        "hooks" => hooks::main(argv0, rest),
        "search" => search::main(argv0, rest),
        "module" => private::module(rest),
        "reserved" => private::reserved(argv0, rest),
        "builtin" => private::builtin(rest),
        "help-hook" => helphook::main(argv0, rest),
        "held" => helphook::held(rest),
        _ => usage(),
    }
}

fn usage() -> i32 {
    let _ = std::io::stderr()
        .write_all(b"engine: usage: engine <piece> [<argument>...] (the pieces: config, package, run, hooks, search, module, reserved, builtin, help-hook, held)\n");
    1
}
