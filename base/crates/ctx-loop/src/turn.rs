//! The turn: today's unit lock, one folder under the drawer's locks with the holder's id inside,
//! waited for 60 s and probed for a live process before a dead holder's folder is taken. The
//! loop's turn contract takes the job's named set in name order before the first read and gives
//! it back when the set drops after the landing.

use std::time::{Duration, Instant};

use ctx_core::contract::Unit;
use ctx_storage::sys::{alive_since, mkdir_p, path_of, q, remove_tree};

use crate::store::Fail;

/// The wait today's unit lock allows a held lock before it refuses.
const WAIT: Duration = Duration::from_secs(60);

/// One unit's turn, held from before the first read to the landing: the lock folder and the unit
/// it belongs to, removed when the turn drops.
#[derive(Debug)]
pub struct Turn {
    dir: Vec<u8>,
    unit: Vec<u8>,
}

impl Turn {
    /// Take the unit's turn for the caller handed in, as today's unit lock took it for the
    /// process id.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when the lock folder cannot be made, its holder id cannot be written, or
    /// the lock stays held past the timeout.
    pub fn take(root: &[u8], unit: &[u8], who: u32) -> Result<Turn, Fail> {
        Turn::take_waiting(root, unit, who, WAIT)
    }

    fn take_waiting(root: &[u8], unit: &[u8], who: u32, wait: Duration) -> Result<Turn, Fail> {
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
        let deadline = Instant::now() + wait;
        let mut missing = 0;
        while Instant::now() < deadline {
            if std::fs::create_dir(path_of(&lock)).is_ok() {
                if std::fs::write(
                    path_of(&q(&[&lock, b"/pid"])),
                    format!("{who}\n").as_bytes(),
                )
                .is_err()
                {
                    remove_tree(&lock);
                    return Err(Fail { rc: 2, stderr: b"unit: error: cannot write the unit lock holder pid (ERR_STORAGE_WRITE)\n".to_vec() });
                }
                crate::clean::hold(&lock);
                return Ok(Turn {
                    dir: lock,
                    unit: unit.to_vec(),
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
            } else if alive_since(pid, &q(&[&lock, b"/pid"])) {
                missing = 0;
            } else {
                remove_tree(&lock);
                continue;
            }

            std::thread::sleep(Duration::from_millis(100));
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

    /// The unit whose turn this is.
    pub fn unit(&self) -> &[u8] {
        &self.unit
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        remove_tree(&self.dir);
        crate::clean::release(&self.dir);
    }
}

/// The turn contract: one job's named set of units, taken in name order before the first read and
/// given back when the set drops after the landing. An empty set takes nothing, so a read's run
/// holds no turn. A set that cannot be taken whole gives back the turns it already took.
#[derive(Debug)]
pub struct Turns {
    held: Vec<Turn>,
}

impl Turns {
    /// Take every unit's turn in name order, each unit once.
    ///
    /// # Errors
    ///
    /// Returns [`Fail`] when a unit's turn cannot be taken; the turns already taken are given
    /// back before the refusal returns.
    pub fn take(root: &[u8], set: &[Unit], who: u32) -> Result<Turns, Fail> {
        let mut units: Vec<&Unit> = set.iter().collect();
        units.sort();
        units.dedup();
        let mut held = Vec::with_capacity(units.len());
        for unit in units {
            match Turn::take(root, unit.as_bytes(), who) {
                Ok(t) => held.push(t),
                Err(f) => return Err(f),
            }
        }
        Ok(Turns { held })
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
}
