//! driver-resolver: the storage core's driver resolver, answering the shell resolver's calling
//! convention byte for byte. It finds the drawer, takes the configured driver's name, and
//! either answers its own commands (resolve, capability, modes, check, require, has, and the
//! storage moving freeze's move-freeze, move-release, move-state) or dispatches one function to
//! the driver after its gates in order: help mode, the freeze, the override rule, the key and
//! value gate with its staging, the freeze again over the staged payload, resolution, the
//! handshake, then the exec of the driver with the staged payload as its stdin.
//!
//! Exit codes: 0 success; 1 an argument or semantic refusal (ERR_INVALID_ARGUMENT), and has's
//! silent miss; 2 a storage, driver, or protocol refusal; 129, 130, 143 a hangup, interrupt, or
//! termination while staging or in move-freeze; on dispatch, the driver's own.

mod card;
mod door;
mod freeze;
mod gate;
pub mod record;

pub use freeze::{declared_namespaces, drain_namespaces, freeze_drain, DrainFail};

use std::ffi::OsString;
use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::sync::{Mutex, MutexGuard, Once};
use std::time::Duration;

use crate::flags;
use crate::sys::{
    cat, env_bytes, is_dir, is_file, os_bytes, path_of, placed, q, searchable, shell_pwd,
    status_rc, stdout_writer,
};
pub(crate) use crate::sys::{logical, self_path};

pub(crate) const INVALID: &str = "ERR_INVALID_ARGUMENT";
pub(crate) const READ: &str = "ERR_STORAGE_READ";
pub(crate) const WRITE: &str = "ERR_STORAGE_WRITE";
pub(crate) const LOCKED: &str = "ERR_STORAGE_LOCKED";
pub(crate) const NOT_FOUND: &str = "ERR_ENTITY_NOT_FOUND";

const ENOEXEC: i32 = 8;

const USAGE: &[u8] = b"usage: driver-resolver [options] [command] [args...]
commands:
  resolve [name]                    print resolved driver executable path
  capability [name]                 validate capability handshake and print capabilities
  check [name]                      verify resolution and capabilities
  require <capability>...           rc 0 when the driver declares every one, rc 2 naming the missing
  has <capability>                  rc 0 declared, rc 1 not declared, no message
  modes [name]                      the search mode registry: one name TAB description line per mode
  exec <subsystem>.<method> [args]  dispatch call to active driver (stdin passes through)
  <subsystem>.<method> [args]       direct dispatch form
  move-freeze <pid> <target>        freeze every write but the move's own, once the writes in flight drain
  move-release <pid>                end the freeze the named holder took
  move-state                        free, held <target>, or stale <target>
  move-list <namespace>             the raw driver listing the move engine checks before a move
options:
  --driver=<name>, -d <name>        read through another driver; writes go through the configured one
";

/// What a hangup, interrupt, or termination cleans up: armed once the call stages a payload or
/// takes the freeze (the shell's traps), the staged file, the child in flight (a handshake's
/// driver call or the take's drain probe) with the handshake's scratch file, and the take's own
/// marker. Every field here is created and registered while HELD is held, and on_signal holds
/// the same lock across release_held and exit_now, so a signal finds each object either whole
/// and registered or not yet created.
struct Held {
    armed: bool,
    stage: Option<Vec<u8>>,
    child: i32,
    errf: Option<Vec<u8>>,
    marker: Option<Vec<u8>>,
}

static HELD: Mutex<Held> = Mutex::new(Held {
    armed: false,
    stage: None,
    child: 0,
    errf: None,
    marker: None,
});
static TRAPS: Once = Once::new();

fn held() -> MutexGuard<'static, Held> {
    crate::lock::held(&HELD)
}

fn release_held(h: &mut Held) {
    if h.child > 0 {
        crate::sys::stop_child(h.child);
        h.child = 0;
    }
    if let Some(f) = h.errf.take() {
        let _ = std::fs::remove_file(path_of(&f));
    }
    if let Some(s) = h.stage.take() {
        let _ = std::fs::remove_file(path_of(&s));
    }
    if let Some(m) = h.marker.take() {
        crate::sys::remove_tree(&m);
    }
}

