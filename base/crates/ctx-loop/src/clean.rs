//! The held turn paths a signal handler removes: the loop registers a taken turn's lock folder
//! and a workspace file's stage in the process registry's cleanup holds, and forgets each when it
//! drops, so an app that owns the signals removes exactly what a signal interrupts, never a path
//! re-derived outside the loop. Holds stand only once the app has declared its handler.

use ctx_storage::registry::{self, PathKind};
use ctx_storage::sys::{path_of, remove_tree};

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

/// Remove every held stage file first, then every held turn's lock folder: the handler a
/// signal's cleanup runs until the one hold through exit lands.
pub fn clean_now() {
    let (files, folders) = registry::drain_path_holds();
    for path in files {
        let _ = std::fs::remove_file(path_of(&path));
    }
    for path in folders {
        remove_tree(&path);
    }
}
