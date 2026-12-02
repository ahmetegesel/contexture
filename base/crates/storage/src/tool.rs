//! What the storage core's private tools (store-clear, store-move, driver-behavior) share: the
//! shell's traps over the calls in flight and the scratch they hold, a call run from files as
//! the shell's `( ... ) < in > out 2> err &; wait $!` runs it, the tool's own folder, the
//! workspace lookup, and the re-framing of a storage refusal line.

use std::ffi::OsString;
use std::fs::File;
use std::io::Write;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::{Mutex, MutexGuard, Once};

use crate::sys::{
    dirname, env_bytes, find, find_from, is_dir, is_root, path_of, q, rfind, self_path, shell_pwd,
};

/// What a hangup, interrupt, or termination stops and removes: the calls in flight, the
/// scratch trees, and a folder the run made to hold them.
pub(crate) struct Held {
    children: Vec<i32>,
    trees: Vec<Vec<u8>>,
    made: Option<Vec<u8>>,
}

static HELD: Mutex<Held> = Mutex::new(Held {
    children: Vec::new(),
    trees: Vec::new(),
    made: None,
});
static TRAPS: Once = Once::new();

pub(crate) fn held() -> MutexGuard<'static, Held> {
    HELD.lock().unwrap_or_else(|e| e.into_inner())
}

impl Held {
    /// A scratch tree removed when the run ends, however it ends.
    pub(crate) fn hold(&mut self, tree: &[u8]) {
        self.trees.push(tree.to_vec());
    }

    /// A folder the run made (removed when empty as it ends).
    pub(crate) fn made(&mut self, dir: &[u8]) {
        self.made = Some(dir.to_vec());
    }

    fn clean(&mut self) {
        for t in self.trees.drain(..) {
            crate::sys::remove_scratch(&t);
        }
        if let Some(d) = self.made.take() {
            let _ = std::fs::remove_dir(path_of(&d));
        }
    }
}

#[cfg(unix)]
fn stop_all(pids: &[i32]) {
    extern "C" {
        fn kill(pid: i32, sig: std::os::raw::c_int) -> std::os::raw::c_int;
        fn waitpid(pid: i32, status: *mut std::os::raw::c_int, options: std::os::raw::c_int)
            -> i32;
    }
    // SAFETY: each pid is a child this process started and has not reaped
    unsafe {
        for &p in pids {
            kill(p, 15);
        }
    }
    // SAFETY: the same children; a pid another thread reaped meanwhile answers ECHILD, ignored
    unsafe {
        for &p in pids {
            let mut status = 0;
            waitpid(p, &mut status, 0);
        }
    }
}

#[cfg(not(unix))]
fn stop_all(_pids: &[i32]) {}

/// Every call in flight stopped (a termination, then a wait) and the scratch held removed.
fn release(h: &mut Held) {
    let pids = std::mem::take(&mut h.children);
    stop_all(&pids);
    h.clean();
}

/// The hold stays taken through the exit, so no write into a held tree lands after the cleanup.
fn on_signal(code: i32) -> ! {
    let mut h = held();
    release(&mut h);
    crate::sys::exit_now(code)
}

/// The traps set: from here a hangup, interrupt, or termination stops every call in flight
/// (a termination, then a wait), removes the scratch held, and exits 129, 130, or 143; and
/// SIGPIPE is ignored in process, so a broken pipe fails the write it meets (emit, warn).
pub(crate) fn arm() {
    TRAPS.call_once(|| {
        crate::sys::ignore_sigpipe();
        crate::sys::on_signals(on_signal);
    });
}

/// A write refused by a broken pipe ends the run by SIGPIPE once its calls and scratch are
/// released, as the shell tool's exit trap ran before its death, unless the caller ignored or
/// blocked the signal, when the write fails as the shell's printf failed; any other refusal
/// passes.
fn written(h: &mut Held, r: std::io::Result<()>) {
    if r.is_err_and(|e| e.kind() == std::io::ErrorKind::BrokenPipe) && crate::entry::pipe_kills() {
        release(h);
        crate::sys::die_by(13);
    }
}

