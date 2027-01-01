//! The process registry: one process-wide state holding the file driver's two in-memory lists,
//! the turn floor's queues, and the cleanup holds a signal handler drains. A wait is first come
//! first served in memory; the mutex is a leaf held only for field updates and released while a
//! ticket waits, so no disk work runs under it.

use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, Once};
use std::time::{Duration, Instant};

use crate::sys::{os_bytes, path_of};

/// Which queue a lease belongs to: the file driver's namespace locks, or the turns above every
/// driver.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Floor {
    Driver,
    Turn,
}

/// The process registry's live counts: held or waited locks, in-flight batches, and cleanup
/// holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Occupancy {
    pub driver_locks: usize,
    pub batches: usize,
    pub turns: usize,
    pub holds: usize,
}

/// Why a lease was not granted: a non-blocking try found the slot busy, or the handed wait ran
/// out while waiting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    Busy,
    Timeout,
}

struct LockSlot {
    key: Vec<u8>,
    holder: Option<u64>,
    waiters: VecDeque<u64>,
}

struct BatchSlot {
    key: Vec<u8>,
    owner: u64,
}

/// Whether a held path is a stage file or a lock folder, so cleanup removes files first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathKind {
    File,
    Folder,
}

pub(crate) enum HoldEntry {
    DriverCell(Arc<Mutex<crate::posix::held::HeldState>>),
    FrontCell(Arc<Mutex<crate::front::Held>>),
    Path { kind: PathKind, path: Vec<u8> },
}

struct HoldSlot {
    id: u64,
    entry: HoldEntry,
}

struct State {
    next_change: u64,
    driver_locks: Vec<LockSlot>,
    turns: Vec<LockSlot>,
    batches: Vec<BatchSlot>,
    holds: Vec<HoldSlot>,
    armed: bool,
    sigpipe_count: usize,
    sigpipe_prev: usize,
}

impl State {
    const fn new() -> State {
        State {
            next_change: 0,
            driver_locks: Vec::new(),
            turns: Vec::new(),
            batches: Vec::new(),
            holds: Vec::new(),
            armed: false,
            sigpipe_count: 0,
            sigpipe_prev: 0,
        }
    }

    fn next_id(&mut self) -> u64 {
        self.next_change += 1;
        self.next_change
    }

    fn locks_mut(&mut self, floor: Floor) -> &mut Vec<LockSlot> {
        match floor {
            Floor::Driver => &mut self.driver_locks,
            Floor::Turn => &mut self.turns,
        }
    }
}

struct Registry {
    state: Mutex<State>,
    cv: Condvar,
}

static PROCESS: Registry = Registry {
    state: Mutex::new(State::new()),
    cv: Condvar::new(),
};

static SHELL_ARMED: Once = Once::new();

fn locked() -> MutexGuard<'static, State> {
    PROCESS.state.lock().unwrap_or_else(|e| e.into_inner())
}

/// A canonical identity for one path: the canonical path when it exists, else the canonical
/// parent joined with its base name, else the normalized logical path.
pub fn identity(path: &[u8]) -> Vec<u8> {
    let p = path_of(path);
    if let Ok(c) = std::fs::canonicalize(&p) {
        return os_bytes(c.as_os_str());
    }
    if let Ok(c) = p
        .parent()
        .map_or_else(|| std::fs::canonicalize(&p), std::fs::canonicalize)
    {
        let mut out = os_bytes(c.as_os_str());
        if let Some(base) = p.file_name() {
            let b = os_bytes(base);
            if !b.is_empty() {
                if !out.ends_with(b"/") {
                    out.push(b'/');
                }
                out.extend_from_slice(&b);
            }
        }
        return out;
    }
    crate::sys::logical(path)
}

/// One held turn in memory: the floor, the identity key, the holder's change id, and the wait
/// left after the memory queue. Dropping it gives the turn back and promotes the next waiter.
#[derive(Debug)]
pub struct Lease {
    floor: Floor,
    key: Vec<u8>,
    id: u64,
    remaining: Duration,
}

