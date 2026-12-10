//! The held turn paths a signal handler removes: the loop registers a taken turn's lock folder
//! here and forgets it when the turn drops, so an app that owns the signals (and the data
//! program behind a module's own door) removes exactly what a signal interrupts, never a path
//! re-derived outside the loop.

use std::sync::Mutex;

use ctx_storage::sys::remove_tree;

/// The lock folders the turns currently hold, in take order.
static HELD: Mutex<Vec<Vec<u8>>> = Mutex::new(Vec::new());

/// Register one held turn's lock folder.
pub fn hold(path: &[u8]) {
    let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner());
    held.push(path.to_vec());
}

/// Forget one turn's lock folder, once the turn removed it.
pub fn release(path: &[u8]) {
    let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner());
    held.retain(|p| p != path);
}

/// Remove every held turn's lock folder, the handler a signal's cleanup runs.
pub fn clean_now() {
    let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner());
    for path in held.drain(..) {
        remove_tree(&path);
    }
}
