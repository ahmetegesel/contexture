//! The fixture driver: the storage driver of contract 5, store only, answering the shell
//! driver's calling convention byte for byte: capability, storage.health, storage.place,
//! storage.leftovers, and storage.sweep as its own methods, the six store functions (store.list, store.get,
//! store.put, store.delete, store.batch, store.scan), and the optional store.promote and
//! store.cond, over each namespace's declared data file, root, and fallback root. The resolver
//! front door validates declarations and keys, filters list and scan keys, answers exact search
//! over scan values, and turns the plain health facts into the verdict.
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
mod read;
mod sweep;
mod undo;
mod walk;
mod write;

use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::io::Write;
use std::sync::{Mutex, MutexGuard, Once};

use ctx_storage::store_data;
use ctx_storage::sys::{
    dirname, env_bytes, is_dir, is_root, mkdir_p, os_bytes, path_of, shell_pwd, stdout_writer,
    writable,
};

pub(crate) const READ: &str = "ERR_STORAGE_READ";
pub(crate) const WRITE: &str = "ERR_STORAGE_WRITE";
pub(crate) const INVALID: &str = "ERR_INVALID_ARGUMENT";
pub(crate) const NOT_FOUND: &str = "ERR_ENTITY_NOT_FOUND";
pub(crate) const EXISTS: &str = "ERR_ENTITY_EXISTS";

pub(crate) use ctx_storage::sys::q;

/// What a call holds that its cleanup gives back: the namespace lock, its temps, a batch's stage
/// folder, and a batch's undo log from its records' write to the stage's removal.
struct State {
    ws: Vec<u8>,
    lock: Option<Vec<u8>>,
    temps: Vec<Vec<u8>>,
    stage: Option<Vec<u8>>,
    undo: Option<undo::Log>,
}

static STATE: Mutex<State> = Mutex::new(State {
    ws: Vec::new(),
    lock: None,
    temps: Vec::new(),
    stage: None,
    undo: None,
});
static TRAPS: Once = Once::new();

fn state() -> MutexGuard<'static, State> {
    crate::lock::held(&STATE)
}

/// The system temp's contexture folder for this user.
fn tmp_fallback() -> Vec<u8> {
    let mut base = env_bytes("TMPDIR");
    if base.is_empty() {
        base = b"/tmp".to_vec();
    }
    q(&[&base, b"/contexture-", &env_bytes("USER")])
}

/// The drawer's scratch folder when it is (or can be made) a writable folder, else the system
/// temp's contexture folder for this user.
pub(crate) fn tmp_dir(ws: &[u8]) -> Vec<u8> {
    let t = q(&[ws, b"/.contexture/tmp"]);
    if (is_dir(&t) && writable(&t)) || (mkdir_p(&t) && writable(&t)) {
        return t;
    }
    let d = tmp_fallback();
    mkdir_p(&d);
    d
}

/// The folder tmp_dir answers when it already stands, read without making either, so a read
/// writes nothing to find it; none when neither stands.
pub(crate) fn tmp_found(ws: &[u8]) -> Option<Vec<u8>> {
    let t = q(&[ws, b"/.contexture/tmp"]);
    if is_dir(&t) && writable(&t) {
        return Some(t);
    }
    let d = tmp_fallback();
    is_dir(&d).then_some(d)
}

/// The lock folder beside the drawer's scratch folder, made when absent.
pub(crate) fn lock_dir(ws: &[u8]) -> Vec<u8> {
    let d = q(&[&tmp_dir(ws), b"/locks"]);
    mkdir_p(&d);
    d
}

fn unlock(st: &mut State) {
    let Some(lock) = st.lock.take() else { return };
    ctx_storage::lockdir::release(&lock, std::process::id().to_string().as_bytes());
    let base = lock_dir(&st.ws);
    let mut p = dirname(&lock);
    while p != base && !is_root(&p) {
        if std::fs::remove_dir(path_of(&p)).is_err() {
            break;
        }
        p = dirname(&p);
    }
}

