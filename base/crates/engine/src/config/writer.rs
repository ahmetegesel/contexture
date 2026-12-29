//! The configuration's locked writer (cfg_write_locked): the lock folder config.lock under the
//! drawer's lock folder holding its holder pid, a dead holder's lock taken over at once and a
//! pid-less one after ten polls of grace, a live holder refused past the wait handed in; the
//! new text staged beside the configuration as `config.tmp.<pid>` and renamed onto it, every
//! other line kept byte for byte, CRLF included. A hangup, interrupt, or termination while it
//! writes removes the stage and the lock and exits 129, 130, or 143.

use std::io::Write;
use std::sync::Once;
use std::time::Duration;

use ctx_storage::conf::{line, records, text, Line};
use ctx_storage::registry::{self, PathKind};
use ctx_storage::sys::{is_file, mkdir_p, path_of, q};

use super::schema::line_value;
use crate::fail::Fail;

/// What the writer's normal cleanup removes: the lock folder, the stage file, and the
/// configuration turn's lease. The lock folder and stage file register their own path holds in
/// the process registry so the app's signal drain removes them under the registry guard.
#[derive(Default)]
struct Held {
    lock: Option<Vec<u8>>,
    tmp: Option<Vec<u8>>,
    wait: Duration,
    lease: Option<registry::Lease>,
}

static TRAPS: Once = Once::new();

fn clean(h: &mut Held) {
    if let Some(t) = h.tmp.take() {
        let _ = std::fs::remove_file(path_of(&t));
        registry::release_path(PathKind::File, &t);
    }
    if let Some(l) = h.lock.take() {
        ctx_storage::lockdir::release_steps(
            &l,
            std::process::id().to_string().as_bytes(),
            h.wait,
            ctx_storage::lockdir::LockSteps::product(),
        );
        registry::release_path(PathKind::Folder, &l);
    }
    drop(h.lease.take());
}

fn on_signal(code: i32) -> ! {
    registry::drain_and_exit(code, ctx_storage::sys::exit_now)
}

