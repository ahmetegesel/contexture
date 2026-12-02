//! ctx unit migrate: the sweep the native ctx still serves, its storage layer call run as a held
//! child so a hangup, interrupt, or termination stops it at its next step and names the stop. The
//! root move and the pointer rewrite stay on v0.85.0 and are refused here.

use std::io::Write;
use std::process::{Command, Stdio};
use std::sync::{Mutex, Once};

use ctx_record::views;
use ctx_storage::flags;
use ctx_storage::sys::{env_bytes, is_file, path_of, writable};

use super::wire::{self, cat, line};

const USAGE: &[u8] = b"Usage: ctx unit migrate [--dry-run] [--forward=<old prefix>=<new prefix>] <unit> [<unit>...] | ctx unit migrate [--dry-run] [--forward=<old prefix>=<new prefix>] --all | ctx unit migrate --sweep [--dry-run] [--delete] (<unit> [<unit>...] | --all)";

/// What the signal handler acts on: the child in flight, the sweep's scratch folder, the mark's
/// root, and the phase (the stop line before the call ended, a silent exit after).
struct State {
    root: Vec<u8>,
    base: Vec<u8>,
    owned: bool,
    dir: Vec<u8>,
    child: i32,
    dry: bool,
    del: bool,
    after: bool,
}

static STATE: Mutex<State> = Mutex::new(State {
    root: Vec::new(),
    base: Vec::new(),
    owned: false,
    dir: Vec::new(),
    child: 0,
    dry: false,
    del: false,
    after: false,
});
static TRAPS: Once = Once::new();
/// A handler has taken the run over: the main thread prints nothing more and waits for its exit.
static STOPPING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// The leftovers mark's path, as the verb library's stamp names it.
fn mark(root: &[u8]) -> Vec<u8> {
    let base = {
        let s = env_bytes("CTX_STORE_ROOT");
        if s.is_empty() {
            root.to_vec()
        } else {
            s
        }
    };
    cat(&[&base, b"/.contexture/tmp/unit-leftovers.stamp"])
}

/// vb_stamp_put: the mark written whole through a temp beside it; silent when the drawer cannot
/// hold it.
fn mark_put(root: &[u8], text: &[u8]) {
    let p = mark(root);
    // an entry at the stamp's place that is no regular file is never renamed over
    if path_of(&p)
        .symlink_metadata()
        .map(|m| !m.file_type().is_file())
        .unwrap_or(false)
    {
        return;
    }
    if let Some(d) = path_of(&p).parent().map(|x| x.to_path_buf()) {
        let _ = std::fs::create_dir_all(&d);
    }
    let t = cat(&[&p, b".", std::process::id().to_string().as_bytes()]);
    if std::fs::write(path_of(&t), cat(&[text, b"\n"])).is_ok()
        && ctx_storage::sys::replace(&t, &p).is_ok()
    {
        return;
    }
    let _ = std::fs::remove_file(path_of(&t));
}

fn mark_clear(root: &[u8]) {
    let _ = std::fs::remove_file(path_of(&mark(root)));
}

/// mg_sweep_stop: the held child and its descendants terminated and waited for, the mark lifted,
/// then the one stop line; a run after the call ends exits silently as the shell's later traps
/// did.
fn on_signal(code: i32) -> ! {
    STOPPING.store(true, std::sync::atomic::Ordering::SeqCst);
    let (root, base, owned, dir, child, dry, del, after) = {
        let s = state();
        (
            s.root.clone(),
            s.base.clone(),
            s.owned,
            s.dir.clone(),
            s.child,
            s.dry,
            s.del,
            s.after,
        )
    };
    if child > 0 {
        stop_tree(child);
    }
    if !dry {
        mark_clear(&root);
    }
    let stamp = if after {
        Vec::new()
    } else {
        std::fs::read(path_of(&cat(&[&dir, b"/run"])))
            .ok()
            .and_then(|b| b.split(|&c| c == b'\n').next().map(|l| l.to_vec()))
            .unwrap_or_default()
    };
    if owned {
        // the shell's exit trap removed its own scratch, a stop included
        ctx_storage::sys::remove_scratch(&base);
    }
    if !after {
        let out = if dry {
            b"migrate: stopped by a signal; nothing written\n".to_vec()
        } else if del {
            b"migrate: stopped by a signal; what the sweep deleted before the stop stays deleted\n"
                .to_vec()
        } else if !stamp.is_empty() {
            cat(&[b"migrate: stopped by a signal; what the sweep moved before the stop lies in the backup stamped ", &stamp, b"\n"])
        } else {
            b"migrate: stopped by a signal before the sweep moved anything\n".to_vec()
        };
        let _ = std::io::stderr().write_all(&out);
    }
    std::process::exit(code)
}