fn on_signal(code: i32) -> ! {
    let mut h = held();
    if !h.armed {
        crate::sys::die_by(code - 128);
    }
    release_held(&mut h);
    crate::sys::exit_now(code)
}

/// The traps set: from here a hangup, interrupt, or termination cleans up and exits 129, 130,
/// or 143.
fn arm() {
    TRAPS.call_once(|| crate::sys::on_signals(on_signal));
    held().armed = true;
}

/// A child started and marked as the one in flight under one hold of HELD, so a signal that
/// arrives as it starts finds it (the shell's $! names the child from its fork).
fn start(c: &mut Command) -> std::io::Result<std::process::Child> {
    let mut h = held();
    let child = c.spawn()?;
    h.child = child.id() as i32;
    Ok(child)
}

/// The child in flight has ended and been reaped.
fn ended() {
    held().child = 0;
}

/// The call ends: what it holds given back (the shell's EXIT trap and move_abort), then rc.
fn bail(code: i32) -> ! {
    release_held(&mut held());
    std::process::exit(code)
}

/// One stderr line.
fn err_line(line: &[u8]) {
    let _ = std::io::stderr().write_all(&cat(line, b"\n"));
}

/// The answer on stdout; an output that refuses it refuses the call rc 2.
fn out(b: &[u8]) {
    let ok = stdout_writer()
        .and_then(|mut w| w.write_all(b).and_then(|_| w.flush()))
        .is_ok();
    if !ok {
        err_line(b"driver-resolver: ERROR: the answer cannot be written (ERR_STORAGE_WRITE)");
        bail(2);
    }
}

/// The exit code a shell gives a command it cannot run: 127 not found, else 126.
fn spawn_rc(e: &std::io::Error) -> i32 {
    if e.kind() == std::io::ErrorKind::NotFound {
        127
    } else {
        126
    }
}

/// The line a shell prints for a command it cannot run, its script and line number aside:
/// <resolver>: <path>: <reason>.
fn spawn_line(me: &[u8], path: &[u8], e: &std::io::Error) -> Vec<u8> {
    let text = e.to_string();
    let why = if is_dir(path) {
        "is a directory"
    } else {
        text.split(" (os error").next().unwrap_or_default()
    };
    q(&[me, b": ", path, b": ", why.as_bytes()])
}

/// The resolver's state for one call.
pub(crate) struct Res {
    /// the drawer (CTX_DIR as found)
    ctx: Vec<u8>,
    /// the resolver's own file ($0), whose time a cached verdict must pass
    me: Vec<u8>,
    /// the shell's working folder at the start
    pwd: Vec<u8>,
    /// variables a started driver sees with a value of the resolver's (CTX_DIR always, the
    /// walked drawer the resolver validated; the take's workspace and folder)
    env: Vec<(Vec<u8>, Vec<u8>)>,
    cli: Vec<u8>,
    target: Vec<u8>,
    method: Vec<u8>,
    /// move-list: the move engine's store.list dispatch reads the driver's raw listing while
    /// store.list itself filters at the door
    raw_list: bool,
    mark: Vec<u8>,
    /// the freeze drain's wait, handed in by the resolver entry
    wait: Duration,
    mv: freeze::Marker,
    source_pass: bool,
    decl: gate::Decl,
    staged: gate::Staged,
    /// the front-door admission this call carries: strict for module data programs and plain
    /// store paths, RecordPath for the shared logic's record path
    admission: gate::Admission,
    /// a batch's raw stdin bytes read once at the entry
    input: Option<Vec<u8>>,
}

