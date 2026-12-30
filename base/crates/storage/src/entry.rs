//! The state the caller left the process in, recorded before the Rust runtime's start changes
//! it: which of the descriptors 0, 1, and 2 were closed, whether SIGPIPE was ignored, and the
//! blocked signal mask. The binary's start runs record from a constructor, so every entry
//! answers as the shell file it replaces: a closed descriptor holds a placeholder (the null
//! device opened the other way, so a read of stdin or a write of stdout or stderr refuses) that
//! closes at any exec, so a child sees it closed as a shell's child did; a child starts with
//! the entry mask, SIGPIPE ignored when the caller ignored it; this process keeps an ignored
//! SIGPIPE ignored.

#[cfg(unix)]
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

#[cfg(unix)]
static PIPE_IGNORED: AtomicBool = AtomicBool::new(false);
#[cfg(unix)]
static MASK: [AtomicU64; 16] = [const { AtomicU64::new(0) }; 16];

#[cfg(unix)]
const SIGPIPE: i32 = 13;

#[cfg(unix)]
extern "C" {
    fn signal(signum: std::os::raw::c_int, handler: usize) -> usize;
}

/// Records the entry state and holds each closed standard descriptor with its placeholder.
/// Runs before main, before the runtime opens the null device on a closed descriptor and sets
/// SIGPIPE to ignore; it calls only the C library and stores atomics.
#[cfg(unix)]
pub extern "C" fn record() {
    use std::os::raw::{c_char, c_int};
    extern "C" {
        fn fcntl(fd: c_int, cmd: c_int, ...) -> c_int;
        fn open(path: *const c_char, flags: c_int, ...) -> c_int;
        fn dup2(old: c_int, new: c_int) -> c_int;
        fn close(fd: c_int) -> c_int;
    }
    const F_GETFD: c_int = 1;
    const F_SETFD: c_int = 2;
    const FD_CLOEXEC: c_int = 1;
    const O_RDONLY: c_int = 0;
    const O_WRONLY: c_int = 1;
    for fd in 0..3 {
        // SAFETY: F_GETFD only reads the descriptor's flags
        if unsafe { fcntl(fd, F_GETFD) } != -1 {
            continue;
        }
        let mode = if fd == 0 { O_WRONLY } else { O_RDONLY };
        // SAFETY: the null device opens on the lowest free descriptor
        let p = unsafe { open(c"/dev/null".as_ptr(), mode) };
        if p < 0 {
            continue;
        }
        if p != fd {
            // SAFETY: p and fd are open descriptors; dup2 moves p onto fd
            unsafe { dup2(p, fd) };
            // SAFETY: p was just moved onto fd, so closing it drops the spare descriptor
            unsafe { close(p) };
        }
        // SAFETY: fd is open and the flag only marks it close at an exec
        unsafe { fcntl(fd, F_SETFD, FD_CLOEXEC) };
    }
    // SAFETY: the action is read by setting it to ignore, before any thread starts
    let p = unsafe { signal(SIGPIPE, 1) };
    // SAFETY: the previous action is restored before any thread starts
    unsafe { signal(SIGPIPE, p) };
    let prev = p;
    PIPE_IGNORED.store(prev == 1, Relaxed);
    let mut old = crate::sys::SigSet([0; 16]);
    // SAFETY: a null set reads the calling thread's mask into old without changing it
    unsafe {
        crate::sys::pthread_sigmask(crate::sys::SIG_BLOCK, std::ptr::null(), &mut old);
    }
    for (w, v) in MASK.iter().zip(old.0) {
        w.store(v, Relaxed);
    }
}

/// The off-unix entry record: Windows installs no constructor for the entry state, so nothing
/// is captured before the runtime's start.
#[cfg(not(unix))]
pub extern "C" fn record() {}

#[cfg(unix)]
fn mask() -> crate::sys::SigSet {
    let mut s = crate::sys::SigSet([0; 16]);
    for (v, w) in s.0.iter_mut().zip(&MASK) {
        *v = w.load(Relaxed);
    }
    s
}

/// Whether the signal was blocked when the process started.
#[cfg(unix)]
pub fn blocked(sig: i32) -> bool {
    let s = mask();
    // SAFETY: s is a signal set the C library filled
    unsafe { crate::sys::sigismember(&s, sig) == 1 }
}

#[cfg(not(unix))]
pub fn blocked(_sig: i32) -> bool {
    false
}

/// A broken pipe ends the process by SIGPIPE, as it ended the shell file each entry replaces,
/// unless the caller ignored the signal, which a shell can neither trap nor reset: the write
/// then fails as it failed in the shell. The runtime's start left the signal ignored.
#[cfg(unix)]
pub fn sigpipe() {
    if !PIPE_IGNORED.load(Relaxed) {
        // SAFETY: restores one signal's default action before any thread or child starts
        unsafe {
            signal(SIGPIPE, 0);
        }
    }
}

/// The off-unix entry signal state: Windows starts no process with SIGPIPE, so the entry
/// records and restores nothing.
#[cfg(not(unix))]
pub fn sigpipe() {}

/// Whether the caller started this process with SIGPIPE ignored.
#[cfg(unix)]
pub fn pipe_ignored() -> bool {
    PIPE_IGNORED.load(Relaxed)
}

#[cfg(not(unix))]
pub fn pipe_ignored() -> bool {
    false
}

/// Whether a broken pipe ends the process by SIGPIPE, as it ended the shell: the caller left
/// the signal neither ignored nor blocked, else the write fails as the shell's write failed.
#[cfg(unix)]
pub fn pipe_kills() -> bool {
    !pipe_ignored() && !blocked(SIGPIPE)
}

/// Off unix no SIGPIPE ends a write: a broken pipe reads as a failed write the caller reports.
#[cfg(not(unix))]
pub fn pipe_kills() -> bool {
    true
}

/// A child starts in the signal state the caller left this process in, as a shell's child
/// did: the entry mask (replacing the mask on_signals adds, which std's Command passes on),
/// and SIGPIPE ignored when the caller ignored it (std's Command resets it). The
/// placeholders of closed descriptors close at the exec by themselves. Async signal safe.
#[cfg(unix)]
pub fn child(c: &mut std::process::Command) {
    crate::count::child_start();
    use std::os::unix::process::CommandExt;
    let s = mask();
    let ignore = PIPE_IGNORED.load(Relaxed);
    // SAFETY: pre_exec runs the closure in the forked child; child_signals calls only signal
    // and pthread_sigmask over a set made before the fork
    unsafe {
        c.pre_exec(move || child_signals(ignore, s));
    }
}

/// The child's signal state, set after the fork and before the exec; async signal safe.
#[cfg(unix)]
fn child_signals(ignore: bool, s: crate::sys::SigSet) -> std::io::Result<()> {
    if ignore {
        // SAFETY: the child resets SIGPIPE to ignore before its exec
        unsafe { signal(SIGPIPE, 1) };
    }
    // SAFETY: s was made before the fork; the child restores it with a null old set
    unsafe { crate::sys::pthread_sigmask(crate::sys::SIG_SETMASK, &s, std::ptr::null_mut()) };
    Ok(())
}

/// The off-unix child setup: the Windows child path carries the entry state; only the
/// child-start record is taken before the spawn.
#[cfg(not(unix))]
pub fn child(_c: &mut std::process::Command) {
    crate::count::child_start();
}
