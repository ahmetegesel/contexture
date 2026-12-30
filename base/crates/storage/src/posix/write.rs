//! The single writes: store.put, store.delete, store.cond, and store.promote, under the namespace
//! lock.

use std::fs;
use std::io::Write;
use std::time::Duration;

use super::{esc, lock_dir_of, q, Drv, End, StopPoint, EXISTS, INVALID, NOT_FOUND, READ, WRITE};
use crate::keyrule::{FoldSet, PutRefusal};
use crate::sys::{dirname, exists, is_dir, mkdir_p, path_of};

/// Why a namespace lock the posix driver takes could not be won, with the exact line the
/// driver's function prints under its own label.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NamespaceLockFail {
    /// the drawer's lock folder could not be made for the namespace lock
    Folder,
    /// the lock folder stood but its holder pid could not be written
    HolderPid,
    /// a live holder kept the lock through the whole wait
    Timeout,
}

impl NamespaceLockFail {
    /// The contract code and message the refusal prints under the driver function's label.
    pub fn refusal(&self, ns: &[u8], tail: &[u8]) -> (&'static str, Vec<u8>) {
        match self {
            NamespaceLockFail::Folder => (
                WRITE,
                b"cannot make the storage layer's lock folder".to_vec(),
            ),
            NamespaceLockFail::HolderPid => (
                WRITE,
                b"cannot write the storage layer's lock holder pid".to_vec(),
            ),
            NamespaceLockFail::Timeout => (
                "ERR_STORAGE_LOCKED",
                q(&[
                    b"the storage layer's namespace '",
                    ns,
                    b"' is locked (60 s timeout)",
                    tail,
                ]),
            ),
        }
    }

    /// The exact one stderr line for the driver function label.
    pub fn line(&self, label: &[u8], ns: &[u8], tail: &[u8]) -> Vec<u8> {
        let (code, msg) = self.refusal(ns, tail);
        crate::fail::Refusal::new(2, code, &msg).render(label)
    }
}

fn namespace_lock_folder(
    ws: &[u8],
    fallback_tmp: &[u8],
    ns: &[u8],
) -> Result<Vec<u8>, NamespaceLockFail> {
    let lock = q(&[&lock_dir_of(ws, fallback_tmp), b"/store-", ns, b".lock"]);
    if !mkdir_p(&dirname(&lock)) {
        return Err(NamespaceLockFail::Folder);
    }
    Ok(lock)
}

fn lock_step(result: Result<(), crate::lockdir::Fail>) -> Result<(), NamespaceLockFail> {
    match result {
        Ok(()) => Ok(()),
        Err(crate::lockdir::Fail::HolderPid) => Err(NamespaceLockFail::HolderPid),
        Err(crate::lockdir::Fail::Timeout) => Err(NamespaceLockFail::Timeout),
    }
}

fn take_namespace_lock_recording(
    ws: &[u8],
    ns: &[u8],
    wait: Duration,
    steps: crate::lockdir::LockSteps,
    fallback_tmp: &[u8],
    owner: impl FnOnce() -> (Vec<u8>, Option<u64>),
    record: impl FnOnce(&[u8]),
) -> Result<Vec<u8>, NamespaceLockFail> {
    let lock = namespace_lock_folder(ws, fallback_tmp, ns)?;
    let (pid, start) = owner();
    record(&lock);
    lock_step(crate::lockdir::take_steps(&lock, &pid, start, wait, steps))?;
    Ok(lock)
}

/// Take one namespace's lock under the drawer's lock folder for the wait handed in:
/// `<lock folder>/store-<ns>.lock` holding `pid`, the folder made when absent, a dead holder
/// taken over at once, a pid-less lock given the lockdir grace, and a live holder refused past
/// the wait. On success returns the lock's path; the caller gives it back with
/// [`crate::lockdir::release`] and its holder pid.
///
/// # Errors
///
/// Returns [`NamespaceLockFail::Folder`] when the lock folder cannot be made,
/// [`NamespaceLockFail::HolderPid`] when the lock folder stood but its holder pid could not be
/// written, and [`NamespaceLockFail::Timeout`] when a live holder kept the lock through the
/// whole wait.
pub fn take_namespace_lock(
    ws: &[u8],
    ns: &[u8],
    pid: &[u8],
    wait: Duration,
) -> Result<Vec<u8>, NamespaceLockFail> {
    let fallback_tmp = super::edge_fallback_tmp();
    take_namespace_lock_recording(
        ws,
        ns,
        wait,
        crate::lockdir::LockSteps::product(),
        &fallback_tmp,
        || (pid.to_vec(), crate::sys::own_start_token()),
        |_| {},
    )
}

