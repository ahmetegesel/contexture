//! The ideas module's Rust binary: the seven verbs over the engine's hidden doorway.

mod cli;
mod data;
mod json;
mod record;
mod refs;
mod text;
mod wire;

fn main() {
    let argv: Vec<std::ffi::OsString> = std::env::args_os().collect();
    std::process::exit(cli::run(argv));
}
