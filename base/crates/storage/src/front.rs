//! The storage front door as one function: the values a call carries, its entry counter, the
//! format gate for dispatched storage methods, the exact gate order, the file driver called in
//! process, an extension driver started as a child, and the record path's admission as a value
//! of the call.

use std::collections::BTreeSet;
use std::io::Read;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use crate::drawer::LookupError;
use crate::posix::{Answer, End, Nonce, Sink, Waits};
use crate::stop::Stop;
use crate::sys::{cat, path_of, q, remove_tree, stop_child};

/// What is opened for a call, with no environment read inside: the workspace root, the drawer,
/// the temporary fallback, the waits, and the file driver's relative place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrontWorkspace {
    pub root: Vec<u8>,
    pub drawer: Vec<u8>,
    pub fallback_tmp: Vec<u8>,
    pub waits: Waits,
    pub place: Vec<u8>,
}

/// The storage opened once for one workspace: its exact five workspace values, immutable and
/// shared across calls; neither the record's format nor the configured driver is held here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opened {
    pub root: Vec<u8>,
    pub drawer: Vec<u8>,
    pub fallback_tmp: Vec<u8>,
    pub waits: Waits,
    pub place: Vec<u8>,
}

impl Opened {
    /// Open the storage for one workspace from its values alone, reading nothing.
    pub fn new(
        root: Vec<u8>,
        drawer: Vec<u8>,
        fallback_tmp: Vec<u8>,
        waits: Waits,
        place: Vec<u8>,
    ) -> Opened {
        Opened {
            root,
            drawer,
            fallback_tmp,
            waits,
            place,
        }
    }

    /// One call through the opened front door: the edge's option values and the call's own
    /// values, with no environment read and no process started for the file driver.
    pub fn call(&self, edge: &FrontEdge, values: OpenedCall<'_>) -> Answer {
        let OpenedCall {
            admission,
            args,
            input,
            move_token,
            help,
            env_driver,
            nonce,
            arm,
            driver,
            out,
            err,
        } = values;
        let workspace = FrontWorkspace {
            root: self.root.clone(),
            drawer: self.drawer.clone(),
            fallback_tmp: self.fallback_tmp.clone(),
            waits: self.waits,
            place: self.place.clone(),
        };
        let driver = match driver {
            Some(d) => Some(d),
            None => edge.driver.as_ref().map(|s| {
                let d: &dyn DriverValue = s.0.as_ref();
                d
            }),
        };
        call(FrontCall {
            workspace: Ok(workspace),
            pwd: edge.pwd.clone(),
            me: edge.me.clone(),
            admission,
            args,
            input,
            help: help.unwrap_or(edge.help),
            move_token,
            env_driver: env_driver.unwrap_or_else(|| edge.env_driver.clone()),
            scratch_root: edge.scratch_root.clone(),
            stop: edge.stop.clone(),
            pid: edge.pid.clone(),
            start_token: edge.start_token,
            nonce,
            local_time: edge.local_time,
            env_paths: edge.env_paths.clone(),
            arm,
            driver,
            out,
            err,
        })
    }
}

/// The option values one app reads once at its edge and hands to every opened call.
#[derive(Clone, Debug)]
pub struct FrontEdge {
    pub pwd: Vec<u8>,
    pub me: Vec<u8>,
    pub help: bool,
    pub env_driver: Vec<u8>,
    pub scratch_root: Vec<u8>,
    pub stop: Stop,
    pub move_token: Vec<u8>,
    pub pid: Vec<u8>,
    pub start_token: Option<u64>,
    pub local_time: fn(&str) -> Vec<u8>,
    pub env_paths: EnvPaths,
    pub nonce_seed: u64,
    pub driver: Option<DriverSeam>,
}

impl FrontEdge {
    /// The edge carrying a driver seam for every call opened through it, for direct tests; no
    /// production code sets one.
    pub fn with_driver(mut self, seam: DriverSeam) -> FrontEdge {
        self.driver = Some(seam);
        self
    }
}