impl Lease {
    pub fn floor(&self) -> Floor {
        self.floor
    }

    pub fn key(&self) -> &[u8] {
        &self.key
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    /// The wait handed in minus the time spent waiting in memory.
    pub fn remaining(&self) -> Duration {
        self.remaining
    }
}

impl Drop for Lease {
    fn drop(&mut self) {
        let mut st = locked();
        let slots = st.locks_mut(self.floor);
        let Some(i) = slots.iter().position(|s| s.key == self.key) else {
            return;
        };
        if slots[i].holder != Some(self.id) {
            return;
        }
        if let Some(next) = slots[i].waiters.pop_front() {
            slots[i].holder = Some(next);
        } else {
            slots.remove(i);
        }
        drop(st);
        PROCESS.cv.notify_all();
    }
}

/// The next unique change id of this process.
pub fn change_id() -> u64 {
    locked().next_id()
}

/// Take a floor's slot for the path first come first served, waiting at most `wait` in memory.
pub fn acquire(floor: Floor, path: &[u8], wait: Duration) -> Result<Lease, Refused> {
    let key = identity(path);
    let start = Instant::now();
    let deadline = start.checked_add(wait);
    let mut st = locked();
    let id = st.next_id();
    let idx = {
        let slots = st.locks_mut(floor);
        match slots.iter().position(|s| s.key == key) {
            Some(i) => i,
            None => {
                slots.push(LockSlot {
                    key: key.clone(),
                    holder: None,
                    waiters: VecDeque::new(),
                });
                slots.len() - 1
            }
        }
    };
    let granted = {
        let slots = st.locks_mut(floor);
        match slots.get_mut(idx) {
            Some(slot) if slot.holder.is_none() && slot.waiters.is_empty() => {
                slot.holder = Some(id);
                true
            }
            Some(slot) => {
                slot.waiters.push_back(id);
                false
            }
            None => false,
        }
    };
    if granted {
        drop(st);
        return Ok(Lease {
            floor,
            key,
            id,
            remaining: wait,
        });
    }
    loop {
        {
            let slots = st.locks_mut(floor);
            let held_now = slots
                .iter()
                .find(|s| s.key == key)
                .is_some_and(|s| s.holder == Some(id));
            if held_now {
                let remaining = wait.saturating_sub(start.elapsed());
                drop(st);
                return Ok(Lease {
                    floor,
                    key,
                    id,
                    remaining,
                });
            }
        }
        let now = Instant::now();
        let left = match deadline {
            Some(dl) => {
                if now >= dl {
                    break;
                }
                dl.saturating_duration_since(now)
            }
            None => wait,
        };
        let (guard, _) = match PROCESS.cv.wait_timeout(st, left) {
            Ok(r) => r,
            Err(p) => p.into_inner(),
        };
        st = guard;
    }
    {
        let slots = st.locks_mut(floor);
        if let Some(i) = slots.iter().position(|s| s.key == key) {
            if slots[i].holder == Some(id) {
                let remaining = wait.saturating_sub(start.elapsed());
                drop(st);
                return Ok(Lease {
                    floor,
                    key,
                    id,
                    remaining,
                });
            }
            if let Some(w) = slots[i].waiters.iter().position(|&x| x == id) {
                slots[i].waiters.remove(w);
            }
            if slots[i].holder.is_none() && slots[i].waiters.is_empty() {
                slots.remove(i);
            }
        }
    }
    drop(st);
    PROCESS.cv.notify_all();
    Err(Refused::Timeout)
}

/// Take a floor's slot for the path only when it is free: held or with a waiter answers
/// [`Refused::Busy`].
pub fn try_acquire(floor: Floor, path: &[u8]) -> Result<Lease, Refused> {
    let key = identity(path);
    let mut st = locked();
    {
        let slots = st.locks_mut(floor);
        if let Some(slot) = slots.iter().find(|s| s.key == key) {
            if slot.holder.is_some() || !slot.waiters.is_empty() {
                return Err(Refused::Busy);
            }
        }
    }
    let id = st.next_id();
    let slots = st.locks_mut(floor);
    if let Some(slot) = slots.iter_mut().find(|s| s.key == key) {
        slot.holder = Some(id);
    } else {
        slots.push(LockSlot {
            key: key.clone(),
            holder: Some(id),
            waiters: VecDeque::new(),
        });
    }
    Ok(Lease {
        floor,
        key,
        id,
        remaining: Duration::ZERO,
    })
}

/// Claim one in-flight batch under its stage identity before its stage is made.
pub fn claim_batch(key: &[u8], change_id: u64) -> bool {
    let mut st = locked();
    if st.batches.iter().any(|b| b.key == key) {
        return false;
    }
    st.batches.push(BatchSlot {
        key: key.to_vec(),
        owner: change_id,
    });
    true
}

/// Release one in-flight batch claim at the end of its change.
pub fn release_batch(key: &[u8]) {
    let mut st = locked();
    st.batches.retain(|b| b.key != key);
}

/// Whether this process's in-flight batch list names the stage identity.
pub fn batch_in_flight(key: &[u8]) -> bool {
    locked().batches.iter().any(|b| b.key == key)
}

/// The change id that claimed the stage identity, when the batch list names it.
pub fn batch_owner(key: &[u8]) -> Option<u64> {
    locked()
        .batches
        .iter()
        .find(|b| b.key == key)
        .map(|b| b.owner)
}

/// The live counts of the process registry.
pub fn occupancy() -> Occupancy {
    let st = locked();
    Occupancy {
        driver_locks: st
            .driver_locks
            .iter()
            .filter(|s| s.holder.is_some() || !s.waiters.is_empty())
            .count(),
        batches: st.batches.len(),
        turns: st
            .turns
            .iter()
            .filter(|s| s.holder.is_some() || !s.waiters.is_empty())
            .count(),
        holds: st.holds.len(),
    }
}

/// How many waiters stand in a floor's queue for the path.
pub fn waiters(floor: Floor, path: &[u8]) -> usize {
    let key = identity(path);
    let st = locked();
    let slots = match floor {
        Floor::Driver => &st.driver_locks,
        Floor::Turn => &st.turns,
    };
    slots
        .iter()
        .find(|s| s.key == key)
        .map_or(0, |s| s.waiters.len())
}

/// One driver guard cell's registration in the cleanup holds; dropping it removes the entry.
pub(crate) struct HoldToken {
    id: u64,
}

impl Drop for HoldToken {
    fn drop(&mut self) {
        let mut st = locked();
        st.holds.retain(|h| h.id != self.id);
    }
}

/// Register one driver call's guard cell for the app's signal cleanup.
pub(crate) fn register_driver_cell(cell: Arc<Mutex<crate::posix::held::HeldState>>) -> HoldToken {
    let mut st = locked();
    let id = st.next_id();
    st.holds.push(HoldSlot {
        id,
        entry: HoldEntry::DriverCell(cell),
    });
    HoldToken { id }
}

/// Register one front door call's held state for the app's signal cleanup.
pub(crate) fn register_front_cell(cell: Arc<Mutex<crate::front::Held>>) -> HoldToken {
    let mut st = locked();
    let id = st.next_id();
    st.holds.push(HoldSlot {
        id,
        entry: HoldEntry::FrontCell(cell),
    });
    HoldToken { id }
}

/// Register one held stage file or lock folder for the app's signal cleanup: only once the app
/// has declared its handler.
pub fn hold_path(kind: PathKind, path: &[u8]) {
    let mut st = locked();
    if !st.armed {
        return;
    }
    let id = st.next_id();
    st.holds.push(HoldSlot {
        id,
        entry: HoldEntry::Path {
            kind,
            path: path.to_vec(),
        },
    });
}

/// Forget one held stage file or lock folder once it landed, was removed, or the turn dropped.
pub fn release_path(kind: PathKind, path: &[u8]) {
    let mut st = locked();
    st.holds.retain(|h| {
        !matches!(
            &h.entry,
            HoldEntry::Path {
                kind: k,
                path: p
            } if *k == kind && p.as_slice() == path
        )
    });
}

/// The cleanup holds drained under the registry guard: every settled cell's lock is still held,
/// the front cell guards first and the driver cell guards after, and the memory registrations
/// wait to be released once the exit seam returns.
struct Drained<'a> {
    any: bool,
    front: Vec<MutexGuard<'a, crate::front::Held>>,
    drivers: Vec<MutexGuard<'a, crate::posix::held::HeldState>>,
    released: Vec<crate::posix::held::Released>,
}

