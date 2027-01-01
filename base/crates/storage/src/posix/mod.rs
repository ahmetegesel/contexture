//! The posix driver: the zero dependency storage driver of contract 6, store only, answering
//! the shell driver's calling convention byte for byte: capability, storage.health,
//! storage.healths, storage.place, storage.leftovers, and storage.sweep as its own methods, the
//! six store functions (store.list, store.get, store.put, store.delete, store.batch, store.scan),
//! and the optional store.promote and store.cond, over each namespace's declared data file, root,
//! and fallback root. The resolver's front door validates declarations and keys, filters listed
//! and scanned keys, answers the exact search over scan values, and turns the plain health facts
//! here into the verdict. Contract 6 names `storage.healths` a contract method beside
//! `storage.health` and `storage.place`, and knows the reserved `_decl` and `_trace` areas as
//! storage's own: the walk hides them from list, scan, and health presence, and the sweep and
//! leftovers probe never count or move them.
//!
//! A key's file is `<workspace>/<root>/<key><suffix>`; a namespace's fallback root is read after
//! its root and never written, and a put, a delete, or a batch first lifts the key's top folder
//! from the fallback to the root. Writes hold the namespace lock (a folder under the drawer's
//! lock folder holding its holder pid, shared with every other writer of the layout), a put is
//! a temp beside the key renamed over it, and a batch lands whole under one undo log kept in its
//! stage, which the next call of the namespace that writes or reads its data rolls back when the
//! batch's writer died. A hangup, interrupt, or termination after the declaration read rolls a
//! batch back, removes the temps and the stage, releases the lock, and exits 129, 130, or 143.

mod batch;
mod call;
pub(crate) mod held;
mod read;
pub(crate) use read::b64;
mod signal;
mod sweep;
mod undo;
mod walk;
mod write;

pub use crate::stop::{Stop, StopPoint};
pub use call::{Answer, Call, Nonce, Sink, Waits, Workspace};
pub(crate) use call::{End, FreezeGate};
pub use write::{take_namespace_lock, NamespaceLockFail};

use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::io::Read;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use crate::drawer::LookupError;
use crate::store_data;
use crate::sys::{env_bytes, is_dir, mkdir_p, os_bytes, path_of, writable};

pub(crate) const READ: &str = "ERR_STORAGE_READ";
pub(crate) const WRITE: &str = "ERR_STORAGE_WRITE";
pub(crate) const INVALID: &str = "ERR_INVALID_ARGUMENT";
pub(crate) const NOT_FOUND: &str = "ERR_ENTITY_NOT_FOUND";
pub(crate) const EXISTS: &str = "ERR_ENTITY_EXISTS";

pub(crate) use crate::sys::q;

/// The system temp's contexture folder for one user from the edge's TMPDIR and USER values.
pub fn fallback_tmp_value(tmpdir: &[u8], user: &[u8]) -> Vec<u8> {
    let base: &[u8] = if tmpdir.is_empty() { b"/tmp" } else { tmpdir };
    q(&[base, b"/contexture-", user])
}

/// The system temp's contexture folder for this user, read at the shell edge.
pub(crate) fn edge_fallback_tmp() -> Vec<u8> {
    fallback_tmp_value(&env_bytes("TMPDIR"), &env_bytes("USER"))
}

/// The drawer's scratch folder when it is (or can be made) a writable folder, else the fallback
/// temp folder handed in.
pub(crate) fn tmp_dir(ws: &[u8], fallback_tmp: &[u8]) -> Vec<u8> {
    let t = q(&[ws, b"/.contexture/tmp"]);
    if (is_dir(&t) && writable(&t)) || (mkdir_p(&t) && writable(&t)) {
        return t;
    }
    mkdir_p(fallback_tmp);
    fallback_tmp.to_vec()
}

