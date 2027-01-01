//! What one call holds and gives back on every way out: the namespace lock, its in-memory lease,
//! its temps, a batch's stage and claim, and its undo log. The guard rolls back before it
//! releases the lock; a failed rollback or stage removal keeps the lock and the stage for the
//! next writer and records the notice that names the retained batch. The in-memory lease and hold
//! are released only after the disk lock is given back, and never while the cell lock is held.

use std::sync::{Arc, Mutex};

use super::call::Waits;
use super::undo;

pub(crate) struct HeldState {
    pub(crate) ws: Vec<u8>,
    pub(crate) fallback_tmp: Vec<u8>,
    pub(crate) pid: Vec<u8>,
    pub(crate) ns: Vec<u8>,
    pub(crate) waits: Waits,
    pub(crate) lock: Option<Vec<u8>>,
    pub(crate) lease: Option<crate::registry::Lease>,
    pub(crate) temps: Vec<Vec<u8>>,
    pub(crate) stage: Option<Vec<u8>>,
    pub(crate) batch: Option<Vec<u8>>,
    pub(crate) hold: Option<crate::registry::HoldToken>,
    pub(crate) undo: Option<undo::Log>,
    pub(crate) retain_lock: bool,
    pub(crate) notice: Option<Vec<u8>>,
    pub(crate) done: bool,
}

#[derive(Default)]
pub(crate) struct Released {
    lease: Option<crate::registry::Lease>,
    hold: Option<crate::registry::HoldToken>,
    batch: Option<Vec<u8>>,
    lock: Option<Vec<u8>>,
    pid: Vec<u8>,
    wait_ws: Vec<u8>,
    wait_fallback: Vec<u8>,
    waits: Option<Waits>,
}

fn with_cell<R>(cell: &Arc<Mutex<HeldState>>, f: impl FnOnce(&mut HeldState) -> R) -> R {
    let mut guard = match cell.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    f(&mut guard)
}

/// The one notice line a batch that could not be rolled back leaves standing, naming its
/// namespace and the retained lock and stage.
pub(crate) fn notice_line(ns: &[u8]) -> Vec<u8> {
    crate::sys::q(&[
        b"store.batch: error: the batch in namespace '",
        ns,
        b"' could not be rolled back; its lock and stage stay held and the next change there tries again (ERR_STORAGE_WRITE)\n",
    ])
}

/// The one notice line a batch whose stage could not be removed leaves standing.
pub(crate) fn removal_notice_line(ns: &[u8]) -> Vec<u8> {
    crate::sys::q(&[
        b"store.batch: error: the batch in namespace '",
        ns,
        b"' left a stage that could not be removed; its lock and stage stay held and the next change there tries again (ERR_STORAGE_WRITE)\n",
    ])
}

impl Released {
    pub(crate) fn take_batch(&mut self) -> Option<Vec<u8>> {
        self.batch.take()
    }
}

pub(crate) fn release_disk(r: &mut Released) {
    if let (Some(lock), Some(waits)) = (r.lock.take(), r.waits.take()) {
        disk_unlock_parts(&lock, &r.pid, waits, &r.wait_ws, &r.wait_fallback);
    }
}

pub(crate) fn release_released(mut r: Released) {
    if let Some(key) = r.batch.take() {
        crate::registry::release_batch(&key);
    }
    release_disk(&mut r);
    drop(r.hold.take());
    drop(r.lease);
}

fn disk_unlock_parts(lock: &[u8], pid: &[u8], waits: Waits, ws: &[u8], fallback_tmp: &[u8]) {
    crate::lockdir::release_steps(lock, pid, waits.lock, waits.lock_steps());
    let base = super::lock_dir_of(ws, fallback_tmp);
    let mut p = crate::sys::dirname(lock);
    while p != base && !crate::sys::is_root(&p) {
        if std::fs::remove_dir(crate::sys::path_of(&p)).is_err() {
            break;
        }
        p = crate::sys::dirname(&p);
    }
}