/// Clean every hold under the caller's registry guard: front cells stop children and remove
/// their transients, driver cells settle rollback first, then held files are removed, then held
/// lock and turn folders. Each settled cell's lock stays in the returned [`Drained`] across the
/// exit seam so no writer takes its next step before the process ends; a returning seam releases
/// the guards in order and drops the memory registrations outside both locks.
fn drain_holds<'a>(holds: &'a [HoldSlot], state: &mut State) -> Drained<'a> {
    let mut any = false;
    let mut front_cells = Vec::new();
    let mut driver_cells = Vec::new();
    let mut files = Vec::new();
    let mut folders = Vec::new();
    for slot in holds {
        match &slot.entry {
            HoldEntry::FrontCell(cell) => front_cells.push(cell),
            HoldEntry::DriverCell(cell) => driver_cells.push(cell),
            HoldEntry::Path {
                kind: PathKind::File,
                path,
            } => files.push(path.as_slice()),
            HoldEntry::Path {
                kind: PathKind::Folder,
                path,
            } => folders.push(path.as_slice()),
        }
    }
    let mut front = Vec::with_capacity(front_cells.len());
    for cell in front_cells {
        let mut h = cell.lock().unwrap_or_else(|e| e.into_inner());
        if h.armed {
            any = true;
            crate::front::release_held(&mut h);
        }
        front.push(h);
    }
    let mut drivers = Vec::with_capacity(driver_cells.len());
    let mut released = Vec::with_capacity(driver_cells.len());
    for cell in driver_cells {
        any = true;
        let mut st = cell.lock().unwrap_or_else(|e| e.into_inner());
        let mut r = crate::posix::held::settle_state(&mut st);
        if let Some(key) = r.take_batch() {
            state.batches.retain(|b| b.key != key);
        }
        crate::posix::held::release_disk(&mut r);
        drivers.push(st);
        released.push(r);
    }
    for path in files {
        any = true;
        let _ = std::fs::remove_file(path_of(path));
    }
    for path in folders {
        any = true;
        crate::sys::remove_tree(path);
    }
    Drained {
        any,
        front,
        drivers,
        released,
    }
}

