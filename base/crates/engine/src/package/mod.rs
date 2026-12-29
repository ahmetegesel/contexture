//! The package pieces of ctx: the verbs of ctx package (list, catalog, info, and the install
//! and uninstall handoff), the package overlay installer and uninstaller they run in process,
//! the driver package run those share, and the package manifest reader ctx _package answers
//! through. Each answers the shell file it replaced (the engine's package verbs,
//! package-install, package-uninstall, config-lib's driver run, package_file_parse) byte for
//! byte: its arguments, environment, lines, and exit codes.
//!
//!   install `<package-root>`                     the installer (CTX_PACKAGE_AS, CTX_PACKAGE_OLD,
//!                                              CTX_PACKAGE_DRIVER_CONFIG, CTX_PACKAGE_TTY)
//!   uninstall <package-root|package-name>      the uninstaller (CTX_PACKAGE_DATA, CTX_PACKAGE_OLD)
//!
//! Each is handed the workspace root ctx serves, so neither looks for one (the shell files'
//! fallback from a package path or the working folder, for a caller without CTX_ROOT, is gone
//! with them).
//!
//! A hangup, interrupt, or termination is taken by one signal thread: it notes the first and
//! stops the held child's process group (TERM, then KILL after 10 s), and the run acts on it
//! where the shell's trap ran, between its steps; an unwind ignores further signals.

mod authoring;
mod cache;
mod decls;
mod driver;
mod git;
mod guide;
mod install;
pub mod manifest;
pub(crate) mod needs;
mod rhythm_records;
mod settle;
mod source;
pub(crate) mod uninstall;
pub(crate) mod verbs;

use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering::SeqCst};
use std::sync::{Mutex, Once};

use crate::stream::Output;
use ctx_storage::sys::{lstat, os_bytes, path_of, q, remove_scratch, remove_tree, status_rc};

/// Why a step stopped: a signal the run now acts on, or an exit whose line is printed.
pub(crate) enum Stop {
    Sig(i32),
    Exit(i32),
}

pub(crate) type S<T> = Result<T, Stop>;

/// One stderr line under the label.
pub(crate) fn say(label: &[u8], msg: &[u8], sink: &mut Output) {
    sink.err(&q(&[label, b": ", msg, b"\n"]));
}

/// The line printed, then the exit it ends the run with.
pub(crate) fn die(label: &[u8], rc: i32, msg: &[u8], sink: &mut Output) -> Stop {
    say(label, msg, sink);
    Stop::Exit(rc)
}

/// What the run leaves to remove however it ends (the shell's EXIT trap): its scratch, and the
/// driver run's folder unless the run keeps it for the next one.
struct Clean {
    scratch: Vec<u8>,
    run: Vec<u8>,
    keep: bool,
}

static CLEAN: Mutex<Clean> = Mutex::new(Clean {
    scratch: Vec::new(),
    run: Vec::new(),
    keep: false,
});

fn clean() -> std::sync::MutexGuard<'static, Clean> {
    CLEAN.lock().unwrap_or_else(|e| e.into_inner())
}

/// Whether a reinstall runs under ctx migrate's format 0 step: its install and uninstall calls
/// skip the extension's and its modules' hooks, and an unmet need answers rc 3 so the migration
/// can leave that extension uninstalled with its data kept.
pub(crate) fn migrating() -> bool {
    ctx_storage::sys::env_bytes("CTX_MIGRATE_REINSTALL") == b"1"
}

pub(crate) fn hold_scratch(p: &[u8]) {
    clean().scratch = p.to_vec();
}

pub(crate) fn hold_run(p: &[u8]) {
    clean().run = p.to_vec();
}

pub(crate) fn keep_run(keep: bool) {
    clean().keep = keep;
}

pub(crate) fn cleanup() {
    let mut c = clean();
    if !c.scratch.is_empty() {
        remove_scratch(&c.scratch);
        c.scratch.clear();
    }
    if !c.run.is_empty() && !c.keep {
        remove_tree(&c.run);
        c.run.clear();
    }
}

