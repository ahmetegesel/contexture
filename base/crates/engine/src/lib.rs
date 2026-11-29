//! The engine of the native ctx: each module answers one piece of the shell engine byte for
//! byte, the shell engine being the parity target.

pub mod compose;
pub mod config;
pub mod discovery;
pub mod package;

use std::ffi::OsString;
use std::io::Write;

/// The private engine entry: the piece named first, its arguments after it, so the shell engine
/// reaches each native piece through one placed name until the binary is ctx itself. Out of
/// help and the laws.
pub fn main(argv0: &OsString, args: &[OsString]) -> i32 {
    match args.split_first() {
        Some((piece, rest)) if piece == "config" => config::main(argv0, rest),
        Some((piece, rest)) if piece == "package" => package::main(argv0, rest),
        _ => {
            let _ = std::io::stderr().write_all(b"engine: usage: engine <piece> [<argument>...] (the pieces: config, package)\n");
            1
        }
    }
}