/// Drain the process registry under its guard, then exit through the handed function while the
/// guard and every settled cell's lock are still held; they never drop before the exit.
pub fn drain_and_exit(code: i32, exit: fn(i32) -> !) -> ! {
    let mut guard = locked();
    let holds = std::mem::take(&mut guard.holds);
    let _drained = drain_holds(&holds, &mut guard);
    exit(code)
}

/// The same drain with the exit handed in as a seam for tests: the registry guard and every
/// settled cell's lock stay held while the seam runs, then release in order (cell guards, holds,
/// registry guard) and the memory registrations drop outside both locks.
pub fn drain_and_exit_with(code: i32, exit: impl FnOnce(i32)) {
    let mut guard = locked();
    let holds = std::mem::take(&mut guard.holds);
    let released = {
        let drained = drain_holds(&holds, &mut guard);
        exit(code);
        let Drained {
            front,
            drivers,
            released,
            ..
        } = drained;
        drop(front);
        drop(drivers);
        released
    };
    drop(holds);
    drop(guard);
    for r in released {
        crate::posix::held::release_released(r);
    }
}

fn shell_drain(code: i32, exit: impl FnOnce(bool, i32)) {
    let mut guard = locked();
    let holds = std::mem::take(&mut guard.holds);
    let released = {
        let drained = drain_holds(&holds, &mut guard);
        let any = drained.any;
        exit(any, code);
        let Drained {
            front,
            drivers,
            released,
            ..
        } = drained;
        drop(front);
        drop(drivers);
        released
    };
    drop(holds);
    drop(guard);
    for r in released {
        crate::posix::held::release_released(r);
    }
}