/// An answer on stdout. A broken pipe ends the run by SIGPIPE once its scratch is removed, as
/// the shell's write ended it, unless the caller ignored or blocked the signal; any other
/// refused write is passed over, as the shell's printf was.
pub(crate) fn answer(b: &[u8], sink: &mut Output) -> i32 {
    if let Err(e) = sink.out_checked(b) {
        if e.kind() == std::io::ErrorKind::BrokenPipe && ctx_storage::entry::pipe_kills() {
            cleanup();
            sink.die_broken_pipe();
        }
    }
    0
}

static PENDING: AtomicI32 = AtomicI32::new(0);
static IGNORE: AtomicBool = AtomicBool::new(false);
static GROUP: AtomicI32 = AtomicI32::new(0);
static TRAPS: Once = Once::new();

const TERM: i32 = 15;
const KILL: i32 = 9;

/// The first hangup, interrupt, or termination noted and the held child's group stopped,
/// TERM then KILL after 10 s; the run acts on it at its next step. A signal during an unwind,
/// or after the first, changes nothing.
fn on_signal(code: i32) {
    if IGNORE.load(SeqCst) || PENDING.load(SeqCst) != 0 {
        return;
    }
    PENDING.store(code, SeqCst);
    let g = GROUP.load(SeqCst);
    if g <= 0 {
        return;
    }
    ctx_storage::sys::kill_group(g, TERM);
    for _ in 0..100 {
        if GROUP.load(SeqCst) != g {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    if GROUP.load(SeqCst) == g {
        ctx_storage::sys::kill_group(g, KILL);
    }
}

/// The signal thread started once, with SIGPIPE ignored in process, the configuration writer
/// and the composer embedded (neither takes a signal of its own while the run holds them).
pub(crate) fn traps() {
    TRAPS.call_once(|| {
        ctx_storage::sys::ignore_sigpipe();
        crate::config::embed();
        ctx_storage::sys::signal_loop(on_signal);
    });
}

/// trap '' HUP INT TERM: from here the run ignores every signal.
pub(crate) fn ignore_signals() {
    IGNORE.store(true, SeqCst);
}

/// The signal the run has not yet acted on.
pub(crate) fn pending() -> Option<i32> {
    match PENDING.load(SeqCst) {
        0 => None,
        _ if IGNORE.load(SeqCst) => None,
        c => Some(c),
    }
}

/// A step boundary, where the shell ran a trap that arrived during the step before it.
pub(crate) fn check() -> S<()> {
    match pending() {
        Some(c) => Err(Stop::Sig(c)),
        None => Ok(()),
    }
}

/// The internal test stop: when CTX_PACKAGE_TEST_STOP names this point the run holds until
/// 120 s after it began on the wall clock, whatever a sleep stretches to, until a test kills
/// it; no output, no file, and unset leaves the run unchanged.
pub(crate) fn test_stop(point: &[u8]) {
    if ctx_storage::sys::env_bytes("CTX_PACKAGE_TEST_STOP").as_slice() != point {
        return;
    }
    ctx_storage::sys::hold_by_clock(
        ctx_storage::TEST_STOP_HOLD,
        std::time::Instant::now,
        std::thread::sleep,
    );
}

/// The one place the piece starts a process: an extension's part, a storage core tool, or the
/// behavior test, each through the start's child state.
fn spawn(c: &mut Command) -> std::io::Result<Child> {
    ctx_storage::entry::child(c);
    c.spawn()
}

/// The shell's status for a program its exec could not start.
fn exec_rc(e: &std::io::Error) -> i32 {
    if e.kind() == std::io::ErrorKind::NotFound {
        127
    } else {
        126
    }
}

const ENOEXEC: i32 = 8;

/// A part's two command forms, or the line its interpreter is found nowhere answers.
pub(crate) enum Part {
    Forms(Box<(Command, Command)>),
    Missing(Vec<u8>),
}

impl From<(Command, Command)> for Part {
    fn from(forms: (Command, Command)) -> Part {
        Part::Forms(Box::new(forms))
    }
}

/// The program the shell's `[ ! -x "$f" ] || exec "$f"; exec sh "$f"` runs: the file itself
/// when executable (a file of no executable format read by sh, as the shell's exec read it),
/// else sh with the file; sh alone for a module part hook, as the shell ran it. The setup gives
/// both forms one environment. On Windows the file runs by its own first line's rules.
pub(crate) fn part_command(file: &[u8], sh_only: bool, setup: &dyn Fn(&mut Command)) -> Part {
    #[cfg(unix)]
    {
        let sh = || {
            let mut c = Command::new("sh");
            c.arg(path_of(file));
            setup(&mut c);
            c
        };
        if sh_only || !ctx_storage::sys::searchable(file) {
            return Part::Forms(Box::new((sh(), sh())));
        }
        let mut direct = Command::new(path_of(file));
        setup(&mut direct);
        Part::Forms(Box::new((direct, sh())))
    }
    #[cfg(windows)]
    {
        let sh = || -> Option<Command> {
            let f = ctx_storage::sys::which(b"sh")?;
            let mut c = Command::new(path_of(&f.path));
            if let Some(root) = &f.root {
                ctx_storage::sys::child_path(&mut c, root);
            }
            c.arg(path_of(file));
            Some(c)
        };
        let pair = if sh_only {
            match (sh(), sh()) {
                (Some(a), Some(b)) => Ok((a, b)),
                _ => Err(b"sh".to_vec()),
            }
        } else {
            match (
                ctx_storage::sys::program(file),
                ctx_storage::sys::program(file),
            ) {
                (Ok(a), Ok(b)) => Ok((a, b)),
                (Err(name), _) | (_, Err(name)) => Err(name),
            }
        };
        match pair {
            Ok((mut a, mut b)) => {
                setup(&mut a);
                setup(&mut b);
                Part::Forms(Box::new((a, b)))
            }
            Err(name) => Part::Missing(ctx_storage::sys::missing_interpreter(file, &name)),
        }
    }
    #[cfg(not(any(unix, windows)))]
    {
        let sh = || {
            let mut c = Command::new("sh");
            c.arg(path_of(file));
            setup(&mut c);
            c
        };
        Part::Forms(Box::new((sh(), sh())))
    }
}

/// The part a declared package probe names: a path relative to the package root, or a bare
/// program on the PATH.
pub(crate) fn probe_part(pkg: &[u8], program: &[u8], setup: &dyn Fn(&mut Command)) -> Part {
    if program.contains(&b'/') {
        return part_command(&q(&[pkg, b"/", program]), false, setup);
    }
    let make = || -> Option<Command> {
        #[cfg(not(windows))]
        let mut c = Command::new(path_of(program));
        #[cfg(windows)]
        let mut c = {
            let f = ctx_storage::sys::which(program)?;
            let mut c = Command::new(path_of(&f.path));
            if let Some(root) = &f.root {
                ctx_storage::sys::child_path(&mut c, root);
            }
            c
        };
        setup(&mut c);
        Some(c)
    };
    match (make(), make()) {
        (Some(a), Some(b)) => Part::Forms(Box::new((a, b))),
        _ => Part::Missing(q(&[program, b": program not found on the PATH"])),
    }
}

/// A foreground child, its exit code: the first form, the second when the first has no
/// executable format.
pub(crate) fn foreground(part: Part, stdin_null: bool, sink: &mut Output) -> i32 {
    let (mut a, mut b) = match part {
        Part::Missing(line) => {
            say(b"ctx", &line, sink);
            return 127;
        }
        Part::Forms(forms) => *forms,
    };
    for c in [&mut a, &mut b] {
        if stdin_null {
            c.stdin(Stdio::null());
        }
    }
    let child = match spawn(&mut a) {
        Err(e) if e.raw_os_error() == Some(ENOEXEC) => spawn(&mut b),
        r => r,
    };
    match child {
        Ok(mut ch) => ch.wait().map(status_rc).unwrap_or(2),
        Err(e) => exec_rc(&e),
    }
}

/// A foreground child with stdin the null device and both streams into one file (the readiness
/// probe's capture), its exit code: the first form, the second when the first has no
/// executable format.
pub(crate) fn captured(part: Part, file: &std::fs::File, sink: &mut Output) -> i32 {
    let (mut a, mut b) = match part {
        Part::Missing(line) => {
            say(b"ctx", &line, sink);
            return 127;
        }
        Part::Forms(forms) => *forms,
    };
    let streams = |c: &mut Command| -> Option<()> {
        let (o, e) = (file.try_clone().ok()?, file.try_clone().ok()?);
        c.stdin(Stdio::null()).stdout(o).stderr(e);
        Some(())
    };
    if streams(&mut a).is_none() {
        return 2;
    }
    let child = match spawn(&mut a) {
        Err(e) if e.raw_os_error() == Some(ENOEXEC) => match streams(&mut b) {
            Some(()) => spawn(&mut b),
            None => return 2,
        },
        r => r,
    };
    match child {
        Ok(mut ch) => ch.wait().map(status_rc).unwrap_or(2),
        Err(e) => exec_rc(&e),
    }
}

/// A storage core tool's answer: its exit code and its stdout; none when it cannot start.
pub(crate) fn answer_of(c: &mut Command) -> Option<(i32, Vec<u8>)> {
    c.stdout(Stdio::piped());
    let o = spawn(c).ok()?.wait_with_output().ok()?;
    Some((status_rc(o.status), o.stdout))
}

/// Where a held child's output goes: two files, or one file taking both streams.
pub(crate) enum Out<'a> {
    Files(&'a [u8], &'a [u8]),
    Both(&'a [u8]),
    Null(&'a [u8]),
}

fn create(p: &[u8]) -> Option<std::fs::File> {
    std::fs::File::create(path_of(p)).ok()
}

/// A held step: the child started in a process group of its own with stdin the null device,
/// its group noted in the note folder (the driver run's, else the scratch) while it runs, and
/// waited for; a signal that arrived meanwhile stops it and is answered instead of its status.
pub(crate) fn held(part: impl Into<Part>, out: Out<'_>, note: &[u8], sink: &mut Output) -> S<i32> {
    let (mut a, mut b) = match part.into() {
        Part::Missing(line) => {
            say(b"ctx", &line, sink);
            return Ok(127);
        }
        Part::Forms(forms) => *forms,
    };
    let streams = |c: &mut Command| -> Option<()> {
        let (o, e): (Stdio, Stdio) = match out {
            Out::Files(o, e) => (create(o)?.into(), create(e)?.into()),
            Out::Both(f) => {
                let x = create(f)?;
                let y = x.try_clone().ok()?;
                (x.into(), y.into())
            }
            Out::Null(e) => (Stdio::null(), create(e)?.into()),
        };
        c.stdin(Stdio::null()).stdout(o).stderr(e);
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            c.process_group(0);
        }
        Some(())
    };
    if streams(&mut a).is_none() {
        return Ok(2);
    }
    let child = match spawn(&mut a) {
        Err(x) if x.raw_os_error() == Some(ENOEXEC) => match streams(&mut b) {
            Some(()) => spawn(&mut b),
            None => return Ok(2),
        },
        r => r,
    };
    let mut child = match child {
        Ok(c) => c,
        Err(x) => return Ok(exec_rc(&x)),
    };
    let pid = child.id() as i32;
    let noted = q(&[note, b"/held"]);
    GROUP.store(pid, SeqCst);
    crate::children::note(note, pid);
    let rc = child.wait().map(status_rc).unwrap_or(2);
    GROUP.store(0, SeqCst);
    let _ = std::fs::remove_file(path_of(&noted));
    if let Some(sig) = pending() {
        std::thread::sleep(std::time::Duration::from_millis(200));
        ctx_storage::sys::kill_group(pid, KILL);
        return Err(Stop::Sig(sig));
    }
    Ok(rc)
}

/// The variables of the engine's own runs and of the other hook kinds that no package hook,
/// module part hook, or readiness probe holds: the drawer a caller named, a point hook's point
/// and scratch, a driver hook's own, and the private answers of ctx package.
pub(crate) const NOT_A_PACKAGE_HOOKS: &[&str] = &[
    "CTX_DIR",
    "CTX_HOOK_POINT",
    "CTX_SCRATCH_ROOT",
    "CTX_DRIVER",
    "CTX_DRIVER_DIRECTION",
    "CTX_DRIVER_OLD_COPY",
    "CTX_DRIVER_BACKUP",
    "CTX_PACKAGE_AS",
    "CTX_PACKAGE_DATA",
    "CTX_PACKAGE_OLD",
    "CTX_PACKAGE_DRIVER_CONFIG",
    "CTX_PACKAGE_PIN",
    "CTX_PACKAGE_QUIET",
    "CTX_PLATFORM",
    "CTX_EXTENSION_INSTALL",
];

/// Whether one environment key names a storage variable: CTX_STORAGE_ followed only by ASCII
/// letters, digits, or underscores.
pub(crate) fn storage_var_key(k: &[u8]) -> bool {
    k.strip_prefix(b"CTX_STORAGE_")
        .is_some_and(|r| r.iter().all(|&b| b.is_ascii_alphanumeric() || b == b'_'))
}

/// The storage variable names among the given environment keys, sorted and unique.
pub(crate) fn storage_var_names<'a>(keys: impl Iterator<Item = &'a [u8]>) -> Vec<Vec<u8>> {
    let mut v: Vec<Vec<u8>> = keys
        .filter(|k| storage_var_key(k))
        .map(<[u8]>::to_vec)
        .collect();
    v.sort();
    v.dedup();
    v
}

/// The environment names a pattern `CTX_STORAGE_[A-Za-z0-9_]*` matches, sorted.
pub(crate) fn storage_vars() -> Vec<Vec<u8>> {
    let keys: Vec<Vec<u8>> = std::env::vars_os().map(|(k, _)| os_bytes(&k)).collect();
    storage_var_names(keys.iter().map(Vec::as_slice))
}

/// The refusal line when the environment sets storage variable names, already joined for the
/// answer; None when it sets none.
pub(crate) fn storage_env_refusal(names: &[u8]) -> Option<Vec<u8>> {
    (!names.is_empty()).then(|| {
        q(&[
            b"the environment sets ",
            names,
            b"; a storage variable can point a driver elsewhere, so unset it and run again",
        ])
    })
}

/// ls -ld's permission column without its type letter, the link's own when the path is one.
pub(crate) fn mode_of(p: &[u8]) -> Option<Vec<u8>> {
    let m = lstat(p)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let b = m.permissions().mode();
        let bit = |mask: u32, c: u8| if b & mask != 0 { c } else { b'-' };
        let special = |x: u32, s: u32, on: u8, off: u8| match (b & x != 0, b & s != 0) {
            (true, true) => on,
            (false, true) => off,
            (true, false) => b'x',
            (false, false) => b'-',
        };
        Some(vec![
            bit(0o400, b'r'),
            bit(0o200, b'w'),
            special(0o100, 0o4000, b's', b'S'),
            bit(0o040, b'r'),
            bit(0o020, b'w'),
            special(0o010, 0o2000, b's', b'S'),
            bit(0o004, b'r'),
            bit(0o002, b'w'),
            special(0o001, 0o1000, b't', b'T'),
        ])
    }
    #[cfg(not(unix))]
    {
        Some(if m.permissions().readonly() {
            b"r--r--r--".to_vec()
        } else {
            b"rw-rw-rw-".to_vec()
        })
    }
}