impl Res {
    /// A command for a driver: the file itself, or sh reading it as a script when the file is
    /// no binary and has no #! line (a shell runs such a file so); on Windows the file's own
    /// first line picks the program, the Git for Windows root first.
    fn command(&self, prog: &[u8], args: &[&[u8]], as_script: bool) -> Result<Command, Vec<u8>> {
        #[cfg(unix)]
        let mut c = if as_script {
            let mut c = Command::new("/bin/sh");
            c.arg(path_of(prog));
            c
        } else {
            Command::new(path_of(prog))
        };
        #[cfg(windows)]
        let mut c = if as_script {
            let Some(sh) = crate::sys::which(b"sh") else {
                return Err(b"sh".to_vec());
            };
            let mut c = Command::new(path_of(&sh.path));
            if let Some(root) = &sh.root {
                crate::sys::child_path(&mut c, root);
            }
            c.arg(path_of(prog));
            c
        } else {
            crate::sys::program(prog)?
        };
        #[cfg(not(any(unix, windows)))]
        let mut c = Command::new(path_of(prog));
        c.args(args.iter().map(|a| path_of(a).into_os_string()));
        for (k, v) in &self.env {
            c.env(path_of(k), path_of(v));
        }
        crate::entry::child(&mut c);
        Ok(c)
    }

    /// The answer for a part whose interpreter is found nowhere: the line and 127, into the
    /// given stderr file or this process's own.
    fn missing(&self, path: &[u8], name: &[u8], errf: Option<&std::fs::File>) -> (i32, Vec<u8>) {
        let line = q(&[
            b"ctx: ",
            &crate::sys::missing_interpreter(path, name),
            b"\n",
        ]);
        match errf {
            Some(mut f) => {
                let _ = f.write_all(&line);
            }
            None => {
                let _ = std::io::stderr().write_all(&line);
            }
        }
        (127, Vec::new())
    }