/// The started shell's drain with the exit handed in as a seam for tests: the exit receives the
/// signal code when any hold stood and the code minus the signal when none did, symmetric to
/// [`drain_and_exit_with`].
pub fn shell_on_signal_with(code: i32, exit: impl FnOnce(i32)) {
    shell_drain(code, |any, code| {
        exit(if any { code } else { code - 128 });
    });
}

pub(crate) fn shell_on_signal(code: i32) -> ! {
    shell_drain(code, |any, code| {
        if any {
            crate::sys::exit_now(code);
        } else {
            crate::sys::die_by(code - 128);
        }
    });
    crate::sys::exit_now(code)
}

/// The started shell's arm hook, installed once through the one registry: declares the handler
/// and starts the signal thread that drains every hold under the registry guard before exiting.
pub(crate) fn arm_shell_handler() {
    declare_app_handler();
    SHELL_ARMED.call_once(|| crate::sys::on_signals(shell_on_signal));
}

/// Whether the registry's state guard is currently held, for the signal seam's probe.
pub fn is_locked() -> bool {
    PROCESS.state.try_lock().is_err()
}

/// The app declares its signal handler before its first thread: library calls' holds register
/// from then on. The library itself installs no handler.
pub fn declare_app_handler() {
    locked().armed = true;
}

/// Whether the app has declared its signal handler.
pub fn app_handled() -> bool {
    locked().armed
}

/// One process-counted SIGPIPE guard taken: the first sets SIGPIPE to ignore and remembers the
/// action in force before it.
pub(crate) fn acquire_sigpipe_guard() {
    let mut st = locked();
    if st.sigpipe_count == 0 {
        st.sigpipe_prev = crate::sys::sigpipe_ignore();
    }
    st.sigpipe_count += 1;
}

/// One process-counted SIGPIPE guard dropped: the prior action returns only when the last guard
/// drops.
pub(crate) fn release_sigpipe_guard() {
    let mut st = locked();
    if st.sigpipe_count == 0 {
        return;
    }
    st.sigpipe_count -= 1;
    if st.sigpipe_count == 0 {
        crate::sys::sigpipe_restore(st.sigpipe_prev);
    }
}

#[cfg(test)]
mod tests {
    use super::{
        acquire, app_handled, declare_app_handler, occupancy, register_driver_cell, Floor,
    };
    use crate::sys::{os_bytes, q};
    use std::sync::Arc;
    use std::time::Duration;

    #[test]
    fn a_poisoned_registry_mutex_is_recovered() {
        let _ = std::panic::catch_unwind(|| {
            let _guard = super::PROCESS
                .state
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            panic!("planted poison");
        });
        let base = std::env::temp_dir();
        let dir = os_bytes(base.as_os_str());
        let path = q(&[&dir, b"/ctx-registry-poison"]);
        let lease = acquire(Floor::Driver, &path, Duration::from_secs(1))
            .expect("the poisoned registry still grants a lease");
        assert_eq!(lease.floor(), Floor::Driver);
        let id = lease.id();
        drop(lease);
        let again = acquire(Floor::Driver, &path, Duration::from_secs(1))
            .expect("the slot was released after poison");
        assert!(again.id() > id, "a change id is never reused");
        drop(again);
    }

    #[test]
    fn an_app_handler_declaration_arms_holds_and_a_token_registers_and_removes_one() {
        declare_app_handler();
        assert!(app_handled());
        let guard = crate::posix::held::Guard::new(b"", b"", b"1", crate::posix::Waits::product());
        let cell: Arc<_> = guard.cell();
        let before = occupancy().holds;
        let token = register_driver_cell(cell);
        assert_eq!(occupancy().holds, before + 1);
        drop(token);
        assert_eq!(occupancy().holds, before);
    }
}
