//! A batch's undo log, kept in its stage: the header naming the namespace, the writer, and the
//! workspace; one record per commit act, written and made durable before the first act; the
//! rollback a failed commit and the next call of the namespace both run from it; and the
//! settling of a dead writer's stage under the namespace lock.
//!
//! The log's marker file moves through three names: log (records live: roll back), done (the
//! commit landed: finish its prune), gone (settled: only to be removed).

use std::collections::HashSet;
use std::fs;

use super::call::Waits;
use super::write::prune;
use super::{q, tmp_found, Drv, End, WRITE};
use crate::sys::{alive_since, is_dir, is_link, lstat, names, path_of, same_dir};
use crate::text::line_escape as escape;

pub(crate) const LOG: &[u8] = b"log";
pub(crate) const DONE: &[u8] = b"done";
pub(crate) const GONE: &[u8] = b"gone";
const MARK: &[u8] = b"posix-batch 1 ";

/// One act of a commit: d a folder the batch makes, p a put of a key's file, x a delete of one
/// root's copy; bak the stage's backup of the file the path held when the batch first touched
/// it; path relative to the workspace root.
#[derive(Clone)]
pub(crate) struct Rec {
    pub kind: u8,
    pub bak: Option<Vec<u8>>,
    pub path: Vec<u8>,
}

pub(crate) struct Head {
    pub pid: Vec<u8>,
    pub ns: Vec<u8>,
    pub ws: Vec<u8>,
}

pub(crate) fn header(pid: &[u8], ns: &[u8], ws: &[u8]) -> Vec<u8> {
    q(&[MARK, pid, b" ", ns, b" ", &escape(ws), b"\n"])
}

pub(crate) fn line(r: &Rec) -> Vec<u8> {
    q(&[
        &[r.kind],
        b" ",
        r.bak.as_deref().unwrap_or(b"-"),
        b" ",
        &escape(&r.path),
        b"\n",
    ])
}

fn bak_ok(b: &[u8]) -> bool {
    b.strip_prefix(b"bak.")
        .is_some_and(|n| !n.is_empty() && n.iter().all(u8::is_ascii_digit))
}

/// The header and the records of a log's text; none when its first line is no complete native
/// header. Only newline ended lines count, so a torn last record is left out, and the records
/// stop at the first line that is not one.
pub(crate) fn read_log(text: &[u8]) -> Option<(Head, Vec<Rec>)> {
    let mut lines: Vec<&[u8]> = text.split(|&c| c == b'\n').collect();
    lines.pop();
    let (first, rest) = lines.split_first()?;
    let mut f = first.strip_prefix(MARK)?.splitn(3, |&c| c == b' ');
    let (pid, ns, ws) = (f.next()?, f.next()?, f.next()?);
    if pid.is_empty() || !pid.iter().all(u8::is_ascii_digit) || ns.is_empty() || ws.is_empty() {
        return None;
    }
    let mut recs = Vec::new();
    for l in rest {
        let mut f = l.splitn(3, |&c| c == b' ');
        let (Some(k), Some(b), Some(p)) = (f.next(), f.next(), f.next()) else {
            break;
        };
        let path = super::unescape(p);
        let kind = match k {
            b"d" | b"p" | b"x" => k[0],
            _ => break,
        };
        let bak = match b {
            b"-" => None,
            b if bak_ok(b) && kind != b'd' => Some(b.to_vec()),
            _ => break,
        };
        if path.is_empty() || path[0] == b'/' {
            break;
        }
        recs.push(Rec { kind, bak, path });
    }
    Some((
        Head {
            pid: pid.to_vec(),
            ns: ns.to_vec(),
            ws: super::unescape(ws),
        },
        recs,
    ))
}

/// The stage's marker and what its log reads; none for a folder holding no native log.
pub(crate) fn read_stage(stage: &[u8]) -> Option<(&'static [u8], Head, Vec<Rec>)> {
    for m in [LOG, DONE, GONE] {
        if let Ok(t) = fs::read(path_of(&q(&[stage, b"/", m]))) {
            let (h, r) = read_log(&t)?;
            return Some((m, h, r));
        }
    }
    None
}

/// A batch's log as a call settles it: the in process commit's, or a dead writer's read back.
pub(crate) struct Log {
    pub stage: Vec<u8>,
    pub ws: Vec<u8>,
    /// the namespace's roots, absolute, the fallback empty when none is declared
    pub roots: [Vec<u8>; 2],
    pub recs: Vec<Rec>,
    pub mark: &'static [u8],
    pub waits: Waits,
}