/// cksum < <file>, as '<crc>:<size>'.
pub(crate) fn cksum_of(p: &[u8]) -> Option<Vec<u8>> {
    let b = std::fs::read(path_of(p)).ok()?;
    let (crc, n) = crate::compose::posix_cksum(&b);
    Some(format!("{crc}:{n}").into_bytes())
}

/// The install record's reader, the leaf's one definition.
pub(crate) use crate::install_state::{rec_file, Rec};

/// awk '$1 == "<k>" && NF == 2 { print $2; exit }' over the lines.
pub(crate) fn first2(lines: &[Rec], k: &[u8]) -> Vec<u8> {
    lines
        .iter()
        .find(|r| r.f.len() == 2 && r.f[0] == k)
        .map(|r| r.f[1].clone())
        .unwrap_or_default()
}

/// A kept origin's package and its module line's original name for the namespace: the
/// package's first line and the first module line naming the namespace.
pub(crate) fn origin(lines: &[Rec], ns: &[u8]) -> (Vec<u8>, Vec<u8>) {
    let m = lines
        .iter()
        .find(|r| r.f.len() == 3 && r.f[0] == b"module" && r.f[1] == ns)
        .map(|r| r.f[2].clone())
        .unwrap_or_default();
    (first2(lines, b"package"), m)
}

