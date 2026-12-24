//! The storage moving freeze. A move holds its marker, a folder of the drawer's lock folder
//! holding the move's target driver, its source driver, then its holder pid; while the holder
//! lives every dispatched function but the reads refuses at once, whichever driver it addresses.
//! The move's own calls pass: the holder's token (CTX_STORAGE_MOVE) toward the move's target,
//! and a delete only batch carrying it toward the move's source. move-freeze takes the marker
//! and drains the writes in flight, move-release ends it, move-state reads it.

use std::time::Duration;

use super::{arm, bail, err_line, held, out, Res, INVALID, LOCKED, READ, WRITE};
use crate::store_data;
use crate::sys::{
    alive, alive_since, env_bytes, is_dir, mkdir_p, path_of, q, remove_tree, writable,
};

/// A freeze drain refusal: the exit code, the contract code, and the message the resolver's
/// one stderr line carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrainFail {
    /// The call's exit code.
    pub rc: i32,
    /// The contract code the line ends with.
    pub code: &'static str,
    /// The refusal's message before ` (<code>)`.
    pub message: Vec<u8>,
}

impl DrainFail {
    /// The exact resolver stderr line, trailing newline included.
    pub fn line(&self) -> Vec<u8> {
        q(&[
            b"driver-resolver: ERROR: ",
            &self.message,
            b" (",
            self.code.as_bytes(),
            b")\n",
        ])
    }
}

/// The namespaces the workspace's declaration listing names, in listing order: one per
/// module's data file read in process from `ws`, never from the exported store workspace.
///
/// # Errors
///
/// Returns the resolver's READ refusal when the declaration listing cannot be read whole.
pub fn declared_namespaces(ws: &[u8]) -> Result<Vec<Vec<u8>>, DrainFail> {
    let (rc, listing, _) = store_data::call(ws, &[b"--list"]);
    if rc != 0 {
        return Err(DrainFail {
            rc: 2,
            code: READ,
            message: b"the module declarations cannot be listed whole, so the writes in flight cannot be drained".to_vec(),
        });
    }
    let mut list: Vec<Vec<u8>> = Vec::new();
    for line in listing.split(|&c| c == b'\n') {
        let field = line.split(|&c| c == b'\t').next().unwrap_or_default();
        list.extend(
            field
                .split(|c| b" \t".contains(c))
                .filter(|w| !w.is_empty())
                .map(|w| w.to_vec()),
        );
    }
    Ok(list)
}

fn health_fail(target: &[u8], ns: &[u8]) -> DrainFail {
    DrainFail {
        rc: 2,
        code: READ,
        message: q(&[
            b"the health of namespace '",
            ns,
            b"' cannot be read through driver '",
            target,
            b"'",
        ]),
    }
}

fn timeout_fail(ns: &[u8]) -> DrainFail {
    DrainFail {
        rc: 2,
        code: LOCKED,
        message: q(&[
            b"the storage layer's namespace '",
            ns,
            b"' is still locked by a writer (60 s timeout)",
        ]),
    }
}