/// One opened call's own values: its admission, arguments, input, move token, optional help
/// override, optional environment driver override, nonce, arm hook, driver seam, and output
/// sinks.
pub struct OpenedCall<'a> {
    pub admission: Admission,
    pub args: &'a [Vec<u8>],
    pub input: &'a mut dyn Read,
    pub move_token: Vec<u8>,
    pub help: Option<bool>,
    pub env_driver: Option<Vec<u8>>,
    pub nonce: Nonce,
    pub arm: Option<&'a (dyn Fn() + Sync)>,
    pub driver: Option<&'a dyn DriverValue>,
    pub out: Sink,
    pub err: Sink,
}

/// Which front-door admission a call carries: module data programs and plain store paths keep
/// the strict key rule and namespace pattern, while the shared logic's record path admits valid
/// keys under storage's reserved `_decl` and `_trace` areas ahead of both.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Admission {
    #[default]
    Module,
    RecordPath,
}

/// The environment values an extension child's start reads on hosts that resolve programs from
/// them, read at the shell edge and passed as values.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EnvPaths {
    pub path: Option<Vec<u8>>,
    pub pathext: Option<Vec<u8>>,
    pub system_root: Option<Vec<u8>>,
}

/// One driver invocation handed to a [`DriverValue`] seam.
pub struct DriverCall<'a> {
    pub name: &'a [u8],
    pub path: &'a [u8],
    pub args: &'a [Vec<u8>],
    pub input: &'a [u8],
}

/// A driver handed in by a caller for direct tests: the front door invokes it where it would
/// call the file driver or start an extension child.
pub trait DriverValue {
    fn call(&self, call: DriverCall<'_>) -> Answer;
}

/// A driver seam carried on the edge so every opened call inherits it, for direct tests.
#[derive(Clone)]
pub struct DriverSeam(pub Arc<dyn DriverValue + Send + Sync>);

impl std::fmt::Debug for DriverSeam {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("DriverSeam")
    }
}

/// One front door call's values.
pub struct FrontCall<'a> {
    pub workspace: Result<FrontWorkspace, LookupError>,
    pub pwd: Vec<u8>,
    pub me: Vec<u8>,
    pub admission: Admission,
    pub args: &'a [Vec<u8>],
    pub input: &'a mut dyn Read,
    pub help: bool,
    pub move_token: Vec<u8>,
    pub env_driver: Vec<u8>,
    pub scratch_root: Vec<u8>,
    pub stop: Stop,
    pub pid: Vec<u8>,
    pub start_token: Option<u64>,
    pub nonce: Nonce,
    pub local_time: fn(&str) -> Vec<u8>,
    pub env_paths: EnvPaths,
    pub arm: Option<&'a (dyn Fn() + Sync)>,
    pub driver: Option<&'a dyn DriverValue>,
    pub out: Sink,
    pub err: Sink,
}

/// What one call holds for a hangup, interrupt, or termination: the armed flag, the staged file,
/// the children in flight, the handshake's scratch file, and the take's own marker.
#[derive(Default)]
pub(crate) struct Held {
    pub(crate) armed: bool,
    pub(crate) stage: Option<Vec<u8>>,
    pub(crate) children: BTreeSet<i32>,
    pub(crate) errf: Option<Vec<u8>>,
    pub(crate) marker: Option<Vec<u8>>,
}

impl Held {
    pub(crate) fn remember_child(&mut self, pid: i32) {
        if pid > 0 {
            self.children.insert(pid);
        }
    }

    pub(crate) fn forget_child(&mut self, pid: i32) {
        self.children.remove(&pid);
    }
}

pub(crate) fn release_held(h: &mut Held) {
    let children: Vec<i32> = std::mem::take(&mut h.children).into_iter().collect();
    for pid in children {
        stop_child(pid);
    }
    if let Some(f) = h.errf.take() {
        let _ = std::fs::remove_file(path_of(&f));
    }
    if let Some(s) = h.stage.take() {
        let _ = std::fs::remove_file(path_of(&s));
    }
    if let Some(m) = h.marker.take() {
        remove_tree(&m);
    }
}

