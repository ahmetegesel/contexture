//! The extension overlay's note: a feature install, an upgrade, a kept data take back, or an
//! uninstall writes its plan and stage on stable storage before its first move into the
//! extension tree, and the next install, uninstall, or bare install of the extension settles a
//! dead run's note before its preflight: back to the recorded state when the record did not
//! land, forward when it did. A live run's note is never touched; a note whose pid a later
//! process took is read dead by its recorded start time, and one that cannot be told apart or
//! settled refuses rc 2 naming the state and the rerun.
//!
//! The stage is `.contexture/extensions/.state/.stage.<pid>`; its payload copies live under
//! `files/`, its note at `plan` (renamed `done` at the run's commit point), its new record at
//! `record`, its backups flat under `backup/bak.<n>` beside `.record`, `.uninstall`, `.kept/`
//! and `.kept.old/`, and an uninstall's kept declarations under `kept/<namespace>`. The note's
//! first line is the header, then one record per act; only newline ended lines count, so a torn
//! note means no act was taken, since the note and every backup are synced before the first.

use std::fs;
use std::process::Command;

use ctx_storage::drawer::under;
use ctx_storage::sys::{
    alive_since, dirname, exists, is_dir, is_file, is_link, mkdir_p, move_entry, names, path_of,
    placed, q, remove_tree, same_dir, sync_dir,
};
use ctx_storage::text::{line_escape as escape, line_unescape as unescape};

use super::driver::cp_p;
use super::{cksum_of, die, mode_of, say, S};
use crate::stream::Output;

const MARK: &[u8] = b"package-stage 1 ";
pub(crate) const PLAN: &[u8] = b"plan";
pub(crate) const DONE: &[u8] = b"done";

/// One act of the run, in the order the note records it.
pub(crate) enum Act {
    Put {
        mode: Vec<u8>,
        crc: Vec<u8>,
        bak: Option<Vec<u8>>,
        path: Vec<u8>,
    },
    Del {
        mode: Vec<u8>,
        crc: Vec<u8>,
        bak: Option<Vec<u8>>,
        path: Vec<u8>,
    },
    Dir {
        path: Vec<u8>,
    },
    Stash {
        put: bool,
        prior: bool,
    },
    Take {
        ns: Vec<u8>,
        prior: bool,
    },
    Keep {
        ns: Vec<u8>,
        prior: bool,
    },
    DelNs {
        ns: Vec<u8>,
        kept: bool,
    },
    DropCons {
        name: Vec<u8>,
    },
}

/// The plan's decision data and its acts.
pub(crate) struct Note {
    pub rec_prior: Vec<u8>,
    pub rec_new: Vec<u8>,
    pub acts: Vec<Act>,
}

pub(crate) struct Head {
    pub kind: Vec<u8>,
    pub pid: Vec<u8>,
    pub start: Vec<u8>,
    pub pkg: Vec<u8>,
    pub ws: Vec<u8>,
}

pub(crate) struct Read {
    pub head: Head,
    pub note: Option<Note>,
}

/// This run's header: its kind, pid, start time, extension, and workspace.
pub(crate) fn head(kind: &[u8], pkg: &[u8], ws: &[u8]) -> Head {
    let pid = std::process::id();
    let start = crate::children::start_of(pid as i32).unwrap_or_else(|| b"-".to_vec());
    Head {
        kind: kind.to_vec(),
        pid: pid.to_string().into_bytes(),
        start,
        pkg: pkg.to_vec(),
        ws: ws.to_vec(),
    }
}

fn yes(s: &[u8]) -> Option<bool> {
    match s {
        b"yes" => Some(true),
        b"no" => Some(false),
        _ => None,
    }
}