/// The run ends: the scratch held removed (the shell's EXIT trap), then rc.
pub(crate) fn exit(code: i32) -> ! {
    let _ = std::io::stdout().flush();
    held().clean();
    std::process::exit(code)
}

pub(crate) fn status_rc(s: ExitStatus) -> i32 {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        s.code().unwrap_or_else(|| 128 + s.signal().unwrap_or(0))
    }
    #[cfg(not(unix))]
    s.code().unwrap_or(1)
}

/// A filesystem act in the scratch held, taken whole under the hold a signal's cleanup takes,
/// so the cleanup never meets an entry made while it removes the tree.
pub(crate) fn locked<T>(f: impl FnOnce() -> T) -> T {
    let _h = held();
    f()
}

/// The call's exit code as the wait builtin answers it, the call no longer in flight.
fn wait(mut child: Child) -> i32 {
    let pid = child.id() as i32;
    let rc = child.wait().map(status_rc).unwrap_or(127);
    held().children.retain(|&p| p != pid);
    rc
}

/// The exit code a shell gives a command it cannot run, and its reason.
fn cannot_run(e: &std::io::Error) -> (i32, String) {
    let rc = if e.kind() == std::io::ErrorKind::NotFound {
        127
    } else {
        126
    };
    (
        rc,
        e.to_string()
            .split(" (os error")
            .next()
            .unwrap_or_default()
            .to_string(),
    )
}

/// One call with its stdin from a file and its stdout and stderr into files; the exit code.
/// A redirection that fails answers 2 with nothing run (the shell's line for it is its own);
/// a program that cannot run writes `<program>: <reason>` into the stderr file. The files are
/// made and the call started with an empty signal mask under one hold, the call then marked as
/// in flight, so a signal that arrives meanwhile finds both.
pub(crate) fn run_files(c: &mut Command, input: &[u8], out: &[u8], err: &[u8]) -> i32 {
    let mut h = held();
    let (Ok(i), Ok(o), Ok(mut e)) = (
        File::open(path_of(input)),
        File::create(path_of(out)),
        File::create(path_of(err)),
    ) else {
        return 2;
    };
    let Ok(e2) = e.try_clone() else { return 2 };
    c.stdin(Stdio::from(i))
        .stdout(Stdio::from(o))
        .stderr(Stdio::from(e2));
    crate::entry::child(c);
    let started = c.spawn();
    if let Ok(child) = &started {
        h.children.push(child.id() as i32);
    }
    drop(h);
    match started {
        Ok(child) => wait(child),
        Err(x) => {
            let (rc, why) = cannot_run(&x);
            let prog = c.get_program().to_string_lossy().into_owned();
            let _ = writeln!(e, "{prog}: {why}");
            rc
        }
    }
}

/// The file's bytes, empty when it cannot be read.
pub(crate) fn slurp(p: &[u8]) -> Vec<u8> {
    std::fs::read(path_of(p)).unwrap_or_default()
}

/// The first line of a text, its newline left out (`sed -n '1p'` under `$(...)`).
pub(crate) fn first_line(t: &[u8]) -> &[u8] {
    t.split(|&c| c == b'\n').next().unwrap_or_default()
}

/// Bytes to stdout, written at once under the hold a signal's cleanup takes, so nothing
/// prints once the cleanup has started (a file it removed can read as a refusal).
pub(crate) fn emit(b: &[u8]) {
    let mut h = held();
    let mut o = std::io::stdout().lock();
    let r = o.write_all(b).and_then(|_| o.flush());
    written(&mut h, r);
}

/// One stdout line, written at once.
pub(crate) fn say(line: &[u8]) {
    emit(&[line, b"\n"].concat());
}

/// Bytes to stderr as they are, under the same hold.
pub(crate) fn warn(b: &[u8]) {
    let mut h = held();
    let r = std::io::stderr().write_all(b);
    written(&mut h, r);
}

pub(crate) use crate::sys::enter;

/// The tool's own folder, `${0%/*}` entered (the running binary's when it was found by PATH).
pub(crate) fn home(argv0: &OsString) -> Option<Vec<u8>> {
    let me = self_path(argv0);
    let dir = match me.iter().rposition(|&c| c == b'/') {
        Some(i) => me[..i].to_vec(),
        None => b".".to_vec(),
    };
    enter(&dir)
}

