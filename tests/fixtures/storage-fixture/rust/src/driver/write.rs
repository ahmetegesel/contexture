//! The single writes: store.put, store.delete, store.cond, and store.promote, under the namespace
//! lock.

use std::fs;
use std::io::Write;

use super::{done, esc, lock_dir, q, state, Drv, EXISTS, INVALID, NOT_FOUND, READ, WRITE};
use ctx_storage::keyrule::{whole_prefix_ok, FoldSet, PutRefusal};
use ctx_storage::sys::{dirname, exists, is_dir, mkdir_p, path_of};

impl Drv {
    /// The namespace lock's folder under the drawer's lock folder.
    fn lock_path(&self) -> Vec<u8> {
        q(&[&lock_dir(&self.ws), b"/store-", &self.sd.ns, b".lock"])
    }

    /// The namespace lock, a folder under the drawer's lock folder holding its holder pid,
    /// shared by every writer of the namespace: a waiter takes over a holder that died under the
    /// lock guard, gives a lock with no pid ten polls of grace for its holder to write one, and
    /// refuses a live holder rc 2 ERR_STORAGE_LOCKED after 600 polls 0.1 s apart. The lock is the
    /// call's only once the folder is made, so an interrupted waiter removes nothing. Once won,
    /// every batch of the namespace a dead writer left is settled before the call goes on, and a
    /// batch whose writer pid lives without the lock refuses the call ERR_STORAGE_LOCKED.
    pub fn lock(&self, tail: &[u8]) {
        let lock = self.lock_path();
        if !mkdir_p(&dirname(&lock)) {
            self.refuse(2, WRITE, b"cannot make the storage layer's lock folder");
        }
        let pid = std::process::id().to_string().into_bytes();
        // The lock is recorded before the take: a signal that lands while the take makes the
        // folder would otherwise find nothing to give back and leave the folder behind. The
        // release removes it only while its holder pid is this process's, so a waiter that never
        // won the lock still removes nothing.
        state().lock = Some(lock.clone());
        let taken = ctx_storage::lockdir::take(&lock, &pid, ctx_storage::LOCK_WAIT);
        if taken.is_err() {
            state().lock = None;
        }
        match taken {
            Ok(()) => {}
            Err(ctx_storage::lockdir::Fail::HolderPid) => self.refuse(
                2,
                WRITE,
                b"cannot write the storage layer's lock holder pid",
            ),
            Err(ctx_storage::lockdir::Fail::Timeout) => self.refuse(
                2,
                "ERR_STORAGE_LOCKED",
                &q(&[
                    b"the storage layer's namespace '",
                    &self.sd.ns,
                    b"' is locked (60 s timeout)",
                    tail,
                ]),
            ),
        }
        self.recover(tail);
    }

    /// The namespace lock taken once, without waiting and without refusing: a lock whose holder
    /// died is removed and taken; a live holder's or a pid-less one is left. False when not taken.
    pub fn try_lock(&self) -> bool {
        let lock = self.lock_path();
        let pid = std::process::id().to_string().into_bytes();
        state().lock = Some(lock.clone());
        if !ctx_storage::lockdir::try_take(&lock, &pid) {
            state().lock = None;
            return false;
        }
        true
    }

    pub fn unlock(&self) {
        super::unlock(&mut state());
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
        if !is_dir(&parent) && !mkdir_p(&parent) {
            return Err(2);
        }
        if !ctx_storage::sys::move_entry(&from, &to) {
            return Err(2);
        }
        self.fallback_drop();
        Ok(())
    }

    /// The fallback root removed when it holds nothing.
    pub fn fallback_drop(&self) {
        if !self.sd.fallback.is_empty() {
            let _ = fs::remove_dir(path_of(&self.fallback_dir()));
        }
    }