/// The folder tmp_dir answers when it already stands, read without making either, so a read
/// writes nothing to find it; none when neither stands.
pub(crate) fn tmp_found(ws: &[u8], fallback_tmp: &[u8]) -> Option<Vec<u8>> {
    let t = q(&[ws, b"/.contexture/tmp"]);
    if is_dir(&t) && writable(&t) {
        return Some(t);
    }
    is_dir(fallback_tmp).then(|| fallback_tmp.to_vec())
}

/// The lock folder beside the drawer's scratch folder, made when absent, over a fallback temp
/// folder handed in.
pub(crate) fn lock_dir_of(ws: &[u8], fallback_tmp: &[u8]) -> Vec<u8> {
    let d = q(&[&tmp_dir(ws, fallback_tmp), b"/locks"]);
    mkdir_p(&d);
    d
}

/// The lock folder over the product fallback: a wrapper for tests and other callers outside the
/// file driver's call path, which hands the workspace value in.
pub fn lock_dir(ws: &[u8]) -> Vec<u8> {
    lock_dir_of(ws, &edge_fallback_tmp())
}

/// The namespace declaration's facts as the data reader answers them.
#[derive(Default)]
pub(crate) struct Sd {
    pub ns: Vec<u8>,
    pub root: Vec<u8>,
    pub suffix: Vec<u8>,
    pub keypat: Vec<u8>,
    pub fallback: Vec<u8>,
    /// the document rules' lines, then the @unsearched lines when asked
    pub docs: Vec<u8>,
}

/// Folder listings a read-only walk reuses within the call.
type FolderCache = HashMap<Vec<u8>, Option<HashSet<Vec<u8>>>>;

pub(crate) struct Drv<'a> {
    pub fname: Vec<u8>,
    pub ws: Vec<u8>,
    /// the name the driver answers under: the folder name of its part, posix for the core entry
    pub name: Vec<u8>,
    /// the relative place inside the workspace every declared root is prefixed with; empty for
    /// the core entry, which keeps every declared root where its declaration names it
    pub place: Vec<u8>,
    pub sd: Sd,
    /// the namespace lock's wait, handed in by the workspace value
    pub wait: Duration,
    pub waits: Waits,
    pub fallback_tmp: Vec<u8>,
    pub workspace: Result<Workspace, LookupError>,
    pub input: &'a mut dyn Read,
    pub help: bool,
    pub move_token: Vec<u8>,
    pub stop: Stop,
    pub pid: Vec<u8>,
    pub start_token: Option<u64>,
    pub nonce: Nonce,
    pub local_time: fn(&str) -> Vec<u8>,
    pub arm: Option<&'a (dyn Fn() + Sync)>,
    /// a key served from the fallback root: one notice line after an rc 0 read
    pub fb_served: bool,
    pub out: Sink,
    pub err: Sink,
    /// folder listings a read only walk reuses within the call
    pub cache: Option<FolderCache>,
    pub held: held::Guard,
    change: u64,
    track: bool,
    freeze: Option<FreezeGate>,
}

impl<'a> Drv<'a> {
    fn new(call: Call<'a>, wait: Duration) -> Self {
        Self::new_gated(call, wait, None)
    }

    fn new_gated(call: Call<'a>, wait: Duration, freeze: Option<FreezeGate>) -> Self {
        let fname = call.args.first().cloned().unwrap_or_default();
        let Call {
            workspace,
            name,
            place,
            input,
            help,
            move_token,
            scratch_root: _,
            stop,
            pid,
            start_token,
            nonce,
            local_time,
            arm,
            out,
            err,
            ..
        } = call;
        let (ws, fallback_tmp, waits) = match &workspace {
            Ok(w) => (w.root.clone(), w.fallback_tmp.clone(), w.waits),
            Err(_) => (Vec::new(), Vec::new(), Waits::product()),
        };
        let held = held::Guard::new(&ws, &fallback_tmp, &pid, waits);
        let track = arm.is_some() || crate::registry::app_handled();
        Drv {
            fname,
            ws,
            name,
            place,
            sd: Sd::default(),
            wait,
            waits,
            fallback_tmp,
            workspace,
            input,
            help,
            move_token,
            stop,
            pid,
            start_token,
            nonce,
            local_time,
            arm,
            fb_served: false,
            out,
            err,
            cache: None,
            held,
            change: crate::registry::change_id(),
            track,
            freeze,
        }
    }