impl Drv<'_> {
    /// The namespace lock's folder under the drawer's lock folder.
    fn lock_path(&self) -> Vec<u8> {
        q(&[
            &lock_dir_of(&self.ws, &self.fallback_tmp),
            b"/store-",
            &self.sd.ns,
            b".lock",
        ])
    }

    /// The namespace lock, a folder under the drawer's lock folder holding its holder pid,
    /// shared by every writer of the namespace. The in-memory driver lease is taken first come
    /// first served by the lock folder's identity; after a wait in memory the freeze is checked
    /// again and the remaining wait passes to the disk lock, where a holder pid of this call
    /// unknown to the memory list is removed as dead. Once won, every batch of the namespace a
    /// dead writer left is settled before the call goes on, and a batch whose writer pid lives
    /// without the lock refuses the call ERR_STORAGE_LOCKED.
    pub fn lock(&mut self, tail: &[u8]) -> Result<(), End> {
        let lock = match namespace_lock_folder(&self.ws, &self.fallback_tmp, &self.sd.ns) {
            Ok(l) => l,
            Err(f) => {
                let (code, msg) = f.refusal(&self.sd.ns, tail);
                return Err(self.refuse(2, code, &msg));
            }
        };
        self.ensure_hold();
        let lease = match crate::registry::acquire(crate::registry::Floor::Driver, &lock, self.wait)
        {
            Ok(l) => l,
            Err(_) => {
                let (code, msg) = NamespaceLockFail::Timeout.refusal(&self.sd.ns, tail);
                return Err(self.refuse(2, code, &msg));
            }
        };
        if let Some(gate) = self.freeze.clone() {
            if !crate::resolver::freeze::recheck_passes(&gate) {
                drop(lease);
                return Err(self.refuse(
                    2,
                    "ERR_STORAGE_LOCKED",
                    b"storage is being moved to another driver; retry after the move ends",
                ));
            }
        }
        let remaining = lease.remaining();
        let disk_wait = if remaining.is_zero() {
            self.waits.poll
        } else {
            remaining
        };
        // The lock and its memory lease are recorded before the disk take: a signal that lands
        // while the take makes the folder would otherwise find nothing to give back.
        self.held.with(|st| {
            st.lock = Some(lock.clone());
            st.lease = Some(lease);
        });
        if let Err(f) = crate::lockdir::take_steps_owned(
            &lock,
            &self.pid,
            self.start_token,
            disk_wait,
            self.waits.lock_steps(),
            Some(&self.pid),
        ) {
            let lease = self.held.with(|st| {
                st.lock = None;
                st.lease.take()
            });
            drop(lease);
            let f = match f {
                crate::lockdir::Fail::HolderPid => NamespaceLockFail::HolderPid,
                crate::lockdir::Fail::Timeout => NamespaceLockFail::Timeout,
            };
            let (code, msg) = f.refusal(&self.sd.ns, tail);
            return Err(self.refuse(2, code, &msg));
        }
        self.recover(tail)?;
        self.stop.hit(StopPoint::Locked, self.waits.test_stop_hold);
        Ok(())
    }

    /// The namespace lock taken once, without waiting and without refusing: the in-memory lease
    /// is tried non-blocking, and a lock whose holder died or whose pid is this call's own
    /// unknown to the list is removed and taken. False when not taken.
    pub fn try_lock(&mut self) -> bool {
        let lock = self.lock_path();
        self.ensure_hold();
        let lease = match crate::registry::try_acquire(crate::registry::Floor::Driver, &lock) {
            Ok(l) => l,
            Err(_) => return false,
        };
        self.held.with(|st| {
            st.lock = Some(lock.clone());
            st.lease = Some(lease);
        });
        if !crate::lockdir::try_take_owned(&lock, &self.pid, self.start_token, Some(&self.pid)) {
            let lease = self.held.with(|st| {
                st.lock = None;
                st.lease.take()
            });
            drop(lease);
            return false;
        }
        true
    }

    pub fn unlock(&self) {
        self.held.unlock();
    }

    /// The fallback root's folder (a key prefix without its slash) moved to the root by one
    /// rename under the lock the caller holds, then the fallback root dropped when the move
    /// emptied it: Ok when it moved or the fallback holds no such folder, Err(1) when the root
    /// holds it too, Err(2) when the move failed.
    ///
    /// # Errors
    ///
    /// `Err(1)` when the root already holds the folder, `Err(2)` when the rename fails.
    pub fn lift(&self, top: &[u8]) -> Result<(), i32> {
        let from = q(&[&self.fallback_dir(), b"/", top]);
        if self.sd.fallback.is_empty() || !is_dir(&from) {
            return Ok(());
        }
        let to = q(&[&self.root_dir(), b"/", top]);
        if exists(&to) {
            return Err(1);
        }
        let parent = dirname(&to);
        if !is_dir(&parent) {
            let made = self.held.with(|_st| mkdir_p(&parent));
            if !made {
                return Err(2);
            }
        }
        let waits = self.waits;
        let moved = self.held.with(|_st| {
            crate::sys::move_entry_with(&from, &to, waits.sharing_budget, waits.sharing_cap)
        });
        if !moved {
            return Err(2);
        }
        self.fallback_drop();
        Ok(())
    }

    /// The fallback root removed when it holds nothing.
    pub fn fallback_drop(&self) {
        if !self.sd.fallback.is_empty() {
            self.held.with(|_st| {
                let _ = fs::remove_dir(path_of(&self.fallback_dir()));
            });
        }
    }

    /// The lift of the key's top segment folder before a put or a delete writes it, a refusal in
    /// the function's own frame.
    fn lift_for(&mut self, ns: &[u8], key: &[u8]) -> Result<(), End> {
        let top = key.split(|&c| c == b'/').next().unwrap_or(key);
        match self.lift(top) {
            Ok(()) => Ok(()),
            Err(1) => {
                self.unlock();
                Err(self.refuse(
                    1,
                    EXISTS,
                    &q(&[
                        b"key prefix '",
                        top,
                        b"/' is held in both roots of namespace '",
                        ns,
                        b"'",
                    ]),
                ))
            }
            Err(_) => {
                self.unlock();
                Err(self.refuse(
                    2,
                    WRITE,
                    &q(&[
                        b"the move of key prefix '",
                        top,
                        b"/' in namespace '",
                        ns,
                        b"' failed",
                    ]),
                ))
            }
        }
    }

    /// A stored key whose file the path resolves to while the exact key is absent: a case
    /// insensitive filesystem can fold more than ASCII, and the exact key must always be the key
    /// the store lists.
    pub fn fold_twin(&mut self, key: &[u8], path: &[u8]) -> Option<Vec<u8>> {
        if self.key_exists(key) || !exists(path) {
            return None;
        }
        let ino = inode(path)?;
        for k in self.list_keys(b"", false, false) {
            if k == key {
                continue;
            }
            if inode(&self.path(&k)) == Some(ino) {
                return Some(k);
            }
        }
        None
    }

    pub fn fold_refusal(&mut self, ns: &[u8], key: &[u8], stored: &[u8]) -> End {
        self.refuse(
            1,
            EXISTS,
            &q(&[
                b"key '",
                key,
                b"' cannot be represented exactly beside '",
                stored,
                b"' under the filesystem's case folding; the two keys never coexist in namespace '",
                ns,
                b"'",
            ]),
        )
    }

    /// The refusal of a twin pass failure: ERR_ENTITY_EXISTS for a put whose leading run folds
    /// onto a stored run of another spelling, ERR_INVALID_ARGUMENT for a put whose new leading
    /// run ends in a segment Windows cannot store, framed by its action in a batch.
    pub fn twin_refuse(&mut self, n: usize, key: &[u8], r: &PutRefusal) -> End {
        let ns = &self.sd.ns;
        let (code, msg) = match r {
            PutRefusal::Reserved { seg } => (
                INVALID,
                q(&[
                    b"key '",
                    key,
                    b"' holds segment '",
                    seg,
                    b"', which Windows cannot store as a file name (a reserved device name or a trailing dot)",
                ]),
            ),
            PutRefusal::Twin { twin, whole: true, .. } => (
                EXISTS,
                q(&[
                    b"key '",
                    key,
                    b"' folds onto '",
                    twin,
                    b"' under ASCII case; keys differing only by case never coexist in namespace '",
                    ns,
                    b"'",
                ]),
            ),
            PutRefusal::Twin { twin, at, whole: false } => (
                EXISTS,
                q(&[
                    b"key '",
                    key,
                    b"' folds onto '",
                    twin,
                    b"' under ASCII case at its leading segments '",
                    at,
                    b"'; keys whose leading segments differ only by case never coexist in namespace '",
                    ns,
                    b"'",
                ]),
            ),
        };
        if self.fname == b"store.batch" {
            return self.batch_refuse(1, n, b"put", key, code, &msg);
        }
        self.unlock();
        self.refuse(1, code, &msg)
    }
}

