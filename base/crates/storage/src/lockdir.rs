//! The lock folder the core writers share: `<dir>/<name>.lock`, a folder holding its holder's
//! pid, taken by one mkdir and given back by removing it. A waiter takes over a holder that died
//! only under a guard file the operating system locks for its taker, so no two waiters remove the
//! same lock and a lock another writer just took is never removed, and a release removes the lock
//! only while its pid names the releaser.

use std::fs;
use std::time::Duration;

use crate::sys::{alive_lock, is_dir, own_start_token, path_of, q, remove_tree};

/// The contract's poll step: the wait handed in by the caller is spent in polls this far
/// apart, the product's [`crate::LOCK_WAIT`] being 600 polls.
const POLL_MS: u64 = 100;
/// A lock made without its pid yet gets this many polls for its holder to write one.
const GRACE: usize = 10;
/// A release retries the guard this far apart while its handed wait runs.
const RELEASE_MS: u64 = 5;

/// The lock's wait steps as values: poll spacing, pid-less grace, and the release guard retry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LockSteps {
    pub poll: Duration,
    pub grace: usize,
    pub release_step: Duration,
}

impl LockSteps {
    /// The product values: 100 ms polls, ten grace polls, and a 5 ms release retry step.
    pub const fn product() -> LockSteps {
        LockSteps {
            poll: Duration::from_millis(POLL_MS),
            grace: GRACE,
            release_step: Duration::from_millis(RELEASE_MS),
        }
    }
}

/// A lock step's refusal: the holder pid could not be written, or a holder kept the lock
/// through the whole wait. A printed refusal is the storage layer's [`crate::fail::Refusal`].
#[derive(Debug, PartialEq, Eq)]
pub enum Fail {
    /// the lock folder stood but its holder pid could not be written
    HolderPid,
    /// a holder kept the lock for the whole wait
    Timeout,
}

enum Step {
    Held,
    Busy,
}

/// The guard's file beside the lock. It is never removed: a removal while it is open would let a
/// second process make a new file and lock that one instead.
fn guard_file(lock: &[u8]) -> Vec<u8> {
    q(&[lock, b".take"])
}

/// The guard held for one step of the takeover or the release. The operating system gives it back
/// when the holder exits, so a taker that dies leaves nothing to clear.
struct Guard {
    _file: fs::File,
}

fn guard(lock: &[u8]) -> Option<Guard> {
    for _ in 0..2 {
        let f = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(path_of(&guard_file(lock)));
        let f = match f {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => return None,
        };
        match f.try_lock() {
            Ok(()) => return Some(Guard { _file: f }),
            Err(fs::TryLockError::Error(e)) if e.kind() == std::io::ErrorKind::Interrupted => {
                continue;
            }
            Err(_) => return None,
        }
    }
    None
}

/// The holder pid a lock folder names, its trailing newlines away; empty when it names none.
pub fn holder(lock: &[u8]) -> Vec<u8> {
    let mut b = fs::read(path_of(&q(&[lock, b"/pid"]))).unwrap_or_default();
    while b.last() == Some(&b'\n') {
        b.pop();
    }
    b
}

fn pid_ok(pid: &[u8]) -> bool {
    !pid.is_empty() && pid.iter().all(u8::is_ascii_digit)
}

/// The lock folder made and its holder pid written, under the guard the caller holds.
fn make(lock: &[u8], pid: &[u8], start: Option<u64>) -> Result<Step, Fail> {
    if fs::create_dir(path_of(lock)).is_err() {
        return Ok(Step::Busy);
    }
    if fs::write(path_of(&q(&[lock, b"/pid"])), q(&[pid, b"\n"])).is_err() {
        remove_tree(lock);
        return Err(Fail::HolderPid);
    }
    // The holder's start time, written last and newline ended, so a waiter tells a reused pid
    // from the holder; a torn or absent write is no token, and the pid file's own time decides.
    if let Some(token) = start {
        let _ = fs::write(path_of(&q(&[lock, b"/start"])), format!("{token}\n"));
    }
    Ok(Step::Held)
}