pub enum Mode<'a> {
    Set(&'a [u8]),
    Raw(&'a [u8]),
    Unset,
    /// the saved file (or "-" for none) put back while the configuration equals the expected file
    Restore(&'a [u8]),
}

/// cfg_validate_str: no carriage return, no newline, valid UTF-8.
///
/// # Errors
///
/// The refusal line naming the carriage return, the newline, or the invalid UTF-8, with
/// `ERR_INVALID_ARGUMENT`.
pub fn plain(label: &[u8], what: &[u8], v: &[u8]) -> Result<(), Fail> {
    let why: &[u8] = if v.contains(&b'\r') {
        b"holds a carriage return"
    } else if v.contains(&b'\n') {
        b"holds a newline"
    } else if std::str::from_utf8(v).is_err() {
        b"is not valid UTF-8"
    } else {
        return Ok(());
    };
    Err(Fail::line(
        1,
        q(&[
            label,
            b": error: ",
            what,
            b" ",
            why,
            b" (ERR_INVALID_ARGUMENT)",
        ]),
    ))
}

/// cfg_write_key_ok
fn key_ok(key: &[u8]) -> Result<(), Fail> {
    if key.is_empty() {
        return Err(Fail::line(
            1,
            b"config: error: configuration key cannot be empty (ERR_INVALID_ARGUMENT)".to_vec(),
        ));
    }
    plain(b"config", &q(&[b"key '", key, b"'"]), key)?;
    if key.iter().any(|c| b" \t\x0b\x0c:=#".contains(c)) {
        return Err(Fail::line(
            1,
            q(&[
                b"config: error: malformed configuration key '",
                key,
                b"' (ERR_INVALID_ARGUMENT)",
            ]),
        ));
    }
    Ok(())
}

/// The configuration's lines with the key's lines replaced by one (in the first one's place,
/// else appended) or removed; none when an unset finds no line of the key. The last line keeps
/// a missing newline when it is an untouched one.
fn rewrite(content: &[u8], key: &[u8], new: Option<&[u8]>) -> Option<Vec<u8>> {
    let no_nl = content.last().is_some_and(|&c| c != b'\n');
    let mut out: Vec<(Vec<u8>, bool)> = Vec::new();
    let (mut found, mut done) = (false, false);
    for raw in records(content) {
        if let Line::Entry(k, _) = line(raw) {
            if k == key {
                found = true;
                if let (Some(l), false) = (new, done) {
                    out.push((l.to_vec(), true));
                    done = true;
                }
                continue;
            }
        }
        out.push((raw.to_vec(), false));
    }
    match new {
        None if !found => return None,
        Some(l) if !done => out.push((l.to_vec(), true)),
        _ => {}
    }
    let last = out.len().saturating_sub(1);
    let mut b = Vec::with_capacity(content.len() + 64);
    for (j, (l, modded)) in out.into_iter().enumerate() {
        b.extend_from_slice(&l);
        if !(j == last && no_nl && !modded) {
            b.push(b'\n');
        }
    }
    Some(b)
}

const WRITE_FAIL: &[u8] =
    b"config: error: cannot write the workspace configuration (ERR_STORAGE_WRITE)";
const STAGE_FAIL: &[u8] =
    b"config: error: cannot stage the workspace configuration (ERR_STORAGE_WRITE)";

/// The stage opened once, its text written through this one descriptor: its path is registered
/// in the cleanup holds before it is made; a name already there (a stale stage, a FIFO) is
/// opened without being made, so an open the cleanup outran makes nothing. None when it cannot
/// be opened, the name then not the writer's.
fn open_stage(tmp: &[u8], h: &mut Held) -> Option<std::fs::File> {
    registry::hold_path(PathKind::File, tmp);
    h.tmp = Some(tmp.to_vec());
    let made = ctx_storage::sys::create_new(tmp);
    let f = match made {
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => std::fs::OpenOptions::new()
            .write(true)
            .truncate(true)
            .open(path_of(tmp)),
        r => r,
    };
    if f.is_err() {
        h.tmp = None;
        registry::release_path(PathKind::File, tmp);
    }
    f.ok()
}

/// cp -p into the open stage: the saved file's bytes, then its mode and times.
fn copy_into(saved: &[u8], f: &mut std::fs::File) -> bool {
    let Ok(mut src) = std::fs::File::open(path_of(saved)) else {
        return false;
    };
    let Ok(m) = src.metadata() else { return false };
    if std::io::copy(&mut src, f).is_err() || f.set_permissions(m.permissions()).is_err() {
        return false;
    }
    if let (Ok(a), Ok(md)) = (m.accessed(), m.modified()) {
        let _ = f.set_times(std::fs::FileTimes::new().set_accessed(a).set_modified(md));
    }
    true
}

/// The writer embedded in a run that takes the signals itself: it starts no signal thread of its
/// own, the run acting on a signal once the write returns.
pub fn embed() {
    TRAPS.call_once(|| {});
}

/// One write of the drawer's configuration under its lock, waiting the duration handed in; its
/// exit code, each refusal's line printed. A restore answers 3 and writes nothing when the
/// configuration's bytes differ from the expected file's (another writer changed it).
pub fn write(
    ctx: &[u8],
    key: &[u8],
    mode: Mode<'_>,
    wait: Duration,
    sink: &mut crate::stream::Output,
) -> i32 {
    match apply(ctx, key, mode, wait) {
        Ok(()) => 0,
        Err(f) if f.stderr.is_empty() => f.rc,
        Err(f) => f.print(sink),
    }
}

type Done = Result<(), Fail>;

fn fail(rc: i32, l: &[u8]) -> Done {
    let f = if l.is_empty() {
        Fail::new(rc, Vec::new())
    } else {
        Fail::line(rc, l.to_vec())
    };
    Err(f)
}

/// The write, its refusal's line returned unprinted (a restore's 3 with none), waiting the
/// duration handed in for the configuration lock: the product passes `ctx_storage::LOCK_WAIT`
/// and a test of the writer hands in a short wait.
///
/// # Errors
///
/// The refusal carrier for a malformed key or value, an unreadable existing configuration, an
/// unwritable stage, a lock that cannot be taken, or a restore whose configuration changed; the
/// restore's silent 3 carries no line.
pub fn apply(ctx: &[u8], key: &[u8], mode: Mode<'_>, wait: Duration) -> Done {
    if !matches!(mode, Mode::Restore(_)) {
        key_ok(key)?;
    }
    if let Mode::Set(v) | Mode::Raw(v) = mode {
        if v.is_empty() {
            return fail(
                1,
                &q(&[
                    b"config: error: empty value for key '",
                    key,
                    b"' (use unset to remove a key) (ERR_INVALID_ARGUMENT)",
                ]),
            );
        }
        plain(b"config", &q(&[b"value for '", key, b"'"]), v)?;
    }
    let conf = q(&[ctx, b"/config"]);
    if matches!(mode, Mode::Unset) && !is_file(&conf) {
        return Ok(());
    }
    TRAPS.call_once(|| {
        registry::declare_app_handler();
        ctx_storage::sys::on_signals(on_signal);
    });
    let mut held = Held::default();
    let rc = locked(ctx, &conf, key, mode, wait, &mut held);
    clean(&mut held);
    rc
}

/// The exact refusal line a configuration lock failure carries: a holder pid that cannot be
/// written or a live holder that kept the lock through the missed wait; an answered take passes
/// as it stands. The pure seam beside `locked` and the bytes the writer prints when the lock
/// step fails.
pub fn lock_refusal(taken: Result<(), ctx_storage::lockdir::Fail>) -> Done {
    match taken {
        Ok(()) => {}
        Err(ctx_storage::lockdir::Fail::HolderPid) => {
            return fail(2, b"config.lock: error: cannot write the configuration lock holder pid (ERR_STORAGE_WRITE)");
        }
        Err(ctx_storage::lockdir::Fail::Timeout) => {
            return fail(2, b"config.lock: error: the configuration lock is held (60 s timeout) (ERR_STORAGE_LOCKED)");
        }
    }
    Ok(())
}

fn locked(
    ctx: &[u8],
    conf: &[u8],
    key: &[u8],
    mode: Mode<'_>,
    wait: Duration,
    held: &mut Held,
) -> Done {
    let dir = q(&[ctx, b"/tmp/locks"]);
    if !mkdir_p(&dir) {
        return fail(
            2,
            b"config.lock: error: cannot create the configuration lock folder (ERR_STORAGE_WRITE)",
        );
    }
    let lock = q(&[&dir, b"/config.lock"]);
    let pid = std::process::id().to_string();
    let lease = match registry::acquire(registry::Floor::Turn, &lock, wait) {
        Ok(l) => l,
        Err(_) => return lock_refusal(Err(ctx_storage::lockdir::Fail::Timeout)),
    };
    held.wait = wait;
    let remaining = lease.remaining();
    let wait = if remaining.is_zero() {
        ctx_storage::lockdir::LockSteps::product().poll
    } else {
        remaining
    };
    let start = ctx_storage::sys::own_start_token();
    lock_refusal(ctx_storage::lockdir::take_steps_owned(
        &lock,
        pid.as_bytes(),
        start,
        wait,
        ctx_storage::lockdir::LockSteps::product(),
        Some(pid.as_bytes()),
    ))?;
    registry::hold_path(PathKind::Folder, &lock);
    held.lock = Some(lock.clone());
    held.lease = Some(lease);
    let tmp = q(&[ctx, b"/config.tmp.", pid.as_bytes()]);
    // a stage that did not land stays marked, so the cleanup removes it
    let land = |h: &mut Held| {
        let ok = ctx_storage::sys::replace(&tmp, conf).is_ok();
        if ok {
            h.tmp = None;
            registry::release_path(PathKind::File, &tmp);
        }
        ok
    };
    if let Mode::Restore(expected) = mode {
        let same = is_file(conf)
            && matches!((std::fs::read(path_of(conf)), std::fs::read(path_of(expected))), (Ok(a), Ok(b)) if a == b);
        if !same {
            return fail(3, b"");
        }
        if key == b"-" {
            return if std::fs::remove_file(path_of(conf)).is_ok() {
                Ok(())
            } else {
                fail(2, WRITE_FAIL)
            };
        }
        let Some(mut f) = open_stage(&tmp, held) else {
            return fail(2, WRITE_FAIL);
        };
        if !copy_into(key, &mut f) || !land(held) {
            return fail(2, WRITE_FAIL);
        }
        return Ok(());
    }
    if matches!(mode, Mode::Unset) && !is_file(conf) {
        return Ok(());
    }
    let existing = match text(conf) {
        None => None,
        Some(Ok(c)) => Some(c),
        Some(Err(e)) => return fail(2, e),
    };
    let Some(mut f) = open_stage(&tmp, held) else {
        return fail(2, STAGE_FAIL);
    };
    let new_line = match mode {
        Mode::Set(v) => Some(q(&[key, b": ", &line_value(v)])),
        Mode::Raw(v) => Some(q(&[key, b": ", v])),
        _ => None,
    };
    let body = match &existing {
        Some(c) => match rewrite(c, key, new_line.as_deref()) {
            Some(b) => b,
            None => return Ok(()),
        },
        None => q(&[new_line.as_deref().unwrap_or_default(), b"\n"]),
    };
    if f.write_all(&body).is_err() {
        return fail(
            2,
            if existing.is_some() {
                STAGE_FAIL
            } else {
                WRITE_FAIL
            },
        );
    }
    drop(f);
    if !land(held) {
        return fail(2, WRITE_FAIL);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{key_ok, rewrite};

    fn rw(c: &str, k: &str, n: Option<&str>) -> Option<String> {
        rewrite(c.as_bytes(), k.as_bytes(), n.map(str::as_bytes))
            .map(|b| String::from_utf8(b).unwrap())
    }

    #[test]
    fn rewrites_as_the_shell_writer() {
        assert_eq!(
            rw(
                "# top\nfoo.k = one\n# mid\nfoo.k: two\nother.k: keep\n",
                "foo.k",
                Some("foo.k: three")
            )
            .as_deref(),
            Some("# top\nfoo.k: three\n# mid\nother.k: keep\n")
        );
        assert_eq!(
            rw("alpha.x: 1\nbeta.y: 2", "alpha.x", None).as_deref(),
            Some("beta.y: 2")
        );
        assert_eq!(rw("alpha.x: 1\nbeta.y: 2", "missing", None), None);
        assert_eq!(
            rw("a: 1", "b", Some("b: 2")).as_deref(),
            Some("a: 1\nb: 2\n")
        );
        assert_eq!(
            rw("k: 1\r\nm: old\n# f\r\n", "m", Some("m: new")).as_deref(),
            Some("k: 1\r\nm: new\n# f\r\n")
        );
        assert_eq!(rw("only: 1\n", "only", None).as_deref(), Some(""));
        assert_eq!(rw("", "a", Some("a: 1")).as_deref(), Some("a: 1\n"));
    }

    #[test]
    fn refuses_keys_as_the_shell_writer() {
        assert!(key_ok(b"a.b-c_d").is_ok());
        for k in [
            &b""[..],
            b"a b",
            b"a:b",
            b"a=b",
            b"a#b",
            b"a\x0bb",
            b"a\rb",
            b"a\nb",
            b"\xff",
        ] {
            assert!(key_ok(k).is_err());
        }
    }
}