/// The workspace root: CTX_ROOT when it holds a drawer, else the nearest folder above the
/// working folder holding one (the root itself never tested); not yet entered.
pub(crate) fn workspace() -> Option<Vec<u8>> {
    let root = env_bytes("CTX_ROOT");
    if !root.is_empty() && is_dir(&q(&[&root, b"/.contexture"])) {
        return Some(root);
    }
    let mut d = shell_pwd();
    while !d.is_empty() && !is_root(&d) {
        if is_dir(&q(&[&d, b"/.contexture"])) {
            return Some(d);
        }
        let up = dirname(&d);
        if up == d {
            break;
        }
        d = up;
    }
    None
}

/// The glob `*<a>*<b>*)`: a, then b after it, and a closing parenthesis ending the text after
/// both.
fn holds_then_closes(t: &[u8], a: &[u8], b: &[u8]) -> bool {
    let Some(i) = find(t, a) else { return false };
    let j = if b.is_empty() {
        i + a.len()
    } else {
        let Some(j) = find_from(t, b, i + a.len()) else {
            return false;
        };
        j
    };
    t.ends_with(b")") && t.len() > j + b.len()
}

/// The code in the message's last parentheses and the message before them:
/// `${m##*" ("}` less its `)`, and `${m%" ("*")"}`.
fn split_code(m: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let at = rfind(m, b" (").unwrap_or(0);
    let code = &m[at + 2..];
    let code = code.strip_suffix(b")").unwrap_or(code);
    (m[..at].to_vec(), code.to_vec())
}

/// A storage refusal line re-framed: the message after `<function>: error: ` and its code, or
/// the resolver's own line after `driver-resolver: ERROR: ` with its code when it names an
/// ERR_ one, else the line whole with no code.
pub(crate) fn relay_parse(line: &[u8]) -> (Vec<u8>, Option<Vec<u8>>) {
    if holds_then_closes(line, b": error: ", b" (") {
        let at = find(line, b": error: ").unwrap_or(0);
        let (msg, code) = split_code(&line[at + 9..]);
        return (msg, Some(code));
    }
    if let Some(rest) = line.strip_prefix(b"driver-resolver: ERROR: ") {
        if holds_then_closes(rest, b" (ERR_", b"") {
            let (msg, code) = split_code(rest);
            return (msg, Some(code));
        }
        return (rest.to_vec(), None);
    }
    (line.to_vec(), None)
}

#[cfg(test)]
mod tests {
    use super::relay_parse;

    fn r(l: &str) -> (String, Option<String>) {
        let (m, c) = relay_parse(l.as_bytes());
        (
            String::from_utf8(m).unwrap(),
            c.map(|c| String::from_utf8(c).unwrap()),
        )
    }

    #[test]
    fn relays_as_the_shell_tools_parse() {
        assert_eq!(r("store.list: error: namespace 'x' is declared by no module data file (ERR_ENTITY_NOT_FOUND)"), ("namespace 'x' is declared by no module data file".into(), Some("ERR_ENTITY_NOT_FOUND".into())));
        assert_eq!(
            r("a: error: b (c) d (ERR_X)"),
            ("b (c) d".into(), Some("ERR_X".into()))
        );
        assert_eq!(
            r("driver-resolver: ERROR: the freeze holds (ERR_STORAGE_LOCKED)"),
            ("the freeze holds".into(), Some("ERR_STORAGE_LOCKED".into()))
        );
        assert_eq!(
            r("driver-resolver: ERROR: no code here"),
            ("no code here".into(), None)
        );
        assert_eq!(
            r("driver-resolver: ERROR: a (ERR_A) then (x)"),
            ("a (ERR_A) then".into(), Some("x".into()))
        );
        assert_eq!(
            r("driver-resolver: ERROR: (ERR_A) unspaced"),
            ("(ERR_A) unspaced".into(), None)
        );
        assert_eq!(r("plain words"), ("plain words".into(), None));
        assert_eq!(
            r("f: error: no parentheses"),
            ("f: error: no parentheses".into(), None)
        );
        assert_eq!(r(""), ("".into(), None));
    }
}