    /// Registers the guard cell cleanup hold when the shell or app handler is armed.
    pub(crate) fn ensure_hold(&self) {
        if self.track {
            self.held.ensure_hold();
        }
    }

    /// Records that a batch that could not be rolled back keeps its lock and stage and names
    /// itself.
    pub(crate) fn retain_lock_notice(&mut self) {
        let ns = self.sd.ns.clone();
        self.held.with(|st| {
            st.retain_lock = true;
            if st.notice.is_none() {
                st.notice = Some(held::notice_line(&ns));
            }
        });
    }

    /// Records that a batch whose stage could not be removed keeps its lock and stage and names
    /// itself.
    pub(crate) fn retain_removal_notice(&mut self) {
        let ns = self.sd.ns.clone();
        self.held.with(|st| {
            st.retain_lock = true;
            if st.notice.is_none() {
                st.notice = Some(held::removal_notice_line(&ns));
            }
        });
    }

    fn into_answer(mut self, end: End) -> Answer {
        self.settle();
        let stdout = self.out.bytes();
        let stderr = self.err.bytes();
        Answer {
            rc: end.0,
            stdout,
            stderr,
        }
    }

    /// The one fixed stderr line of a refusal, then its exit code.
    pub fn refuse(&mut self, rc: i32, code: &str, msg: &[u8]) -> End {
        let line = crate::fail::Refusal::new(rc, code, msg).render(&self.fname);
        let _ = self.err.write_all(&line);
        End(rc)
    }

    /// A batch's one failure line, framed by its action.
    pub fn batch_refuse(
        &mut self,
        rc: i32,
        n: usize,
        op: &[u8],
        key: &[u8],
        code: &str,
        msg: &[u8],
    ) -> End {
        let line = q(&[
            b"store.batch: error: action ",
            n.to_string().as_bytes(),
            b" (",
            op,
            b" '",
            key,
            b"'): ",
            msg,
            b" (",
            code.as_bytes(),
            b")\n",
        ]);
        let _ = self.err.write_all(&line);
        End(rc)
    }

    /// Bytes of the answer on stdout; an output that refuses them refuses the call rc 2.
    pub fn answer(&mut self, b: &[u8]) -> Result<(), End> {
        if self.out.write_all(b).is_err() {
            return Err(self.refuse(2, WRITE, b"the answer cannot be written"));
        }
        Ok(())
    }

    /// The one notice line of a read that served a key from the fallback root.
    pub fn notice(&mut self) {
        if self.fb_served {
            let line = q(&[
                &self.fname,
                b": notice: namespace '",
                &self.sd.ns,
                b"' was read from its deprecated fallback root\n",
            ]);
            let _ = self.err.write_all(&line);
        }
    }

    /// The call's end once it answered: what it holds given back, then rc 0.
    pub fn done(&mut self) -> End {
        self.settle();
        End(0)
    }

    /// Gives back what the call holds now, then appends the retained notice line when the
    /// call failed to roll a batch back.
    pub fn settle(&mut self) {
        self.held.settle();
        if let Some(line) = self.held.take_notice() {
            let _ = self.err.write_all(&line);
        }
    }

