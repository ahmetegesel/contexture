//! The turn: today's unit lock and the store's library lock, the turn contract's two kinds of
//! set. A unit's turn is one folder under the drawer's locks with the holder's id inside; a
//! namespace's turn is the library lock under its own folder, holding the same handed-in id. Each
//! is waited for the wait its caller hands in and probed for a live process before a dead holder's
//! folder is taken. The loop takes the job's named set in name order before the first read and
//! gives it back when the set drops after the landing.

use std::time::{Duration, Instant};

use ctx_core::contract::{TurnSet, Unit};
use ctx_storage::lockdir;
use ctx_storage::registry::{self, Floor, Lease};
use ctx_storage::sys::{alive_since, mkdir_p, path_of, q, remove_tree};

use crate::store::Fail;

/// One unit's turn, held from before the first read to the landing: the lock folder, the unit
/// it belongs to, and the turn floor's lease held until the folder is removed.
#[derive(Debug)]
pub struct Turn {
    dir: Vec<u8>,
    unit: Vec<u8>,
    lease: Option<Lease>,
}

impl Turn {
    /// Take the unit's turn for the caller handed in, as today's unit lock took it for the
    /// process id, with the product's one lock wait handed in from the storage core.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the lock folder cannot be made, its holder id cannot be written, or
    /// the lock stays held past the timeout.
    pub fn take(root: &[u8], unit: &[u8], who: u32) -> Result<Turn, Fail> {
        Turn::take_waiting(root, unit, who, ctx_storage::LOCK_WAIT)
    }

    /// Take the unit's turn waiting the duration handed in: the short-wait seam for the turn's
    /// own tests and callers that choose their bound.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the lock folder cannot be made, its holder id cannot be written, or
    /// the lock stays held past `wait`.
    pub fn take_waiting(root: &[u8], unit: &[u8], who: u32, wait: Duration) -> Result<Turn, Fail> {
        let tmp = q(&[root, b"/.contexture/tmp"]);
        let dir = q(&[&tmp, b"/locks/unit"]);
        if !mkdir_p(&dir) {
            return Err(Fail {
                rc: 2,
                stderr: b"unit: error: cannot create the lock folder (ERR_STORAGE_WRITE)\n"
                    .to_vec(),
            });
        }
        let lock = q(&[&dir, b"/", unit, b".lock"]);
        let lease = match registry::acquire(Floor::Turn, &lock, wait) {
            Ok(l) => l,
            Err(_) => return Err(Turn::timeout(unit)),
        };
        let deadline = Instant::now() + lease.remaining();
        let own = who.to_string();
        let mut first = true;
        let mut missing = 0;
        while first || Instant::now() < deadline {
            first = false;
            if std::fs::create_dir(path_of(&lock)).is_ok() {
                if std::fs::write(
                    path_of(&q(&[&lock, b"/pid"])),
                    format!("{who}\n").as_bytes(),
                )
                .is_err()
                {
                    remove_tree(&lock);
                    return Err(Turn::holder_pid_refusal());
                }
                crate::clean::hold(&lock);
                return Ok(Turn {
                    dir: lock,
                    unit: unit.to_vec(),
                    lease: Some(lease),
                });
            }
            let pid = std::fs::read(path_of(&q(&[&lock, b"/pid"]))).unwrap_or_default();
            let pid = pid.split(|&c| c == b'\n').next().unwrap_or_default();
            if pid.is_empty() || !pid.iter().all(u8::is_ascii_digit) {
                missing += 1;
                if missing >= 10 {
                    remove_tree(&lock);
                    missing = 0;
                    continue;
                }
            } else if pid != own.as_bytes() && alive_since(pid, &q(&[&lock, b"/pid"])) {
                missing = 0;
            } else {
                remove_tree(&lock);
                continue;
            }
            let left = deadline.saturating_duration_since(Instant::now());
            let nap = Duration::from_millis(100).min(left);
            if nap.is_zero() {
                break;
            }
            std::thread::sleep(nap);
        }
        drop(lease);
        Err(Turn::timeout(unit))
    }

    /// The refusal line a unit turn whose holder kept it through the wait carries.
    fn timeout(unit: &[u8]) -> Fail {
        Fail {
            rc: 2,
            stderr: q(&[
                b"unit: error: the unit lock of '",
                unit,
                b"' is held (60 s timeout) (ERR_STORAGE_LOCKED)\n",
            ]),
        }
    }