/// One guarded attempt: with the guard held, a lock that stands with no live holder is removed
/// and the lock is made; a live holder's lock, or one in its pid-less grace, is left.
fn attempt(
    lock: &[u8],
    pid: &[u8],
    start: Option<u64>,
    grace: usize,
    miss: &mut usize,
    own_pid: Option<&[u8]>,
) -> Result<Step, Fail> {
    let Some(_g) = guard(lock) else {
        return Ok(Step::Busy);
    };
    for _ in 0..2 {
        if !is_dir(lock) {
            return make(lock, pid, start);
        }
        let p = holder(lock);
        if !pid_ok(&p) {
            *miss += 1;
            if *miss < grace {
                return Ok(Step::Busy);
            }
            *miss = 0;
            remove_tree(lock);
        } else if own_pid.is_some_and(|own| p.as_slice() == own) {
            *miss = 0;
            remove_tree(lock);
        } else if alive_lock(&p, lock) {
            *miss = 0;
            return Ok(Step::Busy);
        } else {
            remove_tree(lock);
        }
    }
    Ok(Step::Busy)
}

/// The lock taken as its writer takes it: a wait of the duration handed in, spent in polls
/// `POLL_MS` apart, a dead holder taken over at once, a pid-less lock given `GRACE` polls.
///
/// # Errors
///
/// Returns [`Fail::HolderPid`] when the lock folder was made but its holder pid could not be
/// written, and [`Fail::Timeout`] when a live holder kept the lock for the whole wait.
pub fn take(lock: &[u8], pid: &[u8], wait: Duration) -> Result<(), Fail> {
    take_steps(lock, pid, own_start_token(), wait, LockSteps::product())
}

/// The lock taken with the wait steps and the holder's own start time handed in as values.
///
/// # Errors
///
/// Returns [`Fail::HolderPid`] when the lock folder was made but its holder pid could not be
/// written, and [`Fail::Timeout`] when a live holder kept the lock for the whole wait.
pub fn take_steps(
    lock: &[u8],
    pid: &[u8],
    start: Option<u64>,
    wait: Duration,
    steps: LockSteps,
) -> Result<(), Fail> {
    take_steps_owned(lock, pid, start, wait, steps, None)
}

/// The lock taken with the wait steps and start time handed in, and with an own process id
/// whose standing lock folder is treated as dead because the caller's in-memory turn shows no
/// other change of this program holds it.
///
/// # Errors
///
/// Returns [`Fail::HolderPid`] when the lock folder was made but its holder pid could not be
/// written, and [`Fail::Timeout`] when a live holder kept the lock for the whole wait.
pub fn take_steps_owned(
    lock: &[u8],
    pid: &[u8],
    start: Option<u64>,
    wait: Duration,
    steps: LockSteps,
    own_pid: Option<&[u8]>,
) -> Result<(), Fail> {
    let mut miss = 0;
    let poll_ms = u64::try_from(steps.poll.as_millis())
        .unwrap_or(u64::MAX)
        .max(1);
    for _ in 0..crate::polls(wait, poll_ms) {
        match attempt(lock, pid, start, steps.grace, &mut miss, own_pid)? {
            Step::Held => return Ok(()),
            Step::Busy => {}
        }
        std::thread::sleep(Duration::from_millis(poll_ms));
    }
    Err(Fail::Timeout)
}

/// The lock taken once, without waiting: a lock whose holder died is removed and taken, a live
/// holder's or a pid-less one is left. False when not taken.
pub fn try_take(lock: &[u8], pid: &[u8], start: Option<u64>) -> bool {
    try_take_owned(lock, pid, start, None)
}

/// The lock taken once with an own process id whose standing lock folder is treated as dead
/// under the caller's in-memory turn.
pub fn try_take_owned(lock: &[u8], pid: &[u8], start: Option<u64>, own_pid: Option<&[u8]>) -> bool {
    let mut miss = 0;
    matches!(
        attempt(lock, pid, start, GRACE, &mut miss, own_pid),
        Ok(Step::Held)
    )
}