    /// The declaration facts of the namespace, read in process by the data reader without
    /// validating or refusing them: the front door validated the declaration already. From here
    /// a hangup, interrupt, or termination cleans up and exits 129, 130, or 143. A data read
    /// first settles a batch a dead writer left.
    pub fn store_data(&mut self, fname: &[u8], ns: &[u8]) -> Result<(), End> {
        self.fname = fname.to_vec();
        let lookup = match &self.workspace {
            Ok(w) => Ok(w.root.clone()),
            Err(e) => Err((e.rc(), e.code(), e.message())),
        };
        let ws = match lookup {
            Ok(ws) => ws,
            Err((rc, code, msg)) => return Err(self.refuse(rc, code, &msg)),
        };
        if let Some(arm) = self.arm {
            arm();
        }
        let with_unsearched = matches!(fname, b"storage.leftovers" | b"storage.sweep");
        let f = store_data::raw_facts(&ws, ns, with_unsearched);
        self.sd = Sd {
            ns: f.ns,
            root: f.root,
            suffix: f.suffix,
            keypat: f.keypat,
            fallback: f.fallback,
            docs: f.docs,
        };
        if !self.place.is_empty() {
            self.sd.root = q(&[&self.place, b"/", &self.sd.root]);
            if !self.sd.fallback.is_empty() {
                self.sd.fallback = q(&[&self.place, b"/", &self.sd.fallback]);
            }
        }
        self.ws = ws;
        let ns = self.sd.ns.clone();
        self.held.with(|st| st.ns = ns);
        if matches!(fname, b"store.list" | b"store.get" | b"store.scan") {
            self.recover_for_read()?;
        }
        Ok(())
    }

    /// The posix mapping of a validated key in the root.
    pub fn path(&self, key: &[u8]) -> Vec<u8> {
        q(&[&self.ws, b"/", &self.sd.root, b"/", key, &self.sd.suffix])
    }

    pub fn root_dir(&self) -> Vec<u8> {
        q(&[&self.ws, b"/", &self.sd.root])
    }

    pub fn fallback_dir(&self) -> Vec<u8> {
        q(&[&self.ws, b"/", &self.sd.fallback])
    }

    /// The storage move's own call toward this driver: its freeze marker beside the namespace
    /// locks stands, its holder pid lives and equals the token the resolver passed on
    /// (CTX_STORAGE_MOVE), and the marker names this driver as the target.
    pub fn move_own(&self) -> bool {
        let token = &self.move_token;
        if token.is_empty() || !token.iter().all(u8::is_ascii_digit) {
            return false;
        }
        let mark = q(&[
            &lock_dir_of(&self.ws, &self.fallback_tmp),
            b"/storage-moving",
        ]);
        if !is_dir(&mark) {
            return false;
        }
        let first = |f: &[u8]| -> Vec<u8> {
            let b = std::fs::read(path_of(&q(&[&mark, b"/", f]))).unwrap_or_default();
            b.split(|&c| c == b'\n').next().unwrap_or_default().to_vec()
        };
        let pid = first(b"pid");
        pid.as_slice() == token.as_slice()
            && first(b"target").as_slice() == self.name.as_slice()
            && crate::sys::alive_since(&pid, &q(&[&mark, b"/pid"]))
    }

    pub fn out_write(&mut self, b: &[u8]) -> std::io::Result<()> {
        self.out.write_all(b)
    }
}

pub(crate) use crate::text::driver_esc as esc;

/// Lines of the standard input as the shell's read -r gives them: split at newlines, a last
/// line without one still read, NUL bytes dropped.
pub(crate) fn stdin_lines(input: &mut dyn Read) -> Vec<Vec<u8>> {
    let mut all = Vec::new();
    let _ = input.read_to_end(&mut all);
    all.retain(|&c| c != 0);
    let mut lines: Vec<Vec<u8>> = all.split(|&c| c == b'\n').map(|l| l.to_vec()).collect();
    if lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    lines
}

/// The payload decode of the batch's key= and the search's query=: \n, \t, \r, and any other
/// escaped byte as itself, a lone trailing backslash dropped.
pub(crate) use crate::text::unescape;

/// Runs one file driver call over the values handed in. Answers the exit code, the answer's
/// bytes, and the error's bytes; ends no process; the guard gives back what the call held on
/// every way out, a panic included, rolling back before it releases the lock.
pub fn call(call: Call<'_>) -> Answer {
    call_gated(call, None)
}