    /// The refusal line a unit lock whose holder id cannot be written carries.
    pub fn holder_pid_refusal() -> Fail {
        Fail {
            rc: 2,
            stderr: b"unit: error: cannot write the unit lock holder pid (ERR_STORAGE_WRITE)\n"
                .to_vec(),
        }
    }

    /// The unit whose turn this is.
    pub fn unit(&self) -> &[u8] {
        &self.unit
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        remove_tree(&self.dir);
        crate::clean::release(&self.dir);
        drop(self.lease.take());
    }
}

/// One namespace's library lock: the folder under the drawer's locks, the file its namespace
/// names, and the holder handed in inside. The store's write verbs hold it from before their
/// first read to their landing; the old paths outside the turn take it too.
#[derive(Debug)]
pub struct LibLock {
    dir: Vec<u8>,
    lease: Option<Lease>,
}

impl LibLock {
    /// Take the namespace's library lock for the caller handed in, with the product's one lock
    /// wait handed in from the storage core.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the lock folder cannot be made, its holder id cannot be written, or
    /// the lock stays held past the timeout.
    pub fn take(root: &[u8], namespace: &[u8], who: u32) -> Result<LibLock, Fail> {
        LibLock::take_waiting(root, namespace, who, ctx_storage::LOCK_WAIT)
    }

    /// Take the namespace's library lock waiting the duration handed in: the short-wait seam for
    /// the library lock's own tests and callers that choose their bound.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the lock folder cannot be made, its holder id cannot be written, or
    /// the lock stays held past `wait`.
    pub fn take_waiting(
        root: &[u8],
        namespace: &[u8],
        who: u32,
        wait: Duration,
    ) -> Result<LibLock, Fail> {
        let dir = q(&[root, b"/.contexture/tmp/locks/lib"]);
        if !mkdir_p(&dir) {
            return Err(Fail {
                rc: 2,
                stderr: q(&[
                    b"lib.lock: error: cannot create the library lock folder of '",
                    namespace,
                    b"' (ERR_STORAGE_WRITE)\n",
                ]),
            });
        }
        let lock = q(&[&dir, b"/", namespace, b".lock"]);
        let lease = match registry::acquire(Floor::Turn, &lock, wait) {
            Ok(l) => l,
            Err(_) => return Err(LibLock::timeout(namespace)),
        };
        let deadline = Instant::now() + lease.remaining();
        let own = who.to_string();
        let mut first = true;
        let mut missing = 0;
        while first || Instant::now() < deadline {
            first = false;
            if std::fs::create_dir(path_of(&lock)).is_ok() {
                if std::fs::write(
                    path_of(&q(&[&lock, b"/pid"])),
                    format!("{who}\n").as_bytes(),
                )
                .is_err()
                {
                    remove_tree(&lock);
                    return Err(LibLock::holder_pid_refusal(namespace));
                }
                crate::clean::hold(&lock);
                return Ok(LibLock {
                    dir: lock,
                    lease: Some(lease),
                });
            }
            let pid = std::fs::read(path_of(&q(&[&lock, b"/pid"]))).unwrap_or_default();
            let pid = pid.split(|&c| c == b'\n').next().unwrap_or_default();
            if pid.is_empty() || !pid.iter().all(u8::is_ascii_digit) {
                missing += 1;
                if missing >= 10 {
                    remove_tree(&lock);
                    missing = 0;
                    continue;
                }
            } else if pid != own.as_bytes() && alive_since(pid, &q(&[&lock, b"/pid"])) {
                missing = 0;
            } else {
                remove_tree(&lock);
                continue;
            }
            let left = deadline.saturating_duration_since(Instant::now());
            let nap = Duration::from_millis(100).min(left);
            if nap.is_zero() {
                break;
            }
            std::thread::sleep(nap);
        }
        drop(lease);
        Err(LibLock::timeout(namespace))
    }

    /// The refusal line a library lock whose holder kept it through the wait carries.
    fn timeout(namespace: &[u8]) -> Fail {
        Fail {
            rc: 2,
            stderr: q(&[
                b"lib.lock: error: the library lock of '",
                namespace,
                b"' is held (60 s timeout) (ERR_STORAGE_LOCKED)\n",
            ]),
        }
    }

    /// The refusal line a library lock whose holder id cannot be written carries.
    pub fn holder_pid_refusal(namespace: &[u8]) -> Fail {
        Fail {
            rc: 2,
            stderr: q(&[
                b"lib.lock: error: cannot write the library lock holder pid of '",
                namespace,
                b"' (ERR_STORAGE_WRITE)\n",
            ]),
        }
    }
}