fn move_with(from: &[u8], to: &[u8], waits: Waits) -> bool {
    match crate::sys::replace_with(from, to, waits.sharing_budget, waits.sharing_cap) {
        Ok(()) => true,
        Err(e) if e.raw_os_error() == Some(crate::sys::CROSS_VOLUME) => {
            crate::sys::copy_tree(from, to)
                && crate::sys::remove_tree_with(from, waits.sharing_budget, waits.sharing_cap)
        }
        Err(_) => false,
    }
}

#[cfg(unix)]
fn same_file(a: &[u8], b: &[u8]) -> bool {
    use std::os::unix::fs::MetadataExt;
    match (lstat(a), lstat(b)) {
        (Some(x), Some(y)) => x.dev() == y.dev() && x.ino() == y.ino(),
        _ => false,
    }
}

#[cfg(not(unix))]
fn same_file(_a: &[u8], _b: &[u8]) -> bool {
    false
}

impl Log {
    fn abs(&self, p: &[u8]) -> Vec<u8> {
        q(&[&self.ws, b"/", p])
    }

    /// The batch undone: each path's first record restores the path as it stood before the
    /// batch, whatever its later acts did (its backup renamed back over it, a no-op while the
    /// act was not taken, or the file the batch made there removed); then the folders the batch
    /// made removed again, deepest first, each kept while it holds an entry. Every step can run
    /// again, so a rollback stopped midway is finished by the next writer. False when a step
    /// failed.
    pub fn rollback(&self) -> bool {
        let mut seen: HashSet<&[u8]> = HashSet::new();
        let firsts: Vec<&Rec> = self
            .recs
            .iter()
            .filter(|r| r.kind != b'd' && seen.insert(&r.path))
            .collect();
        let mut ok = true;
        for r in firsts.into_iter().rev() {
            let p = self.abs(&r.path);
            let file = |p: &[u8]| lstat(p).is_some_and(|m| !m.is_dir());
            match &r.bak {
                Some(b) => {
                    let b = q(&[&self.stage, b"/", b]);
                    if lstat(&b).is_some() && !same_file(&b, &p) && !move_with(&b, &p, self.waits) {
                        ok = false;
                    }
                }
                None if r.kind == b'p' && file(&p) => {
                    let _ = crate::sys::remove_file_with(
                        &p,
                        self.waits.sharing_budget,
                        self.waits.sharing_cap,
                    );
                    ok &= !file(&p);
                }
                None => {}
            }
        }
        for r in self.recs.iter().rev().filter(|r| r.kind == b'd') {
            let _ = fs::remove_dir(path_of(&self.abs(&r.path)));
        }
        ok
    }

    /// The folders each delete emptied, pruned in both roots as the delete itself prunes (from
    /// the key's folder up to the first folder still holding an entry, never the root).
    fn prune(&self) {
        let roots: Vec<&Vec<u8>> = self.roots.iter().filter(|r| !r.is_empty()).collect();
        for r in self.recs.iter().filter(|r| r.kind == b'x') {
            let p = self.abs(&r.path);
            let Some(rel) = roots.iter().find_map(|root| {
                p.strip_prefix(root.as_slice())
                    .and_then(|t| t.strip_prefix(b"/"))
            }) else {
                continue;
            };
            for root in &roots {
                prune(root, rel);
            }
        }
    }

    /// The log settled: a live log rolled back, a done log's prune finished, then the marker
    /// renamed gone, after which no rollback runs again. False when the rollback failed or the
    /// marker could not be renamed, the stage then kept as it is.
    pub fn settle(&self) -> bool {
        if self.mark == LOG && !self.rollback() {
            return false;
        }
        if self.mark == DONE {
            self.prune();
        }
        self.mark == GONE
            || crate::sys::replace_with(
                &q(&[&self.stage, b"/", self.mark]),
                &q(&[&self.stage, b"/", GONE]),
                self.waits.sharing_budget,
                self.waits.sharing_cap,
            )
            .is_ok()
    }
}