/// What the call holds given back: a batch's log settled (rolled back, or its committed prune
/// finished), its stage removed unless the rollback failed, which keeps the stage and its log
/// for the next writer, then the temps and the lock.
fn cleanup(st: &mut State) {
    let settled = st
        .undo
        .take()
        .is_none_or(|log| log.settle() || log.mark != undo::LOG);
    for t in std::mem::take(&mut st.temps) {
        let _ = ctx_storage::sys::remove_file(&t);
    }
    if let Some(s) = st.stage.take() {
        if settled {
            undo::remove_stage(&s);
        }
    }
    unlock(st);
}

fn on_signal(code: i32) -> ! {
    let mut st = state();
    cleanup(&mut st);
    ctx_storage::sys::exit_now(code)
}

/// The call ends: what it holds given back, then the exit code.
pub(crate) fn finish(code: i32) -> ! {
    let mut st = state();
    cleanup(&mut st);
    let _ = std::io::stderr().flush();
    std::process::exit(code)
}

/// The fixture's place: the configuration's storage.root, else the part's `place` file, else
/// .contexture/<name>, a relative folder inside the workspace with no dot or parent segment.
pub(crate) fn fixture_place(
    ws: &[u8],
    part: &[u8],
    name: &[u8],
) -> Result<Vec<u8>, (i32, &'static str, Vec<u8>)> {
    let file = q(&[ws, b"/.contexture/config"]);
    let mut place = match ctx_storage::conf::get_file(&file, b"storage.root") {
        Ok(Some(v)) => v,
        Ok(None) => crate::seam::part_place(part, name),
        Err(_) => return Err((2, READ, b"cannot read the workspace configuration".to_vec())),
    };
    while place.last() == Some(&b'/') {
        place.pop();
    }
    let bad = place.is_empty()
        || place.first() == Some(&b'/')
        || place.split(|&c| c == b'/').any(|s| s == b".." || s == b".");
    if bad {
        return Err((
            1,
            INVALID,
            b"the fixture driver's place (storage.root) must name a folder inside the workspace"
                .to_vec(),
        ));
    }
    Ok(place)
}

