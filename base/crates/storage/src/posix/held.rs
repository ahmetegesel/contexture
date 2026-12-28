//! What one call holds and gives back on every way out: the namespace lock, its temps, a batch's
//! stage, and its undo log. The guard rolls back before it releases the lock; a failed rollback
//! keeps the lock and the stage for the next writer.

use std::sync::{Arc, Mutex};

use super::call::Waits;
use super::undo;

pub(crate) struct HeldState {
    pub(crate) ws: Vec<u8>,
    pub(crate) fallback_tmp: Vec<u8>,
    pub(crate) pid: Vec<u8>,
    pub(crate) waits: Waits,
    pub(crate) lock: Option<Vec<u8>>,
    pub(crate) temps: Vec<Vec<u8>>,
    pub(crate) stage: Option<Vec<u8>>,
    pub(crate) undo: Option<undo::Log>,
    pub(crate) done: bool,
}

fn with_cell<R>(cell: &Arc<Mutex<HeldState>>, f: impl FnOnce(&mut HeldState) -> R) -> R {
    let mut guard = match cell.lock() {
        Ok(g) => g,
        Err(poisoned) => poisoned.into_inner(),
    };
    f(&mut guard)
}

fn unlock_state(st: &mut HeldState) {
    let Some(lock) = st.lock.take() else {
        return;
    };
    crate::lockdir::release_steps(&lock, &st.pid, st.waits.lock_steps());
    let base = super::lock_dir_of(&st.ws, &st.fallback_tmp);
    let mut p = crate::sys::dirname(&lock);
    while p != base && !crate::sys::is_root(&p) {
        if std::fs::remove_dir(crate::sys::path_of(&p)).is_err() {
            break;
        }
        p = crate::sys::dirname(&p);
    }
}

fn settle_state(st: &mut HeldState) {
    if st.done {
        return;
    }
    st.done = true;
    let settled = st
        .undo
        .take()
        .is_none_or(|log| log.settle() || log.mark != undo::LOG);
    for t in std::mem::take(&mut st.temps) {
        let _ = crate::sys::remove_file_with(&t, st.waits.sharing_budget, st.waits.sharing_cap);
    }
    if let Some(s) = st.stage.take() {
        if settled {
            undo::remove_stage(&s, st.waits);
        }
    }
    if settled {
        unlock_state(st);
    }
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
                waits,
                lock: None,
                temps: Vec::new(),
                stage: None,
                undo: None,
                done: false,
            })),
        }
    }

    pub(crate) fn cell(&self) -> Arc<Mutex<HeldState>> {
        Arc::clone(&self.cell)
    }

    /// Runs `f` over the held state, recovering a poisoned lock.
    pub(crate) fn with<R>(&self, f: impl FnOnce(&mut HeldState) -> R) -> R {
        with_cell(&self.cell, f)
    }

    /// Gives the lock back now, removing its emptied parent folders.
    pub(crate) fn unlock(&self) {
        with_cell(&self.cell, unlock_state);
    }

    /// Settles what the call held: rollback first, then the temps, then the stage, then unlock
    /// last; idempotent.
    pub(crate) fn settle(&self) {
        with_cell(&self.cell, settle_state);
    }
}

impl Drop for Guard {
    fn drop(&mut self) {
        self.settle();
    }
}

/// Settles one registered cell for the shell's signal handler.
pub(crate) fn settle_cell(cell: &Arc<Mutex<HeldState>>) {
    with_cell(cell, settle_state);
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
    use std::time::Duration;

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
        assert!(crate::lockdir::take(&lock, &pid, Duration::from_millis(100)).is_ok());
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