#[cfg(unix)]
fn inode(p: &[u8]) -> Option<u64> {
    use std::os::unix::fs::MetadataExt;
    crate::sys::lstat(p).map(|m| m.ino())
}

#[cfg(not(unix))]
fn inode(_p: &[u8]) -> Option<u64> {
    None
}

/// Each folder above the key file removed while it is empty, from the file's own folder
/// upward, stopping at the first folder that still holds an entry and never removing the root
/// folder itself.
pub(crate) fn prune(base: &[u8], rel: &[u8]) {
    let mut r = rel;
    while let Some(i) = r.iter().rposition(|&c| c == b'/') {
        r = &r[..i];
        if fs::remove_dir(path_of(&q(&[base, b"/", r]))).is_err() {
            return;
        }
    }
}

pub(crate) fn put(d: &mut Drv<'_>, a: &[Vec<u8>]) -> End {
    d.fname = b"store.put".to_vec();
    if a.len() < 2 {
        return d.refuse(1, INVALID, b"store.put takes the namespace and the key");
    }
    if a.len() > 2 {
        return d.refuse(1, INVALID, &q(&[b"unknown argument '", &a[2], b"'"]));
    }
    let (ns, key) = (&a[0], &a[1]);
    if let Err(e) = d.store_data(b"store.put", ns) {
        return e;
    }
    if let Err(e) = d.lock(b"") {
        return e;
    }
    write_put(d, ns, key)
}