/// Drain the writes in flight over the declared namespaces for the wait, quiet rounds, and poll
/// step handed in: a round asks `probe` once for all namespaces in list order, a snapshot of
/// every namespace's locked fact at that round, until `quiet_rounds` rounds in a row read none
/// locked; a namespace found locked (the first in list order) is moved to the front and asked
/// first from then on, and one still locked past the wait refuses naming it. `probe` answers one
/// locked fact per namespace in list order, or the namespace whose health cannot be read. Each
/// round sleeps `poll_ms` after its probe except the last quiet one.
///
/// # Errors
///
/// Returns the READ refusal when a probe fails or answers fewer or more facts than asked, or the
/// LOCKED refusal naming the namespace still locked past the wait.
pub fn drain_namespaces<P>(
    wait: Duration,
    quiet_rounds: usize,
    poll_ms: u64,
    target: &[u8],
    list: &mut Vec<Vec<u8>>,
    mut probe: P,
) -> Result<(), DrainFail>
where
    P: FnMut(&[Vec<u8>]) -> Result<Vec<bool>, Vec<u8>>,
{
    let max = crate::polls(wait, poll_ms);
    let (mut n, mut free) = (0usize, 0usize);
    while free < quiet_rounds {
        let facts = match probe(list) {
            Ok(facts) => facts,
            Err(ns) => return Err(health_fail(target, &ns)),
        };
        if facts.len() != list.len() {
            let ns = list
                .get(facts.len())
                .or_else(|| list.first())
                .cloned()
                .unwrap_or_default();
            return Err(health_fail(target, &ns));
        }
        let mut locked = None;
        for (ns, &is_locked) in list.iter().zip(facts.iter()) {
            if is_locked {
                locked = Some(ns.clone());
                break;
            }
        }
        n += 1;
        if let Some(ns) = locked {
            if n >= max {
                return Err(timeout_fail(&ns));
            }
            free = 0;
            if let Some(i) = list.iter().position(|x| *x == ns) {
                list.remove(i);
            }
            list.insert(0, ns);
        } else {
            free += 1;
            if free >= quiet_rounds {
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(poll_ms));
    }
    Ok(())
}

/// The freeze drain for the workspace's declarations: list the namespaces through `list`, then
/// drain them through `probe` over the wait, quiet rounds, and poll step handed in; the marker
/// `mark` is removed on any refusal.
///
/// # Errors
///
/// Returns the listing, probe, or bound refusal after removing the marker.
pub fn freeze_drain<L, P>(
    wait: Duration,
    quiet_rounds: usize,
    poll_ms: u64,
    target: &[u8],
    mark: &[u8],
    list: L,
    probe: P,
) -> Result<(), DrainFail>
where
    L: FnOnce() -> Result<Vec<Vec<u8>>, DrainFail>,
    P: FnMut(&[Vec<u8>]) -> Result<Vec<bool>, Vec<u8>>,
{
    let result = list().and_then(|mut names| {
        drain_namespaces(wait, quiet_rounds, poll_ms, target, &mut names, probe)
    });
    if result.is_err() {
        let _ = remove_tree(mark);
    }
    result
}

/// A pid-less marker's grace: ten polls of 100 ms for its holder to write one, as the retired
/// pause count held. The count is the contract; the wait's wall clock is the host's.
const GRACE_POLLS: usize = 10;
const GRACE_POLL_MS: u64 = 100;

const READS: &[&[u8]] = &[
    b"store.list",
    b"store.get",
    b"store.scan",
    b"store.search",
    b"storage.health",
    b"storage.healths",
    b"storage.place",
    b"storage.leftovers",
    b"capability",
];

fn digits(s: &[u8]) -> bool {
    !s.is_empty() && s.iter().all(u8::is_ascii_digit)
}

/// The first line of a file as the shell's read -r takes it; empty when it cannot be read.
fn first_line(p: &[u8]) -> Vec<u8> {
    let b = std::fs::read(path_of(p)).unwrap_or_default();
    let mut l = b.split(|&c| c == b'\n').next().unwrap_or_default().to_vec();
    l.retain(|&c| c != 0);
    l
}

/// The take's absolute form of a path, as given beside the working folder.
fn absolute(pwd: &[u8], p: &[u8]) -> Vec<u8> {
    if crate::sys::root_len(p) > 0 {
        p.to_vec()
    } else {
        q(&[pwd, b"/", p])
    }
}

/// The workspace root the take enters: the drawer's parent as the drawer layer spells it, in
/// the take's absolute form. A drawer at a drive root names `X:/`, never the drive-relative
/// `X:` a hand cut at the last slash yields.
fn take_root(pwd: &[u8], ctx: &[u8]) -> Vec<u8> {
    absolute(pwd, &crate::drawer::workspace_root(ctx))
}

/// The marker as read: its holder pid, its target driver, and its source driver.
#[derive(Default)]
pub struct Marker {
    pid: Vec<u8>,
    target: Vec<u8>,
    source: Vec<u8>,
}

impl Res {
    /// move_read: the dispatched function only reads (the reads listed, a sweep's dry run); a
    /// function a later contract adds is a write until it is listed here.
    fn move_read(&self, a: &[Vec<u8>]) -> bool {
        if READS.contains(&self.method.as_slice()) {
            return true;
        }
        self.method == b"storage.sweep"
            && a.len() > 1
            && a[1..].iter().any(|x| {
                matches!(
                    crate::flags::classify(x),
                    crate::flags::Kind::Flag {
                        name: b"dry-run",
                        value: None
                    }
                )
            })
    }

    /// move_marker: the marker's three files read, the pid first; false when no marker stands.
    fn move_marker(&mut self) -> bool {
        self.mv = Marker::default();
        if !is_dir(&self.mark) {
            return false;
        }
        self.mv.pid = first_line(&q(&[&self.mark, b"/pid"]));
        self.mv.target = first_line(&q(&[&self.mark, b"/target"]));
        self.mv.source = first_line(&q(&[&self.mark, b"/source"]));
        true
    }

    /// move_live: the marker read counts as held: no numeric holder pid, or a live one.
    fn move_live(&self) -> bool {
        !digits(&self.mv.pid) || alive_since(&self.mv.pid, &q(&[&self.mark, b"/pid"]))
    }

    /// move_holder: the call carries the token of the marker read.
    fn move_holder(&self) -> bool {
        digits(&self.mv.pid) && env_bytes("CTX_STORAGE_MOVE") == self.mv.pid
    }

    /// move_own: a held marker stands, the call carries its token, and the call's driver is
    /// the move's target.
    fn move_own(&mut self) -> bool {
        self.move_marker()
            && self.move_live()
            && self.move_holder()
            && self.target == self.mv.target
    }

    fn move_refuse(&self) -> ! {
        err_line(&q(&[&self.method, b": error: storage is being moved to another driver; retry after the move ends (ERR_STORAGE_LOCKED)"]));
        bail(2)
    }

    /// move_pass: the move's own call or a holder that is gone passes; the holder's batch to
    /// the move's source waits for its payload check; every other call refuses.
    fn move_pass(&mut self) {
        if self.move_own() || !self.move_live() {
            return;
        }
        if !(self.move_holder() && self.method == b"store.batch" && self.target == self.mv.source) {
            self.move_refuse();
        }
        self.source_pass = true;
    }

    /// move_check: the freeze at dispatch, before the gate reads any stdin.
    pub fn move_check(&mut self, a: &[Vec<u8>]) {
        if self.move_read(a) || !is_dir(&self.mark) {
            return;
        }
        self.move_pass();
    }

    /// move_override: a one off override reads only: a write whose driver differs from the
    /// configured one refuses rc 1 before the gate reads any stdin, unless it is the move's own.
    pub fn move_override(&mut self, a: &[Vec<u8>]) {
        if self.cli.is_empty() && env_bytes("CTX_STORAGE_DRIVER").is_empty() {
            return;
        }
        if self.move_read(a) || self.source_pass || self.move_own() {
            return;
        }
        let conf = crate::conf::driver(&self.ctx).unwrap_or_else(|| b"posix".to_vec());
        if self.target == conf {
            return;
        }
        err_line(&q(&[
            &self.method,
            b": error: the driver override '",
            &self.target,
            b"' reads only; writes go through the configured driver '",
            &conf,
            b"' (ERR_INVALID_ARGUMENT)",
        ]));
        bail(1)
    }

    /// move_staged: once a put's or a batch's stdin is staged, the marker is tested again; the
    /// holder's batch to the move's source passes only when its staged actions are all deletes.
    pub fn move_staged(&mut self) {
        if !self.source_pass {
            if self.staged.file.is_none() || !is_dir(&self.mark) {
                return;
            }
            self.move_pass();
            if !self.source_pass {
                return;
            }
        }
        let ok = self.staged.file.is_some()
            && self
                .staged
                .wire
                .as_deref()
                .is_some_and(super::gate::deletes_only);
        if !ok {
            self.move_refuse();
        }
    }

    fn move_fail(&self, rc: i32, code: &str, msg: &[u8]) -> ! {
        err_line(&q(&[
            b"driver-resolver: ERROR: ",
            msg,
            b" (",
            code.as_bytes(),
            b")",
        ]));
        bail(rc)
    }

    /// The take's absolute form of a path, as given beside the working folder.
    fn abs(&self, p: &[u8]) -> Vec<u8> {
        absolute(&self.pwd, p)
    }

    /// move-freeze <pid> <target>: the freeze taken for the holder, then the writes in flight
    /// drained; success leaves the marker.
    pub fn move_take(&mut self, a: &[Vec<u8>]) -> ! {
        if a.len() != 2 {
            self.move_fail(
                1,
                INVALID,
                b"move-freeze takes the holder pid and the target driver",
            );
        }
        let (pid, target) = (&a[0], &a[1]);
        if !digits(pid) || pid[0] == b'0' {
            self.move_fail(1, INVALID, &q(&[b"malformed holder pid '", pid, b"'"]));
        }
        if !alive(pid) {
            self.move_fail(
                1,
                INVALID,
                &q(&[b"the holder pid '", pid, b"' names no live process"]),
            );
        }
        if let Err(rc) = self.resolve_target_driver(target) {
            bail(rc);
        }
        let src = match self.resolve_target_driver(&self.target.clone()) {
            Ok(p) => p,
            Err(rc) => bail(rc),
        };
        let ws = take_root(&self.pwd, &self.ctx);
        let src = self.abs(&src);
        self.mark = self.abs(&self.mark.clone());
        let locks = self.mark[..self.mark.iter().rposition(|&c| c == b'/').unwrap_or(0)].to_vec();
        if !((is_dir(&locks) || mkdir_p(&locks)) && writable(&locks)) {
            self.move_fail(
                2,
                WRITE,
                b"the drawer's lock folder cannot hold the storage moving marker",
            );
        }
        if std::env::set_current_dir(path_of(&ws)).is_err() {
            self.move_fail(2, READ, b"the workspace root cannot be entered");
        }
        self.env.push((b"CTX_STORE_WORKSPACE".to_vec(), ws.clone()));
        self.env.push((b"PWD".to_vec(), super::logical(&ws)));
        arm();
        let mut miss = 0;
        loop {
            let mut h = held();
            if std::fs::create_dir(path_of(&self.mark)).is_ok() {
                h.marker = Some(self.mark.clone());
                let wrote =
                    std::fs::write(path_of(&q(&[&self.mark, b"/target"])), q(&[target, b"\n"]))
                        .is_ok()
                        && std::fs::write(
                            path_of(&q(&[&self.mark, b"/source"])),
                            q(&[&self.target, b"\n"]),
                        )
                        .is_ok()
                        && std::fs::write(path_of(&q(&[&self.mark, b"/pid"])), q(&[pid, b"\n"]))
                            .is_ok();
                drop(h);
                if !wrote {
                    self.move_fail(2, WRITE, b"the storage moving marker cannot be written");
                }
                break;
            }
            drop(h);
            if !is_dir(&self.mark) {
                self.move_fail(
                    2,
                    WRITE,
                    b"the drawer's lock folder cannot hold the storage moving marker",
                );
            }
            self.move_marker();
            if !digits(&self.mv.pid) {
                miss += 1;
                if miss < GRACE_POLLS {
                    std::thread::sleep(Duration::from_millis(GRACE_POLL_MS));
                    continue;
                }
                miss = 0;
            } else if alive_since(&self.mv.pid, &q(&[&self.mark, b"/pid"])) {
                self.move_fail(
                    2,
                    LOCKED,
                    &q(&[
                        b"storage is already being moved to driver '",
                        &self.mv.target,
                        b"'; one move at a time",
                    ]),
                );
            }
            if self.mv.target.is_empty() {
                err_line(b"driver-resolver: notice: a crashed take left its freeze before naming its target, removed now");
            } else {
                err_line(&q(&[
                    b"driver-resolver: notice: a crashed move to driver '",
                    &self.mv.target,
                    b"' left its freeze, removed now; that move needs its recovery",
                ]));
            }
            if !remove_tree(&self.mark) {
                self.move_fail(2, WRITE, b"the freeze of a crashed move cannot be removed");
            }
        }
        self.move_drain(&ws, &src);
        {
            let mut h = held();
            let _ = std::fs::remove_file(path_of(&q(&[&self.mark, b"/probe"])));
            h.marker = None;
            h.armed = false;
        }
        std::process::exit(0)
    }

    /// move_drain: every namespace the workspace's declaration listing names, asked in one
    /// `storage.healths` call per round through the source driver until none reads locked for
    /// the quiet rounds handed in, the poll step apart; one still locked past the wait handed in
    /// refuses the take. A namespace found locked is asked first from then on.
    fn move_drain(&self, ws: &[u8], src: &[u8]) {
        let probe = q(&[&self.mark, b"/probe"]);
        let result = freeze_drain(
            self.wait,
            crate::FREEZE_QUIET_ROUNDS,
            crate::FREEZE_POLL_MS,
            &self.target,
            &self.mark,
            || declared_namespaces(ws),
            |names| {
                if names.is_empty() {
                    return Ok(Vec::new());
                }
                let created = {
                    let _h = held();
                    std::fs::File::create(path_of(&probe))
                };
                let Ok(f) = created else {
                    return Err(names[0].clone());
                };
                if self.probe(src, names, f) != 0 {
                    return Err(names[0].clone());
                }
                let answer = std::fs::read(path_of(&probe)).unwrap_or_default();
                super::door::parse_healths(&answer, names)
            },
        );
        if let Err(f) = result {
            self.move_fail(f.rc, f.code, &f.message);
        }
    }

    /// move-release <pid>: the marker removed when the named holder holds it.
    pub fn move_release(&mut self, a: &[Vec<u8>]) -> ! {
        if a.len() != 1 {
            self.move_fail(1, INVALID, b"move-release takes the holder pid");
        }
        if !digits(&a[0]) || a[0][0] == b'0' {
            self.move_fail(1, INVALID, &q(&[b"malformed holder pid '", &a[0], b"'"]));
        }
        if !self.move_marker() {
            std::process::exit(0);
        }
        if self.mv.pid != a[0] {
            self.move_fail(
                1,
                INVALID,
                &q(&[
                    b"the storage moving freeze is not held by pid '",
                    &a[0],
                    b"'",
                ]),
            );
        }
        if !remove_tree(&self.mark) {
            self.move_fail(2, WRITE, b"the storage moving marker cannot be removed");
        }
        std::process::exit(0)
    }

    /// move-state: free, held <target>, or stale <target> (a holder pid that is gone).
    pub fn move_state(&mut self, a: &[Vec<u8>]) -> ! {
        if !a.is_empty() {
            self.move_fail(1, INVALID, b"move-state takes no argument");
        }
        let line = if !self.move_marker() {
            b"free\n".to_vec()
        } else if self.move_live() {
            if self.mv.target.is_empty() {
                b"held\n".to_vec()
            } else {
                q(&[b"held ", &self.mv.target, b"\n"])
            }
        } else {
            q(&[b"stale ", &self.mv.target, b"\n"])
        };
        out(&line);
        std::process::exit(0)
    }
}

#[cfg(test)]
mod tests {
    use super::{take_root, GRACE_POLLS, GRACE_POLL_MS};
    use std::time::Duration;

    #[test]
    fn a_pidless_marker_gets_ten_polls_of_one_hundred_milliseconds() {
        assert_eq!((GRACE_POLLS, GRACE_POLL_MS), (10, 100));
    }

    // [the-engine-r-mvf01] the product's freeze defaults are today's 60 s wait in 600 polls of
    // 100 ms, 20 quiet rounds, and 10 x 100 ms marker grace
    #[test]
    fn the_product_freeze_defaults_are_sixty_seconds_twenty_rounds_and_one_hundred_milliseconds() {
        assert_eq!(
            (
                crate::LOCK_WAIT,
                crate::FREEZE_QUIET_ROUNDS,
                crate::FREEZE_POLL_MS,
                crate::polls(crate::LOCK_WAIT, crate::FREEZE_POLL_MS)
            ),
            (Duration::from_secs(60), 20, 100, 600)
        );
    }

    #[test]
    fn the_take_root_spells_a_drive_root_and_a_relative_drawer_as_their_parent() {
        let root = take_root(b"/w", b"X:/.contexture");
        if cfg!(windows) {
            assert_eq!(root, b"X:/".to_vec());
        } else {
            assert_eq!(root, b"/w/X:/".to_vec());
        }
        assert_eq!(take_root(b"/w", b"/w/.contexture"), b"/w".to_vec());
        assert_eq!(
            take_root(b"/w", b"one/two/.contexture"),
            b"/w/one/two".to_vec()
        );
    }
}