/// The key count's words for a line: '1 key', 'N keys', 'key count unknown'.
pub(crate) fn keys_text(n: &[u8]) -> Vec<u8> {
    match n {
        b"unknown" => b"key count unknown".to_vec(),
        b"1" => b"1 key".to_vec(),
        _ => q(&[n, b" keys"]),
    }
}

/// The entries a glob `<dir>/*` lists: no hidden name, in byte order.
pub(crate) fn listed(dir: &[u8]) -> Vec<Vec<u8>> {
    let mut v: Vec<Vec<u8>> = ctx_storage::sys::names(dir)
        .unwrap_or_default()
        .into_iter()
        .filter(|n| n.first() != Some(&b'.'))
        .collect();
    v.sort();
    v
}

/// The entries a glob `<dir>/*`, then `.[!.]*`, then `..?*` lists, each run sorted.
pub(crate) fn every_entry(dir: &[u8]) -> Vec<Vec<u8>> {
    let mut names = ctx_storage::sys::names(dir).unwrap_or_default();
    names.sort();
    let plain = names.iter().filter(|n| n.first() != Some(&b'.'));
    let dot = names
        .iter()
        .filter(|n| n.first() == Some(&b'.') && n.get(1).is_some_and(|&c| c != b'.'));
    let dots = names.iter().filter(|n| n.starts_with(b"..") && n.len() > 2);
    plain.chain(dot).chain(dots).cloned().collect()
}