fn ns_ok(s: &[u8]) -> bool {
    !s.is_empty()
        && s[0] != b'.'
        && s.iter()
            .all(|&c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
}

fn path_ok(p: &[u8]) -> bool {
    p.starts_with(b".contexture/extensions/")
        && !p.starts_with(b".contexture/extensions/.state")
        && !p
            .split(|&c| c == b'/')
            .any(|s| s.is_empty() || s == b"." || s == b"..")
}

fn bak_ok(b: &[u8]) -> bool {
    b.strip_prefix(b"bak.")
        .is_some_and(|n| !n.is_empty() && n.iter().all(u8::is_ascii_digit))
}

fn crc_ok(c: &[u8]) -> bool {
    match c.iter().position(|&x| x == b':') {
        Some(i) => {
            i > 0 && i + 1 < c.len() && c.iter().filter(|&&x| x != b':').all(|x| x.is_ascii_digit())
        }
        None => false,
    }
}

fn mode_ok(m: &[u8]) -> bool {
    m.len() == 9 && m.iter().all(|c| b"-rwsStTx".contains(c))
}

/// The note's bytes: the header, its record decision, and one line per act.
pub(crate) fn note_bytes(h: &Head, prior: &[u8], new: &[u8], acts: &[Act]) -> Vec<u8> {
    let mut b = q(&[
        MARK,
        &h.kind,
        b" ",
        &h.pid,
        b" ",
        &h.start,
        b" ",
        &h.pkg,
        b" ",
        &escape(&h.ws),
        b"\n",
    ]);
    b.extend_from_slice(&q(&[b"rec prior ", prior, b"\nrec new ", new, b"\n"]));
    for a in acts {
        match a {
            Act::Put {
                mode,
                crc,
                bak,
                path,
            } => b.extend_from_slice(&q(&[
                b"file put ",
                mode,
                b" ",
                crc,
                b" ",
                bak.as_deref().unwrap_or(b"-"),
                b" ",
                &escape(path),
                b"\n",
            ])),
            Act::Del {
                mode,
                crc,
                bak,
                path,
            } => b.extend_from_slice(&q(&[
                b"file del ",
                mode,
                b" ",
                crc,
                b" ",
                bak.as_deref().unwrap_or(b"-"),
                b" ",
                &escape(path),
                b"\n",
            ])),
            Act::Dir { path } => b.extend_from_slice(&q(&[b"d ", &escape(path), b"\n"])),
            Act::Stash { put, prior } => b.extend_from_slice(&q(&[
                b"stash ",
                if *put { &b"put"[..] } else { &b"drop"[..] },
                b" ",
                if *prior { &b"yes"[..] } else { &b"no"[..] },
                b"\n",
            ])),
            Act::Take { ns, prior } => b.extend_from_slice(&q(&[
                b"take ",
                ns,
                b" ",
                if *prior { &b"yes"[..] } else { &b"no"[..] },
                b"\n",
            ])),
            Act::Keep { ns, prior } => b.extend_from_slice(&q(&[
                b"keep ",
                ns,
                b" ",
                if *prior { &b"yes"[..] } else { &b"no"[..] },
                b"\n",
            ])),
            Act::DelNs { ns, kept } => b.extend_from_slice(&q(&[
                b"delns ",
                ns,
                b" ",
                if *kept { &b"yes"[..] } else { &b"no"[..] },
                b"\n",
            ])),
            Act::DropCons { name } => {
                b.extend_from_slice(&q(&[b"dropcons ", &escape(name), b"\n"]))
            }
        }
    }
    b
}

/// The note read back: the header alone when no complete plan follows (a torn write, which
/// means no act was taken), none when the first line is no complete header.
pub(crate) fn read_note(text: &[u8]) -> Option<Read> {
    let mut lines: Vec<&[u8]> = text.split(|&c| c == b'\n').collect();
    if lines.last().is_some_and(|l| !l.is_empty()) {
        lines.pop();
    }
    let (first, rest) = lines.split_first()?;
    let mut f = first.strip_prefix(MARK)?.splitn(5, |&c| c == b' ');
    let (kind, pid, start, pkg, ws) = (f.next()?, f.next()?, f.next()?, f.next()?, f.next()?);
    if !matches!(kind, b"install" | b"uninstall")
        || pid.is_empty()
        || !pid.iter().all(u8::is_ascii_digit)
        || start.is_empty()
        || pkg.is_empty()
        || ws.is_empty()
    {
        return None;
    }
    let head = Head {
        kind: kind.to_vec(),
        pid: pid.to_vec(),
        start: start.to_vec(),
        pkg: pkg.to_vec(),
        ws: unescape(ws),
    };
    let (mut prior, mut new) = (None, None);
    let mut acts = Vec::new();
    for l in rest {
        let f: Vec<&[u8]> = l.splitn(6, |&c| c == b' ').collect();
        match f.first().copied() {
            Some(b"rec") if f.len() == 3 && f[1] == b"prior" && (f[2] == b"-" || crc_ok(f[2])) => {
                prior = Some(f[2].to_vec())
            }
            Some(b"rec") if f.len() == 3 && f[1] == b"new" && (f[2] == b"-" || crc_ok(f[2])) => {
                new = Some(f[2].to_vec())
            }
            Some(b"stash") if f.len() == 3 && matches!(f[1], b"put" | b"drop") => match yes(f[2]) {
                Some(prior) => acts.push(Act::Stash {
                    put: f[1] == b"put",
                    prior,
                }),
                None => break,
            },
            Some(b"file")
                if f.len() == 6
                    && matches!(f[1], b"put" | b"del")
                    && mode_ok(f[2])
                    && crc_ok(f[3])
                    && path_ok(&unescape(f[5])) =>
            {
                let bak = if f[4] == b"-" {
                    Some(None)
                } else if bak_ok(f[4]) {
                    Some(Some(f[4].to_vec()))
                } else {
                    None
                };
                let path = unescape(f[5]);
                match (bak, f[1]) {
                    (Some(bak), b"put") => acts.push(Act::Put {
                        mode: f[2].to_vec(),
                        crc: f[3].to_vec(),
                        bak,
                        path,
                    }),
                    (Some(bak), _) => acts.push(Act::Del {
                        mode: f[2].to_vec(),
                        crc: f[3].to_vec(),
                        bak,
                        path,
                    }),
                    _ => break,
                }
            }
            Some(b"d") if f.len() == 2 && path_ok(&unescape(f[1])) => acts.push(Act::Dir {
                path: unescape(f[1]),
            }),
            Some(b"take") if f.len() == 3 && ns_ok(f[1]) => match yes(f[2]) {
                Some(prior) => acts.push(Act::Take {
                    ns: f[1].to_vec(),
                    prior,
                }),
                None => break,
            },
            Some(b"keep") if f.len() == 3 && ns_ok(f[1]) => match yes(f[2]) {
                Some(prior) => acts.push(Act::Keep {
                    ns: f[1].to_vec(),
                    prior,
                }),
                None => break,
            },
            Some(b"delns") if f.len() == 3 && ns_ok(f[1]) => match yes(f[2]) {
                Some(kept) => acts.push(Act::DelNs {
                    ns: f[1].to_vec(),
                    kept,
                }),
                None => break,
            },
            Some(b"dropcons") if f.len() == 2 && ns_ok(&unescape(f[1])) => {
                acts.push(Act::DropCons {
                    name: unescape(f[1]),
                })
            }
            _ => break,
        }
    }
    let note = match (prior, new) {
        (Some(rec_prior), Some(rec_new)) => {
            let shaped = (kind == b"install" && rec_new != b"-")
                || (kind == b"uninstall" && rec_new == b"-" && rec_prior != b"-");
            shaped.then_some(Note {
                rec_prior,
                rec_new,
                acts,
            })
        }
        _ => None,
    };
    Some(Read { head, note })
}

/// The plan written and its backup flat files and record bodies synced; false when either step
/// failed, before any act.
pub(crate) fn write(stage: &[u8], bytes: &[u8]) -> bool {
    fs::write(path_of(&q(&[stage, b"/", PLAN])), bytes).is_ok()
}

fn sync_file(p: &[u8]) -> bool {
    fs::File::options()
        .write(true)
        .open(path_of(p))
        .and_then(|f| f.sync_all())
        .is_ok()
}

pub(crate) fn sync(stage: &[u8], files: &[Vec<u8>]) -> bool {
    if !sync_dir(stage) {
        return false;
    }
    let b = q(&[stage, b"/backup"]);
    if is_dir(&b) && !sync_dir(&b) {
        return false;
    }
    files.iter().all(|f| sync_file(&q(&[stage, b"/", f])))
}

pub(crate) fn commit(stage: &[u8]) {
    let _ = ctx_storage::sys::replace(&q(&[stage, b"/", PLAN]), &q(&[stage, b"/", DONE]));
}

/// A backup of the file or folder at `from` at `to`: a hard link where the filesystem allows
/// it, else a copy with its mode and times.
pub(crate) fn backup(from: &[u8], to: &[u8]) -> bool {
    mkdir_p(&dirname(to)) && (fs::hard_link(path_of(from), path_of(to)).is_ok() || cp_p(from, to))
}

#[derive(PartialEq)]
enum Live {
    Dead,
    Alive,
    Unknown,
}

fn liveness(h: &Head, file: &[u8]) -> Live {
    let Ok(pid) = std::str::from_utf8(&h.pid)
        .ok()
        .and_then(|s| s.parse::<i32>().ok())
        .ok_or(())
    else {
        return Live::Dead;
    };
    if pid <= 0 || pid == std::process::id() as i32 {
        return Live::Dead;
    }
    if !alive_since(&h.pid, file) {
        return Live::Dead;
    }
    if cfg!(windows) {
        return Live::Alive;
    }
    let (Some(now), true) = (crate::children::start_of(pid), h.start != b"-") else {
        return Live::Unknown;
    };
    if now == h.start {
        Live::Alive
    } else {
        Live::Dead
    }
}

fn stage_pid(n: &[u8]) -> Option<Vec<u8>> {
    let r = n.strip_prefix(b".stage.")?;
    if r.is_empty() || !r.iter().all(u8::is_ascii_digit) {
        return None;
    }
    Some(r.to_vec())
}

fn record(state: &[u8], pkg: &[u8]) -> Vec<u8> {
    q(&[state, b"/", pkg, b".files"])
}

/// A stage named with this run's pid cannot be a live run of the extension: a settle runs before
/// its caller makes its own stage.
fn mine(pid: &[u8]) -> bool {
    pid == std::process::id().to_string().as_bytes()
}

fn swept_before_note(stage: &[u8], pid: &[u8], label: &[u8], sink: &mut Output) {
    remove_stage(stage);
    say(
        label,
        &q(&[
            b"swept the stage a dead run left (pid ",
            pid,
            b") before its note",
        ]),
        sink,
    );
}

/// Settle every dead stage of the extension before the caller's preflight; a live stage is left,
/// and a stage that cannot be settled refuses rc 2 naming the state and the rerun.
pub(crate) fn settle(
    ws: &[u8],
    app: &crate::inputs::App,
    state: &[u8],
    pkg: &[u8],
    label: &[u8],
    verb: &[u8],
    sink: &mut Output,
) -> S<()> {
    if !is_dir(state) {
        return Ok(());
    }
    let rerun = q(&[b"ctx extension ", verb, b" ", pkg]);
    let mut found: Vec<Vec<u8>> = names(state)
        .unwrap_or_default()
        .into_iter()
        .filter(|n| n.starts_with(b".stage."))
        .collect();
    found.sort();
    for n in found {
        let stage = q(&[state, b"/", &n]);
        if is_link(&stage) || !is_dir(&stage) {
            continue;
        }
        let mark = [DONE, PLAN]
            .into_iter()
            .find(|m| is_file(&q(&[&stage, b"/", m])));
        let Some(mark) = mark else {
            let Some(pid) = stage_pid(&n) else { continue };
            if alive_since(&pid, &stage) && !mine(&pid) {
                continue;
            }
            swept_before_note(&stage, &pid, label, sink);
            continue;
        };
        let Some(read) =
            read_note(&fs::read(path_of(&q(&[&stage, b"/", mark]))).unwrap_or_default())
        else {
            let Some(pid) = stage_pid(&n) else { continue };
            if alive_since(&pid, &stage) && !mine(&pid) {
                continue;
            }
            swept_before_note(&stage, &pid, label, sink);
            continue;
        };
        if read.head.pkg != pkg || !same_dir(&read.head.ws, ws) {
            continue;
        }
        match liveness(&read.head, &stage) {
            Live::Alive => continue,
            Live::Unknown => {
                return Err(die(
                    label,
                    2,
                    &q(&[b"the dead run of '", pkg, b"' (pid ", &read.head.pid, b") cannot be told from a live process holding its pid; its stage is kept, so nothing lands over it; once that process ends, run ", &rerun, b" again"]),
                 sink))
            }
            Live::Dead => {}
        }
        let Some(note) = read.note else {
            remove_stage(&stage);
            say(
                label,
                &q(&[
                    b"swept the stage a dead run left (pid ",
                    &read.head.pid,
                    b") before its note",
                ]),
                sink,
            );
            continue;
        };
        let rec = record(state, pkg);
        let now = if is_file(&rec) {
            cksum_of(&rec).unwrap_or_else(|| b"?".to_vec())
        } else {
            b"-".to_vec()
        };
        let forward = now == note.rec_new;
        let rollback = now == note.rec_prior;
        if !forward && !rollback {
            return Err(die(
                label,
                2,
                &q(&[
                    b"the dead run of '",
                    pkg,
                    b"' (pid ",
                    &read.head.pid,
                    b") cannot be settled: its record reads neither the state before the run nor the state it would have landed; its stage is kept, so nothing lands over it; check the record and run ",
                    &rerun,
                    b" again",
                ]),
             sink));
        }
        let done = if forward {
            forward_note(ws, app, state, pkg, &stage, &read.head, &note, label, sink)
                .map_err(|why| (true, why))
        } else {
            rollback_note(ws, state, pkg, &stage, &note)
                .then_some(())
                .ok_or((false, b"a rollback step".to_vec()))
        };
        if let Err((fwd, why)) = done {
            return Err(die(
                label,
                2,
                &q(&[
                    b"the dead run of '",
                    pkg,
                    b"' (pid ",
                    &read.head.pid,
                    b") cannot be settled: ",
                    &why,
                    b" failed in its ",
                    if fwd {
                        &b"finish"[..]
                    } else {
                        &b"rollback"[..]
                    },
                    b"; its stage is kept, so nothing lands over it; fix what it names and run ",
                    &rerun,
                    b" again",
                ]),
                sink,
            ));
        }
        remove_stage(&stage);
        let what: &[u8] = match (read.head.kind.as_slice(), forward) {
            (b"install", true) => b"the record had landed, so the overlay was kept and its remaining steps finished",
            (b"install", false) => b"the record had not landed, so the overlay was rolled back to the recorded state",
            (_, true) => b"the record was gone, so the removal was finished",
            _ => b"the record had not landed, so the removal was rolled back and the extension stands as before",
        };
        say(
            label,
            &q(&[
                b"settled the dead run of '",
                pkg,
                b"' (pid ",
                &read.head.pid,
                b"): ",
                what,
                b"; its stage was removed",
            ]),
            sink,
        );
    }
    Ok(())
}

fn rollback_note(ws: &[u8], state: &[u8], pkg: &[u8], stage: &[u8], note: &Note) -> bool {
    let kept_root = q(&[state, b"/retained"]);
    let stash = q(&[state, b"/", pkg, b".uninstall"]);
    let mut ok = true;
    for a in note.acts.iter().rev() {
        match a {
            Act::Put { path, bak, .. } => {
                let t = under(ws, path);
                match bak {
                    Some(b) => {
                        let b = q(&[stage, b"/backup/", b]);
                        if is_file(&b) {
                            ok &= mkdir_p(&dirname(&t)) && move_entry(&b, &t);
                        }
                    }
                    None => {
                        if is_file(&t) {
                            let _ = fs::remove_file(path_of(&t));
                            ok &= !is_file(&t);
                        }
                    }
                }
            }
            Act::Del { path, bak, .. } => {
                if let Some(b) = bak {
                    let (t, b) = (under(ws, path), q(&[stage, b"/backup/", b]));
                    if is_file(&b) {
                        ok &= mkdir_p(&dirname(&t)) && move_entry(&b, &t);
                    }
                }
            }
            Act::Stash { prior, .. } => {
                let b = q(&[stage, b"/backup/.uninstall"]);
                if *prior {
                    if is_file(&b) {
                        ok &= mkdir_p(&dirname(&stash)) && move_entry(&b, &stash);
                    }
                } else if exists(&stash) {
                    let _ = fs::remove_file(path_of(&stash));
                    ok &= !exists(&stash);
                }
            }
            Act::Take { ns, prior } => {
                if *prior {
                    let (b, t) = (
                        q(&[stage, b"/backup/.kept/", ns]),
                        q(&[&kept_root, b"/", ns]),
                    );
                    if is_dir(&b) {
                        ok &= mkdir_p(&kept_root) && move_entry(&b, &t);
                    }
                }
            }
            Act::Keep { ns, .. } => {
                let (live, staged, old) = (
                    q(&[&kept_root, b"/", ns]),
                    q(&[stage, b"/kept/", ns]),
                    q(&[stage, b"/backup/.kept.old/", ns]),
                );
                if !is_dir(&staged) && is_dir(&live) {
                    remove_tree(&live);
                    ok &= !exists(&live);
                }
                if is_dir(&old) {
                    ok &= mkdir_p(&kept_root) && move_entry(&old, &live);
                }
            }
            Act::Dir { .. } | Act::DelNs { .. } | Act::DropCons { .. } => {}
        }
    }
    for a in note.acts.iter().rev() {
        if let Act::Dir { path } = a {
            let d = under(ws, path);
            if is_dir(&d) {
                let _ = fs::remove_dir(path_of(&d));
            }
        }
    }
    let _ = fs::remove_dir(path_of(&kept_root));
    ok
}

/// The same rollback for a run that meets a failure before its record lands: its stage removed
/// by the caller when every step stood.
pub(crate) fn undo(ws: &[u8], state: &[u8], pkg: &[u8], stage: &[u8], note: &Note) -> bool {
    rollback_note(ws, state, pkg, stage, note)
}

/// The stage removed, marker last, for a run that settled its own note.
pub(crate) fn discard(stage: &[u8]) {
    remove_stage(stage);
}

#[expect(
    clippy::too_many_arguments,
    reason = "the forward settle carries the workspace, state, package, stage, head, note, label and the sink"
)]
fn forward_note(
    ws: &[u8],
    app: &crate::inputs::App,
    state: &[u8],
    pkg: &[u8],
    stage: &[u8],
    head: &Head,
    note: &Note,
    label: &[u8],
    sink: &mut Output,
) -> Result<(), Vec<u8>> {
    let kept_root = q(&[state, b"/retained"]);
    let stash = q(&[state, b"/", pkg, b".uninstall"]);
    let mut ok = true;
    if head.kind.as_slice() == b"install" {
        for a in &note.acts {
            match a {
                Act::Stash { put, .. } => {
                    let su = q(&[stage, b"/uninstall"]);
                    if *put {
                        if is_file(&su) && (!mkdir_p(&dirname(&stash)) || !move_entry(&su, &stash))
                        {
                            return Err(b"the uninstall hook stash".to_vec());
                        }
                    } else if exists(&stash) {
                        let _ = fs::remove_file(path_of(&stash));
                        ok &= !exists(&stash);
                    }
                }
                Act::Take { ns, prior } => {
                    let live = q(&[&kept_root, b"/", ns]);
                    if *prior && is_dir(&live) {
                        let b = q(&[stage, b"/backup/.kept"]);
                        if !mkdir_p(&b) || !move_entry(&live, &q(&[&b, b"/", ns])) {
                            return Err(b"the kept data take back".to_vec());
                        }
                    }
                }
                _ => {}
            }
        }
        let _ = fs::remove_dir(path_of(&kept_root));
        if crate::compose::embedded_in(&under(ws, b".contexture/laws"), sink) != 0 {
            say(label, b"warning: the dead run's law layer did not recompose; run ctx compose and fix what it names", sink);
        }
    } else {
        for a in &note.acts {
            match a {
                Act::Del {
                    mode, crc, path, ..
                } => {
                    let t = under(ws, path);
                    if is_file(&t)
                        && mode_of(&t).as_deref() == Some(mode.as_slice())
                        && cksum_of(&t).as_deref() == Some(crc.as_slice())
                        && fs::remove_file(path_of(&t)).is_err()
                    {
                        return Err(b"a recorded file's removal".to_vec());
                    }
                }
                Act::Keep { ns, .. } => {
                    let (live, staged) = (q(&[&kept_root, b"/", ns]), q(&[stage, b"/kept/", ns]));
                    if is_dir(&staged) {
                        if is_dir(&live) {
                            let old = q(&[stage, b"/backup/.kept.old"]);
                            if !mkdir_p(&old) || !move_entry(&live, &q(&[&old, b"/", ns])) {
                                return Err(b"a kept declaration's replacement".to_vec());
                            }
                        }
                        if !mkdir_p(&kept_root) || !move_entry(&staged, &live) {
                            return Err(b"a kept declaration".to_vec());
                        }
                    }
                }
                Act::DelNs { ns, kept } => {
                    let decl = if *kept {
                        q(&[&kept_root, b"/", ns])
                    } else {
                        q(&[
                            &under(ws, b".contexture/extensions/modules"),
                            b"/",
                            ns,
                            b"/data",
                        ])
                    };
                    if exists(&decl) {
                        if let Err(why) = delete_ns(ws, &kept_root, ns, *kept) {
                            return Err(q(&[b"a data delete of '", ns, b"': ", &why]));
                        }
                    }
                }
                Act::DropCons { name } => {
                    let store = ctx_record::store::Store::open(
                        &app.opened,
                        &app.edge,
                        crate::store_verbs::wire::NS,
                    );
                    if crate::store_verbs::declaration::drop_owned(&store, name, pkg, label, sink)
                        .is_err()
                    {
                        return Err(q(&[b"a container drop of '", name, b"'"]));
                    }
                }
                _ => {}
            }
        }
        prune(ws, note);
        if exists(&stash) {
            let _ = fs::remove_file(path_of(&stash));
        }
        let _ = fs::remove_dir(path_of(&kept_root));
        let _ = fs::remove_dir(path_of(state));
        if crate::compose::embedded_in(&under(ws, b".contexture/laws"), sink) != 0 {
            say(label, b"warning: the dead run's law layer did not recompose; run ctx compose and fix what it names", sink);
        }
    }
    let _ = ok;
    Ok(())
}