impl Drv<'_> {
    /// The namespace's roots, absolute, the fallback empty when none is declared.
    pub(crate) fn roots(&self) -> [Vec<u8>; 2] {
        [
            self.root_dir(),
            if self.sd.fallback.is_empty() {
                Vec::new()
            } else {
                self.fallback_dir()
            },
        ]
    }

    /// Every stage of this namespace and workspace but the call's own, as its log reads, with
    /// its header's writer pid. The workspace is the folder the header names, whatever its
    /// spelling, since every spelling shares the one namespace lock. Another namespace's or
    /// workspace's stage and a folder holding no native log are never among them.
    fn stages(&self) -> Vec<(Vec<u8>, Log)> {
        let Some(base) = tmp_found(&self.ws, &self.fallback_tmp) else {
            return Vec::new();
        };
        let own = self.held.with(|st| st.stage.clone());
        let mut found = names(&base).unwrap_or_default();
        found.sort();
        let mut logs = Vec::new();
        for n in found.into_iter().filter(|n| n.starts_with(b"store-batch.")) {
            let s = q(&[&base, b"/", &n]);
            if own.as_ref() == Some(&s) || is_link(&s) || !is_dir(&s) {
                continue;
            }
            let Some((mark, head, recs)) = read_stage(&s) else {
                continue;
            };
            if head.ns != self.sd.ns || !same_dir(&head.ws, &self.ws) {
                continue;
            }
            logs.push((
                head.pid,
                Log {
                    stage: s,
                    ws: self.ws.clone(),
                    roots: self.roots(),
                    recs,
                    mark,
                    waits: self.waits,
                },
            ));
        }
        logs
    }

    /// Whether a stage header's writer counts as dead: a header pid equal to the call's own is
    /// dead only when this process's in-flight batch list does not name its stage, and any
    /// other pid counts dead when it no longer names the process that wrote the stage.
    fn dead(&self, pid: &[u8], stage: &[u8]) -> bool {
        if pid == self.pid.as_slice() {
            let key = crate::registry::identity(stage);
            !crate::registry::batch_in_flight(&key)
        } else {
            !alive_since(pid, stage)
        }
    }

    /// Every stage of this namespace and workspace whose writer is dead: the lock's pid rule, a
    /// header pid no signal reaches, or the call's own pid, which another stage can carry only
    /// as a dead writer's pid reused by this call.
    fn dead_stages(&self) -> Vec<Log> {
        self.stages()
            .into_iter()
            .filter(|(pid, log)| self.dead(pid, &log.stage))
            .map(|(_, log)| log)
            .collect()
    }

    /// Each dead writer's stage settled and removed under the namespace lock the call holds;
    /// the failure kind when one could not be settled or its stage removed, which stays.
    fn settle_dead(&self) -> Result<(), SettleFail> {
        let dead = self.dead_stages();
        self.held.with(|_st| settle_all(dead))
    }

    /// A writer's recovery, under the namespace lock it just won and before its own checks. A
    /// stage holding a record, or marked done or gone, was written by the lock's holder, which
    /// settles it before giving the lock back. Its writer dead, it lost the lock to the pid
    /// rule and is settled; its pid live, it is a dead writer's whose pid another process took,
    /// or one whose lock was broken, so the call refuses rather than land over it, the stage
    /// left as it stands. A live writer's stage holding its header alone is a batch still
    /// staging or waiting for the lock, and stays. A stage that cannot be settled refuses the
    /// call, so no write lands over a half rolled back batch. The tail closes the refusal.
    pub(crate) fn recover(&mut self, tail: &[u8]) -> Result<(), End> {
        let (settle, live): (Vec<_>, Vec<_>) = self
            .stages()
            .into_iter()
            .partition(|(pid, log)| self.dead(pid, &log.stage));
        if let Some((pid, _)) = live
            .iter()
            .find(|(_, log)| !log.recs.is_empty() || log.mark != LOG)
        {
            return Err(self.refuse(
                2,
                "ERR_STORAGE_LOCKED",
                &q(&[
                    b"the namespace '",
                    &self.sd.ns,
                    b"' holds a batch whose writer pid ",
                    pid,
                    b" is live but holds no lock, so it is left as it is; retry once that process ends",
                    tail,
                ]),
            ));
        }
        let settled = self
            .held
            .with(|_st| settle_all(settle.into_iter().map(|(_, log)| log).collect()));
        match settled {
            Ok(()) => Ok(()),
            Err(SettleFail::Rollback) => {
                self.retain_lock_notice();
                Err(self.refuse(
                    2,
                    WRITE,
                    &q(&[
                        b"the batch a dead writer left in namespace '",
                        &self.sd.ns,
                        b"' cannot be rolled back",
                    ]),
                ))
            }
            Err(SettleFail::Removal) => {
                self.retain_removal_notice();
                Err(self.refuse(
                    2,
                    WRITE,
                    &q(&[
                        b"the stage of the batch a dead writer left in namespace '",
                        &self.sd.ns,
                        b"' cannot be removed",
                    ]),
                ))
            }
        }
    }

    /// A data read's recovery: when a dead writer's stage of the namespace stands, the lock is
    /// taken once without waiting and the stage settled as a writer settles it, so a read never
    /// serves a batch its dead writer left half done. A lock a live writer holds is left to that
    /// writer, which settles the stage once it wins; a rollback that cannot be had keeps the
    /// lock and stage, records the naming notice, and leaves the read to answer from what the
    /// store holds. In help mode (CTX_HELP=1) a read settles nothing, since help writes nothing.
    pub(crate) fn recover_for_read(&mut self) -> Result<(), End> {
        if self.help || self.dead_stages().is_empty() || !self.try_lock() {
            return Ok(());
        }
        match self.settle_dead() {
            Ok(()) => self.unlock(),
            Err(SettleFail::Rollback) => self.retain_lock_notice(),
            Err(SettleFail::Removal) => self.retain_removal_notice(),
        }
        Ok(())
    }
}