/// Runs one file driver call with the front door's freeze gate carried in, checked again after
/// the in-memory driver wait and before the namespace lock is taken on disk.
pub(crate) fn call_gated(call: Call<'_>, gate: Option<FreezeGate>) -> Answer {
    let cmd = call.args.first().cloned().unwrap_or_default();
    let rest: Vec<Vec<u8>> = call.args.iter().skip(1).cloned().collect();
    let wait = match &call.workspace {
        Ok(w) => w.waits.lock,
        Err(_) => Waits::product().lock,
    };
    let mut d = match gate {
        Some(g) => Drv::new_gated(call, wait, Some(g)),
        None => Drv::new(call, wait),
    };
    let end = call::dispatch(&mut d, &cmd, &rest);
    d.into_answer(end)
}

/// A failing input reader handed to a direct call or built at the edge when the standard input
/// cannot be taken: every read answers the same error.
pub(crate) struct FailingRead {
    kind: std::io::ErrorKind,
    msg: String,
}

impl Read for FailingRead {
    fn read(&mut self, _buf: &mut [u8]) -> std::io::Result<usize> {
        Err(std::io::Error::new(self.kind, self.msg.clone()))
    }
}

static EDGE_SEQ: AtomicU64 = AtomicU64::new(0);

/// The posix driver's entry: the six store functions, and the capability, health, place,
/// leftovers, sweep, promote, and cond commands, over the namespace the arguments name.
///
/// The core entry takes the name `posix` and no place and reads no environment value: the name
/// and place are internal value arguments a starter hands directly to `main_named`. They are
/// not a user setting, configuration key, CLI flag, or documented switch, and the core entry's
/// printed and stored bytes are unchanged.
pub fn main(args: &[OsString]) -> i32 {
    main_named(args, b"posix", b"")
}

/// The driver's entry over the name and place handed in: the internal value contract for a
/// starter that runs this driver under its own part folder name at its own relative place.
/// Direct tests and the tests' thin second driver call it with their own values; `main` passes
/// the core entry's name and no place.
pub fn main_named(args: &[OsString], name: &[u8], place: &[u8]) -> i32 {
    let a: Vec<Vec<u8>> = args.iter().map(|s| os_bytes(s)).collect();
    let pwd = crate::sys::shell_pwd();
    let workspace = crate::drawer::find(&pwd).map(|drawer| {
        let root = crate::drawer::workspace_root(&drawer);
        Workspace {
            root,
            drawer,
            fallback_tmp: edge_fallback_tmp(),
            waits: Waits::product(),
        }
    });
    let help = env_bytes("CTX_HELP") == b"1";
    let move_token = env_bytes("CTX_STORAGE_MOVE");
    let scratch_root = env_bytes("CTX_SCRATCH_ROOT");
    let stop = Stop::from_edge(&env_bytes("CTX_BATCH_TEST_STOP"));
    let pid_num = std::process::id();
    let pid = pid_num.to_string().into_bytes();
    let start_token = crate::sys::own_start_token();
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let seq = EDGE_SEQ.fetch_add(0x9e37_79b9_7f4a_7c15, Ordering::Relaxed);
    let nonce = Nonce::edge(nanos ^ (u64::from(pid_num) << 32) ^ seq);
    let mut input: Box<dyn Read> = match crate::sys::stdin_reader() {
        Ok(r) => r,
        Err(e) => Box::new(FailingRead {
            kind: e.kind(),
            msg: e.to_string(),
        }),
    };
    let out = Sink::live(crate::sys::stdout_writer_send());
    let err = Sink::live(Ok(Box::new(std::io::stderr())));
    let arm_fn: fn() = signal::arm_hook;
    let arm: &(dyn Fn() + Sync) = &arm_fn;
    let c = Call {
        workspace,
        name: name.to_vec(),
        place: place.to_vec(),
        args: &a,
        input: &mut *input,
        help,
        move_token,
        scratch_root,
        stop,
        pid,
        start_token,
        nonce,
        local_time: crate::sys::local_time,
        arm: Some(arm),
        out,
        err,
    };
    call(c).rc
}