/// The put under the lock the caller holds: the twin pass, the lift, the staged value renamed
/// onto the key, then the answer and the call's end.
fn write_put(d: &mut Drv<'_>, ns: &[u8], key: &[u8]) -> End {
    let mut fold = FoldSet::new(d.move_own());
    let hold = !fold.moving && fold.new_reserved(key).is_some();
    for k in d.live_for(&[key]) {
        fold.add(&k);
        if hold {
            fold.hold(&k);
        }
    }
    if let Some(r) = fold.put(key) {
        return d.twin_refuse(1, key, &r);
    }
    let path = d.path(key);
    if let Some(f) = d.fold_twin(key, &path) {
        d.unlock();
        return d.fold_refusal(ns, key, &f);
    }
    if let Err(e) = d.lift_for(ns, key) {
        return e;
    }
    let failed = q(&[b"the storage write of key '", key, b"' failed"]);
    let dir = dirname(&path);
    let made = d.held.with(|_st| mkdir_p(&dir));
    if !made {
        d.unlock();
        return d.refuse(2, WRITE, &failed);
    }
    let name = &path[dir.len() + 1..];
    let held = &d.held;
    let nonce = &mut d.nonce;
    let made = held.with(|st| {
        if st.done {
            return None;
        }
        let mut made = None;
        for _ in 0..100 {
            let tmp = q(&[&dir, b"/.", name, &nonce.tail()]);
            st.temps.push(tmp.clone());
            match crate::sys::create_new(&tmp) {
                Ok(f) => {
                    temp_created_probe(&tmp, &st.temps);
                    made = Some((tmp, f));
                    break;
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                    st.temps.retain(|t| *t != tmp);
                }
                Err(_) => {
                    st.temps.retain(|t| *t != tmp);
                    break;
                }
            }
        }
        made
    });
    let Some((tmp, mut f)) = made else {
        d.unlock();
        return d.refuse(2, WRITE, &failed);
    };
    let mut copied = true;
    let mut buf = [0u8; 8192];
    loop {
        let n = match d.input.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => {
                copied = false;
                break;
            }
        };
        let wrote = d.held.with(|st| {
            if st.done {
                return false;
            }
            f.write_all(&buf[..n]).is_ok() && f.flush().is_ok()
        });
        if !wrote {
            copied = false;
            break;
        }
    }
    drop(f);
    if copied {
        d.stop.hit(StopPoint::Staged, d.waits.test_stop_hold);
    }
    let waits = d.waits;
    let landed = copied
        && d.held.with(|st| {
            #[cfg(not(windows))]
            let ok = crate::sys::replace(&tmp, &path).is_ok();
            #[cfg(windows)]
            let ok = crate::sys::replace_with(&tmp, &path, waits.sharing_budget, waits.sharing_cap)
                .is_ok();
            if ok {
                st.temps.retain(|t| *t != tmp);
            }
            ok
        });
    if !landed {
        d.held.with(|st| {
            let _ = crate::sys::remove_file_with(&tmp, waits.sharing_budget, waits.sharing_cap);
            st.temps.retain(|t| *t != tmp);
        });
        d.unlock();
        return d.refuse(2, WRITE, &failed);
    }
    if let Some(f) = d.fold_twin(key, &path) {
        d.held.with(|_st| {
            let _ = crate::sys::remove_file_with(&path, waits.sharing_budget, waits.sharing_cap);
        });
        d.unlock();
        return d.fold_refusal(ns, key, &f);
    }
    d.stop.hit(StopPoint::Committed, d.waits.test_stop_hold);
    d.unlock();
    if let Err(e) = d.answer(&q(&[
        b"{\"namespace\":\"",
        &esc(ns),
        b"\",\"key\":\"",
        &esc(key),
        b"\"}\n",
    ])) {
        return e;
    }
    d.done()
}