/// The lock given back: removed under the guard only while its pid names the releaser, so a lock
/// another writer took over stands. The guard is waited on up to the product's lock wait; left
/// standing past it, the lock is freed by this process's next change there or the next writer
/// after this process exits.
pub fn release(lock: &[u8], pid: &[u8]) {
    release_steps(lock, pid, crate::LOCK_WAIT, LockSteps::product());
}

/// The lock given back with the wait and the release steps handed in as values: while the lock
/// folder stands the guard is retried at `release_step` spacing for up to `wait` (one attempt at
/// least), and the lock is removed only while its pid names the releaser. A lock folder already
/// gone returns at once; a guard still held past the wait leaves the lock standing for this
/// process's next change there or the next writer after exit.
pub fn release_steps(lock: &[u8], pid: &[u8], wait: Duration, steps: LockSteps) {
    let release_step_ms = u64::try_from(steps.release_step.as_millis())
        .unwrap_or(u64::MAX)
        .max(1);
    for _ in 0..crate::polls(wait, release_step_ms).max(1) {
        if !is_dir(lock) {
            return;
        }
        let Some(_g) = guard(lock) else {
            std::thread::sleep(steps.release_step);
            continue;
        };
        if holder(lock) == pid {
            remove_tree(lock);
        }
        return;
    }
}

#[cfg(test)]
mod tests {
    use super::{holder, release, take, take_steps, try_take, LockSteps, GRACE};
    use crate::sys::{mkdir_p, path_of, q, remove_tree};

    fn scratch(name: &str) -> Vec<u8> {
        let base = crate::sys::env_bytes("TMPDIR");
        let base = if base.is_empty() {
            b"/tmp".to_vec()
        } else {
            base
        };
        let dir = q(&[
            &base,
            b"/contexture-lockdir-",
            &crate::sys::env_bytes("USER"),
            b"/",
            name.as_bytes(),
            b"/",
            std::process::id().to_string().as_bytes(),
        ]);
        let _ = remove_tree(&dir);
        assert!(mkdir_p(&dir));
        dir
    }

    fn dead_pid() -> Vec<u8> {
        let mut n = 900_000u32;
        while crate::sys::alive(n.to_string().as_bytes()) {
            n += 1;
        }
        n.to_string().into_bytes()
    }

    #[test]
    fn a_dead_holders_lock_is_taken_over_and_a_live_one_is_waited_on() {
        let dir = scratch("takeover");
        let lock = q(&[&dir, b"/store-docs.lock"]);
        let mine = std::process::id().to_string().into_bytes();
        assert_eq!(take(&lock, &mine, crate::LOCK_WAIT), Ok(()));
        assert_eq!(holder(&lock), mine);
        release(&lock, &mine);
        assert!(!crate::sys::is_dir(&lock));

        let dead = dead_pid();
        assert!(std::fs::create_dir(path_of(&lock)).is_ok());
        assert!(std::fs::write(path_of(&q(&[&lock, b"/pid"])), q(&[&dead, b"\n"])).is_ok());
        assert_eq!(take(&lock, &mine, crate::LOCK_WAIT), Ok(()));
        assert_eq!(holder(&lock), mine);
        release(&lock, &mine);
        let _ = remove_tree(&dir);
    }

    #[test]
    fn a_release_leaves_a_lock_another_writer_took() {
        let dir = scratch("release");
        let lock = q(&[&dir, b"/config.lock"]);
        let mine = std::process::id().to_string().into_bytes();
        let other = b"999999".to_vec();
        assert!(std::fs::create_dir(path_of(&lock)).is_ok());
        assert!(std::fs::write(path_of(&q(&[&lock, b"/pid"])), q(&[&other, b"\n"])).is_ok());
        release(&lock, &mine);
        assert!(crate::sys::is_dir(&lock));
        assert_eq!(holder(&lock), other);
        release(&lock, &other);
        assert!(!crate::sys::is_dir(&lock));
        let _ = remove_tree(&dir);
    }