fn handler(code: i32) {
    on_signal(code);
}

/// The child started in a process group of its own, so a stop reaches its resolver and the
/// driver beyond it.
#[cfg(unix)]
fn new_group(c: &mut Command) {
    use std::os::unix::process::CommandExt;
    // SAFETY: pre_exec runs the closure in the forked child; set_group calls setpgid alone
    unsafe {
        c.pre_exec(set_group);
    }
}

/// The child's own group, set after the fork and before the exec.
#[cfg(unix)]
fn set_group() -> std::io::Result<()> {
    extern "C" {
        fn setpgid(pid: i32, pgid: i32) -> i32;
    }
    // SAFETY: the child calls setpgid on itself; nothing else
    unsafe { setpgid(0, 0) };
    Ok(())
}

#[cfg(not(unix))]
fn new_group(_c: &mut Command) {}

/// vb_stop_child: the held child and its descendants sent a termination, waited for up to 10 s,
/// then killed. The child's own trap releases its locks as it ends.
fn stop_tree(pid: i32) {
    let p = pid.to_string().into_bytes();
    if pid <= 1 || !ctx_storage::sys::alive(&p) {
        return;
    }
    ctx_storage::sys::kill_group(pid, 15);
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while std::time::Instant::now() < deadline && ctx_storage::sys::alive(&p) {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    ctx_storage::sys::kill_group(pid, 9);
}

fn arm() {
    TRAPS.call_once(|| ctx_storage::sys::signal_loop(handler));
}

/// vb_tmp: the verb's scratch folder; the caller's root when the dispatch exported one, else a
/// folder of the verb's own under the drawer's scratch.
fn scratch(root: &[u8]) -> Result<(Vec<u8>, bool), i32> {
    let given = env_bytes("CTX_SCRATCH_ROOT");
    if !given.is_empty() && ctx_storage::sys::mkdir_p(&given) && writable(&given) {
        return Ok((given, false));
    }
    let tmp = cat(&[root, b"/.contexture/tmp"]);
    if !ctx_storage::sys::mkdir_p(&tmp) {
        line(b"ERROR: cannot create a scratch folder under .contexture/tmp");
        return Err(2);
    }
    match ctx_storage::sys::mktemp_dir(&cat(&[&tmp, b"/rec."])) {
        Some(d) => Ok((d, true)),
        None => {
            line(b"ERROR: cannot create a scratch folder under .contexture/tmp");
            Err(2)
        }
    }
}

/// A scratch folder the verb made removed when the run ends, however it ends.
struct Cleanup(Vec<u8>, bool);

impl Drop for Cleanup {
    fn drop(&mut self) {
        if self.1 {
            ctx_storage::sys::remove_scratch(&self.0);
        }
    }
}

/// mg_sweep_label: one sweep line under its label.
fn label(kind: &[u8], name: &[u8], text: &[u8]) -> Vec<u8> {
    match kind {
        b"unit" => cat(&[b"unit ", name, b": ", text, b"\n"]),
        b"prefix" => cat(&[b"outside the units, key segment ", name, b": ", text, b"\n"]),
        _ => cat(&[b"outside the units: ", text, b"\n"]),
    }
}

/// One sweep answer file's flattened text, or the refusal a malformed answer takes.
fn flat_of(file: &[u8]) -> Result<Vec<u8>, Vec<u8>> {
    match std::fs::read(path_of(file)) {
        Ok(b) => ctx_storage::json::flatten(&b).map_err(|_| {
            b"store.sweep: error: the sweep answer is malformed (ERR_STORAGE_READ)".to_vec()
        }),
        Err(_) => {
            Err(b"store.sweep: error: the sweep answer cannot be read (ERR_STORAGE_READ)".to_vec())
        }
    }
}

/// mg_sweep_partial: the lines of what the run swept before a refusal, then the run total and the
/// backup's stamp.
fn partial(dir: &[u8], dry: bool, del: bool) {
    let run = cat(&[dir, b"/run"]);
    if !is_file(&run) {
        return;
    }
    let stamp = std::fs::read(path_of(&run))
        .ok()
        .and_then(|b| b.split(|&c| c == b'\n').next().map(|l| l.to_vec()))
        .unwrap_or_default();
    let mut n: i64 = 0;
    let tsv = std::fs::read(path_of(&cat(&[dir, b"/sweep.tsv"]))).unwrap_or_default();
    for l in tsv.split(|&c| c == b'\n').filter(|l| !l.is_empty()) {
        let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
        if f.len() < 3 || f[2].is_empty() {
            continue;
        }
        let Ok(flat) = flat_of(&cat(&[dir, b"/", f[2]])) else {
            continue;
        };
        let text = views::sweep_summary(&flat);
        let t = text.strip_suffix(b"\n").unwrap_or(&text).to_vec();
        wire::out(&label(f[0], f[1], &t));
        n += views::sweep_items(&flat);
    }
    let stop = std::fs::read(path_of(&cat(&[dir, b"/stop"])))
        .ok()
        .and_then(|b| b.split(|&c| c == b'\n').next().map(|l| l.to_vec()))
        .unwrap_or_default();
    let extra: i64 = String::from_utf8_lossy(&stop).trim().parse().unwrap_or(0);
    n += extra;
    let w = if n == 1 {
        "1 item".to_string()
    } else {
        format!("{n} items")
    };
    let out = if dry {
        if n == 0 {
            b"dry run: would stop before sweeping anything; nothing written\n".to_vec()
        } else {
            format!("dry run: would stop after sweeping {w}; nothing written\n").into_bytes()
        }
    } else if n == 0 {
        b"stopped: nothing swept before the stop\n".to_vec()
    } else if del {
        format!("stopped: swept {w} before the stop, deleted with no backup kept\n").into_bytes()
    } else {
        format!(
            "stopped: swept {w} before the stop, moved into the backup stamped {}\n",
            String::from_utf8_lossy(&stamp)
        )
        .into_bytes()
    };
    wire::out(&out);
}

/// mg_bad_forward: the one refusal line of a forward that cannot run.
fn bad_forward(value: &[u8], why: &[u8]) -> i32 {
    line(&cat(&[
        b"migrate: error: malformed forward '",
        value,
        b"': ",
        why,
        b" (ERR_INVALID_ARGUMENT)",
    ]));
    1
}

/// mg_prefix_ok: a side of a forward is a full address prefix, names no retired short form, holds
/// no placeholder, and ends in a slash or a hash.
fn prefix_ok(root: &[u8], value: &[u8], side: &[u8]) -> Option<i32> {
    if !ctx_record::engine::ref_shape_ok(&cat(&[side, b"x"])) {
        return Some(bad_forward(value, b"the form is --forward=<old prefix>=<new prefix>, each prefix an owner, a hash, and an optional path prefix, one token without blanks, control characters, or double quotes"));
    }
    if super::refs_wire::suggest(root, &cat(&[side, b"x"]), b"<unit>").is_some() {
        return Some(bad_forward(
            value,
            &cat(&[
                b"the prefix '",
                side,
                b"' is a retired short form, never a full address",
            ]),
        ));
    }
    if side.iter().any(|c| matches!(c, b'<' | b'>' | b'*')) || side.windows(3).any(|w| w == b"...")
    {
        return Some(bad_forward(value, &cat(&[b"the prefix '", side, b"' holds a placeholder character (an angle bracket, a star, or three dots), which the rewrite never forwards"])));
    }
    if side.last() != Some(&b'/') && side.last() != Some(&b'#') {
        return Some(bad_forward(
            value,
            &cat(&[
                b"the prefix '",
                side,
                b"' ends in neither a slash nor a hash, so it cuts inside a name",
            ]),
        ));
    }
    None
}

/// mg_new_inside: a file# new prefix names a path inside the workspace.
fn new_inside(root: &[u8], value: &[u8], side: &[u8]) -> Option<i32> {
    let p = side.strip_prefix(b"file#")?;
    let p = p.split(|&c| c == b'#').next().unwrap_or_default();
    if super::refs_wire::inside(root, p) {
        None
    } else {
        Some(bad_forward(
            value,
            &cat(&[
                b"the new prefix '",
                side,
                b"' names a path outside the workspace, where no forwarded target is checked",
            ]),
        ))
    }
}

pub fn run(root: &[u8], args: &[Vec<u8>]) -> i32 {
    let (mut dry, mut sweep, mut del, mut fwd) = (false, false, false, false);
    let (mut fwd_old, mut fwd_new) = (Vec::new(), Vec::new());
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        match flags::classify(a) {
            flags::Kind::Flag {
                name: b"dry-run",
                value: None,
            } => {
                if dry {
                    return wire::unknown(b"migrate", a);
                }
                dry = true;
            }
            flags::Kind::Flag {
                name: b"sweep",
                value: None,
            } => {
                if sweep {
                    return wire::unknown(b"migrate", a);
                }
                sweep = true;
            }
            flags::Kind::Flag {
                name: b"delete",
                value: None,
            } => {
                if del {
                    return wire::unknown(b"migrate", a);
                }
                del = true;
            }
            flags::Kind::Flag {
                name: b"forward",
                value,
            } => {
                if fwd {
                    line(b"migrate: error: --forward is given once per run (ERR_INVALID_ARGUMENT)");
                    return 1;
                }
                fwd = true;
                let v = value.unwrap_or_default();
                if let Some(e) = v.iter().position(|&c| c == b'=') {
                    fwd_old = v[..e].to_vec();
                    fwd_new = v[e + 1..].to_vec();
                }
                if fwd_old.is_empty() || fwd_new.is_empty() {
                    return bad_forward(v, b"the form is --forward=<old prefix>=<new prefix>, each prefix an owner, a hash, and an optional path prefix, one token without blanks, control characters, or double quotes");
                }
                if let Some(rc) = prefix_ok(root, v, &fwd_old) {
                    return rc;
                }
                if let Some(rc) = prefix_ok(root, v, &fwd_new) {
                    return rc;
                }
                if let Some(rc) = new_inside(root, v, &fwd_new) {
                    return rc;
                }
                if fwd_new.starts_with(&fwd_old[..]) || fwd_old.starts_with(&fwd_new[..]) {
                    return bad_forward(
                        v,
                        b"one prefix starts with the other, so a second run would forward again",
                    );
                }
            }
            _ => break,
        }
        i += 1;
    }
    if del && !sweep {
        line(b"migrate: error: --delete removes what the sweep finds, so it takes --sweep (ERR_INVALID_ARGUMENT)");
        return 1;
    }
    if sweep && fwd {
        line(b"migrate: error: --sweep runs no other migration, so it takes no --forward (ERR_INVALID_ARGUMENT)");
        return 1;
    }
    let rest: Vec<Vec<u8>> = args[i..].to_vec();
    if rest.is_empty() {
        return wire::usage(&[USAGE, b"help: ctx unit help migrate"]);
    }
    if matches!(
        flags::classify(&rest[0]),
        flags::Kind::Flag {
            name: b"all",
            value: None
        }
    ) {
        if rest.len() > 1 {
            return wire::unknown(b"migrate", &rest[1]);
        }
    } else {
        for u in &rest {
            if u.first() == Some(&b'-') {
                return wire::unknown(b"migrate", u);
            }
            if !wire::slug_ok(u) {
                line(&cat(&[
                    b"migrate: error: malformed unit '",
                    u,
                    b"' (ERR_INVALID_ARGUMENT)",
                ]));
                return 1;
            }
        }
    }
    if !sweep {
        line(b"migrate: error: the root move and the pointer rewrite stay on v0.85.0; the native ctx serves ctx unit migrate --sweep alone (ERR_INVALID_ARGUMENT)");
        return 1;
    }

    let (base, owned) = match scratch(root) {
        Ok(v) => v,
        Err(rc) => return rc,
    };
    let _clean = Cleanup(base.clone(), owned);
    let dir = cat(&[&base, b"/sweep"]);
    if !ctx_storage::sys::mkdir_p(&dir) {
        line(b"migrate: error: cannot create the sweep folder in the verb scratch (ERR_STORAGE_WRITE)");
        return 2;
    }
    {
        let mut s = state();
        s.root = root.to_vec();
        s.base = base.clone();
        s.owned = owned;
        s.dir = dir.clone();
        s.dry = dry;
        s.del = del;
        s.child = 0;
        s.after = false;
    }
    arm();
    if !dry {
        mark_put(
            root,
            &cat(&[
                &ctx_storage::sys::local_time("%Y-%m-%d"),
                b" sweeping ",
                std::process::id().to_string().as_bytes(),
            ]),
        );
    }
    let data = cat(&[root, b"/.contexture/modules/unit/scripts/data"]);
    if !is_file(&data) {
        line(
            b"migrate: error: the unit module data script is not installed (ERR_DRIVER_NOT_FOUND)",
        );
        return 2;
    }
    let mut argv: Vec<Vec<u8>> = vec![b"unit.sweep".to_vec()];
    if dry {
        argv.push(b"--dry-run".to_vec());
    }
    if del {
        argv.push(b"--delete".to_vec());
    }
    argv.extend(rest.iter().cloned());
    let mut c = Command::new(path_of(&data));
    for a in &argv {
        c.arg(path_of(a));
    }
    c.current_dir(path_of(root))
        .env("CTX_ROOT", path_of(root))
        .env("LC_ALL", "C")
        .env("SW_DIR", path_of(&dir))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    ctx_storage::entry::child(&mut c);
    new_group(&mut c);
    let child = match c.spawn() {
        Ok(c) => c,
        Err(e) => {
            line(&cat(&[b"migrate: error: ", e.to_string().as_bytes()]));
            return 2;
        }
    };
    {
        let mut s = state();
        s.child = child.id() as i32;
    }
    let out = child.wait_with_output();
    // a handler that took the run over stops the child and exits; this thread only waits for it
    // so nothing of the answer is printed after its stop line
    while STOPPING.load(std::sync::atomic::Ordering::SeqCst) {
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    {
        let mut s = state();
        s.child = 0;
        s.after = true;
    }
    if !dry {
        mark_clear(root);
    }
    let out = match out {
        Ok(o) => o,
        Err(e) => {
            line(&cat(&[b"migrate: error: ", e.to_string().as_bytes()]));
            return 2;
        }
    };
    let rc = out.status.code().unwrap_or(2);
    if rc != 0 {
        partial(&dir, dry, del);
        let _ = std::io::stderr().write_all(&out.stderr);
        return rc;
    }
    let tsv = std::fs::read(path_of(&cat(&[&dir, b"/sweep.tsv"]))).unwrap_or_default();
    let mut flats: Vec<Vec<u8>> = Vec::new();
    let mut emitted: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    for l in tsv.split(|&c| c == b'\n').filter(|l| !l.is_empty()) {
        let f: Vec<&[u8]> = l.split(|&c| c == b'\t').collect();
        if f.len() < 3 || f[2].is_empty() {
            continue;
        }
        match flat_of(&cat(&[&dir, b"/", f[2]])) {
            Ok(flat) => {
                emitted.push((f[0].to_vec(), f[1].to_vec()));
                flats.push(flat);
            }
            Err(e) => {
                line(&cat(&[b"migrate: error: ", &e]));
                return 2;
            }
        }
    }
    if flats.is_empty() {
        wire::out(b"swept: no unit to sweep\n");
        let _ = std::io::stderr().write_all(&out.stderr);
        return 0;
    }
    for (i, flat) in flats.iter().enumerate() {
        let text = views::sweep_summary(flat);
        let t = text.strip_suffix(b"\n").unwrap_or(&text).to_vec();
        wire::out(&label(&emitted[i].0, &emitted[i].1, &t));
    }
    let refs: Vec<&[u8]> = flats.iter().map(|f| f.as_slice()).collect();
    wire::out(&views::sweep_close(&refs));
    let _ = std::io::stderr().write_all(&out.stderr);
    0
}