pub(crate) fn delete(d: &mut Drv<'_>, a: &[Vec<u8>]) -> End {
    d.fname = b"store.delete".to_vec();
    if a.len() < 2 {
        return d.refuse(1, INVALID, b"store.delete takes the namespace and the key");
    }
    if a.len() > 2 {
        return d.refuse(1, INVALID, &q(&[b"unknown argument '", &a[2], b"'"]));
    }
    let (ns, key) = (&a[0], &a[1]);
    if let Err(e) = d.store_data(b"store.delete", ns) {
        return e;
    }
    if let Err(e) = d.lock(b"") {
        return e;
    }
    if !d.key_exists(key) {
        d.unlock();
        return d.refuse(
            1,
            NOT_FOUND,
            &q(&[b"key '", key, b"' not found in namespace '", ns, b"'"]),
        );
    }
    write_delete(d, ns, key)
}

/// The delete under the lock the caller holds: the key's files removed, the folders it emptied
/// pruned, then the answer and the call's end.
fn write_delete(d: &mut Drv<'_>, ns: &[u8], key: &[u8]) -> End {
    if let Err(e) = d.lift_for(ns, key) {
        return e;
    }
    let mut paths = vec![d.path(key)];
    if !d.sd.fallback.is_empty() {
        paths.push(q(&[&d.fallback_dir(), b"/", key, &d.sd.suffix]));
    }
    let waits = d.waits;
    for p in &paths {
        let removed = match crate::sys::lstat(p) {
            None => true,
            Some(m) if m.file_type().is_dir() => false,
            Some(_) => d.held.with(|_st| {
                crate::sys::remove_file_with(p, waits.sharing_budget, waits.sharing_cap)
            }),
        };
        if !removed || exists(p) {
            d.unlock();
            return d.refuse(
                2,
                WRITE,
                &q(&[b"the storage remove of key '", key, b"' failed"]),
            );
        }
    }
    let rel = q(&[key, &d.sd.suffix]);
    let root_dir = d.root_dir();
    let fallback_dir = d.fallback_dir();
    let has_fallback = !d.sd.fallback.is_empty();
    d.held.with(|_st| {
        prune(&root_dir, &rel);
        if has_fallback {
            prune(&fallback_dir, &rel);
        }
    });
    d.stop.hit(StopPoint::Committed, d.waits.test_stop_hold);
    d.unlock();
    if let Err(e) = d.answer(&q(&[
        b"{\"namespace\":\"",
        &esc(ns),
        b"\",\"key\":\"",
        &esc(key),
        b"\"}\n",
    ])) {
        return e;
    }
    d.done()
}