impl Drop for LibLock {
    fn drop(&mut self) {
        remove_tree(&self.dir);
        crate::clean::release(&self.dir);
        drop(self.lease.take());
    }
}

/// One workspace file's turn: the configuration lock the drawer's writers share, taken at the
/// file's folder for the holder handed in, held from before the core's first read through the
/// landing, and given back when it drops. The lock folder, its holder pid, and the wait are
/// today's configuration writer's, byte for byte.
#[derive(Debug)]
pub struct FileTurn {
    lock: Vec<u8>,
    who: Vec<u8>,
    wait: Duration,
    lease: Option<Lease>,
}

impl FileTurn {
    /// Take the configuration lock for the file's turn, waiting the duration handed in.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] with today's `config.lock:` line when the lock folder cannot be made,
    /// its holder id cannot be written, or a live holder keeps it through `wait`.
    pub fn take(root: &[u8], path: &[u8], who: u32, wait: Duration) -> Result<FileTurn, Fail> {
        let dir = crate::file::lock_dir(root, path);
        if !mkdir_p(&dir) {
            return Err(Fail {
                rc: 2,
                stderr: b"config.lock: error: cannot create the configuration lock folder (ERR_STORAGE_WRITE)\n".to_vec(),
            });
        }
        let lock = q(&[&dir, b"/config.lock"]);
        let pid = who.to_string();
        let lease = match registry::acquire(Floor::Turn, &lock, wait) {
            Ok(l) => l,
            Err(_) => return Err(FileTurn::refusal(lockdir::Fail::Timeout)),
        };
        let handed = wait;
        let remaining = lease.remaining();
        let wait = if remaining.is_zero() {
            lockdir::LockSteps::product().poll
        } else {
            remaining
        };
        let start = ctx_storage::sys::own_start_token();
        match lockdir::take_steps_owned(
            &lock,
            pid.as_bytes(),
            start,
            wait,
            lockdir::LockSteps::product(),
            Some(pid.as_bytes()),
        ) {
            Ok(()) => {
                crate::clean::hold(&lock);
                Ok(FileTurn {
                    lock,
                    who: pid.into_bytes(),
                    wait: handed,
                    lease: Some(lease),
                })
            }
            Err(fail) => Err(FileTurn::refusal(fail)),
        }
    }

    /// The refusal line a failed configuration lock attempt carries: its holder pid could not
    /// be written or a live holder kept the lock through the wait handed to [`FileTurn::take`].
    pub fn refusal(fail: lockdir::Fail) -> Fail {
        match fail {
            lockdir::Fail::HolderPid => Fail {
                rc: 2,
                stderr: b"config.lock: error: cannot write the configuration lock holder pid (ERR_STORAGE_WRITE)\n".to_vec(),
            },
            lockdir::Fail::Timeout => Fail {
                rc: 2,
                stderr: b"config.lock: error: the configuration lock is held (60 s timeout) (ERR_STORAGE_LOCKED)\n".to_vec(),
            },
        }
    }
}

impl Drop for FileTurn {
    fn drop(&mut self) {
        lockdir::release_steps(
            &self.lock,
            &self.who,
            self.wait,
            lockdir::LockSteps::product(),
        );
        crate::clean::release(&self.lock);
        drop(self.lease.take());
    }
}

/// The turn contract: one job's named set, taken in name order before the first read and given
/// back when the set drops after the landing. A unit's set takes today's unit locks; a namespace's
/// set takes the store handle's library lock; a workspace file's set takes the drawer's
/// configuration lock at the file. An empty set takes nothing, so a read's run holds no turn. A
/// set that cannot be taken whole gives back the turns it already took.
#[derive(Debug)]
pub struct Turns {
    held: Vec<Turn>,
    _library: Option<LibLock>,
    _file: Option<FileTurn>,
}