/// The workspace root: the shared drawer lookup from the logical working folder, which the
/// resolver's validated CTX_DIR and the walk make one.
fn find_workspace_root() -> Result<Vec<u8>, ctx_storage::drawer::LookupError> {
    let dir = ctx_storage::drawer::find(&shell_pwd())?;
    Ok(ctx_storage::drawer::workspace_root(&dir))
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

pub(crate) struct Drv {
    pub fname: Vec<u8>,
    pub ws: Vec<u8>,
    /// the driver name the part answers, the name of its folder
    pub name: Vec<u8>,
    /// the part folder, for its declared seams
    pub part: Vec<u8>,
    /// the fixture's relative place, every declared root prefixed with it
    pub place: Vec<u8>,
    /// whether the live flip-scan seam is on
    pub flip_live: bool,
    pub sd: Sd,
    /// a key served from the fallback root: one notice line after an rc 0 read
    pub fb_served: bool,
    out: Option<Box<dyn Write>>,
    /// folder listings a read only walk reuses within the call
    cache: Option<FolderCache>,
}

impl Drv {
    fn new(fname: &[u8], name: &[u8], part: &[u8]) -> Self {
        Drv {
            fname: fname.to_vec(),
            ws: Vec::new(),
            name: name.to_vec(),
            part: part.to_vec(),
            place: Vec::new(),
            flip_live: false,
            sd: Sd::default(),
            fb_served: false,
            out: None,
            cache: None,
        }
    }

    /// The one fixed stderr line of a refusal, then the call ends.
    pub fn refuse(&self, rc: i32, code: &str, msg: &[u8]) -> ! {
        let line = ctx_storage::fail::Refusal::new(rc, code, msg).render(&self.fname);
        let _ = std::io::stderr().write_all(&line);
        finish(rc)
    }

    /// A batch's one failure line, framed by its action.
    pub fn batch_refuse(
        &self,
        rc: i32,
        n: usize,
        op: &[u8],
        key: &[u8],
        code: &str,
        msg: &[u8],
    ) -> ! {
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
        let _ = std::io::stderr().write_all(&line);
        finish(rc)
    }

    /// Bytes of the answer on stdout; an output that refuses them refuses the call rc 2.
    pub fn answer(&mut self, b: &[u8]) {
        if self.out.is_none() {
            match stdout_writer() {
                Ok(w) => self.out = Some(w),
                Err(_) => self.refuse(2, WRITE, b"the answer cannot be written"),
            }
        }
        if self.out.as_mut().is_some_and(|w| w.write_all(b).is_err()) {
            self.refuse(2, WRITE, b"the answer cannot be written");
        }
    }

    /// The one notice line of a read that served a key from the fallback root.
    pub fn notice(&self) {
        if self.fb_served {
            let line = q(&[
                &self.fname,
                b": notice: namespace '",
                &self.sd.ns,
                b"' was read from its deprecated fallback root\n",
            ]);
            let _ = std::io::stderr().write_all(&line);
        }
    }

    /// The declaration facts of the namespace read in process without validating or refusing
    /// them: the resolver's front door validated the declaration already. From here a hangup,
    /// interrupt, or termination cleans up and exits 129, 130, or 143. A data read first settles
    /// a batch a dead writer left.
    pub fn store_data(&mut self, fname: &[u8], ns: &[u8]) {
        self.fname = fname.to_vec();
        let ws = match find_workspace_root() {
            Ok(ws) => ws,
            Err(e) => self.refuse(e.rc(), e.code(), &e.message()),
        };
        state().ws = ws.clone();
        TRAPS.call_once(|| ctx_storage::sys::on_signals(on_signal));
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
        let place = match fixture_place(&ws, &self.part, &self.name) {
            Ok(p) => p,
            Err((rc, code, msg)) => self.refuse(rc, code, &msg),
        };
        self.sd.root = q(&[&place, b"/", &self.sd.root]);
        if !self.sd.fallback.is_empty() {
            self.sd.fallback = q(&[&place, b"/", &self.sd.fallback]);
        }
        self.place = place;
        self.ws = ws;
        if matches!(fname, b"store.list" | b"store.get" | b"store.scan") {
            self.recover_for_read();
        }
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
        let token = env_bytes("CTX_STORAGE_MOVE");
        if token.is_empty() || !token.iter().all(u8::is_ascii_digit) {
            return false;
        }
        let mark = q(&[&lock_dir(&self.ws), b"/storage-moving"]);
        if !is_dir(&mark) {
            return false;
        }
        let first = |f: &[u8]| -> Vec<u8> {
            let b = std::fs::read(path_of(&q(&[&mark, b"/", f]))).unwrap_or_default();
            b.split(|&c| c == b'\n').next().unwrap_or_default().to_vec()
        };
        let pid = first(b"pid");
        pid == token
            && first(b"target") == self.name
            && ctx_storage::sys::alive_since(&pid, &q(&[&mark, b"/pid"]))
    }
}

pub(crate) use ctx_storage::text::driver_esc as esc;

/// Lines of the standard input as the shell's read -r gives them: split at newlines, a last
/// line without one still read, NUL bytes dropped.
pub(crate) fn stdin_lines() -> Vec<Vec<u8>> {
    use std::io::Read;
    let mut all = Vec::new();
    let _ = std::io::stdin().lock().read_to_end(&mut all);
    all.retain(|&c| c != 0);
    let mut lines: Vec<Vec<u8>> = all.split(|&c| c == b'\n').map(|l| l.to_vec()).collect();
    if lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    lines
}

/// The payload decode of the batch's key= and the search's query=: \n, \t, \r, and any other
/// escaped byte as itself, a lone trailing backslash dropped.
pub(crate) use ctx_storage::text::unescape;

/// The posix driver's entry: the six store functions, store.search, and the capability,
/// health, leftovers, sweep, promote, and cond commands, over the namespace the arguments name.
/// The part's name and place and the suite's seams answer before any store call.
pub fn main(argv0: &std::ffi::OsStr, args: &[OsString]) -> i32 {
    let a: Vec<Vec<u8>> = args.iter().map(|s| os_bytes(s)).collect();
    let cmd = a.first().cloned().unwrap_or_default();
    let rest: Vec<Vec<u8>> = a.iter().skip(1).cloned().collect();
    let name = crate::seam::part_name(argv0);
    let part = crate::seam::part_dir(argv0);
    if crate::seam::on(argv0, "fail-behavior") {
        return 2;
    }
    if crate::seam::on(argv0, "slow-behavior") {
        crate::seam::hold(argv0, "twin-behavior.pid");
        return 2;
    }
    if cmd == b"store.batch" {
        if crate::seam::on(argv0, "fail-batch") {
            let line = b"store.batch: error: the twin refuses this batch (ERR_STORAGE_WRITE)\n";
            let _ = std::io::stderr().write_all(line);
            return 2;
        }
        if crate::seam::on(argv0, "slow-batch") {
            crate::seam::hold(argv0, "twin-batch.pid");
            return 2;
        }
    }
    if cmd == b"store.scan"
        && crate::seam::on(argv0, "slow-check")
        && crate::seam::configured(&crate::seam::workspace(), &name)
    {
        crate::seam::hold(argv0, "twin-scan.pid");
        return 2;
    }
    let mut d = Drv::new(&cmd, &name, &part);
    d.flip_live = crate::seam::on(argv0, "flip-scan");
    match cmd.as_slice() {
        b"capability" => {
            d.answer(&q(&[
                b"{\"driver\":\"",
                &esc(&name),
                b"\",\"version\":\"5.0.0\",\"contract\":\"5\",\"store\":[\"list\",\"get\",\"put\",\"delete\",\"batch\",\"scan\"],\"search_modes\":[{\"name\":\"exact\",\"description\":\"a case-insensitive substring of one line, the first matching line as the snippet, alike on every driver\"}],\"optional\":[\"store\",\"store.promote\",\"store.cond\"]}",
            ]));
            d.answer(b"\n");
            0
        }
        b"store.list" => read::list(&mut d, &rest),
        b"store.get" => read::get(&mut d, &rest),
        b"store.put" => write::put(&mut d, &rest),
        b"store.delete" => write::delete(&mut d, &rest),
        b"store.cond" => write::cond(&mut d, &rest),
        b"store.batch" => batch::batch(&mut d, &rest),
        b"store.scan" => read::scan(&mut d, &rest),
        b"store.promote" => write::promote(&mut d, &rest),
        b"storage.health" | b"storage.leftovers" | b"storage.place" => {
            if rest.is_empty() {
                d.refuse(1, INVALID, &q(&[&cmd, b" takes the namespace"]));
            }
            if rest.len() > 1 {
                d.refuse(1, INVALID, &q(&[b"unexpected argument '", &rest[1], b"'"]));
            }
            match cmd.as_slice() {
                b"storage.health" => read::health(&mut d, &rest[0]),
                b"storage.place" => read::place(&mut d, &rest[0]),
                _ => sweep::leftovers(&mut d, &rest[0]),
            }
        }
        b"storage.sweep" => sweep::sweep(&mut d, &rest),
        _ => d.refuse(
            2,
            "ERR_CAPABILITY_UNSUPPORTED",
            &q(&[b"unknown function '", &cmd, b"'"]),
        ),
    }
}

/// The call's end once it answered: what it holds given back, then rc 0.
pub(crate) fn done() -> i32 {
    finish(0)
}

#[cfg(test)]
mod tests {
    use super::read::place_line;
    use super::{fixture_place, INVALID};
    use std::ffi::OsString;
    use std::io::Write;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    const START: &[u8] = b"\x1eFIXTURE_START\x1e\n";
    const END: &[u8] = b"\x1eFIXTURE_END\x1e\n";

    fn scratch(label: &str) -> PathBuf {
        let root = std::env::current_dir()
            .expect("the fixture test's working folder")
            .join("target")
            .join(format!("fixture-place-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join(".contexture/tmp")).expect("the fixture test's scratch");
        std::fs::write(root.join(".contexture/config"), "record.format: 1\n")
            .expect("the fixture test's scratch");
        root
    }

    fn put_data(root: &Path, rel: &str, text: &str) {
        let p = root.join(rel);
        if let Some(dir) = p.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        std::fs::write(p, text).expect("the fixture test's scratch");
    }

    /// The fixture driver's own entry run in a child of this test binary, since its entry
    /// exits the process; argv0 names the part folder so its name and place are the fixture's.
    #[test]
    fn fixture_child_helper() {
        let Ok(raw) = std::env::var("CTX_FIXTURE_CHILD_ARGS") else {
            return;
        };
        let argv0 = std::env::var_os("CTX_FIXTURE_CHILD_ARGV0").unwrap_or_default();
        let args: Vec<OsString> = if raw.is_empty() {
            Vec::new()
        } else {
            raw.split('\n').map(OsString::from).collect()
        };
        let mut out = std::io::stdout();
        let _ = out.write_all(START);
        let _ = out.flush();
        let rc = super::main(std::ffi::OsStr::new(&argv0), &args);
        let _ = out.write_all(END);
        let _ = out.flush();
        std::process::exit(rc);
    }

    fn between(out: &[u8]) -> Vec<u8> {
        let Some(s) = out.windows(START.len()).position(|w| w == START) else {
            return out.to_vec();
        };
        let rest = &out[s + START.len()..];
        if let Some(e) = rest.windows(END.len()).position(|w| w == END) {
            rest[..e].to_vec()
        } else {
            rest.to_vec()
        }
    }

    fn fixture_child(root: &Path, args: &[&str]) -> (i32, String, String) {
        let argv0 = root
            .join(".contexture/extensions/storage/drivers/fixture/driver")
            .to_string_lossy()
            .into_owned();
        let out = Command::new(std::env::current_exe().expect("the test binary"))
            .args([
                "--exact",
                "driver::tests::fixture_child_helper",
                "--quiet",
                "--nocapture",
            ])
            .current_dir(root)
            .env("CTX_FIXTURE_CHILD_ARGS", args.join("\n"))
            .env("CTX_FIXTURE_CHILD_ARGV0", argv0)
            .env(
                "CTX_CEILING_DIRECTORIES",
                root.to_string_lossy().into_owned(),
            )
            .env("TMPDIR", root.join(".contexture/tmp"))
            .env_remove("CTX_DIR")
            .env_remove("CTX_MODULE")
            .env_remove("CTX_STORE_WORKSPACE")
            .output()
            .expect("the fixture child");
        (
            out.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&between(&out.stdout)).into_owned(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    }

    #[test]
    fn storage_place_answers_the_fixture_place_prefixed_root_and_alias() {
        let root = scratch("place");
        put_data(
            &root,
            ".contexture/modules/notes/data",
            "root: .contexture/notes\nkey: <id>\n",
        );
        put_data(
            &root,
            ".contexture/extensions/modules/kb/data",
            "root: .contexture/docs\nkey: <repo>/<slug>\n",
        );
        put_data(
            &root,
            ".contexture/extensions/.state/pkg.files",
            "module kb docs\n",
        );
        let (rc, out, err) = fixture_child(&root, &["storage.place", "notes"]);
        assert_eq!(rc, 0, "{err}");
        assert_eq!(err, "");
        assert_eq!(
            out,
            "{\"namespace\":\"notes\",\"root\":\".contexture/fixture/.contexture/notes\"}\n"
        );
        let (rc, out, err) = fixture_child(&root, &["storage.place", "kb"]);
        assert_eq!(rc, 0, "{err}");
        assert_eq!(err, "");
        assert_eq!(
            out,
            "{\"namespace\":\"kb\",\"root\":\".contexture/fixture/kb\"}\n"
        );
        // configured storage.root replaces the default place
        std::fs::write(
            root.join(".contexture/config"),
            "record.format: 1\nstorage.root: custom/place\n",
        )
        .expect("the fixture test's scratch");
        let (rc, out, err) = fixture_child(&root, &["storage.place", "notes"]);
        assert_eq!(rc, 0, "{err}");
        assert_eq!(err, "");
        assert_eq!(
            out,
            "{\"namespace\":\"notes\",\"root\":\"custom/place/.contexture/notes\"}\n"
        );
        // the part's own place file answers when no storage.root is configured
        std::fs::write(root.join(".contexture/config"), "record.format: 1\n")
            .expect("the fixture test's scratch");
        let part = root.join(".contexture/extensions/storage/drivers/fixture");
        let _ = std::fs::create_dir_all(&part);
        std::fs::write(part.join("place"), "part/place\n").expect("the fixture test's scratch");
        let (rc, out, err) = fixture_child(&root, &["storage.place", "notes"]);
        assert_eq!(rc, 0, "{err}");
        assert_eq!(err, "");
        assert_eq!(
            out,
            "{\"namespace\":\"notes\",\"root\":\"part/place/.contexture/notes\"}\n"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn storage_place_refuses_its_missing_and_extra_argument_directly() {
        let root = scratch("args");
        put_data(
            &root,
            ".contexture/modules/notes/data",
            "root: .contexture/notes\nkey: <id>\n",
        );
        let (rc, out, err) = fixture_child(&root, &["storage.place"]);
        assert_eq!(rc, 1);
        assert_eq!(out, "");
        assert_eq!(
            err,
            "storage.place: error: storage.place takes the namespace (ERR_INVALID_ARGUMENT)\n"
        );
        let (rc, out, err) = fixture_child(&root, &["storage.place", "notes", "extra"]);
        assert_eq!(rc, 1);
        assert_eq!(out, "");
        assert_eq!(
            err,
            "storage.place: error: unexpected argument 'extra' (ERR_INVALID_ARGUMENT)\n"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_place_line_keeps_its_json_escaping_and_empty_root() {
        assert_eq!(
            place_line(b"notes", b".contexture/fixture/.contexture/notes"),
            b"{\"namespace\":\"notes\",\"root\":\".contexture/fixture/.contexture/notes\"}\n"
        );
        assert_eq!(
            place_line(b"ns", b""),
            b"{\"namespace\":\"ns\",\"root\":\"\"}\n"
        );
        assert_eq!(
            place_line(b"kb", b".contexture/fixture/kb"),
            b"{\"namespace\":\"kb\",\"root\":\".contexture/fixture/kb\"}\n"
        );
    }

    #[test]
    fn the_fixture_place_defaults_to_its_name_folder_and_refuses_a_bad_config() {
        let root = scratch("default");
        let part = root.join("part");
        let _ = std::fs::create_dir_all(&part);
        let ws = root.to_string_lossy().into_owned().into_bytes();
        let part_b = part.to_string_lossy().into_owned().into_bytes();
        assert_eq!(
            fixture_place(&ws, &part_b, b"fixture").expect("the default place"),
            b".contexture/fixture"
        );
        std::fs::write(
            root.join(".contexture/config"),
            "storage.root: ../outside\n",
        )
        .expect("the fixture test's scratch");
        let err = fixture_place(&ws, &part_b, b"fixture").expect_err("the bad place");
        assert_eq!(err.0, 1);
        assert_eq!(err.1, INVALID);
        assert_eq!(
            err.2,
            b"the fixture driver's place (storage.root) must name a folder inside the workspace"
        );
        let _ = std::fs::remove_dir_all(&root);
    }
}
