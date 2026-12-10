//! The record's storage layer for the old path: the shared loop's storage client re-used under
//! the name the record's callers already import, and the run's scratch folder, unit lock, and
//! signal cleanup kept here for the families the loop has not taken yet.

use std::sync::{Mutex, Once};

use ctx_storage::sys::{alive_since, env_bytes, is_dir, mkdir_p, path_of, q};

pub use ctx_loop::store::{parse_keys, store_root, Fail, LibLock, Store};

static CLEAN: Mutex<Vec<Vec<u8>>> = Mutex::new(Vec::new());
static TRAPS: Once = Once::new();

fn clean_now() {
    let mut c = CLEAN.lock().unwrap_or_else(|e| e.into_inner());
    for p in c.drain(..) {
        ctx_storage::sys::remove_tree(&p);
    }
}

fn on_signal(code: i32) -> ! {
    clean_now();
    ctx_storage::sys::exit_now(code)
}

fn arm() {
    TRAPS.call_once(|| ctx_storage::sys::on_signals(on_signal));
}

/// The run's scratch folder and locks, given back on every exit, a signal included.
pub struct Work {
    pub dir: Option<Vec<u8>>,
    root: Vec<u8>,
    locks: Vec<Vec<u8>>,
    scratch_root: Vec<u8>,
    made_dir: bool,
}

impl Work {
    /// The run's scratch and lock keeper for one workspace root: it arms the signal cleanup once
    /// and holds no folder or lock until the run asks for one.
    pub fn new(root: &[u8]) -> Work {
        arm();
        Work {
            dir: None,
            root: root.to_vec(),
            locks: Vec::new(),
            scratch_root: Vec::new(),
            made_dir: false,
        }
    }

    /// u_scratch: the verb's scratch root when ctx exported a writable one, else the
    /// workspace's .contexture/tmp.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the scratch root is not writable or its folder cannot be made.
    pub fn scratch(&mut self) -> Result<Vec<u8>, Fail> {
        if let Some(d) = &self.dir {
            return Ok(d.clone());
        }
        let mut base = env_bytes("CTX_SCRATCH_ROOT");
        if !base.is_empty() {
            mkdir_p(&base);
            if !is_dir(&base) || !ctx_storage::sys::writable(&base) {
                base.clear();
            }
        }
        if base.is_empty() {
            base = q(&[&self.root, b"/.contexture/tmp"]);
            mkdir_p(&base);
            if !is_dir(&base) || !ctx_storage::sys::writable(&base) {
                return Err(Fail { rc: 2, stderr: b"unit: error: the workspace scratch folder is not writable (ERR_STORAGE_WRITE)\n".to_vec() });
            }
        }
        let Some(d) = ctx_storage::sys::mktemp_dir(&q(&[&base, b"/unit."])) else {
            return Err(Fail { rc: 2, stderr: b"unit: error: cannot create the data script's scratch folder (ERR_STORAGE_WRITE)\n".to_vec() });
        };
        CLEAN
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(d.clone());
        self.dir = Some(d.clone());
        self.made_dir = true;
        Ok(d)
    }

    /// A file under the run's scratch folder.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the scratch folder cannot be made.
    pub fn file(&mut self, name: &[u8]) -> Result<Vec<u8>, Fail> {
        let d = self.scratch()?;
        Ok(q(&[&d, b"/", name]))
    }

    /// u_lock: the unit's lock folder, held from the read to the batch commit.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the lock folder cannot be made, its holder pid cannot be written,
    /// or the lock stays held past the timeout.
    pub fn lock(&mut self, unit: &[u8]) -> Result<(), Fail> {
        let tmp = q(&[&self.root, b"/.contexture/tmp"]);
        let dir = q(&[&tmp, b"/locks/unit"]);
        if !mkdir_p(&dir) {
            return Err(Fail {
                rc: 2,
                stderr: b"unit: error: cannot create the lock folder (ERR_STORAGE_WRITE)\n"
                    .to_vec(),
            });
        }
        let lock = q(&[&dir, b"/", unit, b".lock"]);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
        let mut missing = 0;
        while std::time::Instant::now() < deadline {
            if std::fs::create_dir(path_of(&lock)).is_ok() {
                if std::fs::write(
                    path_of(&q(&[&lock, b"/pid"])),
                    format!("{}\n", std::process::id()).as_bytes(),
                )
                .is_err()
                {
                    ctx_storage::sys::remove_tree(&lock);
                    return Err(Fail { rc: 2, stderr: b"unit: error: cannot write the unit lock holder pid (ERR_STORAGE_WRITE)\n".to_vec() });
                }
                CLEAN
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .push(lock.clone());
                self.locks.push(lock);
                return Ok(());
            }
            let pid = std::fs::read(path_of(&q(&[&lock, b"/pid"]))).unwrap_or_default();
            let pid = pid.split(|&c| c == b'\n').next().unwrap_or_default();
            if pid.is_empty() || !pid.iter().all(u8::is_ascii_digit) {
                missing += 1;
                if missing >= 10 {
                    ctx_storage::sys::remove_tree(&lock);
                    missing = 0;
                    continue;
                }
            } else if alive_since(pid, &q(&[&lock, b"/pid"])) {
                missing = 0;
            } else {
                ctx_storage::sys::remove_tree(&lock);
                continue;
            }

            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        Err(Fail {
            rc: 2,
            stderr: q(&[
                b"unit: error: the unit lock of '",
                unit,
                b"' is held (60 s timeout) (ERR_STORAGE_LOCKED)\n",
            ]),
        })
    }

    pub fn unlock(&mut self, lock: &[u8]) {
        ctx_storage::sys::remove_tree(lock);
        {
            let mut c = CLEAN.lock().unwrap_or_else(|e| e.into_inner());
            c.retain(|p| p != lock);
        }
        self.locks.retain(|p| p != lock);
    }

    pub fn unlock_all(&mut self) {
        let locks = std::mem::take(&mut self.locks);
        for l in locks {
            self.unlock(&l);
        }
    }

    pub fn keep(&mut self) {
        let _ = &self.scratch_root;
        if self.made_dir {
            if let Some(d) = self.dir.take() {
                ctx_storage::sys::remove_scratch(&d);
                let mut c = CLEAN.lock().unwrap_or_else(|e| e.into_inner());
                c.retain(|p| p != &d);
            }
        }
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        self.unlock_all();
        self.keep();
    }
}