    /// The lift of the key's top segment folder before a put or a delete writes it, a refusal in
    /// the function's own frame.
    fn lift_for(&self, ns: &[u8], key: &[u8]) {
        let top = key.split(|&c| c == b'/').next().unwrap_or(key);
        match self.lift(top) {
            Ok(()) => {}
            Err(1) => {
                self.unlock();
                self.refuse(
                    1,
                    EXISTS,
                    &q(&[
                        b"key prefix '",
                        top,
                        b"/' is held in both roots of namespace '",
                        ns,
                        b"'",
                    ]),
                );
            }
            Err(_) => {
                self.unlock();
                self.refuse(
                    2,
                    WRITE,
                    &q(&[
                        b"the move of key prefix '",
                        top,
                        b"/' in namespace '",
                        ns,
                        b"' failed",
                    ]),
                );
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

    pub fn fold_refusal(&self, ns: &[u8], key: &[u8], stored: &[u8]) -> ! {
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
    pub fn twin_refuse(&self, n: usize, key: &[u8], r: &PutRefusal) -> ! {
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
            self.batch_refuse(1, n, b"put", key, code, &msg);
        }
        self.unlock();
        self.refuse(1, code, &msg)
    }
}

#[cfg(unix)]
fn inode(p: &[u8]) -> Option<u64> {
    use std::os::unix::fs::MetadataExt;
    ctx_storage::sys::lstat(p).map(|m| m.ino())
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

pub(crate) fn put(d: &mut Drv, a: &[Vec<u8>]) -> i32 {
    d.fname = b"store.put".to_vec();
    if a.len() < 2 {
        d.refuse(1, INVALID, b"store.put takes the namespace and the key");
    }
    if a.len() > 2 {
        d.refuse(1, INVALID, &q(&[b"unknown argument '", &a[2], b"'"]));
    }
    let (ns, key) = (&a[0], &a[1]);
    d.store_data(b"store.put", ns);
    d.key_for(key);
    d.lock(b"");
    write_put(d, ns, key)
}

/// The put under the lock the caller holds: the twin pass, the lift, the staged value renamed
/// onto the key, then the answer and the call's end.
fn write_put(d: &mut Drv, ns: &[u8], key: &[u8]) -> i32 {
    let mut fold = FoldSet::new(d.move_own());
    let hold = !fold.moving && fold.new_reserved(key).is_some();
    for k in d.live_for(&[key]) {
        fold.add(&k);
        if hold {
            fold.hold(&k);
        }
    }
    if let Some(r) = fold.put(key) {
        d.twin_refuse(1, key, &r);
    }
    let path = d.path(key);
    if let Some(f) = d.fold_twin(key, &path) {
        d.unlock();
        d.fold_refusal(ns, key, &f);
    }
    d.lift_for(ns, key);
    let failed = q(&[b"the storage write of key '", key, b"' failed"]);
    let dir = dirname(&path);
    if !mkdir_p(&dir) {
        d.unlock();
        d.refuse(2, WRITE, &failed);
    }
    let name = &path[dir.len() + 1..];
    let mut made = None;
    for _ in 0..100 {
        let tmp = q(&[&dir, b"/.", name, &ctx_storage::sys::temp_tail()]);
        let mut st = state();
        match ctx_storage::sys::create_new(&tmp) {
            Ok(f) => {
                st.temps.push(tmp.clone());
                made = Some((tmp, f));
                break;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(_) => break,
        }
    }
    let Some((tmp, mut f)) = made else {
        d.unlock();
        d.refuse(2, WRITE, &failed);
    };
    let copied = ctx_storage::sys::stdin_reader()
        .and_then(|mut i| std::io::copy(&mut i, &mut f))
        .is_ok()
        && f.flush().is_ok();
    drop(f);
    let landed = copied && {
        let mut st = state();
        let ok = ctx_storage::sys::replace(&tmp, &path).is_ok();
        if ok {
            st.temps.retain(|t| *t != tmp);
        }
        ok
    };
    if !landed {
        let mut st = state();
        let _ = ctx_storage::sys::remove_file(&tmp);
        st.temps.retain(|t| *t != tmp);
        super::unlock(&mut st);
        drop(st);
        d.refuse(2, WRITE, &failed);
    }
    if let Some(f) = d.fold_twin(key, &path) {
        let _ = ctx_storage::sys::remove_file(&path);
        d.unlock();
        d.fold_refusal(ns, key, &f);
    }
    d.unlock();
    d.answer(&q(&[
        b"{\"namespace\":\"",
        &esc(ns),
        b"\",\"key\":\"",
        &esc(key),
        b"\"}\n",
    ]));
    done()
}

pub(crate) fn delete(d: &mut Drv, a: &[Vec<u8>]) -> i32 {
    d.fname = b"store.delete".to_vec();
    if a.len() < 2 {
        d.refuse(1, INVALID, b"store.delete takes the namespace and the key");
    }
    if a.len() > 2 {
        d.refuse(1, INVALID, &q(&[b"unknown argument '", &a[2], b"'"]));
    }
    let (ns, key) = (&a[0], &a[1]);
    d.store_data(b"store.delete", ns);
    d.key_for(key);
    d.lock(b"");
    if !d.key_exists(key) {
        d.unlock();
        d.refuse(
            1,
            NOT_FOUND,
            &q(&[b"key '", key, b"' not found in namespace '", ns, b"'"]),
        );
    }
    write_delete(d, ns, key)
}

/// The delete under the lock the caller holds: the key's files removed, the folders it emptied
/// pruned, then the answer and the call's end.
fn write_delete(d: &mut Drv, ns: &[u8], key: &[u8]) -> i32 {
    d.lift_for(ns, key);
    let mut paths = vec![d.path(key)];
    if !d.sd.fallback.is_empty() {
        paths.push(q(&[&d.fallback_dir(), b"/", key, &d.sd.suffix]));
    }
    for p in &paths {
        let removed = match ctx_storage::sys::lstat(p) {
            None => true,
            Some(m) if m.file_type().is_dir() => false,
            Some(_) => ctx_storage::sys::remove_file(p),
        };
        if !removed || exists(p) {
            d.unlock();
            d.refuse(
                2,
                WRITE,
                &q(&[b"the storage remove of key '", key, b"' failed"]),
            );
        }
    }
    let rel = q(&[key, &d.sd.suffix]);
    prune(&d.root_dir(), &rel);
    if !d.sd.fallback.is_empty() {
        prune(&d.fallback_dir(), &rel);
    }
    d.unlock();
    d.answer(&q(&[
        b"{\"namespace\":\"",
        &esc(ns),
        b"\",\"key\":\"",
        &esc(key),
        b"\"}\n",
    ]));
    done()
}

/// The current value of a key the caller holds the lock for: the root's copy, else the
/// fallback's; `Ok(None)` when neither holds it. A stored key the host will not let the driver
/// read is a read failure, never absent: a condition that read it absent would overwrite it.
pub(crate) fn current(d: &mut Drv, key: &[u8]) -> Result<Option<Vec<u8>>, ()> {
    let Some(p) = d.read_path(key) else {
        return Ok(None);
    };
    fs::read(path_of(&p)).map(Some).map_err(|_| ())
}

/// store.cond <namespace> <put|delete> <key> <expected>: the read, the compare, and the write in
/// one call under the namespace lock. The expected fingerprint is the lowercase SHA-256 hex of
/// the value bytes, or the word `absent` for a create only write: a stored key then refuses
/// ERR_ENTITY_EXISTS, and any other mismatch refuses ERR_CONFLICT before anything lands.
pub(crate) fn cond(d: &mut Drv, a: &[Vec<u8>]) -> i32 {
    d.fname = b"store.cond".to_vec();
    if a.len() != 4 {
        d.refuse(
            1,
            INVALID,
            b"store.cond takes the namespace, put or delete, the key, and the expected fingerprint",
        );
    }
    let (ns, op, key, expect) = (&a[0], &a[1], &a[2], &a[3]);
    let put = match op.as_slice() {
        b"put" => true,
        b"delete" => false,
        _ => d.refuse(
            1,
            INVALID,
            &q(&[b"unknown condition action '", op, b"' (put or delete)"]),
        ),
    };
    d.store_data(b"store.cond", ns);
    d.key_for(key);
    d.lock(b"");
    let now = match current(d, key) {
        Ok(Some(v)) => ctx_storage::sha256::hex(&v),
        Ok(None) => b"absent".to_vec(),
        Err(()) => {
            d.unlock();
            d.refuse(
                2,
                READ,
                &q(&[b"cannot read key '", key, b"' in namespace '", ns, b"'"]),
            );
        }
    };
    if expect == b"absent" {
        if now != b"absent" {
            d.unlock();
            d.refuse(
                1,
                EXISTS,
                &q(&[b"key '", key, b"' already exists in namespace '", ns, b"'"]),
            );
        }
    } else if &now != expect {
        d.unlock();
        d.refuse(
            1,
            "ERR_CONFLICT",
            &q(&[b"key '", key, b"' changed since the read"]),
        );
    }
    // the engine's condition race case holds the call between its read and its write, so a
    // plain writer provably cannot interleave; the test seam is a folder the caller names
    let hold = ctx_storage::sys::env_bytes("FIXTURE_COND_HOLD");
    if !hold.is_empty() {
        let ready = path_of(&q(&[&hold, b"/ready"]));
        let go = path_of(&q(&[&hold, b"/go"]));
        let _ = fs::write(ready, b"");
        let start = std::time::Instant::now();
        while !go.exists() && start.elapsed() < std::time::Duration::from_secs(60) {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
    if put {
        write_put(d, ns, key)
    } else if !d.key_exists(key) {
        d.unlock();
        d.refuse(
            1,
            NOT_FOUND,
            &q(&[b"key '", key, b"' not found in namespace '", ns, b"'"]),
        );
    } else {
        write_delete(d, ns, key)
    }
}

/// store.promote <namespace> <prefix>: one whole key prefix moved from the namespace's fallback
/// root to its root, one folder rename under the namespace lock; state moved, or none when the
/// fallback holds no folder for the prefix or the namespace declares no fallback.
pub(crate) fn promote(d: &mut Drv, a: &[Vec<u8>]) -> i32 {
    d.fname = b"store.promote".to_vec();
    if a.len() != 2 {
        d.refuse(
            1,
            INVALID,
            b"store.promote takes the namespace and a key prefix ending in a slash",
        );
    }
    let (ns, prefix) = (&a[0], &a[1]);
    if !(prefix.ends_with(b"/") && whole_prefix_ok(prefix, b"", false)) {
        d.refuse(
            1,
            INVALID,
            &q(&[
                b"malformed key prefix '",
                prefix,
                b"' (whole key segments ending in a slash)",
            ]),
        );
    }
    d.store_data(b"store.promote", ns);
    let top = &prefix[..prefix.len() - 1];
    let mut moved = false;
    if !d.sd.fallback.is_empty() && is_dir(&q(&[&d.fallback_dir(), b"/", top])) {
        d.lock(b"");
        match d.lift(top) {
            Ok(()) => {}
            Err(1) => {
                d.unlock();
                d.refuse(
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
                d.refuse(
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
        d.unlock();
        moved = true;
    } else if !d.sd.fallback.is_empty() {
        d.fallback_drop();
    }
    let state: &[u8] = if moved { b"moved" } else { b"none" };
    d.answer(&q(&[
        b"{\"namespace\":\"",
        &esc(ns),
        b"\",\"prefix\":\"",
        &esc(prefix),
        b"\",\"state\":\"",
        state,
        b"\"}\n",
    ]));
    done()
}