/// The started shell's arm hook, called when a call first stages a payload or takes the freeze;
/// delegates to the one process registry that installs the shell's signal handler once.
pub(crate) fn shell_arm_hook() {
    crate::registry::arm_shell_handler();
}

/// The working value of one front door call.
pub(crate) struct Front<'a> {
    pub(crate) ws: FrontWorkspace,
    pub(crate) ctx: Vec<u8>,
    pub(crate) pwd: Vec<u8>,
    pub(crate) me: Vec<u8>,
    pub(crate) admission: Admission,
    pub(crate) reader: &'a mut dyn Read,
    pub(crate) input: Option<Vec<u8>>,
    pub(crate) help: bool,
    pub(crate) move_token: Vec<u8>,
    pub(crate) env_driver: Vec<u8>,
    pub(crate) scratch_root: Vec<u8>,
    pub(crate) stop: Stop,
    pub(crate) pid: Vec<u8>,
    pub(crate) start_token: Option<u64>,
    pub(crate) nonce: Nonce,
    pub(crate) local_time: fn(&str) -> Vec<u8>,
    pub(crate) env_paths: EnvPaths,
    pub(crate) arm: Option<&'a (dyn Fn() + Sync)>,
    pub(crate) driver: Option<&'a dyn DriverValue>,
    pub(crate) out: Sink,
    pub(crate) err: Sink,
    pub(crate) direct: Option<Answer>,
    held: Arc<Mutex<Held>>,
    _registration: Option<crate::registry::HoldToken>,
    pub(crate) cli: Vec<u8>,
    pub(crate) target: Vec<u8>,
    pub(crate) method: Vec<u8>,
    pub(crate) raw_list: bool,
    pub(crate) mark: Vec<u8>,
    pub(crate) wait: Duration,
    pub(crate) cwd: Option<Vec<u8>>,
    pub(crate) env: Vec<(Vec<u8>, Vec<u8>)>,
    pub(crate) mv: crate::resolver::freeze::Marker,
    pub(crate) source_pass: bool,
    pub(crate) decl: crate::resolver::gate::Decl,
    pub(crate) staged: crate::resolver::gate::Staged,
}

