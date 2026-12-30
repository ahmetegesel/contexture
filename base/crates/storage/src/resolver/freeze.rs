//! The storage moving freeze. A move holds its marker, a folder of the drawer's lock folder
//! holding the move's target driver, its source driver, then its holder pid; while the holder
//! lives every dispatched function but the reads refuses at once, whichever driver it addresses.
//! The move's own calls pass: the holder's token (CTX_STORAGE_MOVE) toward the move's target,
//! and a delete only batch carrying it toward the move's source. move-freeze takes the marker
//! and drains the writes in flight, move-release ends it, move-state reads it.

use std::time::Duration;

use crate::front::Front;
use crate::posix::End;
use crate::store_data;
use crate::sys::{alive, alive_since, is_dir, mkdir_p, path_of, q, remove_tree, writable};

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
    let ans = store_data::list(ws);
    let (rc, listing) = (ans.rc, ans.stdout);
    if rc != 0 {
        return Err(DrainFail {
            rc: 2,
            code: super::READ,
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
        code: super::READ,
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
        code: super::LOCKED,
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

fn freeze_drain_inner<L, P>(
    wait: Duration,
    quiet_rounds: usize,
    poll_ms: u64,
    target: &[u8],
    list: L,
    probe: P,
) -> Result<(), DrainFail>
where
    L: FnOnce() -> Result<Vec<Vec<u8>>, DrainFail>,
    P: FnMut(&[Vec<u8>]) -> Result<Vec<bool>, Vec<u8>>,
{
    list().and_then(|mut names| {
        drain_namespaces(wait, quiet_rounds, poll_ms, target, &mut names, probe)
    })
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
    let result = freeze_drain_inner(wait, quiet_rounds, poll_ms, target, list, probe);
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

/// The freeze checked again after an in-memory wait and before the namespace lock is taken on
/// disk: no marker or a dead holder passes, the move holder's own call to the move target
/// passes, and the holder's delete only source batch passes as the front door accepted it;
/// every other call refuses.
pub(crate) fn recheck_passes(gate: &crate::posix::FreezeGate) -> bool {
    if !is_dir(&gate.marker) {
        return true;
    }
    let pid = first_line(&q(&[&gate.marker, b"/pid"]));
    let target = first_line(&q(&[&gate.marker, b"/target"]));
    let source = first_line(&q(&[&gate.marker, b"/source"]));
    if digits(&pid) && !alive_since(&pid, &q(&[&gate.marker, b"/pid"])) {
        return true;
    }
    if digits(&pid) && gate.token == pid && gate.target == target {
        return true;
    }
    digits(&pid)
        && gate.token == pid
        && gate.method == b"store.batch"
        && gate.target == source
        && gate.source_batch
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
    pub(crate) pid: Vec<u8>,
    pub(crate) target: Vec<u8>,
    pub(crate) source: Vec<u8>,
}

impl<'a> Front<'a> {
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
        digits(&self.mv.pid) && self.move_token == self.mv.pid
    }

    /// move_own: a held marker stands, the call carries its token, and the call's driver is
    /// the move's target.
    fn move_own(&mut self) -> bool {
        self.move_marker()
            && self.move_live()
            && self.move_holder()
            && self.target == self.mv.target
    }

    fn move_refuse(&mut self) -> End {
        let line = q(&[
            &self.method,
            b": error: storage is being moved to another driver; retry after the move ends (ERR_STORAGE_LOCKED)",
        ]);
        self.err_line(&line);
        End(2)
    }

    /// move_pass: the move's own call or a holder that is gone passes; the holder's batch to
    /// the move's source waits for its payload check; every other call refuses.
    fn move_pass(&mut self) -> Result<(), End> {
        if self.move_own() || !self.move_live() {
            return Ok(());
        }
        if !(self.move_holder() && self.method == b"store.batch" && self.target == self.mv.source) {
            return Err(self.move_refuse());
        }
        self.source_pass = true;
        Ok(())
    }

    /// move_check: the freeze at dispatch, before the gate reads any stdin.
    pub fn move_check(&mut self, a: &[Vec<u8>]) -> Result<(), End> {
        if self.move_read(a) || !is_dir(&self.mark) {
            return Ok(());
        }
        self.move_pass()
    }

    /// move_override: a one off override reads only: a write whose driver differs from the
    /// configured one refuses rc 1 before the gate reads any stdin, unless it is the move's own.
    pub fn move_override(&mut self, a: &[Vec<u8>]) -> Result<(), End> {
        if self.cli.is_empty() && self.env_driver.is_empty() {
            return Ok(());
        }
        if self.move_read(a) || self.source_pass || self.move_own() {
            return Ok(());
        }
        let conf = crate::conf::driver(&self.ctx).unwrap_or_else(|| b"posix".to_vec());
        if self.target == conf {
            return Ok(());
        }
        let line = q(&[
            &self.method,
            b": error: the driver override '",
            &self.target,
            b"' reads only; writes go through the configured driver '",
            &conf,
            b"' (ERR_INVALID_ARGUMENT)",
        ]);
        self.err_line(&line);
        Err(End(1))
    }

    /// move_staged: once a put's or a batch's stdin is staged, the marker is tested again; the
    /// holder's batch to the move's source passes only when its staged actions are all deletes.
    pub fn move_staged(&mut self) -> Result<(), End> {
        if !self.source_pass {
            if self.staged.file.is_none() || !is_dir(&self.mark) {
                return Ok(());
            }
            self.move_pass()?;
            if !self.source_pass {
                return Ok(());
            }
        }
        let ok = self.staged.file.is_some()
            && self
                .staged
                .wire
                .as_deref()
                .is_some_and(super::gate::deletes_only);
        if !ok {
            return Err(self.move_refuse());
        }
        Ok(())
    }

    fn move_fail(&mut self, rc: i32, code: &str, msg: &[u8]) -> End {
        let line = q(&[
            b"driver-resolver: ERROR: ",
            msg,
            b" (",
            code.as_bytes(),
            b")",
        ]);
        self.err_line(&line);
        End(rc)
    }

    /// The take's absolute form of a path, as given beside the working folder.
    fn abs(&self, p: &[u8]) -> Vec<u8> {
        absolute(&self.pwd, p)
    }

    /// move-freeze <pid> <target>: the freeze taken for the holder, then the writes in flight
    /// drained; success leaves the marker.
    pub fn move_take(&mut self, a: &[Vec<u8>]) -> Result<(), End> {
        if a.len() != 2 {
            return Err(self.move_fail(
                1,
                super::INVALID,
                b"move-freeze takes the holder pid and the target driver",
            ));
        }
        let (pid, target) = (&a[0], &a[1]);
        if !digits(pid) || pid[0] == b'0' {
            let msg = q(&[b"malformed holder pid '", pid, b"'"]);
            return Err(self.move_fail(1, super::INVALID, &msg));
        }
        if !alive(pid) {
            let msg = q(&[b"the holder pid '", pid, b"' names no live process"]);
            return Err(self.move_fail(1, super::INVALID, &msg));
        }
        let _ = self.resolve_target_driver(target)?;
        let target_source = self.target.clone();
        let src = self.resolve_target_driver(&target_source)?;
        let ws = take_root(&self.pwd, &self.ctx);
        let src = self.abs(&src);
        let mark = self.abs(&self.mark.clone());
        self.mark = mark;
        let locks = self.mark[..self.mark.iter().rposition(|&c| c == b'/').unwrap_or(0)].to_vec();
        let locks_ready = {
            let cell = self.held_cell();
            let _h = cell.lock().unwrap_or_else(|e| e.into_inner());
            (is_dir(&locks) || mkdir_p(&locks)) && writable(&locks)
        };
        if !locks_ready {
            return Err(self.move_fail(
                2,
                super::WRITE,
                b"the drawer's lock folder cannot hold the storage moving marker",
            ));
        }
        if !is_dir(&ws) {
            return Err(self.move_fail(2, super::READ, b"the workspace root cannot be entered"));
        }
        self.cwd = Some(ws.clone());
        self.env.push((b"CTX_STORE_WORKSPACE".to_vec(), ws.clone()));
        self.env.push((b"PWD".to_vec(), super::logical(&ws)));
        self.arm();
        let mut miss = 0;
        loop {
            let created = {
                let mut h = self.held();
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
                            && std::fs::write(
                                path_of(&q(&[&self.mark, b"/pid"])),
                                q(&[pid, b"\n"]),
                            )
                            .is_ok();
                    Some(wrote)
                } else {
                    None
                }
            };
            if let Some(wrote) = created {
                if !wrote {
                    return Err(self.move_fail(
                        2,
                        super::WRITE,
                        b"the storage moving marker cannot be written",
                    ));
                }
                break;
            }
            if !is_dir(&self.mark) {
                return Err(self.move_fail(
                    2,
                    super::WRITE,
                    b"the drawer's lock folder cannot hold the storage moving marker",
                ));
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
                let msg = q(&[
                    b"storage is already being moved to driver '",
                    &self.mv.target,
                    b"'; one move at a time",
                ]);
                return Err(self.move_fail(2, super::LOCKED, &msg));
            }
            if self.mv.target.is_empty() {
                self.err_line(b"driver-resolver: notice: a crashed take left its freeze before naming its target, removed now");
            } else {
                let line = q(&[
                    b"driver-resolver: notice: a crashed move to driver '",
                    &self.mv.target,
                    b"' left its freeze, removed now; that move needs its recovery",
                ]);
                self.err_line(&line);
            }
            let removed = {
                let cell = self.held_cell();
                let _h = cell.lock().unwrap_or_else(|e| e.into_inner());
                remove_tree(&self.mark)
            };
            if !removed {
                return Err(self.move_fail(
                    2,
                    super::WRITE,
                    b"the freeze of a crashed move cannot be removed",
                ));
            }
        }
        if let Err(e) = self.move_drain(&ws, &src) {
            let cell = self.held_cell();
            let _h = cell.lock().unwrap_or_else(|e| e.into_inner());
            let _ = remove_tree(&self.mark);
            return Err(e);
        }
        {
            let mut h = self.held();
            let _ = std::fs::remove_file(path_of(&q(&[&self.mark, b"/probe"])));
            h.marker = None;
            h.armed = false;
        }
        Ok(())
    }

    /// move_drain: every namespace the workspace's declaration listing names, asked in one
    /// `storage.healths` call per round through the source driver until none reads locked for
    /// the quiet rounds handed in, the poll step apart; one still locked past the wait handed in
    /// refuses the take. A namespace found locked is asked first from then on.
    fn move_drain(&mut self, ws: &[u8], src: &[u8]) -> Result<(), End> {
        let probe = q(&[&self.mark, b"/probe"]);
        let wait = self.wait;
        let target = self.target.clone();
        let result = freeze_drain_inner(
            wait,
            crate::FREEZE_QUIET_ROUNDS,
            crate::FREEZE_POLL_MS,
            &target,
            || declared_namespaces(ws),
            |names| {
                if names.is_empty() {
                    return Ok(Vec::new());
                }
                let created = {
                    let _h = self.held();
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
        match result {
            Ok(()) => Ok(()),
            Err(f) => Err(self.move_fail(f.rc, f.code, &f.message)),
        }
    }

    /// move-release <pid>: the marker removed when the named holder holds it.
    pub fn move_release(&mut self, a: &[Vec<u8>]) -> Result<(), End> {
        if a.len() != 1 {
            return Err(self.move_fail(1, super::INVALID, b"move-release takes the holder pid"));
        }
        if !digits(&a[0]) || a[0][0] == b'0' {
            let msg = q(&[b"malformed holder pid '", &a[0], b"'"]);
            return Err(self.move_fail(1, super::INVALID, &msg));
        }
        if !self.move_marker() {
            return Ok(());
        }
        if self.mv.pid != a[0] {
            let msg = q(&[
                b"the storage moving freeze is not held by pid '",
                &a[0],
                b"'",
            ]);
            return Err(self.move_fail(1, super::INVALID, &msg));
        }
        let removed = {
            let cell = self.held_cell();
            let _h = cell.lock().unwrap_or_else(|e| e.into_inner());
            remove_tree(&self.mark)
        };
        if !removed {
            return Err(self.move_fail(
                2,
                super::WRITE,
                b"the storage moving marker cannot be removed",
            ));
        }
        Ok(())
    }

    /// move-state: free, held <target>, or stale <target> (a holder pid that is gone).
    pub fn move_state(&mut self, a: &[Vec<u8>]) -> Result<(), End> {
        if !a.is_empty() {
            return Err(self.move_fail(1, super::INVALID, b"move-state takes no argument"));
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
        self.own_out(&line)?;
        Ok(())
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