/// The state folder's records, the leaf's one definition.
pub(crate) use crate::install_state::state_records;

#[cfg(test)]
mod tests {
    use super::{storage_env_refusal, storage_var_key, storage_var_names};

    #[test]
    fn the_storage_variable_names_select_ctx_storage_keys_and_refuse_them_by_name() {
        assert!(storage_var_key(b"CTX_STORAGE_DRIVER"));
        assert!(storage_var_key(b"CTX_STORAGE_MOVE"));
        assert!(!storage_var_key(b"CTX_STORAGE"));
        assert!(!storage_var_key(b"CTX_ROOT"));
        assert!(!storage_var_key(b"CTX_STORAGE_DRIVER-X"));
        let keys: [&[u8]; 5] = [
            b"CTX_STORAGE_MOVE",
            b"CTX_ROOT",
            b"CTX_STORAGE_DRIVER",
            b"CTX_STORAGE_DRIVER",
            b"CTX_STORAGE_OTHER",
        ];
        assert_eq!(
            storage_var_names(keys.into_iter()),
            vec![
                b"CTX_STORAGE_DRIVER".to_vec(),
                b"CTX_STORAGE_MOVE".to_vec(),
                b"CTX_STORAGE_OTHER".to_vec(),
            ]
        );
        assert_eq!(
            storage_env_refusal(b"CTX_STORAGE_DRIVER"),
            Some(
                b"the environment sets CTX_STORAGE_DRIVER; a storage variable can point a driver elsewhere, so unset it and run again"
                    .to_vec()
            )
        );
        assert_eq!(storage_env_refusal(b""), None);
    }
}