impl<'a> Front<'a> {
    fn new(call: FrontCall<'a>, ws: FrontWorkspace) -> Front<'a> {
        let FrontCall {
            workspace: _,
            pwd,
            me,
            admission,
            args: _,
            input,
            help,
            move_token,
            env_driver,
            scratch_root,
            stop,
            pid,
            start_token,
            nonce,
            local_time,
            env_paths,
            arm,
            driver,
            out,
            err,
        } = call;
        let ctx = ws.drawer.clone();
        let wait = ws.waits.lock;
        let mark = q(&[&ctx, b"/tmp/locks/storage-moving"]);
        let env = vec![(b"CTX_DIR".to_vec(), ctx.clone())];
        let held = Arc::new(Mutex::new(Held::default()));
        let registration = if arm.is_some() || crate::registry::app_handled() {
            Some(crate::registry::register_front_cell(Arc::clone(&held)))
        } else {
            None
        };
        Front {
            ws,
            ctx,
            pwd,
            me,
            admission,
            reader: input,
            input: None,
            help,
            move_token,
            env_driver,
            scratch_root,
            stop,
            pid,
            start_token,
            nonce,
            local_time,
            env_paths,
            arm,
            driver,
            out,
            err,
            direct: None,
            held,
            _registration: registration,
            cli: Vec::new(),
            target: Vec::new(),
            method: Vec::new(),
            raw_list: false,
            mark,
            wait,
            cwd: None,
            env,
            mv: crate::resolver::freeze::Marker::default(),
            source_pass: false,
            decl: crate::resolver::gate::Decl::default(),
            staged: crate::resolver::gate::Staged::default(),
        }
    }

    pub(crate) fn held(&self) -> MutexGuard<'_, Held> {
        self.held.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// An owned handle to the held cell, so a write step can hold the cell lock while a mutable
    /// borrow of the call builds its arguments.
    pub(crate) fn held_cell(&self) -> Arc<Mutex<Held>> {
        Arc::clone(&self.held)
    }

    pub(crate) fn arm(&mut self) {
        {
            let mut h = self.held();
            h.armed = true;
        }
        if let Some(hook) = self.arm {
            hook();
        }
    }

    pub(crate) fn err_line(&mut self, line: &[u8]) {
        let _ = self.err.write_all(&cat(line, b"\n"));
    }

    pub(crate) fn err_raw(&mut self, bytes: &[u8]) {
        if !bytes.is_empty() {
            let _ = self.err.write_all(bytes);
        }
    }

    pub(crate) fn own_out(&mut self, b: &[u8]) -> Result<(), End> {
        if self.out.write_all(b).is_err() {
            self.err_line(
                b"driver-resolver: ERROR: the answer cannot be written (ERR_STORAGE_WRITE)",
            );
            return Err(End(2));
        }
        Ok(())
    }

    pub(crate) fn take_sinks(&mut self) -> (Sink, Sink) {
        (
            std::mem::replace(&mut self.out, Sink::capture()),
            std::mem::replace(&mut self.err, Sink::capture()),
        )
    }

    pub(crate) fn mktemp_nonce(&mut self, prefix: &[u8]) -> Option<(Vec<u8>, std::fs::File)> {
        for _ in 0..100 {
            let p = cat(prefix, &self.nonce.tail());
            let mut o = std::fs::OpenOptions::new();
            o.write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                o.mode(0o600);
            }
            match o.open(path_of(&p)) {
                Ok(f) => return Some((p, f)),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(_) => return None,
            }
        }
        None
    }

    pub(crate) fn finish(mut self, end: End) -> Answer {
        {
            let mut h = self.held();
            release_held(&mut h);
        }
        drop(self._registration.take());
        if let Some(mut a) = self.direct.take() {
            a.rc = end.0;
            return a;
        }
        let stdout = std::mem::replace(&mut self.out, Sink::capture()).bytes();
        let stderr = std::mem::replace(&mut self.err, Sink::capture()).bytes();
        Answer {
            rc: end.0,
            stdout,
            stderr,
        }
    }
}

/// The record format re-read for dispatched storage methods: unreadable, malformed, and newer
/// than the highest format this ctx reads refuse with the lookup's line, while format 0 and 1
/// stay admitted.
pub(crate) fn format_gate(drawer: &[u8]) -> Result<u64, LookupError> {
    let format = crate::drawer::format(drawer)?;
    if format > 2 {
        let written_by = crate::conf::get_file(&q(&[drawer, b"/config"]), b"record.written-by")
            .ok()
            .flatten()
            .filter(|v| !v.is_empty());
        return Err(LookupError::Newer {
            format,
            written_by,
            reads: 2,
        });
    }
    Ok(format)
}

