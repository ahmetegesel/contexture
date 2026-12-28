//! The held turn paths a signal handler removes and the one exit under the process registry's
//! hold: the loop registers a taken turn's lock folder and a workspace file's stage in the process
//! registry's cleanup holds, and forgets each when it drops, so an app that owns the signals
//! removes exactly what a signal interrupts, never a path re-derived outside the loop. Holds stand
//! only once the app has declared its handler.

use ctx_storage::registry::{self, PathKind};

/// Register one held turn's lock folder.
pub fn hold(path: &[u8]) {
    registry::hold_path(PathKind::Folder, path);
}

/// Forget one turn's lock folder, once the turn removed it.
pub fn release(path: &[u8]) {
    registry::release_path(PathKind::Folder, path);
}

/// Register one held stage file, before it is made, so a signal's cleanup removes it.
pub fn hold_file(path: &[u8]) {
    registry::hold_path(PathKind::File, path);
}

/// Forget one held stage file, once it landed or was removed.
pub fn release_file(path: &[u8]) {
    registry::release_path(PathKind::File, path);
}

/// Drain every hold in the process registry and exit while the registry guard is still held, so
/// no change of the program runs on between the cleanup and the exit.
pub fn clean_then_exit(code: i32) -> ! {
    registry::drain_and_exit(code, ctx_storage::sys::exit_now)
}

/// The same drain with the exit handed in as a seam for tests: the registry guard stays held
/// while the seam runs, and drops only if the seam returns.
pub fn clean_then_exit_with(code: i32, exit: impl FnOnce(i32)) {
    registry::drain_and_exit_with(code, exit);
}