fn take_lock(st: &mut HeldState, r: &mut Released) {
    if let Some(lock) = st.lock.take() {
        r.lock = Some(lock);
        r.pid = st.pid.clone();
        r.wait_ws = st.ws.clone();
        r.wait_fallback = st.fallback_tmp.clone();
        r.waits = Some(st.waits);
    }
}

fn unlock_state(st: &mut HeldState) -> Released {
    let mut r = Released::default();
    if !st.retain_lock {
        take_lock(st, &mut r);
    }
    r.batch = st.batch.take();
    r.lease = st.lease.take();
    r.hold = st.hold.take();
    r
}

pub(crate) fn settle_state(st: &mut HeldState) -> Released {
    let mut r = Released::default();
    if st.done {
        return r;
    }
    st.done = true;
    let mut settled = match st.undo.take() {
        None => true,
        Some(log) => {
            let ok = log.settle();
            if ok || log.mark != undo::LOG {
                true
            } else {
                st.retain_lock = true;
                if st.notice.is_none() {
                    st.notice = Some(notice_line(&st.ns));
                }
                false
            }
        }
    };
    for t in std::mem::take(&mut st.temps) {
        let _ = crate::sys::remove_file_with(&t, st.waits.sharing_budget, st.waits.sharing_cap);
    }
    if let Some(s) = st.stage.clone() {
        if settled {
            if undo::remove_stage(&s, st.waits) {
                st.stage = None;
            } else {
                settled = false;
                st.retain_lock = true;
            }
        }
    }
    r.batch = st.batch.take();
    if settled && !st.retain_lock {
        take_lock(st, &mut r);
    }
    r.lease = st.lease.take();
    r.hold = st.hold.take();
    r
}

/// The call's RAII guard and its only handle.
pub(crate) struct Guard {
    cell: Arc<Mutex<HeldState>>,
}

impl Guard {
    pub(crate) fn new(ws: &[u8], fallback_tmp: &[u8], pid: &[u8], waits: Waits) -> Guard {
        Guard {
            cell: Arc::new(Mutex::new(HeldState {
                ws: ws.to_vec(),
                fallback_tmp: fallback_tmp.to_vec(),
                pid: pid.to_vec(),
                ns: Vec::new(),
                waits,
                lock: None,
                lease: None,
                temps: Vec::new(),
                stage: None,
                batch: None,
                hold: None,
                undo: None,
                retain_lock: false,
                notice: None,
                done: false,
            })),
        }
    }

    pub(crate) fn cell(&self) -> Arc<Mutex<HeldState>> {
        Arc::clone(&self.cell)
    }

    /// Registers this call's guard cell in the process cleanup holds when no hold stands yet.
    pub(crate) fn ensure_hold(&self) {
        if with_cell(&self.cell, |st| st.hold.is_some()) {
            return;
        }
        let token = crate::registry::register_driver_cell(self.cell());
        let previous = with_cell(&self.cell, |st| st.hold.replace(token));
        drop(previous);
    }

    /// Runs `f` over the held state, recovering a poisoned lock.
    pub(crate) fn with<R>(&self, f: impl FnOnce(&mut HeldState) -> R) -> R {
        with_cell(&self.cell, f)
    }

    /// Gives the lock back now, removing its emptied parent folders; the memory lease and hold
    /// are released after the disk lock is given back.
    pub(crate) fn unlock(&self) {
        let r = with_cell(&self.cell, unlock_state);
        release_released(r);
    }

    /// Settles what the call held: rollback first, then the temps, then the stage, then unlock
    /// last; idempotent. The memory lease is released outside the cell lock, after the disk
    /// lock is given back; a failed rollback keeps the disk lock and stage and records the
    /// naming notice.
    pub(crate) fn settle(&self) {
        let r = with_cell(&self.cell, settle_state);
        release_released(r);
    }

    /// Takes the retained notice line once, so the driver can append it to its error stream.
    pub(crate) fn take_notice(&self) -> Option<Vec<u8>> {
        with_cell(&self.cell, |st| st.notice.take())
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        self.settle();
    }
}