impl Turns {
    /// Take the job's set against the loop's store: the units in name order, the store handle's
    /// one namespace, or the workspace file's configuration lock. A namespace the handle does not
    /// answer for is the loop's own refusal, never a verb's path.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when a turn cannot be taken within the wait handed in; the turns already
    /// taken are given back before the refusal returns.
    pub fn take(
        store: &crate::store::Store,
        set: &TurnSet,
        who: u32,
        wait: Duration,
    ) -> Result<Turns, Fail> {
        match set {
            TurnSet::Units(units) => {
                let mut units: Vec<&Unit> = units.iter().collect();
                units.sort();
                units.dedup();
                let mut held = Vec::with_capacity(units.len());
                for unit in units {
                    match Turn::take_waiting(store.root(), unit.as_bytes(), who, wait) {
                        Ok(t) => held.push(t),
                        Err(f) => return Err(f),
                    }
                }
                Ok(Turns {
                    held,
                    _library: None,
                    _file: None,
                })
            }
            // the door's own namespace: the land guard holds its writes inside the handle's
            // namespace and no lock is taken above the driver, whose own call is the turn
            TurnSet::Door(_) => Ok(Turns {
                held: Vec::new(),
                _library: None,
                _file: None,
            }),
            TurnSet::File(path) => Ok(Turns {
                held: Vec::new(),
                _library: None,
                _file: Some(FileTurn::take(store.root(), path, who, wait)?),
            }),
            TurnSet::Namespace(namespace) => {
                if namespace.as_slice() != store.ns.as_slice() {
                    return Err(Fail {
                        rc: 2,
                        stderr: q(&[
                            b"lib.lock: error: the loop's store answers namespace '",
                            &store.ns,
                            b"', not '",
                            namespace,
                            b"' (ERR_CAPABILITY_UNSUPPORTED)\n",
                        ]),
                    });
                }
                let lock = LibLock::take_waiting(store.root(), &store.ns, who, wait)?;
                Ok(Turns {
                    held: Vec::new(),
                    _library: Some(lock),
                    _file: None,
                })
            }
        }
    }

    /// The units whose turn the set holds, in the order taken (name order).
    pub fn units(&self) -> Vec<&[u8]> {
        self.held.iter().map(Turn::unit).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> Vec<u8> {
        let root = q(&[
            env!("CARGO_MANIFEST_DIR").as_bytes(),
            b"/../../../.contexture/tmp/trial-loop/",
            name.as_bytes(),
            b"-",
            std::process::id().to_string().as_bytes(),
        ]);
        remove_tree(&root);
        mkdir_p(&root);
        root
    }

    #[test]
    fn the_turn_takes_the_units_folder_and_writes_the_holder_handed_in() {
        let root = scratch("turn-holder");
        let t = Turn::take(&root, b"u", 4242).expect("the turn");
        assert_eq!(t.unit(), b"u");
        let pid = q(&[&root, b"/.contexture/tmp/locks/unit/u.lock/pid"]);
        assert_eq!(
            std::fs::read(path_of(&pid)).expect("the pid file"),
            b"4242\n"
        );
        drop(t);
        assert!(!ctx_storage::sys::is_dir(&q(&[
            &root,
            b"/.contexture/tmp/locks/unit/u.lock"
        ])));
        remove_tree(&root);
    }

    #[test]
    fn a_live_holder_is_waited_for_and_refused_as_todays_unit_lock() {
        let root = scratch("turn-held");
        let dir = q(&[&root, b"/.contexture/tmp/locks/unit"]);
        mkdir_p(&dir);
        let lock = q(&[&dir, b"/u.lock"]);
        std::fs::create_dir(path_of(&lock)).expect("the lock folder");
        std::fs::write(
            path_of(&q(&[&lock, b"/pid"])),
            format!("{}\n", std::process::id()).as_bytes(),
        )
        .expect("the holder");
        let err = Turn::take_waiting(&root, b"u", 4242, Duration::from_millis(150))
            .expect_err("the held turn");
        assert_eq!(err.rc, 2);
        assert_eq!(
            err.stderr,
            b"unit: error: the unit lock of 'u' is held (60 s timeout) (ERR_STORAGE_LOCKED)\n"
        );
        remove_tree(&root);
    }

    #[test]
    fn a_live_library_holder_is_waited_for_and_refused_as_todays_library_lock() {
        let root = scratch("lib-held");
        let dir = q(&[&root, b"/.contexture/tmp/locks/lib"]);
        mkdir_p(&dir);
        let lock = q(&[&dir, b"/store.lock"]);
        std::fs::create_dir(path_of(&lock)).expect("the lock folder");
        std::fs::write(
            path_of(&q(&[&lock, b"/pid"])),
            format!("{}\n", std::process::id()).as_bytes(),
        )
        .expect("the holder");
        let err = LibLock::take_waiting(&root, b"store", 4242, Duration::from_millis(150))
            .expect_err("the held lock");
        assert_eq!(err.rc, 2);
        assert_eq!(
            err.stderr,
            b"lib.lock: error: the library lock of 'store' is held (60 s timeout) (ERR_STORAGE_LOCKED)\n"
        );
        remove_tree(&root);
    }
}