    /// One driver invocation capturing its standard output and standard error; the staged
    /// payload (when any) is this call's input bytes.
    pub(super) fn run_driver(
        &self,
        path: &[u8],
        args: &[&[u8]],
        input: Option<&[u8]>,
    ) -> (i32, Vec<u8>, Vec<u8>) {
        let build = |script: bool| self.command(path, args, script);
        let c = match build(false) {
            Ok(c) => c,
            Err(name) => {
                let line = q(&[
                    b"ctx: ",
                    &crate::sys::missing_interpreter(path, &name),
                    b"\n",
                ]);
                return (127, Vec::new(), line);
            }
        };
        let finish = |mut c: Command| -> std::io::Result<std::process::Output> {
            c.stdin(if input.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
            let mut child = start(&mut c)?;
            if let (Some(inp), Some(mut s)) = (input, child.stdin.take()) {
                let _ = s.write_all(inp);
            }
            let out = child.wait_with_output();
            ended();
            out
        };
        let r = match finish(c) {
            Err(e) if e.raw_os_error() == Some(ENOEXEC) => match build(true) {
                Ok(c) => finish(c),
                Err(name) => {
                    let line = q(&[
                        b"ctx: ",
                        &crate::sys::missing_interpreter(path, &name),
                        b"\n",
                    ]);
                    return (127, Vec::new(), line);
                }
            },
            r => r,
        };
        match r {
            Ok(o) => (status_rc(o.status), o.stdout, o.stderr),
            Err(e) => (
                spawn_rc(&e),
                Vec::new(),
                q(&[&spawn_line(&self.me, path, &e), b"\n"]),
            ),
        }
    }

    /// `<driver> capability` from /dev/null, its stderr to the file given (else nowhere): the
    /// exit code and the card as $(...) captures it; a driver that cannot be run answers the
    /// shell's exit code, its line written to the file given. The call is the child in flight,
    /// so a signal while the gate holds a stage ends it with the resolver.
    fn capture(&self, path: &[u8], errf: Option<&std::fs::File>) -> (i32, Vec<u8>) {
        let run = |c: &mut Command| {
            c.stdin(Stdio::null()).stdout(Stdio::piped());
            c.stderr(match errf.and_then(|f| f.try_clone().ok()) {
                Some(f) => Stdio::from(f),
                None => Stdio::null(),
            });
            let out = start(c)?.wait_with_output();
            ended();
            out
        };
        let mut first = match self.command(path, &[b"capability"], false) {
            Ok(c) => c,
            Err(name) => return self.missing(path, &name, errf),
        };
        let r = match run(&mut first) {
            Err(e) if e.raw_os_error() == Some(ENOEXEC) => {
                match self.command(path, &[b"capability"], true) {
                    Ok(mut c) => run(&mut c),
                    Err(name) => return self.missing(path, &name, errf),
                }
            }
            r => r,
        };
        match r {
            Ok(o) => {
                let mut card = o.stdout;
                card.retain(|&c| c != 0);
                (status_rc(o.status), card::strip_nl(card))
            }
            Err(e) => {
                if let Some(mut f) = errf {
                    let _ = f.write_all(&cat(&spawn_line(&self.me, path, &e), b"\n"));
                }
                (spawn_rc(&e), Vec::new())
            }
        }
    }

    /// One drain probe: `<source driver> storage.healths <ns>...` from /dev/null, its plain
    /// facts answer into the probe file for every asked namespace in one call, its stderr
    /// nowhere; the take's signal handler stops it.
    fn probe(&self, src: &[u8], names: &[Vec<u8>], answer: std::fs::File) -> i32 {
        let spawn = |mut c: Command| -> std::io::Result<std::process::Child> {
            c.stdin(Stdio::null()).stderr(Stdio::null());
            c.stdout(
                answer
                    .try_clone()
                    .map(Stdio::from)
                    .unwrap_or_else(|_| Stdio::null()),
            );
            start(&mut c)
        };
        let mut argv: Vec<&[u8]> = Vec::with_capacity(names.len() + 1);
        argv.push(b"storage.healths");
        argv.extend(names.iter().map(Vec::as_slice));
        let first = match self.command(src, &argv, false) {
            Ok(c) => c,
            Err(name) => {
                self.missing(src, &name, None);
                return 127;
            }
        };
        let child = match spawn(first) {
            Err(e) if e.raw_os_error() == Some(ENOEXEC) => match self.command(src, &argv, true) {
                Ok(c) => spawn(c),
                Err(name) => {
                    self.missing(src, &name, None);
                    return 127;
                }
            },
            r => r,
        };
        let mut child = match child {
            Ok(c) => c,
            Err(e) => return spawn_rc(&e),
        };
        let rc = child.wait().map(status_rc).unwrap_or(1);
        ended();
        rc
    }

    /// exec "$DRIVER_PATH" "$METHOD" "$@": the driver takes the process over, run by its full
    /// path beside the working folder as the shell's exec builtin runs a relative one (its
    /// argument zero kept as given).
    #[cfg(unix)]
    fn exec(&self, path: &[u8], a: &[Vec<u8>]) -> ! {
        use std::os::unix::process::CommandExt;
        let args: Vec<&[u8]> = std::iter::once(self.method.as_slice())
            .chain(a.iter().map(|x| x.as_slice()))
            .collect();
        let full = if crate::sys::root_len(path) > 0 {
            path.to_vec()
        } else {
            let rel = path.strip_prefix(b"./").unwrap_or(path);
            if self.pwd.ends_with(b"/") {
                cat(&self.pwd, rel)
            } else {
                q(&[&self.pwd, b"/", rel])
            }
        };
        let mut e = match self.command(&full, &args, false) {
            Ok(mut c) => c.arg0(path_of(path)).exec(),
            Err(name) => {
                err_line(&q(&[
                    b"ctx: ",
                    &crate::sys::missing_interpreter(path, &name),
                ]));
                std::process::exit(127)
            }
        };
        if e.raw_os_error() == Some(ENOEXEC) {
            e = match self.command(&full, &args, true) {
                Ok(mut c) => c.arg0(path_of(path)).exec(),
                Err(name) => {
                    err_line(&q(&[
                        b"ctx: ",
                        &crate::sys::missing_interpreter(path, &name),
                    ]));
                    std::process::exit(127)
                }
            };
        }
        err_line(&spawn_line(&self.me, path, &e));
        std::process::exit(spawn_rc(&e))
    }

    #[cfg(not(unix))]
    fn exec(&self, path: &[u8], a: &[Vec<u8>]) -> ! {
        let args: Vec<&[u8]> = std::iter::once(self.method.as_slice())
            .chain(a.iter().map(|x| x.as_slice()))
            .collect();
        let mut c = match self.command(path, &args, false) {
            Ok(c) => c,
            Err(name) => {
                err_line(&q(&[
                    b"ctx: ",
                    &crate::sys::missing_interpreter(path, &name),
                ]));
                std::process::exit(127)
            }
        };
        match c.status() {
            Ok(s) => std::process::exit(status_rc(s)),
            Err(e) => {
                err_line(&spawn_line(&self.me, path, &e));
                std::process::exit(spawn_rc(&e))
            }
        }
    }

    /// The configured driver's name in its precedence: the override, CTX_STORAGE_DRIVER, the
    /// configuration, else posix.
    fn determine_driver_name(&self) -> Vec<u8> {
        let env = env_bytes("CTX_STORAGE_DRIVER");
        let name = if !self.cli.is_empty() {
            self.cli.clone()
        } else if !env.is_empty() {
            env
        } else {
            crate::conf::driver(&self.ctx).unwrap_or_else(|| b"posix".to_vec())
        };
        card::strip_nl(name)
    }

    /// find_driver_executable: posix in the storage core, then its base mirror copy; any other
    /// name at the extension root, a folder's driver or a single file.
    fn find_driver_executable(&self, name: &[u8]) -> Option<Vec<u8>> {
        if name == b"posix" {
            return [
                placed(&q(&[&self.ctx, b"/storage/drivers/posix/driver"])),
                placed(&q(&[
                    &self.ctx,
                    b"/../base/.contexture/storage/drivers/posix/driver",
                ])),
            ]
            .into_iter()
            .find(|p| is_file(p) && searchable(p));
        }
        let dir = q(&[&self.ctx, b"/extensions/storage/drivers/", name]);
        let inner = placed(&q(&[&dir, b"/driver"]));
        if searchable(&inner) {
            return Some(inner);
        }
        (is_file(&dir) && searchable(&dir)).then_some(dir)
    }

    /// resolve_target_driver: the driver's path, the core posix driver's canonical path when it
    /// is found nowhere; else the refusal printed and its rc.
    fn resolve_target_driver(&self, name: &[u8]) -> Result<Vec<u8>, i32> {
        let name_ok = !name.is_empty()
            && name[0] != b'.'
            && name
                .iter()
                .all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-'));
        if !name_ok {
            err_line(&q(&[b"driver-resolver: ERROR: malformed storage driver name '", name, b"' (letters, digits, dot, underscore, hyphen; not opening with a dot) (ERR_INVALID_ARGUMENT)"]));
            return Err(1);
        }
        if let Some(p) = self.find_driver_executable(name).filter(|p| searchable(p)) {
            return Ok(p);
        }
        if name == b"posix" {
            return Ok(placed(&q(&[&self.ctx, b"/storage/drivers/posix/driver"])));
        }
        err_line(&q(&[b"driver-resolver: ERROR: storage driver '", name, b"' is neither the core posix driver nor an installed driver package (ERR_DRIVER_NOT_FOUND)"]));
        Err(2)
    }

    fn resolved(&self) -> Vec<u8> {
        self.resolve_target_driver(&self.target)
            .unwrap_or_else(|rc| bail(rc))
    }

    /// The dispatch: the gates in order, then the driver takes the process over.
    fn dispatch(&mut self, a: Vec<Vec<u8>>) -> ! {
        self.move_check(&a);
        self.move_override(&a);
        self.kv_gate(&a, self.admission);
        self.move_staged();
        let path = self.resolved();
        if !searchable(&path) {
            err_line(&q(&[
                b"driver-resolver: ERROR: driver '",
                &self.target,
                b"' executable not found at ",
                &path,
                b" (ERR_DRIVER_NOT_FOUND)",
            ]));
            bail(2);
        }
        if self.handshake_at_dispatch(&path, &self.target).is_err() {
            bail(2);
        }
        self.kv_handoff();
        if self.raw_list {
            self.exec(&path, &a);
        }
        match self.method.as_slice() {
            b"store.list" => self.door_list(&path, &a),
            b"store.scan" => self.door_scan(&path, &a),
            b"store.search" => self.door_search(&path, &a),
            b"storage.health" => self.door_health(&path, &a),
            _ => self.exec(&path, &a),
        }
    }
}

/// find_ctx_dir: the shared drawer lookup from the logical working folder, with `CTX_DIR`
/// naming another drawer refused.
fn find_ctx_dir(pwd: &[u8]) -> Result<Vec<u8>, crate::drawer::LookupError> {
    crate::drawer::find(pwd)
}

/// Reads all of standard input for a batch call: the bytes and whether the read completed.
fn read_input() -> (Vec<u8>, bool) {
    let mut bytes = Vec::new();
    let Ok(mut input) = crate::sys::stdin_reader() else {
        return (bytes, false);
    };
    let complete = input.read_to_end(&mut bytes).is_ok();
    (bytes, complete)
}

/// The resolver's entry: its own commands, or one function dispatched to the configured
/// driver after every gate in order.
pub fn main(argv0: &OsString, args: &[OsString]) -> i32 {
    let a: Vec<Vec<u8>> = args.iter().map(|s| os_bytes(s)).collect();
    let op: &[u8] = match a.first() {
        Some(v) => v,
        None => &[],
    };
    let rest_args: &[Vec<u8>] = if a.is_empty() { &[] } else { &a[1..] };
    let me = self_path(argv0);
    let pwd = shell_pwd();
    let ctx = match find_ctx_dir(&pwd).map(card::strip_nl) {
        Ok(ctx) => ctx,
        Err(e) => {
            if op == b"store.batch" {
                let (bytes, _) = read_input();
                crate::count::storage_call(op, rest_args, Some(crate::count::action_lines(&bytes)));
            } else {
                crate::count::storage_call(op, rest_args, None);
            }
            err_line(&q(&[b"driver-resolver: error: ", &e.line()]));
            return e.rc();
        }
    };
    // the driver reads the validated drawer from CTX_DIR, never a walk of its own
    let env = vec![(b"CTX_DIR".to_vec(), ctx.clone())];
    let mut r = Res {
        mark: q(&[&ctx, b"/tmp/locks/storage-moving"]),
        ctx,
        me,
        pwd,
        env,
        cli: Vec::new(),
        target: Vec::new(),
        method: Vec::new(),
        raw_list: false,
        wait: crate::LOCK_WAIT,
        mv: freeze::Marker::default(),
        source_pass: false,
        decl: gate::Decl::default(),
        staged: gate::Staged::default(),
        admission: gate::Admission::Module,
        input: None,
    };
    if op == b"store.batch" {
        r.stage_placeholder();
        let (bytes, complete) = read_input();
        r.clear_placeholder();
        let count = crate::count::action_lines(&bytes);
        if complete {
            r.input = Some(bytes);
        }
        crate::count::storage_call(op, rest_args, Some(count));
    } else {
        crate::count::storage_call(op, rest_args, None);
    }
    let mut i = 0;
    let mut command: Vec<u8> = Vec::new();
    while i < a.len() {
        let w = &a[i];
        i += 1;
        match flags::classify(w) {
            flags::Kind::Flag {
                name: b"driver",
                value: Some(d),
            } => r.cli = d.to_vec(),
            flags::Kind::Flag {
                name: b"help",
                value: None,
            }
            | flags::Kind::Short(b"-h")
            | flags::Kind::Word(b"help") => {
                out(USAGE);
                return 0;
            }
            flags::Kind::Short(b"-d") => {
                let Some(d) = a.get(i) else {
                    err_line(
                        b"driver-resolver: ERROR: -d requires driver name (ERR_INVALID_ARGUMENT)",
                    );
                    return 1;
                };
                r.cli = d.clone();
                i += 1;
            }
            _ => {
                command = w.clone();
                break;
            }
        }
    }
    let rest: Vec<Vec<u8>> = a[i..].to_vec();
    if env_bytes("CTX_HELP") == b"1" {
        let m: &[u8] = if command == b"exec" || command == b"dispatch" {
            rest.first().map_or(b"", |x| x.as_slice())
        } else {
            &command
        };
        if matches!(
            m,
            b"store.put"
                | b"store.delete"
                | b"store.cond"
                | b"store.batch"
                | b"store.promote"
                | b"storage.sweep"
                | b"record.put"
                | b"record.delete"
                | b"record.batch"
        ) {
            err_line(&q(&[
                b"driver-resolver: ERROR: ",
                m,
                b" refused in help mode: help writes nothing (ERR_INVALID_ARGUMENT)",
            ]));
            return 1;
        }
    }
    r.target = r.determine_driver_name();
    // the shared logic's record path: the direct entry carries the record-path admission with no
    // wire header and no data-program flag, and maps to its store method for the gate and driver
    if let Some((admission, method)) = record::route(&command) {
        r.admission = admission;
        r.method = method.to_vec();
        r.dispatch(rest);
    }
    let named = |r: &mut Res| {
        if let Some(n) = rest.first() {
            r.target = n.clone();
        }
    };
    match command.as_slice() {
        b"" | b"resolve" | b"--resolve" => {
            named(&mut r);
            let p = r.resolved();
            out(&cat(&p, b"\n"));
            0
        }
        b"capability" | b"--capability" | b"capabilities" | b"--capabilities" => {
            named(&mut r);
            let p = r.resolved();
            match r.verify_capabilities(&p, &r.target) {
                Ok(c) => {
                    out(&cat(&c, b"\n"));
                    0
                }
                Err(()) => 2,
            }
        }
        b"modes" => {
            if rest.len() > 1 {
                err_line(b"driver-resolver: ERROR: modes takes at most a driver name (ERR_INVALID_ARGUMENT)");
                return 1;
            }
            named(&mut r);
            let p = r.resolved();
            let Ok(c) = r.verify_capabilities(&p, &r.target) else {
                return 2;
            };
            if let Some(m) = card::desc_modes(&c) {
                out(&m);
            }
            0
        }
        b"check" | b"verify" => {
            named(&mut r);
            let p = r.resolved();
            if r.verify_capabilities(&p, &r.target).is_err() {
                return 2;
            }
            out(&q(&[
                b"OK: storage driver '",
                &r.target,
                b"' verified at ",
                &p,
                b"\n",
            ]));
            0
        }
        b"require" | b"has" => {
            let has = command == b"has";
            if rest.is_empty() || (has && rest.len() != 1) {
                err_line(if has {
                    &b"driver-resolver: ERROR: has takes exactly one capability (ERR_INVALID_ARGUMENT)"[..]
                } else {
                    b"driver-resolver: ERROR: require takes one or more capabilities (ERR_INVALID_ARGUMENT)"
                });
                return 1;
            }
            for c in &rest {
                let ok = c.first().is_some_and(u8::is_ascii_lowercase)
                    && c.iter().all(|&b| {
                        b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'_'
                    });
                if !ok {
                    err_line(&q(&[
                        b"driver-resolver: ERROR: malformed capability '",
                        c,
                        b"' (ERR_INVALID_ARGUMENT)",
                    ]));
                    return 1;
                }
            }
            let p = r.resolved();
            match r.require_caps(has, &p, &r.target, &rest) {
                Ok(true) => 0,
                Ok(false) if has => 1,
                _ => 2,
            }
        }
        b"move-freeze" => r.move_take(&rest),
        b"move-release" => r.move_release(&rest),
        b"move-state" => r.move_state(&rest),
        b"move-list" => {
            r.method = b"store.list".to_vec();
            r.raw_list = true;
            r.dispatch(rest)
        }
        b"exec" | b"dispatch" => {
            let Some(m) = rest.first() else {
                err_line(b"driver-resolver: ERROR: exec requires <subsystem>.<method> argument (ERR_INVALID_ARGUMENT)");
                return 1;
            };
            r.method = m.clone();
            r.dispatch(rest[1..].to_vec())
        }
        c if c.contains(&b'.') => {
            r.method = command.clone();
            r.dispatch(rest)
        }
        _ => {
            if rest.is_empty() {
                r.target = command.clone();
                let p = r.resolved();
                out(&cat(&p, b"\n"));
                return 0;
            }
            err_line(&q(&[
                b"driver-resolver: ERROR: unknown command or invalid method: '",
                &command,
                b"' (ERR_INVALID_ARGUMENT)",
            ]));
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::logical;

    #[test]
    fn logical_paths() {
        assert_eq!(logical(b"/a/./b//c/../d"), b"/a/b/d");
        assert_eq!(logical(b"/.."), b"/");
        assert_eq!(logical(b"/"), b"/");
    }
}