fn store_clear(ws: &[u8], args: &[&[u8]]) -> Option<std::process::Output> {
    let bin = placed(&under(ws, b".contexture/storage/scripts/store-clear"));
    let mut c = Command::new(path_of(&bin));
    for a in args {
        c.arg(path_of(a));
    }
    c.env("CTX_ROOT", path_of(ws));
    ctx_storage::entry::child(&mut c);
    c.output().ok()
}

/// The namespace emptied, the kept declaration removed: a key an orphaned clear already took
/// refuses the batch, so the count is read again and the delete retried while it stands.
fn delete_ns(ws: &[u8], kept_root: &[u8], ns: &[u8], kept: bool) -> Result<(), Vec<u8>> {
    let mut last = Vec::new();
    for _ in 0..3 {
        let count = store_clear(ws, &[b"count", ns])
            .filter(|o| o.status.success())
            .is_some_and(|o| String::from_utf8_lossy(&o.stdout).trim() == "0");
        if count {
            let k = q(&[kept_root, b"/", ns]);
            remove_tree(&k);
            return Ok(());
        }
        let Some(out) = store_clear(ws, &[b"namespace", ns]) else {
            return Err(b"store-clear cannot start".to_vec());
        };
        if out.status.success() {
            if kept {
                let k = q(&[kept_root, b"/", ns]);
                remove_tree(&k);
                if exists(&k) {
                    return Err(b"its kept declaration cannot be removed".to_vec());
                }
            }
            return Ok(());
        }
        last = ctx_storage::datafile::records(&out.stderr)
            .into_iter()
            .next()
            .unwrap_or_default()
            .to_vec();
        if !last.windows(20).any(|w| w == b"ERR_ENTITY_NOT_FOUND") {
            return Err(last);
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let count = store_clear(ws, &[b"count", ns])
        .filter(|o| o.status.success())
        .is_some_and(|o| String::from_utf8_lossy(&o.stdout).trim() == "0");
    if count {
        let k = q(&[kept_root, b"/", ns]);
        remove_tree(&k);
        return Ok(());
    }
    Err(last)
}

fn prune(ws: &[u8], note: &Note) {
    let ext = under(ws, b".contexture/extensions");
    let mut dirs: Vec<Vec<u8>> = note
        .acts
        .iter()
        .filter_map(|a| {
            if let Act::Del { path, .. } = a {
                Some(dirname(&under(ws, path)))
            } else {
                None
            }
        })
        .collect();
    dirs.sort();
    dirs.dedup();
    for d in dirs.iter().rev() {
        let mut dd = d.clone();
        while !dd.is_empty() && dd != b"/" && dd.starts_with(ext.as_slice()) && dd != ext {
            if is_dir(&dd) && fs::remove_dir(path_of(&dd)).is_err() {
                break;
            }
            dd = dirname(&dd);
        }
    }
}

/// The stage removed: every entry but its marker, then the marker, so a removal stopped midway
/// leaves the marker for the next run.
fn remove_stage(stage: &[u8]) {
    for n in names(stage).unwrap_or_default() {
        if n == PLAN || n == DONE {
            continue;
        }
        remove_tree(&q(&[stage, b"/", &n]));
    }
    for m in [PLAN, DONE] {
        let _ = fs::remove_file(path_of(&q(&[stage, b"/", m])));
    }
    let _ = fs::remove_dir(path_of(stage));
}

#[cfg(test)]
mod tests {
    use super::{head, note_bytes, ns_ok, path_ok, read_note, Act};
    #[cfg(unix)]
    use super::{liveness, Head, Live};

    #[test]
    fn a_note_reads_back_as_written() {
        let h = head(b"install", b"pkg", b"/w s");
        let acts = vec![
            Act::Stash {
                put: true,
                prior: false,
            },
            Act::Put {
                mode: b"rw-r--r--".to_vec(),
                crc: b"12:3".to_vec(),
                bak: Some(b"bak.1".to_vec()),
                path: b".contexture/extensions/modules/m".to_vec(),
            },
            Act::Dir {
                path: b".contexture/extensions/modules".to_vec(),
            },
            Act::Take {
                ns: b"m".to_vec(),
                prior: true,
            },
        ];
        let b = note_bytes(&h, b"-", b"45:6", &acts);
        let r = read_note(&b).expect("a native note");
        let n = r.note.expect("a complete note");
        assert_eq!(
            (n.rec_prior.as_slice(), n.rec_new.as_slice()),
            (&b"-"[..], &b"45:6"[..])
        );
        assert_eq!(n.acts.len(), 4);
        assert!(
            matches!(&n.acts[2], Act::Dir { path } if path == b".contexture/extensions/modules")
        );
    }

    #[test]
    fn a_torn_tail_is_not_a_record() {
        let h = head(b"install", b"pkg", b"/w");
        let full = note_bytes(
            &h,
            b"-",
            b"45:6",
            &[Act::Dir {
                path: b".contexture/extensions/modules/m".to_vec(),
            }],
        );
        let torn = &full[..full.len() - 2];
        let r = read_note(torn).expect("a complete header");
        assert!(
            r.note.is_some_and(|n| n.acts.is_empty()),
            "the torn line is no record"
        );
        assert!(
            read_note(b"package-stage 1 install").is_none(),
            "a torn header is no native note"
        );
    }

    #[test]
    fn a_path_outside_the_extension_root_or_a_dot_segment_stops_the_acts() {
        assert!(!path_ok(b".contexture/extensions/../../etc/passwd"));
        assert!(!path_ok(b"/etc/passwd"));
        assert!(!path_ok(b".contexture/extensions/.state/x"));
        assert!(path_ok(b".contexture/extensions/modules/m/m2"));
        assert!(path_ok(
            ".contexture/extensions/modules/m/módulo".as_bytes()
        ));
        assert!(!ns_ok(b"../m"));
        assert!(!ns_ok(b".m"));
        assert!(ns_ok(b"m-1_2.3"));
    }

    #[test]
    fn a_note_with_a_bad_act_keeps_the_acts_before_it() {
        let h = head(b"install", b"pkg", b"/w");
        let mut b = note_bytes(
            &h,
            b"-",
            b"4:5",
            &[Act::Dir {
                path: b".contexture/extensions/modules/m".to_vec(),
            }],
        );
        b.extend_from_slice(b"file del rw-r--r-- 1:1 - .contexture/extensions/../../etc/passwd\n");
        let r = read_note(&b).expect("a header");
        let n = r.note.expect("a note");
        assert_eq!(n.acts.len(), 1);
    }

    #[test]
    fn a_huge_note_reads_without_a_panic() {
        let h = head(b"install", b"pkg", b"/w");
        let mut b = note_bytes(&h, b"-", b"4:5", &[]);
        for _ in 0..20000 {
            b.extend_from_slice(b"garbage that is no record\n");
        }
        let r = read_note(&b).expect("a header");
        assert!(
            r.note.is_some(),
            "the record decision stands before the junk"
        );
    }

    #[cfg(unix)]
    #[test]
    fn a_live_pid_reads_live_only_with_its_recorded_start() {
        let mut child = std::process::Command::new("sleep")
            .arg("30")
            .spawn()
            .expect("a live child");
        let pid = child.id() as i32;
        let start = crate::children::start_of(pid).expect("the child's start time");
        let at = |pid: i32, start: Vec<u8>| Head {
            kind: b"install".to_vec(),
            pid: pid.to_string().into_bytes(),
            start,
            pkg: b"p".to_vec(),
            ws: b"/w".to_vec(),
        };
        assert!(
            matches!(liveness(&at(pid, start), b"."), Live::Alive),
            "the same start is the live run"
        );
        assert!(
            matches!(liveness(&at(pid, b"0.000000".to_vec()), b"."), Live::Dead),
            "a reused pid reads dead"
        );
        let dead = Head {
            kind: b"install".to_vec(),
            pid: b"99999999".to_vec(),
            start: b"-".to_vec(),
            pkg: b"p".to_vec(),
            ws: b"/w".to_vec(),
        };
        assert!(
            matches!(liveness(&dead, b"."), Live::Dead),
            "a dead pid reads dead"
        );
        let _ = child.kill();
        let _ = child.wait();
    }
}