/// The current value of a key the caller holds the lock for: the root's copy, else the
/// fallback's; `Ok(None)` when neither holds it. A stored key the host will not let the driver
/// read is a read failure, never absent: a condition that read it absent would overwrite it.
pub(crate) fn current(d: &mut Drv<'_>, key: &[u8]) -> Result<Option<Vec<u8>>, ()> {
    let Some(p) = d.read_path(key) else {
        return Ok(None);
    };
    fs::read(path_of(&p)).map(Some).map_err(|_| ())
}

/// store.cond <namespace> <put|delete> <key> <expected>: the read, the compare, and the write in
/// one call under the namespace lock. The expected fingerprint is the lowercase SHA-256 hex of
/// the value bytes, or the word `absent` for a create only write: a stored key then refuses
/// ERR_ENTITY_EXISTS, and any other mismatch refuses ERR_CONFLICT before anything lands.
pub(crate) fn cond(d: &mut Drv<'_>, a: &[Vec<u8>]) -> End {
    d.fname = b"store.cond".to_vec();
    if a.len() != 4 {
        return d.refuse(
            1,
            INVALID,
            b"store.cond takes the namespace, put or delete, the key, and the expected fingerprint",
        );
    }
    let (ns, op, key, expect) = (&a[0], &a[1], &a[2], &a[3]);
    let put = match op.as_slice() {
        b"put" => true,
        b"delete" => false,
        _ => {
            return d.refuse(
                1,
                INVALID,
                &q(&[b"unknown condition action '", op, b"' (put or delete)"]),
            );
        }
    };
    if let Err(e) = d.store_data(b"store.cond", ns) {
        return e;
    }
    if let Err(e) = d.lock(b"") {
        return e;
    }
    let now = match current(d, key) {
        Ok(Some(v)) => crate::sha256::hex(&v),
        Ok(None) => b"absent".to_vec(),
        Err(()) => {
            d.unlock();
            return d.refuse(
                2,
                READ,
                &q(&[b"cannot read key '", key, b"' in namespace '", ns, b"'"]),
            );
        }
    };
    if expect == b"absent" {
        if now != b"absent" {
            d.unlock();
            return d.refuse(
                1,
                EXISTS,
                &q(&[b"key '", key, b"' already exists in namespace '", ns, b"'"]),
            );
        }
    } else if &now != expect {
        d.unlock();
        return d.refuse(
            1,
            "ERR_CONFLICT",
            &q(&[b"key '", key, b"' changed since the read"]),
        );
    }
    if put {
        write_put(d, ns, key)
    } else if !d.key_exists(key) {
        d.unlock();
        d.refuse(
            1,
            NOT_FOUND,
            &q(&[b"key '", key, b"' not found in namespace '", ns, b"'"]),
        )
    } else {
        write_delete(d, ns, key)
    }
}

