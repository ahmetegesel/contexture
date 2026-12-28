//! driver-resolver: the storage core's driver resolver, answering the shell resolver's calling
//! convention byte for byte through the front door's one function. Its program is a thin shell
//! reading the edge values once and handing them to the front door.

pub(crate) mod card;
pub(crate) mod door;
pub(crate) mod freeze;
pub(crate) mod gate;
pub mod record;

pub use freeze::{declared_namespaces, drain_namespaces, freeze_drain, DrainFail};

use std::ffi::OsString;
use std::io::{Read, Write};
use std::process::{Command, Stdio};

use crate::flags;
use crate::front::{Admission, DriverCall, EnvPaths, Front, FrontCall, FrontWorkspace};
use crate::posix::{Call as PosixCall, End, Nonce, Sink, Waits, Workspace as PosixWorkspace};
use crate::sys::{
    cat, env_bytes, is_dir, is_file, os_bytes, path_of, placed, q, searchable, shell_pwd, status_rc,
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

fn missing_line(path: &[u8], name: &[u8]) -> Vec<u8> {
    q(&[
        b"ctx: ",
        &crate::sys::missing_interpreter(path, name),
        b"\n",
    ])
}

/// find_ctx_dir: the shared drawer lookup from the logical working folder, with `CTX_DIR`
/// naming another drawer refused.
fn find_ctx_dir(pwd: &[u8]) -> Result<Vec<u8>, crate::drawer::LookupError> {
    crate::drawer::find(pwd)
}

/// Whether a driver file at the placed posix path is a shebang script rather than the shipped
/// driver binary; such a replaced file runs as a child as before.
fn starts_with_shebang(path: &[u8]) -> bool {
    let Ok(mut f) = std::fs::File::open(path_of(path)) else {
        return false;
    };
    let mut b = [0u8; 2];
    f.read_exact(&mut b).is_ok() && &b == b"#!"
}

impl<'a> Front<'a> {
    /// A child started and marked among those in flight under one hold of the call's held state.
    fn start_child(&mut self, c: &mut Command) -> std::io::Result<std::process::Child> {
        self.arm();
        let mut h = self.held();
        let child = c.spawn()?;
        h.remember_child(child.id() as i32);
        Ok(child)
    }

    /// The child for a pid has ended and been reaped.
    fn ended(&mut self, pid: i32) {
        self.held().forget_child(pid);
    }

    /// Starts a child with its stdin piped for a payload or null, and its streams inherited for a
    /// live sink or piped for a capture one.
    fn spawn_child(
        &mut self,
        mut c: Command,
        piped_in: bool,
        live_out: bool,
        live_err: bool,
    ) -> std::io::Result<std::process::Child> {
        c.stdin(if piped_in {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(if live_out {
            Stdio::inherit()
        } else {
            Stdio::piped()
        })
        .stderr(if live_err {
            Stdio::inherit()
        } else {
            Stdio::piped()
        });
        self.start_child(&mut c)
    }

    /// A command for a driver: the file itself, or sh reading it as a script when the file is
    /// no binary and has no #! line (a shell runs such a file so); on Windows the values read at
    /// the shell edge pick the program, the Git for Windows root first.
    pub(crate) fn command(
        &self,
        prog: &[u8],
        args: &[&[u8]],
        as_script: bool,
    ) -> Result<Command, Vec<u8>> {
        #[cfg(not(windows))]
        let _ = &self.env_paths;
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
            let Some(sh) = crate::sys::which_with(&self.env_paths, crate::sys::shell_name()) else {
                return Err(b"sh".to_vec());
            };
            let mut c = Command::new(path_of(&sh.path));
            if let Some(root) = &sh.root {
                crate::sys::child_path_with(&mut c, root, self.env_paths.path.as_deref());
            }
            c.arg(path_of(prog));
            c
        } else {
            crate::sys::program_with(&self.env_paths, prog)?
        };
        #[cfg(not(any(unix, windows)))]
        let mut c = Command::new(path_of(prog));
        self.tune(&mut c, args);
        Ok(c)
    }

    /// The arguments, working folder, explicit environment values, and entry state every child
    /// start takes; the child inherits the rest of the environment.
    fn tune(&self, c: &mut Command, args: &[&[u8]]) {
        c.args(args.iter().map(|a| path_of(a).into_os_string()));
        if let Some(cwd) = &self.cwd {
            c.current_dir(path_of(cwd));
        } else {
            c.current_dir(path_of(&self.pwd));
        }
        for (k, v) in &self.env {
            c.env(path_of(k), path_of(v));
        }
        crate::entry::child(c);
    }

    /// One driver invocation capturing its standard output and standard error; the staged
    /// payload (when any) is this call's input bytes.
    fn run_driver(
        &mut self,
        path: &[u8],
        args: &[&[u8]],
        input: Option<&[u8]>,
    ) -> (i32, Vec<u8>, Vec<u8>) {
        if let Some(d) = self.driver {
            let owned: Vec<Vec<u8>> = args.iter().map(|a| a.to_vec()).collect();
            let ans = d.call(DriverCall {
                name: &self.target,
                path,
                args: &owned,
                input: input.unwrap_or(&[]),
            });
            return (ans.rc, ans.stdout, ans.stderr);
        }
        if self.target == b"posix" && !starts_with_shebang(path) {
            let owned: Vec<Vec<u8>> = args.iter().map(|a| a.to_vec()).collect();
            let mut slice: &[u8] = input.unwrap_or(&[]);
            let c = PosixCall {
                workspace: Ok(PosixWorkspace {
                    root: self.ws.root.clone(),
                    drawer: self.ws.drawer.clone(),
                    fallback_tmp: self.ws.fallback_tmp.clone(),
                    waits: self.ws.waits,
                }),
                name: b"posix".to_vec(),
                place: self.ws.place.clone(),
                args: &owned,
                input: &mut slice,
                help: self.help,
                move_token: self.move_token.clone(),
                scratch_root: self.scratch_root.clone(),
                test_stop: self.test_stop,
                pid: self.pid.clone(),
                start_token: self.start_token,
                nonce: self.nonce,
                local_time: self.local_time,
                arm: self.arm,
                out: Sink::capture(),
                err: Sink::capture(),
            };
            let ans = crate::posix::call(c);
            return (ans.rc, ans.stdout, ans.stderr);
        }
        let first = match self.command(path, args, false) {
            Ok(c) => c,
            Err(name) => return (127, Vec::new(), missing_line(path, &name)),
        };
        let finish = |f: &mut Self, mut c: Command| -> std::io::Result<std::process::Output> {
            c.stdin(if input.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
            let mut child = f.start_child(&mut c)?;
            let pid = child.id() as i32;
            if let (Some(inp), Some(mut s)) = (input, child.stdin.take()) {
                let _ = s.write_all(inp);
            }
            let out = child.wait_with_output();
            f.ended(pid);
            out
        };
        let r = match finish(self, first) {
            Err(e) if e.raw_os_error() == Some(ENOEXEC) => match self.command(path, args, true) {
                Ok(c) => finish(self, c),
                Err(name) => return (127, Vec::new(), missing_line(path, &name)),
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

    /// One drain probe: `<source driver> storage.healths <ns>...` from /dev/null, its plain
    /// facts answer into the probe file for every asked namespace in one call, its stderr
    /// nowhere; the take's signal handler stops it.
    fn probe(&mut self, src: &[u8], names: &[Vec<u8>], mut answer: std::fs::File) -> i32 {
        if let Some(d) = self.driver {
            let mut owned = vec![b"storage.healths".to_vec()];
            owned.extend(names.iter().cloned());
            let ans = d.call(DriverCall {
                name: &self.target,
                path: src,
                args: &owned,
                input: &[],
            });
            let _ = answer.write_all(&ans.stdout);
            return ans.rc;
        }
        if self.target == b"posix" && !starts_with_shebang(src) {
            let mut owned = vec![b"storage.healths".to_vec()];
            owned.extend(names.iter().cloned());
            let mut slice: &[u8] = &[];
            let c = PosixCall {
                workspace: Ok(PosixWorkspace {
                    root: self.ws.root.clone(),
                    drawer: self.ws.drawer.clone(),
                    fallback_tmp: self.ws.fallback_tmp.clone(),
                    waits: self.ws.waits,
                }),
                name: b"posix".to_vec(),
                place: self.ws.place.clone(),
                args: &owned,
                input: &mut slice,
                help: self.help,
                move_token: self.move_token.clone(),
                scratch_root: self.scratch_root.clone(),
                test_stop: self.test_stop,
                pid: self.pid.clone(),
                start_token: self.start_token,
                nonce: self.nonce,
                local_time: self.local_time,
                arm: self.arm,
                out: Sink::capture(),
                err: Sink::capture(),
            };
            let ans = crate::posix::call(c);
            let _ = answer.write_all(&ans.stdout);
            return ans.rc;
        }
        let spawn = |f: &mut Self, mut c: Command| -> std::io::Result<std::process::Child> {
            c.stdin(Stdio::null()).stderr(Stdio::null());
            c.stdout(
                answer
                    .try_clone()
                    .map(Stdio::from)
                    .unwrap_or_else(|_| Stdio::null()),
            );
            f.start_child(&mut c)
        };
        let mut argv: Vec<&[u8]> = Vec::with_capacity(names.len() + 1);
        argv.push(b"storage.healths");
        argv.extend(names.iter().map(Vec::as_slice));
        let first = match self.command(src, &argv, false) {
            Ok(c) => c,
            Err(name) => {
                let line = missing_line(src, &name);
                self.err_raw(&line);
                return 127;
            }
        };
        let child = match spawn(self, first) {
            Err(e) if e.raw_os_error() == Some(ENOEXEC) => match self.command(src, &argv, true) {
                Ok(c) => spawn(self, c),
                Err(name) => {
                    let line = missing_line(src, &name);
                    self.err_raw(&line);
                    return 127;
                }
            },
            r => r,
        };
        let mut child = match child {
            Ok(c) => c,
            Err(e) => return spawn_rc(&e),
        };
        let pid = child.id() as i32;
        let rc = child.wait().map(status_rc).unwrap_or(1);
        self.ended(pid);
        rc
    }

    /// The configured driver's name in its precedence: the override, CTX_STORAGE_DRIVER, the
    /// configuration, else posix.
    fn determine_driver_name(&self) -> Vec<u8> {
        let name = if !self.cli.is_empty() {
            self.cli.clone()
        } else if !self.env_driver.is_empty() {
            self.env_driver.clone()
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
    fn resolve_target_driver(&mut self, name: &[u8]) -> Result<Vec<u8>, End> {
        let name_ok = !name.is_empty()
            && name[0] != b'.'
            && name
                .iter()
                .all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-'));
        if !name_ok {
            let line = q(&[b"driver-resolver: ERROR: malformed storage driver name '", name, b"' (letters, digits, dot, underscore, hyphen; not opening with a dot) (ERR_INVALID_ARGUMENT)"]);
            self.err_line(&line);
            return Err(End(1));
        }
        if let Some(p) = self.find_driver_executable(name).filter(|p| searchable(p)) {
            return Ok(p);
        }
        if name == b"posix" {
            return Ok(placed(&q(&[&self.ctx, b"/storage/drivers/posix/driver"])));
        }
        let line = q(&[b"driver-resolver: ERROR: storage driver '", name, b"' is neither the core posix driver nor an installed driver package (ERR_DRIVER_NOT_FOUND)"]);
        self.err_line(&line);
        Err(End(2))
    }

    fn resolved(&mut self) -> Result<Vec<u8>, End> {
        let target = self.target.clone();
        self.resolve_target_driver(&target)
    }

    /// The dispatch: the format re-read and gates in order, then the driver function or child.
    /// The move's own raw listing keeps its answer without reading the record format.
    fn dispatch(&mut self, a: Vec<Vec<u8>>) -> Result<(), End> {
        if !self.raw_list {
            if let Err(e) = crate::front::format_gate(&self.ws.drawer) {
                self.err_line(&q(&[b"driver-resolver: error: ", &e.line()]));
                return Err(End(e.rc()));
            }
        }
        self.move_check(&a)?;
        self.move_override(&a)?;
        self.kv_gate(&a, self.admission)?;
        self.move_staged()?;
        let target = self.target.clone();
        let path = self.resolve_target_driver(&target)?;
        if !searchable(&path) {
            let line = q(&[
                b"driver-resolver: ERROR: driver '",
                &self.target,
                b"' executable not found at ",
                &path,
                b" (ERR_DRIVER_NOT_FOUND)",
            ]);
            self.err_line(&line);
            return Err(End(2));
        }
        self.handshake_at_dispatch(&path, &target)?;
        self.kv_handoff()?;
        if self.raw_list {
            return self.exec(&path, &a);
        }
        match self.method.as_slice() {
            b"store.list" => self.door_list(&path, &a),
            b"store.scan" => self.door_scan(&path, &a),
            b"store.search" => self.door_search(&path, &a),
            b"storage.health" => self.door_health(&path, &a),
            _ => self.exec(&path, &a),
        }
    }

    /// The direct dispatch: the file driver called in process with live sinks, a seam handed
    /// in, or an extension driver started as a child with the payload on its stdin pipe.
    fn exec(&mut self, path: &[u8], a: &[Vec<u8>]) -> Result<(), End> {
        let mut owned: Vec<Vec<u8>> = Vec::with_capacity(a.len() + 1);
        owned.push(self.method.clone());
        owned.extend(a.iter().cloned());
        let payload: Option<Vec<u8>> = self.staged.payload.take();
        if let Some(d) = self.driver {
            let ans = d.call(DriverCall {
                name: &self.target,
                path,
                args: &owned,
                input: payload.as_deref().unwrap_or(&[]),
            });
            if self.out.write_all(&ans.stdout).is_err() {
                let line = q(&[
                    &self.method,
                    b": error: the answer cannot be written (ERR_STORAGE_WRITE)",
                ]);
                self.err_line(&line);
                return Err(End(2));
            }
            self.err_raw(&ans.stderr);
            return if ans.rc != 0 {
                Err(End(ans.rc))
            } else {
                Ok(())
            };
        }
        if self.target == b"posix" && !starts_with_shebang(path) {
            let (out, err) = self.take_sinks();
            let mut slice: &[u8] = payload.as_deref().unwrap_or(&[]);
            let c = PosixCall {
                workspace: Ok(PosixWorkspace {
                    root: self.ws.root.clone(),
                    drawer: self.ws.drawer.clone(),
                    fallback_tmp: self.ws.fallback_tmp.clone(),
                    waits: self.ws.waits,
                }),
                name: b"posix".to_vec(),
                place: self.ws.place.clone(),
                args: &owned,
                input: &mut slice,
                help: self.help,
                move_token: self.move_token.clone(),
                scratch_root: self.scratch_root.clone(),
                test_stop: self.test_stop,
                pid: self.pid.clone(),
                start_token: self.start_token,
                nonce: self.nonce,
                local_time: self.local_time,
                arm: self.arm,
                out,
                err,
            };
            let gate = crate::posix::FreezeGate {
                marker: self.mark.clone(),
                method: self.method.clone(),
                token: self.move_token.clone(),
                target: self.target.clone(),
                source_batch: self.source_pass,
            };
            let ans = crate::posix::call_gated(c, Some(gate));
            let rc = ans.rc;
            self.direct = Some(ans);
            return if rc != 0 { Err(End(rc)) } else { Ok(()) };
        }
        let argrefs: Vec<&[u8]> = owned.iter().map(Vec::as_slice).collect();
        let live_out = self.out.is_live_writer();
        let live_err = self.err.is_live_writer();
        let piped_in = payload.is_some();
        let c = match self.command(path, &argrefs, false) {
            Ok(c) => c,
            Err(name) => {
                let line = missing_line(path, &name);
                self.err_raw(&line);
                return Err(End(127));
            }
        };
        let mut child = match self.spawn_child(c, piped_in, live_out, live_err) {
            Ok(child) => child,
            Err(e) if e.raw_os_error() == Some(ENOEXEC) => {
                #[cfg(unix)]
                let script = {
                    let mut c = Command::new("/bin/sh");
                    c.arg(path_of(path));
                    self.tune(&mut c, &argrefs);
                    self.spawn_child(c, piped_in, live_out, live_err)
                };
                #[cfg(not(unix))]
                let script = match self.command(path, &argrefs, true) {
                    Ok(c) => self.spawn_child(c, piped_in, live_out, live_err),
                    Err(name) => {
                        let line = missing_line(path, &name);
                        self.err_raw(&line);
                        return Err(End(127));
                    }
                };
                match script {
                    Ok(child) => child,
                    Err(e) => {
                        let line = spawn_line(&self.me, path, &e);
                        self.err_line(&line);
                        return Err(End(spawn_rc(&e)));
                    }
                }
            }
            Err(e) => {
                let line = spawn_line(&self.me, path, &e);
                self.err_line(&line);
                return Err(End(spawn_rc(&e)));
            }
        };
        let pid = child.id() as i32;
        if let (Some(inp), Some(mut s)) = (payload.as_deref(), child.stdin.take()) {
            let _ = s.write_all(inp);
        }
        let out = child.wait_with_output();
        self.ended(pid);
        let rc = match out {
            Ok(o) => {
                if !live_out && self.out.write_all(&o.stdout).is_err() {
                    let line = q(&[
                        &self.method,
                        b": error: the answer cannot be written (ERR_STORAGE_WRITE)",
                    ]);
                    self.err_line(&line);
                    return Err(End(2));
                }
                if !live_err {
                    self.err_raw(&o.stderr);
                }
                status_rc(o.status)
            }
            Err(_) => 1,
        };
        if rc != 0 {
            Err(End(rc))
        } else {
            Ok(())
        }
    }
}

/// The resolver's options, help mode, target driver, record route, own commands, and dispatch.
pub(crate) fn run(f: &mut Front<'_>, a: &[Vec<u8>]) -> Result<End, End> {
    let mut i = 0;
    let mut command: Vec<u8> = Vec::new();
    while i < a.len() {
        let w = &a[i];
        i += 1;
        match flags::classify(w) {
            flags::Kind::Flag {
                name: b"driver",
                value: Some(d),
            } => f.cli = d.to_vec(),
            flags::Kind::Flag {
                name: b"help",
                value: None,
            }
            | flags::Kind::Short(b"-h")
            | flags::Kind::Word(b"help") => {
                f.own_out(USAGE)?;
                return Ok(End(0));
            }
            flags::Kind::Short(b"-d") => {
                let Some(d) = a.get(i) else {
                    f.err_line(
                        b"driver-resolver: ERROR: -d requires driver name (ERR_INVALID_ARGUMENT)",
                    );
                    return Err(End(1));
                };
                f.cli = d.clone();
                i += 1;
            }
            _ => {
                command = w.clone();
                break;
            }
        }
    }
    let rest: Vec<Vec<u8>> = a[i..].to_vec();
    if f.help {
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
            let line = q(&[
                b"driver-resolver: ERROR: ",
                m,
                b" refused in help mode: help writes nothing (ERR_INVALID_ARGUMENT)",
            ]);
            f.err_line(&line);
            return Err(End(1));
        }
    }
    f.target = f.determine_driver_name();
    if let Some((admission, method)) = record::route(&command) {
        f.admission = admission;
        f.method = method.to_vec();
        f.dispatch(rest)?;
        return Ok(End(0));
    }
    match command.as_slice() {
        b"" | b"resolve" | b"--resolve" => {
            if let Some(n) = rest.first() {
                f.target = n.clone();
            }
            let p = f.resolved()?;
            f.own_out(&cat(&p, b"\n"))?;
            Ok(End(0))
        }
        b"capability" | b"--capability" | b"capabilities" | b"--capabilities" => {
            if let Some(n) = rest.first() {
                f.target = n.clone();
            }
            let target = f.target.clone();
            let p = f.resolved()?;
            let c = f.verify_capabilities(&p, &target)?;
            f.own_out(&cat(&c, b"\n"))?;
            Ok(End(0))
        }
        b"modes" => {
            if rest.len() > 1 {
                f.err_line(
                    b"driver-resolver: ERROR: modes takes at most a driver name (ERR_INVALID_ARGUMENT)",
                );
                return Err(End(1));
            }
            if let Some(n) = rest.first() {
                f.target = n.clone();
            }
            let target = f.target.clone();
            let p = f.resolved()?;
            let c = f.verify_capabilities(&p, &target)?;
            if let Some(m) = card::desc_modes(&c) {
                f.own_out(&m)?;
            }
            Ok(End(0))
        }
        b"check" | b"verify" => {
            if let Some(n) = rest.first() {
                f.target = n.clone();
            }
            let target = f.target.clone();
            let p = f.resolved()?;
            f.verify_capabilities(&p, &target)?;
            let line = q(&[
                b"OK: storage driver '",
                &target,
                b"' verified at ",
                &p,
                b"\n",
            ]);
            f.own_out(&line)?;
            Ok(End(0))
        }
        b"require" | b"has" => {
            let has = command == b"has";
            if rest.is_empty() || (has && rest.len() != 1) {
                f.err_line(if has {
                    &b"driver-resolver: ERROR: has takes exactly one capability (ERR_INVALID_ARGUMENT)"[..]
                } else {
                    b"driver-resolver: ERROR: require takes one or more capabilities (ERR_INVALID_ARGUMENT)"
                });
                return Err(End(1));
            }
            for c in &rest {
                let ok = c.first().is_some_and(u8::is_ascii_lowercase)
                    && c.iter().all(|&b| {
                        b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'_'
                    });
                if !ok {
                    let line = q(&[
                        b"driver-resolver: ERROR: malformed capability '",
                        c,
                        b"' (ERR_INVALID_ARGUMENT)",
                    ]);
                    f.err_line(&line);
                    return Err(End(1));
                }
            }
            let target = f.target.clone();
            let p = f.resolved()?;
            let ok = f.require_caps(has, &p, &target, &rest)?;
            if ok {
                Ok(End(0))
            } else if has {
                Ok(End(1))
            } else {
                Err(End(2))
            }
        }
        b"move-freeze" => {
            f.move_take(&rest)?;
            Ok(End(0))
        }
        b"move-release" => {
            f.move_release(&rest)?;
            Ok(End(0))
        }
        b"move-state" => {
            f.move_state(&rest)?;
            Ok(End(0))
        }
        b"move-list" => {
            f.method = b"store.list".to_vec();
            f.raw_list = true;
            f.dispatch(rest)?;
            Ok(End(0))
        }
        b"exec" | b"dispatch" => {
            let Some(m) = rest.first() else {
                f.err_line(
                    b"driver-resolver: ERROR: exec requires <subsystem>.<method> argument (ERR_INVALID_ARGUMENT)",
                );
                return Err(End(1));
            };
            f.method = m.clone();
            f.dispatch(rest[1..].to_vec())?;
            Ok(End(0))
        }
        c if c.contains(&b'.') => {
            f.method = command.clone();
            f.dispatch(rest)?;
            Ok(End(0))
        }
        _ => {
            if rest.is_empty() {
                f.target = command.clone();
                let p = f.resolved()?;
                f.own_out(&cat(&p, b"\n"))?;
                Ok(End(0))
            } else {
                let line = q(&[
                    b"driver-resolver: ERROR: unknown command or invalid method: '",
                    &command,
                    b"' (ERR_INVALID_ARGUMENT)",
                ]);
                f.err_line(&line);
                Err(End(1))
            }
        }
    }
}

/// A standard input that refuses every read, built at the edge when the descriptor cannot be
/// taken.
struct FailingRead {
    kind: std::io::ErrorKind,
    msg: String,
}

impl Read for FailingRead {
    fn read(&mut self, _buf: &mut [u8]) -> std::io::Result<usize> {
        Err(std::io::Error::new(self.kind, self.msg.clone()))
    }
}

/// The resolver's entry: the shell reads the edge values once, calls the front door, and
/// returns its exit code.
pub fn main(argv0: &OsString, args: &[OsString]) -> i32 {
    let a: Vec<Vec<u8>> = args.iter().map(|s| os_bytes(s)).collect();
    let me = self_path(argv0);
    let pwd = shell_pwd();
    let workspace = find_ctx_dir(&pwd).map(card::strip_nl).map(|drawer| {
        let root = crate::drawer::workspace_root(&drawer);
        FrontWorkspace {
            root,
            drawer,
            fallback_tmp: crate::posix::edge_fallback_tmp(),
            waits: Waits::product(),
            place: Vec::new(),
        }
    });
    let help = env_bytes("CTX_HELP") == b"1";
    let move_token = env_bytes("CTX_STORAGE_MOVE");
    let env_driver = env_bytes("CTX_STORAGE_DRIVER");
    let scratch_root = env_bytes("CTX_SCRATCH_ROOT");
    let stop = env_bytes("CTX_BATCH_TEST_STOP");
    let test_stop = stop
        .strip_prefix(b"action:")
        .and_then(|r| std::str::from_utf8(r).ok())
        .and_then(|r| r.parse::<usize>().ok());
    let pid_num = std::process::id();
    let pid = pid_num.to_string().into_bytes();
    let start_token = crate::sys::own_start_token();
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let nonce = Nonce::edge(nanos ^ (u64::from(pid_num) << 32));
    let mut input: Box<dyn Read> = match crate::sys::stdin_reader() {
        Ok(r) => r,
        Err(e) => Box::new(FailingRead {
            kind: e.kind(),
            msg: e.to_string(),
        }),
    };
    let out = Sink::live(crate::sys::stdout_writer_send());
    let err = Sink::live(Ok(Box::new(std::io::stderr())));
    let arm_fn: fn() = crate::front::shell_arm_hook;
    let arm: &(dyn Fn() + Sync) = &arm_fn;
    let opt = |name: &str| {
        let v = env_bytes(name);
        if v.is_empty() {
            None
        } else {
            Some(v)
        }
    };
    let env_paths = EnvPaths {
        path: opt("PATH"),
        pathext: opt("PATHEXT"),
        system_root: opt("SystemRoot"),
    };
    let call = FrontCall {
        workspace,
        pwd,
        me,
        admission: Admission::Module,
        args: &a,
        input: &mut *input,
        help,
        move_token,
        env_driver,
        scratch_root,
        test_stop,
        pid,
        start_token,
        nonce,
        local_time: crate::sys::local_time,
        env_paths,
        arm: Some(arm),
        driver: None,
        out,
        err,
    };
    crate::front::call(call).rc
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