#[cfg(test)]
mod tests {
    use super::{Guard, HeldState};
    use crate::posix::call::Waits;
    use crate::posix::undo::{self, Log, Rec};
    use crate::sys::{is_dir, mkdir_p, os_bytes, path_of, q, remove_tree};
    use std::fs;
    use std::panic::{catch_unwind, AssertUnwindSafe};
    use std::sync::atomic::{AtomicUsize, Ordering};

    static NEXT: AtomicUsize = AtomicUsize::new(0);

    fn scratch(label: &str) -> Vec<u8> {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("ctx-held-{label}-{}-{n}", std::process::id()));
        let b = os_bytes(dir.as_os_str());
        let _ = remove_tree(&b);
        assert!(mkdir_p(&q(&[&b, b"/.contexture/tmp"])));
        assert!(mkdir_p(&q(&[&b, b"/data"])));
        b
    }

    fn staged(label: &str, rollback_ok: bool) -> (Vec<u8>, Guard, Vec<u8>, Vec<u8>, Vec<u8>) {
        let ws = scratch(label);
        let fallback = q(&[&ws, b"/.contexture/tmp"]);
        let pid = b"4242".to_vec();
        let guard = Guard::new(&ws, &fallback, &pid, Waits::product());
        let lock = q(&[
            &crate::posix::lock_dir_of(&ws, &fallback),
            b"/store-notes.lock",
        ]);
        assert!(crate::lockdir::take(&lock, &pid, crate::LOCK_WAIT).is_ok());
        let key = q(&[&ws, b"/data/k"]);
        if rollback_ok {
            assert!(fs::write(path_of(&key), b"new").is_ok());
        } else {
            assert!(fs::create_dir(path_of(&key)).is_ok());
            assert!(fs::write(path_of(&q(&[&key, b"/hold"])), b"x").is_ok());
        }
        let stage = q(&[&ws, b"/stage"]);
        assert!(mkdir_p(&stage));
        assert!(fs::write(path_of(&q(&[&stage, b"/", undo::LOG])), b"log\n").is_ok());
        assert!(fs::write(path_of(&q(&[&stage, b"/bak.1"])), b"old").is_ok());
        let temp = q(&[&ws, b"/temp"]);
        assert!(fs::write(path_of(&temp), b"t").is_ok());
        let log = Log {
            stage: stage.clone(),
            ws: ws.clone(),
            roots: [q(&[&ws, b"/data"]), Vec::new()],
            recs: vec![Rec {
                kind: b'p',
                bak: Some(b"bak.1".to_vec()),
                path: b"data/k".to_vec(),
            }],
            mark: undo::LOG,
            waits: Waits::product(),
        };
        guard.with(|st: &mut HeldState| {
            st.lock = Some(lock.clone());
            st.stage = Some(stage.clone());
            st.undo = Some(log);
            st.temps.push(temp.clone());
        });
        (ws, guard, key, temp, stage)
    }

    #[test]
    fn a_panic_mid_stage_rolls_back_then_removes_temps_stage_and_lock() {
        let (_ws, guard, key, temp, stage) = staged("panic", true);
        let lock = guard.with(|st| st.lock.clone().unwrap_or_default());
        let result = catch_unwind(AssertUnwindSafe(move || {
            let _held = guard;
            panic!("planted panic");
        }));
        assert!(result.is_err());
        assert_eq!(fs::read(path_of(&key)).ok().as_deref(), Some(&b"old"[..]));
        assert!(!crate::sys::exists(&temp));
        assert!(!is_dir(&stage));
        assert!(!is_dir(&lock));
    }

    #[test]
    fn a_failed_rollback_keeps_the_lock_and_the_stage() {
        let (_ws, guard, key, temp, stage) = staged("keep", false);
        let lock = guard.with(|st| st.lock.clone().unwrap_or_default());
        guard.settle();
        assert!(is_dir(&key));
        assert!(!crate::sys::exists(&temp));
        assert!(is_dir(&stage));
        assert!(crate::sys::is_file(&q(&[&stage, b"/", undo::LOG])));
        assert!(is_dir(&lock));
        guard.settle();
        drop(guard);
        assert!(is_dir(&stage));
        assert!(is_dir(&lock));
    }
}