/// store.promote <namespace> <prefix>: one whole key prefix moved from the namespace's fallback
/// root to its root, one folder rename under the namespace lock; state moved, or none when the
/// fallback holds no folder for the prefix or the namespace declares no fallback.
pub(crate) fn promote(d: &mut Drv<'_>, a: &[Vec<u8>]) -> End {
    d.fname = b"store.promote".to_vec();
    if a.len() != 2 {
        return d.refuse(
            1,
            INVALID,
            b"store.promote takes the namespace and a key prefix ending in a slash",
        );
    }
    let (ns, prefix) = (&a[0], &a[1]);
    if let Err(e) = d.store_data(b"store.promote", ns) {
        return e;
    }
    let top = &prefix[..prefix.len() - 1];
    let mut moved = false;
    if !d.sd.fallback.is_empty() && is_dir(&q(&[&d.fallback_dir(), b"/", top])) {
        if let Err(e) = d.lock(b"") {
            return e;
        }
        match d.lift(top) {
            Ok(()) => {}
            Err(1) => {
                d.unlock();
                return d.refuse(
                    1,
                    EXISTS,
                    &q(&[
                        b"key prefix '",
                        prefix,
                        b"' is held in both roots of namespace '",
                        ns,
                        b"'",
                    ]),
                );
            }
            Err(_) => {
                d.unlock();
                return d.refuse(
                    2,
                    WRITE,
                    &q(&[
                        b"the move of key prefix '",
                        prefix,
                        b"' in namespace '",
                        ns,
                        b"' failed",
                    ]),
                );
            }
        }
        d.stop.hit(StopPoint::Committed, d.waits.test_stop_hold);
        d.unlock();
        moved = true;
    } else if !d.sd.fallback.is_empty() {
        d.fallback_drop();
    }
    let state: &[u8] = if moved { b"moved" } else { b"none" };
    if let Err(e) = d.answer(&q(&[
        b"{\"namespace\":\"",
        &esc(ns),
        b"\",\"prefix\":\"",
        &esc(prefix),
        b"\",\"state\":\"",
        state,
        b"\"}\n",
    ])) {
        return e;
    }
    d.done()
}

#[cfg(test)]
fn temp_created_probe(tmp: &[u8], temps: &[Vec<u8>]) {
    tests::TEMP_CREATED_PROBE.with(|cell| {
        if let Some(probe) = cell.borrow_mut().as_mut() {
            probe(tmp, temps);
        }
    });
}

#[cfg(not(test))]
fn temp_created_probe(_tmp: &[u8], _temps: &[Vec<u8>]) {}

