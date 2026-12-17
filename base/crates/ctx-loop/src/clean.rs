//! The held turn paths a signal handler removes: the loop registers a taken turn's lock folder
//! here and forgets it when the turn drops, so an app that owns the signals (and the data
//! program behind a module's own door) removes exactly what a signal interrupts, never a path
//! re-derived outside the loop.

use std::sync::atomic::{AtomicI32, Ordering::SeqCst};
use std::sync::Mutex;

#[cfg(unix)]
use ctx_storage::sys::alive;
use ctx_storage::sys::{path_of, remove_tree};

/// The lock folders the turns currently hold, in take order.
static HELD: Mutex<Vec<Vec<u8>>> = Mutex::new(Vec::new());

/// The stage files a workspace file write holds, in make order: removed before the locks on a
/// signal, as today's writer removed its stage before its lock.
static FILES: Mutex<Vec<Vec<u8>>> = Mutex::new(Vec::new());

/// The storage child a call is waiting for, or 0: the app's signal cleanup stops it, so a
/// signal never leaves a resolver or its driver running past the verb that asked it.
static CHILD: AtomicI32 = AtomicI32::new(0);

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

/// Register one held stage file, before it is made, so a signal's cleanup removes it.
pub fn hold_file(path: &[u8]) {
    let mut files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    files.push(path.to_vec());
}

/// Forget one held stage file, once it landed or was removed.
pub fn release_file(path: &[u8]) {
    let mut files = FILES.lock().unwrap_or_else(|e| e.into_inner());
    files.retain(|p| p != path);
}

/// Register the storage child a call is waiting for.
pub fn child(pid: i32) {
    CHILD.store(pid, SeqCst);
}

/// Forget the storage child once its call returned.
pub fn release_child(pid: i32) {
    let _ = CHILD.compare_exchange(pid, 0, SeqCst, SeqCst);
}

/// Stop the storage child a signal interrupted: a termination, a bounded wait, then a kill, as
/// the sweep stopped its held child before the loop carried the calls.
pub fn stop_child() {
    let pid = CHILD.swap(0, SeqCst);
    if pid > 1 {
        stop(pid);
    }
}

#[cfg(unix)]
fn stop(pid: i32) {
    extern "C" {
        fn kill(pid: i32, sig: std::os::raw::c_int) -> std::os::raw::c_int;
    }
    // SAFETY: the pid is the child this process spawned and registered; a signal to it only
    // reaches that child
    unsafe {
        kill(pid, 15);
    }
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    let p = pid.to_string();
    while std::time::Instant::now() < deadline && alive(p.as_bytes()) {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    // SAFETY: the same registered child, killed when the termination did not end it
    unsafe {
        kill(pid, 9);
    }
}

#[cfg(not(unix))]
fn stop(_pid: i32) {}

/// Remove every held stage file first, then every held turn's lock folder, and stop the storage
/// child: the handler a signal's cleanup runs.
pub fn clean_now() {
    stop_child();
    {
        let mut files = FILES.lock().unwrap_or_else(|e| e.into_inner());
        for path in files.drain(..) {
            let _ = std::fs::remove_file(path_of(&path));
        }
    }
    let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner());
    for path in held.drain(..) {
        remove_tree(&path);
    }
}