/// The front door's one entry: the counter and batch entry read, then the resolver's own
/// commands and the dispatch gate order.
pub fn call(call: FrontCall<'_>) -> Answer {
    let a: Vec<Vec<u8>> = call.args.to_vec();
    let op: &[u8] = a.first().map_or(&[][..], Vec::as_slice);
    let rest_args: &[Vec<u8>] = if a.is_empty() { &[] } else { &a[1..] };
    let ws = match call.workspace.clone() {
        Err(e) => {
            let input = call.input;
            if op == b"store.batch" {
                let mut bytes = Vec::new();
                let _ = input.read_to_end(&mut bytes);
                crate::count::storage_call(op, rest_args, Some(crate::count::action_lines(&bytes)));
            } else {
                crate::count::storage_call(op, rest_args, None);
            }
            let mut err = call.err;
            let line = q(&[b"driver-resolver: error: ", &e.line(), b"\n"]);
            let _ = err.write_all(&line);
            return Answer {
                rc: e.rc(),
                stdout: Vec::new(),
                stderr: err.bytes(),
            };
        }
        Ok(ws) => ws,
    };
    let mut f = Front::new(call, ws);
    if op == b"store.batch" {
        if f.arm.is_some() {
            f.stage_placeholder();
        }
        let mut bytes = Vec::new();
        let complete = f.reader.read_to_end(&mut bytes).is_ok();
        if f.arm.is_some() {
            f.clear_placeholder();
        }
        let count = crate::count::action_lines(&bytes);
        if complete {
            f.input = Some(bytes);
        }
        crate::count::storage_call(op, rest_args, Some(count));
    } else {
        crate::count::storage_call(op, rest_args, None);
    }
    match crate::resolver::run(&mut f, &a) {
        Ok(end) => f.finish(end),
        Err(end) => f.finish(end),
    }
}

#[cfg(test)]
mod tests {
    #[cfg(unix)]
    mod unix {
        use super::super::*;
        use std::process::{Command, Stdio};
        use std::time::Instant;

        extern "C" {
            fn kill(pid: i32, sig: i32) -> i32;
        }

        fn alive(pid: i32) -> bool {
            // SAFETY: signal 0 probes the pid without sending a signal
            unsafe { kill(pid, 0) == 0 }
        }

        fn stop(pid: i32) {
            // SAFETY: the pid names a child this test spawned
            unsafe {
                kill(pid, 15);
            }
        }