#[cfg(test)]
mod tests {
    use super::super::{Call, Drv, Nonce, Sink, Stop, Waits, Workspace};
    use super::put;
    use crate::sys::q;
    use std::io::Cursor;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};

    type TempProbe = Box<dyn FnMut(&[u8], &[Vec<u8>])>;

    thread_local! {
        pub(super) static TEMP_CREATED_PROBE: std::cell::RefCell<Option<TempProbe>> =
            std::cell::RefCell::new(None);
    }

    const NOTES: &str = "root: .contexture/notes\nkey: <id>\n";

    fn scratch(label: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("posix-write-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for dir in [
            ".contexture/modules/note",
            ".contexture/notes",
            ".contexture/tmp",
        ] {
            std::fs::create_dir_all(root.join(dir)).expect("test scratch");
        }
        std::fs::write(root.join(".contexture/modules/note/data"), NOTES).expect("module data");
        root
    }

    fn workspace(root: &Path) -> Workspace {
        let r = crate::sys::os_bytes(root.as_os_str());
        Workspace {
            root: r.clone(),
            drawer: q(&[&r, b"/.contexture"]),
            fallback_tmp: q(&[&r, b"/.contexture/tmp"]),
            waits: Waits::product(),
        }
    }

    fn args() -> Vec<Vec<u8>> {
        vec![b"store.put".to_vec(), b"note".to_vec(), b"k".to_vec()]
    }

    fn call<'a>(
        root: &Path,
        input: &'a mut Cursor<Vec<u8>>,
        argv: &'a [Vec<u8>],
        nonce: Nonce,
    ) -> Call<'a> {
        Call {
            workspace: Ok(workspace(root)),
            name: b"posix".to_vec(),
            place: Vec::new(),
            args: argv,
            input,
            help: false,
            move_token: Vec::new(),
            scratch_root: Vec::new(),
            stop: Stop::none(),
            pid: std::process::id().to_string().into_bytes(),
            start_token: None,
            nonce,
            local_time: crate::sys::local_time,
            arm: None,
            out: Sink::capture(),
            err: Sink::capture(),
        }
    }

    #[test]
    fn a_staged_temp_is_registered_under_the_held_cell_before_its_create_returns() {
        let root = scratch("temp-hold");
        let argv = args();
        let mut input = Cursor::new(b"new\n".to_vec());
        let mut d = Drv::new(
            call(&root, &mut input, &argv, Nonce::fixed(7)),
            crate::LOCK_WAIT,
        );
        let cell = d.held.cell();
        let registered = Arc::new(AtomicBool::new(false));
        let held = Arc::new(AtomicBool::new(false));
        let seen = Arc::new(Mutex::new(Vec::new()));
        let p_registered = Arc::clone(&registered);
        let p_held = Arc::clone(&held);
        let p_seen = Arc::clone(&seen);
        let p_cell = Arc::clone(&cell);
        TEMP_CREATED_PROBE.with(|slot| {
            *slot.borrow_mut() = Some(Box::new(move |tmp: &[u8], temps: &[Vec<u8>]| {
                p_registered.store(temps.iter().any(|t| t == tmp), Ordering::SeqCst);
                p_held.store(p_cell.try_lock().is_err(), Ordering::SeqCst);
                if let Ok(mut v) = p_seen.lock() {
                    v.push(tmp.to_vec());
                }
            }));
        });
        let end = put(&mut d, &argv[1..]);
        TEMP_CREATED_PROBE.with(|slot| {
            *slot.borrow_mut() = None;
        });
        assert_eq!(end.0, 0);
        assert!(
            registered.load(Ordering::SeqCst),
            "the temp path is in the held temps when create_new returns"
        );
        assert!(
            held.load(Ordering::SeqCst),
            "create_new runs under the held cell so the signal drain waits for its temp"
        );
        assert_eq!(seen.lock().map(|v| v.len()).unwrap_or(0), 1);
        let answer = d.into_answer(end);
        assert_eq!(answer.rc, 0);
        assert_eq!(answer.stdout, b"{\"namespace\":\"note\",\"key\":\"k\"}\n");
        assert!(answer.stderr.is_empty());
        assert_eq!(
            std::fs::read(root.join(".contexture/notes/k")).expect("the key"),
            b"new\n"
        );
        let names: Vec<String> = std::fs::read_dir(root.join(".contexture/notes"))
            .expect("notes folder")
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names, vec!["k".to_string()]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_failed_temp_create_leaves_no_registration_and_keeps_existing_files() {
        let root = scratch("temp-fail");
        let notes = root.join(".contexture/notes");
        let mut tails = Nonce::fixed(11);
        for _ in 0..100 {
            let tail = tails.tail();
            let name = format!(".k{}", String::from_utf8_lossy(&tail));
            std::fs::write(notes.join(name), b"existing").expect("occupied temp");
        }
        let argv = args();
        let mut input = Cursor::new(b"new\n".to_vec());
        let mut d = Drv::new(
            call(&root, &mut input, &argv, Nonce::fixed(11)),
            crate::LOCK_WAIT,
        );
        let end = put(&mut d, &argv[1..]);
        assert_eq!(end.0, 2);
        assert!(
            d.held.with(|st| st.temps.is_empty()),
            "a failed candidate removes its registration"
        );
        let answer = d.into_answer(end);
        assert_eq!(answer.rc, 2);
        assert!(answer
            .stderr
            .starts_with(b"store.put: error: the storage write of key 'k' failed"));
        let count = std::fs::read_dir(&notes).expect("notes folder").count();
        assert_eq!(count, 100, "the occupied temp files stay untouched");
        let _ = std::fs::remove_dir_all(&root);
    }
}