/// Why a dead writer's stage could not be settled: its log could not be rolled back or closed, or
/// its folder could not be removed.
enum SettleFail {
    Rollback,
    Removal,
}

/// Each log settled and its stage removed; the first rollback failure wins over a removal
/// failure, and a failed stage stays.
fn settle_all(logs: Vec<Log>) -> Result<(), SettleFail> {
    let mut fail = None;
    for log in logs {
        if !log.settle() {
            if log.mark == LOG {
                fail = Some(SettleFail::Rollback);
            } else if fail.is_none() {
                fail = Some(SettleFail::Removal);
            }
            continue;
        }
        if !remove_stage(&log.stage, log.waits) && fail.is_none() {
            fail = Some(SettleFail::Removal);
        }
    }
    match fail {
        None => Ok(()),
        Some(kind) => Err(kind),
    }
}

/// The stage removed: every entry but its marker, then the marker, then the folder, so a removal
/// stopped midway leaves the marker for the next writer. False when the folder still stands.
pub(crate) fn remove_stage(stage: &[u8], waits: Waits) -> bool {
    let marks = [LOG, DONE, GONE];
    for n in names(stage).unwrap_or_default() {
        if !marks.contains(&n.as_slice()) {
            crate::sys::remove_tree_with(
                &q(&[stage, b"/", &n]),
                waits.sharing_budget,
                waits.sharing_cap,
            );
        }
    }
    for m in marks {
        let _ = crate::sys::remove_file_with(
            &q(&[stage, b"/", m]),
            waits.sharing_budget,
            waits.sharing_cap,
        );
    }
    if is_dir(stage) {
        let _ = fs::remove_dir(path_of(stage));
    }
    !is_dir(stage)
}

#[cfg(test)]
mod tests {
    use super::{header, line, read_log, Rec};

    fn rec(kind: u8, bak: Option<&str>, path: &str) -> Rec {
        Rec {
            kind,
            bak: bak.map(|b| b.as_bytes().to_vec()),
            path: path.as_bytes().to_vec(),
        }
    }

    #[test]
    fn a_log_reads_back_as_written() {
        let recs = [
            rec(b'd', None, "data/a"),
            rec(b'p', Some("bak.1"), "data/a/k 1.md"),
            rec(b'x', None, "old/b\\c\nd.md"),
        ];
        let mut t = header(b"4242", b"my.ns", b"/w s/\\x\ny");
        for r in &recs {
            t.extend(line(r));
        }
        let (h, got) = read_log(&t).expect("a native log");
        assert_eq!(
            (h.pid.as_slice(), h.ns.as_slice(), h.ws.as_slice()),
            (&b"4242"[..], &b"my.ns"[..], &b"/w s/\\x\ny"[..])
        );
        assert_eq!(got.len(), 3);
        for (a, b) in got.iter().zip(&recs) {
            assert_eq!((a.kind, &a.bak, &a.path), (b.kind, &b.bak, &b.path));
        }
    }

    #[test]
    fn a_torn_or_broken_record_ends_the_records() {
        let mut t = header(b"7", b"ns", b"/w");
        t.extend(line(&rec(b'p', None, "r/a.md")));
        let whole = t.clone();
        t.extend(b"x bak.2 r/b".iter());
        assert_eq!(
            read_log(&t).map(|(_, r)| r.len()),
            Some(1),
            "a last line without its newline is torn"
        );
        for bad in [
            "q - r/c.md\n",
            "p bak.x r/c.md\n",
            "d bak.1 r/c\n",
            "p - /etc/c\n",
            "p - \n",
            "p -\n",
        ] {
            let mut b = whole.clone();
            b.extend(bad.as_bytes());
            b.extend(line(&rec(b'p', None, "r/z.md")));
            assert_eq!(
                read_log(&b).map(|(_, r)| r.len()),
                Some(1),
                "{bad:?} stops the records"
            );
        }
    }

    #[test]
    fn no_native_header_reads_as_no_log() {
        for t in [
            "",
            "posix-batch 1 12 ns /w",
            "posix-batch 2 12 ns /w\n",
            "posix-batch 1 x ns /w\n",
            "posix-batch 1 12  /w\n",
            "posix-batch 1 12 ns\n",
            "undo\n",
        ] {
            assert!(read_log(t.as_bytes()).is_none(), "{t:?}");
        }
        assert!(read_log(b"posix-batch 1 12 ns /w\n").is_some_and(|(_, r)| r.is_empty()));
    }
}