        #[test]
        #[expect(
            clippy::zombie_processes,
            reason = "the signal handler stops and reaps both children through stop_child"
        )]
        fn signal_child_helper() {
            let Some(path) = std::env::var_os("CTX_FRONT_SIGNAL_HELPER") else {
                return;
            };
            let path = std::path::PathBuf::from(path);
            let a = Command::new("sleep")
                .arg("30")
                .spawn()
                .expect("first slow child");
            let b = Command::new("sleep")
                .arg("30")
                .spawn()
                .expect("second slow child");
            let mut held = Held {
                armed: true,
                ..Default::default()
            };
            held.remember_child(a.id() as i32);
            held.remember_child(b.id() as i32);
            let cell = Arc::new(Mutex::new(held));
            let _registration = crate::registry::register_front_cell(Arc::clone(&cell));
            std::fs::write(&path, format!("{} {}\n", a.id(), b.id())).expect("pids file");
            crate::registry::shell_on_signal(143);
        }

        #[test]
        fn hold_probe_helper() {
            let Some(path) = std::env::var_os("CTX_FRONT_HOLD_PROBE") else {
                return;
            };
            let path = std::path::PathBuf::from(path);
            let root = path.with_extension("scratch");
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(&root).expect("probe scratch");
            let stage = root.join("stage");
            let marker = root.join("marker");
            std::fs::write(&stage, b"x").expect("probe stage");
            std::fs::create_dir(&marker).expect("probe marker");
            let cell = Arc::new(Mutex::new(Held {
                armed: true,
                stage: Some(stage.to_string_lossy().as_bytes().to_vec()),
                marker: Some(marker.to_string_lossy().as_bytes().to_vec()),
                ..Default::default()
            }));
            let _registration = crate::registry::register_front_cell(Arc::clone(&cell));
            crate::registry::drain_and_exit_with(143, |code| {
                let locked = crate::registry::is_locked();
                let cleaned = !stage.exists() && !marker.exists();
                std::fs::write(
                    &path,
                    format!("code={code} locked={locked} cleaned={cleaned}"),
                )
                .expect("probe answer");
            });
            let _ = std::fs::remove_dir_all(&root);
        }

        #[test]
        fn shell_handler_holds_the_registry_and_drains_a_front_cell_through_exit() {
            if std::env::var_os("CTX_FRONT_HOLD_PROBE").is_some() {
                return;
            }
            let answer =
                std::env::temp_dir().join(format!("ctx-front-hold-{}.answer", std::process::id()));
            let _ = std::fs::remove_file(&answer);
            let exe = std::env::current_exe().expect("the test executable");
            let mut helper = Command::new(exe)
                .args([
                    "--exact",
                    "front::tests::unix::hold_probe_helper",
                    "--quiet",
                    "--nocapture",
                ])
                .env("CTX_FRONT_HOLD_PROBE", &answer)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .expect("the probe helper starts");
            let deadline = Instant::now() + Duration::from_secs(20);
            let status = loop {
                if let Some(status) = helper.try_wait().expect("the probe status") {
                    break status;
                }
                if Instant::now() >= deadline {
                    stop(helper.id() as i32);
                    let _ = helper.kill();
                    panic!("the probe helper did not end");
                }
                std::thread::sleep(Duration::from_millis(10));
            };
            let text = std::fs::read_to_string(&answer).unwrap_or_default();
            let _ = std::fs::remove_file(&answer);
            assert!(status.success(), "the probe helper passed: {status:?}");
            assert_eq!(
                text, "code=143 locked=true cleaned=true",
                "the registry guard is held through the exit seam and the front cell drained"
            );
        }

        #[test]
        fn command_wraps_a_driver_script_with_bin_sh_when_asked() {
            let root =
                std::env::temp_dir().join(format!("ctx-front-command-{}", std::process::id()));
            let root_bytes = root.to_string_lossy().as_bytes().to_vec();
            let ws = FrontWorkspace {
                root: root_bytes.clone(),
                drawer: append_bytes(&root_bytes, b"/.contexture"),
                fallback_tmp: append_bytes(&root_bytes, b"/.contexture/tmp"),
                waits: Waits::product(),
                place: Vec::new(),
            };
            let mut input: &[u8] = b"";
            let call = FrontCall {
                workspace: Ok(ws.clone()),
                pwd: root_bytes.clone(),
                me: b"resolver".to_vec(),
                admission: Admission::Module,
                args: &[],
                input: &mut input,
                help: false,
                move_token: Vec::new(),
                env_driver: Vec::new(),
                scratch_root: Vec::new(),
                stop: Stop::none(),
                pid: b"1".to_vec(),
                start_token: None,
                nonce: Nonce::fixed(1),
                local_time: crate::sys::local_time,
                env_paths: EnvPaths::default(),
                arm: None,
                driver: None,
                out: Sink::capture(),
                err: Sink::capture(),
            };
            let front = Front::new(call, ws);
            let driver = append_bytes(&root_bytes, b"/driver");
            let direct = front
                .command(&driver, &[b"capability"], false)
                .expect("the direct command");
            assert_eq!(direct.get_program().as_encoded_bytes(), driver.as_slice());
            let script = front
                .command(&driver, &[], true)
                .expect("the script command");
            assert_eq!(script.get_program().as_encoded_bytes(), b"/bin/sh");
            let args: Vec<Vec<u8>> = script
                .get_args()
                .map(|a| a.as_encoded_bytes().to_vec())
                .collect();
            assert_eq!(args, vec![driver]);
        }

        fn append_bytes(a: &[u8], b: &[u8]) -> Vec<u8> {
            let mut v = a.to_vec();
            v.extend_from_slice(b);
            v
        }

        #[test]
        fn shell_signal_stops_every_child_in_flight() {
            if std::env::var_os("CTX_FRONT_SIGNAL_HELPER").is_some() {
                return;
            }
            let pids =
                std::env::temp_dir().join(format!("ctx-front-signal-{}.pids", std::process::id()));
            let _ = std::fs::remove_file(&pids);
            let exe = std::env::current_exe().expect("the test executable");
            let mut helper = Command::new(exe)
                .args([
                    "--exact",
                    "front::tests::unix::signal_child_helper",
                    "--quiet",
                    "--nocapture",
                ])
                .env("CTX_FRONT_SIGNAL_HELPER", &pids)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .expect("the helper starts");
            let deadline = Instant::now() + Duration::from_secs(20);
            let text = loop {
                if let Ok(t) = std::fs::read_to_string(&pids) {
                    if !t.trim().is_empty() {
                        break t;
                    }
                }
                assert!(Instant::now() < deadline, "the helper wrote its child pids");
                std::thread::sleep(Duration::from_millis(10));
            };
            let ids: Vec<i32> = text
                .split_whitespace()
                .filter_map(|w| w.parse().ok())
                .collect();
            assert_eq!(ids.len(), 2, "two slow children were in flight: {text}");
            let status = loop {
                if let Some(status) = helper.try_wait().expect("the helper status") {
                    break status;
                }
                if Instant::now() >= deadline {
                    stop(helper.id() as i32);
                    let _ = helper.kill();
                    panic!("the helper did not end by the shell signal handler");
                }
                std::thread::sleep(Duration::from_millis(10));
            };
            let deadline = Instant::now() + Duration::from_secs(5);
            let mut alive_any = true;
            while Instant::now() < deadline {
                alive_any = ids.iter().any(|&pid| alive(pid));
                if !alive_any {
                    break;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            if alive_any {
                for &pid in &ids {
                    stop(pid);
                }
            }
            let _ = std::fs::remove_file(&pids);
            assert_eq!(status.code(), Some(143), "the handler exits 143");
            assert!(
                !alive_any,
                "both slow children stopped by the shell signal handler"
            );
        }
    }

    use super::{
        Admission, Answer, DriverCall, DriverValue, EnvPaths, FrontEdge, Nonce, Opened, OpenedCall,
        Sink, Stop, Waits,
    };
    use std::cell::RefCell;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static NEXT: AtomicUsize = AtomicUsize::new(0);

    fn fixed_time(_format: &str) -> Vec<u8> {
        b"20260101-000000".to_vec()
    }

    fn scratch(label: &str) -> PathBuf {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../.contexture/tmp/opened-values")
            .join(format!("{label}-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for dir in [
            ".contexture/modules/note",
            ".contexture/tmp",
            ".contexture/storage/drivers/posix",
        ] {
            std::fs::create_dir_all(root.join(dir)).expect("test setup");
        }
        std::fs::write(root.join(".contexture/config"), "record.format: 2\n").expect("test setup");
        std::fs::write(root.join(".contexture/modules/note/data"), "key: <id>\n")
            .expect("test setup");
        let driver = root.join(format!(
            ".contexture/storage/drivers/posix/driver{}",
            crate::sys::EXE_SUFFIX
        ));
        std::fs::write(&driver, b"").expect("test setup");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&driver, std::fs::Permissions::from_mode(0o755))
                .expect("test setup");
        }
        root
    }

    fn bytes(p: &std::path::Path) -> Vec<u8> {
        p.to_string_lossy().as_bytes().to_vec()
    }

    fn append(a: &[u8], b: &[u8]) -> Vec<u8> {
        let mut v = a.to_vec();
        v.extend_from_slice(b);
        v
    }

    fn opened(root: &std::path::Path) -> Opened {
        let r = bytes(root);
        Opened::new(
            r.clone(),
            append(&r, b"/.contexture"),
            append(&r, b"/.contexture/tmp"),
            Waits::product(),
            Vec::new(),
        )
    }

    fn edge(root: &std::path::Path) -> FrontEdge {
        let r = bytes(root);
        FrontEdge {
            pwd: r.clone(),
            me: append(&r, b"/me"),
            help: false,
            env_driver: Vec::new(),
            scratch_root: append(&r, b"/.contexture/tmp"),
            stop: Stop::none(),
            move_token: Vec::new(),
            pid: b"4242".to_vec(),
            start_token: None,
            local_time: fixed_time,
            env_paths: EnvPaths::default(),
            nonce_seed: 17,
            driver: None,
        }
    }

    struct ProbeDriver {
        calls: RefCell<Vec<Vec<Vec<u8>>>>,
    }

    impl DriverValue for ProbeDriver {
        fn call(&self, call: DriverCall<'_>) -> Answer {
            self.calls.borrow_mut().push(call.args.to_vec());
            Answer {
                rc: 0,
                stdout: b"driver-answer\n".to_vec(),
                stderr: Vec::new(),
            }
        }
    }

    #[test]
    fn opened_and_edge_are_send_and_sync_and_opened_holds_exact_five_values() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<Opened>();
        assert_send_sync::<FrontEdge>();
        let root = scratch("sync");
        let o = opened(&root);
        assert_eq!(o.root, bytes(&root));
        assert_eq!(o.drawer, append(&bytes(&root), b"/.contexture"));
        assert_eq!(o.fallback_tmp, append(&bytes(&root), b"/.contexture/tmp"));
        assert_eq!(o.waits, Waits::product());
        assert_eq!(o.place, Vec::<u8>::new());
        std::fs::remove_dir_all(&root).expect("cleanup");
    }

    #[test]
    fn fallback_tmp_value_reads_its_two_values_and_defaults_an_empty_tmpdir() {
        assert_eq!(
            crate::posix::fallback_tmp_value(b"/var/tmp", b"ada"),
            b"/var/tmp/contexture-ada"
        );
        assert_eq!(
            crate::posix::fallback_tmp_value(b"", b"ada"),
            b"/tmp/contexture-ada"
        );
    }

    #[test]
    fn opened_call_carries_edge_values_and_call_overrides() {
        let root = scratch("call");
        let o = opened(&root);
        let driver = ProbeDriver {
            calls: RefCell::new(Vec::new()),
        };
        let args = vec![b"store.get".to_vec(), b"note".to_vec(), b"a".to_vec()];
        let mut input: &[u8] = b"";
        let got = o.call(
            &edge(&root),
            OpenedCall {
                admission: Admission::Module,
                args: &args,
                input: &mut input,
                move_token: b"tok".to_vec(),
                help: Some(false),
                env_driver: None,
                nonce: Nonce::fixed(5),
                arm: None,
                driver: Some(&driver),
                out: Sink::capture(),
                err: Sink::capture(),
            },
        );
        assert_eq!(got.rc, 0);
        assert_eq!(got.stdout, b"driver-answer\n");
        assert_eq!(
            driver.calls.borrow().as_slice(),
            &[vec![b"store.get".to_vec(), b"note".to_vec(), b"a".to_vec()]]
        );

        let mut refused_edge = edge(&root);
        refused_edge.help = true;
        let put_args = vec![b"store.put".to_vec(), b"note".to_vec(), b"a".to_vec()];
        let mut input: &[u8] = b"x";
        let refused = o.call(
            &refused_edge,
            OpenedCall {
                admission: Admission::Module,
                args: &put_args,
                input: &mut input,
                move_token: Vec::new(),
                help: None,
                env_driver: None,
                nonce: Nonce::fixed(5),
                arm: None,
                driver: Some(&driver),
                out: Sink::capture(),
                err: Sink::capture(),
            },
        );
        assert_eq!(refused.rc, 1);
        assert_eq!(
            refused.stderr,
            b"driver-resolver: ERROR: store.put refused in help mode: help writes nothing (ERR_INVALID_ARGUMENT)\n"
        );

        let mut input: &[u8] = b"x";
        let overridden = o.call(
            &refused_edge,
            OpenedCall {
                admission: Admission::Module,
                args: &put_args,
                input: &mut input,
                move_token: Vec::new(),
                help: Some(false),
                env_driver: None,
                nonce: Nonce::fixed(5),
                arm: None,
                driver: Some(&driver),
                out: Sink::capture(),
                err: Sink::capture(),
            },
        );
        assert_eq!(overridden.rc, 0);
        assert_eq!(overridden.stdout, b"driver-answer\n");
        std::fs::remove_dir_all(&root).expect("cleanup");
    }
}
