//! The configuration owner: one function serving ctx config and the owner config verbs (ctx
//! search config, ctx store config), over the reader grammar the storage core's resolver shares.
//! The reads and the sets decide in the pure core; the app makes today's bytes, keeps the writer
//! for the installer's own paths, and asks the human where a package question needs one. A
//! drawer argument left out is the one the shared drawer lookup finds above the logical working
//! folder, with a CTX_DIR that names another drawer refused at the engine's gate.

pub(crate) mod answer;
pub(crate) mod assembly;
pub(crate) mod schema;
pub(crate) mod writer;

use std::io::Write;

use ctx_storage::sys::q;

/// The line on stderr, then the exit code.
pub(crate) fn say(rc: i32, line: &[u8]) -> i32 {
    let _ = std::io::stderr().write_all(&q(&[line, b"\n"]));
    rc
}

/// The answer on stdout: rc 0, or rc 2 when it cannot be written.
pub(crate) fn emit(b: &[u8]) -> i32 {
    if b.is_empty() {
        return 0;
    }
    match ctx_storage::sys::stdout_writer().and_then(|mut o| o.write_all(b)) {
        Ok(()) => 0,
        Err(_) => say(
            2,
            b"config: error: the answer cannot be written (ERR_STORAGE_WRITE)",
        ),
    }
}

/// The configuration owner embedded in a run that takes the signals itself.
pub(crate) fn embed() {
    writer::embed();
}

/// cfg_effective_driver: the configured storage driver, else posix.
pub(crate) fn effective_driver(ctx: &[u8]) -> Vec<u8> {
    ctx_storage::conf::driver(ctx).unwrap_or_else(|| b"posix".to_vec())
}

/// cfg_official_catalog: the official catalog's address, pinned to the release tag this binary
/// was built from; a workspace turns it off with catalog.official: none.
pub(crate) fn official_catalog() -> Vec<u8> {
    q(&[
        b"ahmetegesel/contexture/extensions@v",
        env!("CARGO_PKG_VERSION").as_bytes(),
    ])
}