    #[test]
    fn a_lock_made_without_its_pid_gets_its_grace() {
        let dir = scratch("grace");
        let lock = q(&[&dir, b"/store-g.lock"]);
        let mine = std::process::id().to_string().into_bytes();
        assert!(std::fs::create_dir(path_of(&lock)).is_ok());
        let mut miss = 0;
        for _ in 0..GRACE - 1 {
            loop {
                let before = miss;
                assert!(matches!(
                    super::attempt(&lock, &mine, None, GRACE, &mut miss, None),
                    Ok(super::Step::Busy)
                ));
                if miss > before {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(1));
            }
        }
        assert_eq!(miss, GRACE - 1);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        loop {
            match super::attempt(&lock, &mine, None, GRACE, &mut miss, None) {
                Ok(super::Step::Held) => break,
                Ok(super::Step::Busy) => {
                    assert!(
                        std::time::Instant::now() < deadline,
                        "the grace ends and the lock is taken once the guard is free"
                    );
                    std::thread::sleep(std::time::Duration::from_millis(1));
                }
                Err(_) => panic!("the grace attempt writes its holder pid"),
            }
        }
        assert_eq!(holder(&lock), mine);
        release(&lock, &mine);
        let _ = remove_tree(&dir);
    }

    #[cfg(windows)]
    #[test]
    fn a_lock_a_reused_pid_took_with_a_foreign_start_token_is_taken_over() {
        let dir = scratch("reuse");
        let lock = q(&[&dir, b"/store-reuse.lock"]);
        let mine = std::process::id().to_string().into_bytes();
        assert!(std::fs::create_dir(path_of(&lock)).is_ok());
        assert!(std::fs::write(path_of(&q(&[&lock, b"/pid"])), q(&[&mine, b"\n"])).is_ok());
        // this process is live, but the start time is not its own: the lock names a pid another
        // writer took after the lock was written
        assert!(std::fs::write(path_of(&q(&[&lock, b"/start"])), b"0\n").is_ok());
        assert_eq!(take(&lock, &mine, crate::LOCK_WAIT), Ok(()));
        assert_eq!(holder(&lock), mine);
        release(&lock, &mine);
        let _ = remove_tree(&dir);
    }

    #[test]
    fn the_take_without_waiting_leaves_a_live_holders_lock() {
        let dir = scratch("try");
        let lock = q(&[&dir, b"/store-t.lock"]);
        let mine = std::process::id().to_string().into_bytes();
        assert!(std::fs::create_dir(path_of(&lock)).is_ok());
        assert!(std::fs::write(path_of(&q(&[&lock, b"/pid"])), q(&[&mine, b"\n"])).is_ok());
        assert!(!try_take(&lock, b"999998", None));
        assert_eq!(holder(&lock), mine);
        release(&lock, &mine);
        assert!(!crate::sys::is_dir(&lock));
        // a parallel test's forked child can inherit this guard's lock until it execs; the
        // release retries the guard, so the freed lock is retried within a bounded window too
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while !try_take(&lock, b"999998", None) {
            assert!(
                std::time::Instant::now() < deadline,
                "the freed lock is taken once the guard is free"
            );
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        assert_eq!(holder(&lock), b"999998");
        release(&lock, b"999998");
        let _ = remove_tree(&dir);
    }

    #[test]
    fn a_chosen_start_token_is_written_beside_the_lock_pid_and_none_writes_none() {
        let dir = scratch("start-token");
        let mine = std::process::id().to_string().into_bytes();
        let with_token = q(&[&dir, b"/store-token.lock"]);
        assert_eq!(
            take_steps(
                &with_token,
                &mine,
                Some(123_456),
                crate::LOCK_WAIT,
                LockSteps::product()
            ),
            Ok(())
        );
        assert_eq!(
            std::fs::read(path_of(&q(&[&with_token, b"/start"]))).ok(),
            Some(b"123456\n".to_vec())
        );
        release(&with_token, &mine);
        assert!(!crate::sys::is_dir(&with_token));

        let without = q(&[&dir, b"/store-none.lock"]);
        assert_eq!(
            take_steps(
                &without,
                &mine,
                None,
                crate::LOCK_WAIT,
                LockSteps::product()
            ),
            Ok(())
        );
        assert!(!crate::sys::exists(&q(&[&without, b"/start"])));
        release(&without, &mine);
        assert!(!crate::sys::is_dir(&without));
        let _ = remove_tree(&dir);
    }
}
