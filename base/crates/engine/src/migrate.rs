//! ctx migrate: the workspace format migration. It reads the drawer's record format and the
//! ctx version that stamped it, plans the steps (the record's root move, the pointer rewrite,
//! and the format stamp), prints every step's changes, and on a run backs the changed data up,
//! holds the storage layer's moving freeze with its token, runs the steps, and stamps each one
//! so an interrupted run resumes from the last stamped step. A drawer newer than this ctx is
//! refused by the drawer lookup, naming the ctx that wrote it; a shell-era drawer answers its
//! plan and stops at the format 0 step, which the workspace migration's phase B adds.

use std::ffi::OsString;
use std::process::{Command, Stdio};

use ctx_record::store::Store;
use ctx_storage::flags;
use ctx_storage::sys::{
    env_bytes, is_dir, is_file, local_time, mkdir_p, os_bytes, path_of, placed, q, remove_tree,
    searchable,
};

use crate::emit::{put, To};
use crate::listing::Drawer;
use crate::refuse;

/// The ctx version every format stamp records.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

const FORMAT_KEY: &[u8] = b"record.format";
const WRITTEN_KEY: &[u8] = b"record.written-by";

/// The unit record's roots as the builtin declaration names them: the current root and the
/// deprecated fallback. The plan reads both so a unit held in both is refused before any move.
const UNITS_ROOT: &[u8] = b".contexture/units";
const FALLBACK_ROOT: &[u8] = b".contexture/sessions";

const USAGE: &[u8] = b"usage: ctx migrate [--dry-run]

Migrates the workspace's record to this ctx's format: the record's root move (every unit still
in the storage layer's deprecated root moves whole), the pointer rewrite (every REF and REFS
value in an old form becomes its full address), and the format stamp (record.format 1 and the
writing ctx version). On a run it backs the changed data up, holds the storage layer's moving
freeze, and stamps each completed step, so an interrupted run resumes from its last stamped
step. A drawer newer than this ctx refuses, naming the ctx that wrote it; a shell-era drawer
prints its plan and stops at the format 0 step, which the next phase adds.

options:
  --dry-run    print the plan and each step's changes, writing nothing
  --help, -h   print this usage message and exit
";

const INVALID: &[u8] = b"ERR_INVALID_ARGUMENT";
const WRITE: &[u8] = b"ERR_STORAGE_WRITE";

/// A step of the migration, in run order.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    RootMove,
    PointerRewrite,
    RecordFormat,
}

impl Step {
    fn id(self) -> &'static [u8] {
        match self {
            Step::RootMove => b"root-move",
            Step::PointerRewrite => b"pointer-rewrite",
            Step::RecordFormat => b"record-format",
        }
    }
}

/// One artifact holding an old pointer, as the plan found it.
struct Held {
    unit: Vec<u8>,
    key: Vec<u8>,
    count: usize,
}

/// The plan: the units seen, the units in the deprecated root, the artifacts to rewrite, the
/// stamped version found, and the steps in order.
struct Plan {
    units: Vec<Vec<u8>>,
    root_units: Vec<Vec<u8>>,
    both_roots: Vec<Vec<u8>>,
    rewrites: Vec<Held>,
    format: u64,
    written: Option<Vec<u8>>,
    steps: Vec<Step>,
}

impl Plan {
    fn has_record_steps(&self) -> bool {
        self.steps
            .iter()
            .any(|s| matches!(s, Step::RootMove | Step::PointerRewrite))
    }
}

/// One refusal line, printed, and its exit code.
fn refuse_now(rc: i32, code: &[u8], msg: &[u8]) -> i32 {
    put(To::Err, &refuse::line(b"ctx migrate", Some(code), msg));
    rc
}

/// A storage refusal relayed under the migration's label, its code kept.
fn relay(what: &[u8], f: &ctx_record::store::Fail) -> i32 {
    let line = f.stderr.split(|&c| c == b'\n').next().unwrap_or_default();
    let line = line
        .strip_prefix(b"driver-resolver: ERROR: ")
        .unwrap_or(line);
    let mut out = q(&[b"ctx migrate: error: ", what, b": ", line]);
    if !out.ends_with(b"\n") {
        out.push(b'\n');
    }
    put(To::Err, &out);
    f.rc
}

fn warn(msg: &[u8]) {
    put(To::Err, &q(&[b"ctx migrate: note: ", msg, b"\n"]));
}

pub fn main(d: &Drawer, format: u64, args: &[OsString]) -> i32 {
    let a: Vec<Vec<u8>> = args.iter().map(|s| os_bytes(s)).collect();
    let (mut dry, mut help) = (false, false);
    for one in &a {
        match flags::classify(one) {
            flags::Kind::Flag {
                name: b"dry-run",
                value: None,
            } if !dry => dry = true,
            flags::Kind::Flag {
                name: b"help",
                value: None,
            }
            | flags::Kind::Short(b"-h")
                if !help =>
            {
                help = true
            }
            _ => {
                return refuse_now(
                    1,
                    INVALID,
                    &q(&[
                        b"unknown argument '",
                        one,
                        b"' (ctx migrate takes --dry-run)",
                    ]),
                )
            }
        }
    }
    if help {
        if a.len() > 1 {
            return refuse_now(1, INVALID, b"help is ctx migrate --help alone");
        }
        put(To::Out, USAGE);
        return 0;
    }
    if format == 0 {
        return shell_era(dry);
    }
    current(d, dry)
}

/// The shell-era drawer's plan: the format 0 step is phase B's; the dry run prints it, and a
/// run stops before any write.
fn shell_era(dry: bool) -> i32 {
    put(
        To::Out,
        b"ctx migrate: plan (shell-era drawer, record format 0)\n",
    );
    put(
        To::Out,
        b"  step format-0: [not built in this ctx yet] back up and remove the runtime copies, rewrite the package lines as extension lines, reinstall the installed extensions from their sources, rewrite the loader files, seed the LF block, write record.format 1, and recompose\n",
    );
    if dry {
        put(To::Out, b"dry run: 1 step, nothing written\n");
        return 0;
    }
    refuse_now(
        2,
        b"ERR_CAPABILITY_UNSUPPORTED",
        b"the format 0 step is not built into this ctx yet (workspace-migrate phase B adds it)",
    )
}

/// A unit-scoped view of the record's keys.
struct Keys {
    units: Vec<Vec<u8>>,
    by_unit: std::collections::BTreeMap<Vec<u8>, Vec<Vec<u8>>>,
}

fn key_split(key: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    let slash = key.iter().position(|&c| c == b'/')?;
    if slash == 0 || slash + 1 >= key.len() {
        return None;
    }
    Some((key[..slash].to_vec(), key[slash + 1..].to_vec()))
}

fn refs_artifact(rest: &[u8]) -> bool {
    matches!(rest, b"backlog" | b"knowledge" | b"journal")
        || (rest.starts_with(b"lanes/")
            && (rest.ends_with(b"/recipe")
                || rest.ends_with(b"/journal")
                || rest.ends_with(b"/report")))
}

fn collect_keys(store: &Store) -> Result<Keys, i32> {
    let keys = match store.list(b"") {
        Ok(k) => k,
        Err(f) => return Err(relay(b"cannot list the record's keys", &f)),
    };
    let mut units: Vec<Vec<u8>> = Vec::new();
    let mut by_unit: std::collections::BTreeMap<Vec<u8>, Vec<Vec<u8>>> =
        std::collections::BTreeMap::new();
    for key in keys {
        let Some((unit, rest)) = key_split(&key) else {
            continue;
        };
        if !ctx_record::engine::ident_valid(&unit) {
            continue;
        }
        if rest == b"state" && !units.iter().any(|u| u == &unit) {
            units.push(unit.clone());
        }
        by_unit.entry(unit).or_default().push(key);
    }
    units.sort();
    Ok(Keys { units, by_unit })
}

/// Whether the last read was served from the namespace's deprecated fallback root.
fn from_fallback(store: &Store) -> bool {
    store
        .notice
        .borrow()
        .windows(b"deprecated fallback root".len())
        .any(|w| w == b"deprecated fallback root")
}

/// The drawer's configuration value for the given key, none when absent or unreadable.
fn config_value(dir: &[u8], key: &[u8]) -> Option<Vec<u8>> {
    ctx_storage::conf::get_file(&q(&[dir, b"/config"]), key)
        .ok()
        .flatten()
}

/// Whether a unit folder stands in the current root and in the deprecated fallback root. The
/// builtin unit declaration names both; a driver that maps its roots elsewhere still reports a
/// fallback read through the store notice below.
fn root_presence(root: &[u8], unit: &[u8]) -> (bool, bool) {
    (
        is_dir(&q(&[root, b"/", UNITS_ROOT, b"/", unit])),
        is_dir(&q(&[root, b"/", FALLBACK_ROOT, b"/", unit])),
    )
}

fn plan(store: &Store, d: &Drawer) -> Result<Plan, i32> {
    let keys = collect_keys(store)?;
    let mut root_units: Vec<Vec<u8>> = Vec::new();
    let mut both_roots: Vec<Vec<u8>> = Vec::new();
    let mut rewrites: Vec<Held> = Vec::new();
    for unit in &keys.units {
        let (in_root, in_fallback) = root_presence(&d.root, unit);
        if in_fallback && !root_units.iter().any(|u| u == unit) {
            root_units.push(unit.clone());
        }
        if in_root && in_fallback && !both_roots.iter().any(|u| u == unit) {
            both_roots.push(unit.clone());
        }
        store.notice.borrow_mut().clear();
        match store.get(&q(&[unit, b"/state"])) {
            Ok(Some(_)) => {
                if from_fallback(store) && !root_units.iter().any(|u| u == unit) {
                    root_units.push(unit.clone());
                }
            }
            Ok(None) => {}
            Err(f) => {
                return Err(relay(
                    &q(&[b"cannot read the state of unit '", unit, b"'"]),
                    &f,
                ))
            }
        }
        for key in keys.by_unit.get(unit).into_iter().flatten() {
            let Some((_, rest)) = key_split(key) else {
                continue;
            };
            if !refs_artifact(&rest) {
                continue;
            }
            store.notice.borrow_mut().clear();
            let bytes = match store.get(key) {
                Ok(Some(bytes)) => bytes,
                Ok(None) => continue,
                Err(f) => return Err(relay(&q(&[b"cannot read '", key, b"'"]), &f)),
            };
            if from_fallback(store) && !root_units.iter().any(|u| u == unit) {
                root_units.push(unit.clone());
            }
            let (_, count) = rewrite_text(&bytes, unit, &d.root);
            if count > 0 {
                rewrites.push(Held {
                    unit: unit.clone(),
                    key: key.clone(),
                    count,
                });
            }
        }
    }
    let format = ctx_storage::drawer::format(&d.dir).unwrap_or(1);
    let written = config_value(&d.dir, WRITTEN_KEY);
    let mut steps: Vec<Step> = Vec::new();
    if !root_units.is_empty() {
        steps.push(Step::RootMove);
    }
    if !rewrites.is_empty() {
        steps.push(Step::PointerRewrite);
    }
    let format_ok = config_value(&d.dir, FORMAT_KEY).as_deref() == Some(b"1");
    if !format_ok || written.as_deref() != Some(VERSION.as_bytes()) {
        steps.push(Step::RecordFormat);
    }
    Ok(Plan {
        units: keys.units,
        root_units,
        both_roots,
        rewrites,
        format,
        written,
        steps,
    })
}

fn listing(units: &[Vec<u8>]) -> Vec<u8> {
    let mut out = Vec::new();
    for (i, u) in units.iter().enumerate() {
        if i > 0 {
            out.extend_from_slice(b", ");
        }
        out.extend_from_slice(u);
    }
    out
}

fn written_phrase(written: Option<&[u8]>) -> Vec<u8> {
    match written {
        Some(v) if !v.is_empty() => q(&[b"written by ctx ", v]),
        _ => b"written by no ctx yet".to_vec(),
    }
}

fn print_plan(p: &Plan) {
    put(
        To::Out,
        &q(&[
            b"ctx migrate: plan (record.format ",
            p.format.to_string().as_bytes(),
            b", ",
            &written_phrase(p.written.as_deref()),
            b")\n",
        ]),
    );
    for step in &p.steps {
        match step {
            Step::RootMove => {
                let mut line = q(&[
                    b"  step root-move: check ",
                    p.units.len().to_string().as_bytes(),
                    b" units; ",
                    p.root_units.len().to_string().as_bytes(),
                    b" in the deprecated root (",
                ]);
                line.extend_from_slice(&listing(&p.root_units));
                line.extend_from_slice(b"); ");
                if p.both_roots.is_empty() {
                    line.extend_from_slice(
                        b"a unit held in both roots refuses the run and moves nothing",
                    );
                } else {
                    line.extend_from_slice(&q(&[
                        b"a unit held in both roots (",
                        &listing(&p.both_roots),
                        b") refuses the run and moves nothing",
                    ]));
                }
                line.push(b'\n');
                put(To::Out, &line);
            }
            Step::PointerRewrite => {
                let values: usize = p.rewrites.iter().map(|h| h.count).sum();
                let mut line = q(&[
                    b"  step pointer-rewrite: ",
                    values.to_string().as_bytes(),
                    b" old pointer",
                    if values == 1 { &b""[..] } else { &b"s"[..] },
                    b" in ",
                    p.rewrites.len().to_string().as_bytes(),
                    b" artifacts (",
                ]);
                for (i, h) in p.rewrites.iter().enumerate() {
                    if i > 0 {
                        line.extend_from_slice(b", ");
                    }
                    line.extend_from_slice(&q(&[
                        &h.unit,
                        b"/",
                        h.key
                            .strip_prefix(&q(&[&h.unit, b"/"])[..])
                            .unwrap_or(&h.key),
                        b": ",
                        h.count.to_string().as_bytes(),
                    ]));
                }
                line.extend_from_slice(b")\n");
                put(To::Out, &line);
            }
            Step::RecordFormat => {
                put(
                    To::Out,
                    &q(&[
                        b"  step record-format: write record.format 1 and record.written-by ctx ",
                        VERSION.as_bytes(),
                        b" (now ",
                        &written_phrase(p.written.as_deref()),
                        b")\n",
                    ]),
                );
            }
        }
    }
}

/// The one refusal a both-roots unit takes before any move; the store's own promote refusal
/// keeps the same words and code for a driver whose roots the plan cannot see.
fn both_refusal(units: &[Vec<u8>]) -> i32 {
    let unit = units.first().map(Vec::as_slice).unwrap_or_default();
    refuse_now(
        1,
        b"ERR_ENTITY_EXISTS",
        &q(&[
            b"key prefix '",
            unit,
            b"/' is held in both roots of namespace 'unit'",
        ]),
    )
}

fn current(d: &Drawer, dry: bool) -> i32 {
    let store = Store::open(&d.root, b"unit");
    // A dry run is the write-free proof: the plan's reads must not settle a dead writer's batch,
    // which the storage read does under help mode (CTX_HELP=1) as help writes nothing. A real
    // run clears an inherited help mode so its own reads recover as a writer does.
    let saved_help = std::env::var_os("CTX_HELP");
    if dry {
        std::env::set_var("CTX_HELP", "1");
    } else {
        std::env::remove_var("CTX_HELP");
    }
    let planned = plan(&store, d);
    if dry {
        match saved_help {
            Some(v) => std::env::set_var("CTX_HELP", v),
            None => std::env::remove_var("CTX_HELP"),
        }
    }
    let p = match planned {
        Ok(p) => p,
        Err(rc) => return rc,
    };
    print_plan(&p);
    if dry {
        if p.steps.is_empty() {
            put(To::Out, b"dry run: nothing to migrate, nothing written\n");
        } else {
            put(
                To::Out,
                format!(
                    "dry run: {} step{}, nothing written\n",
                    p.steps.len(),
                    if p.steps.len() == 1 { "" } else { "s" }
                )
                .as_bytes(),
            );
        }
        return 0;
    }
    run(d, &store, p)
}

/// The steps' resume stamps under the drawer's scratch.
struct State {
    dir: Vec<u8>,
}

impl State {
    fn new(d: &Drawer) -> State {
        State {
            dir: q(&[&d.root, b"/.contexture/tmp/migrate/state"]),
        }
    }

    fn exists(&self) -> bool {
        is_dir(&self.dir)
    }

    fn stamp(&self, step: Step) -> bool {
        let steps = q(&[&self.dir, b"/steps"]);
        if !mkdir_p(&steps) {
            return false;
        }
        let body = q(&[
            b"ctx ",
            VERSION.as_bytes(),
            b" ",
            &local_time("%Y-%m-%dT%H:%M:%S"),
            b"\n",
        ]);
        std::fs::write(path_of(&q(&[&steps, b"/", step.id()])), body).is_ok()
    }

    fn stamped(&self, step: Step) -> Option<Vec<u8>> {
        std::fs::read(path_of(&q(&[&self.dir, b"/steps/", step.id()])))
            .ok()
            .map(|b| b.trim_ascii().to_vec())
    }

    fn backup(&self) -> Option<Vec<u8>> {
        std::fs::read(path_of(&q(&[&self.dir, b"/backup"])))
            .ok()
            .map(|b| b.trim_ascii().to_vec())
            .filter(|b| !b.is_empty())
    }

    fn set_backup(&self, path: &[u8]) {
        if mkdir_p(&self.dir) {
            let _ = std::fs::write(path_of(&q(&[&self.dir, b"/backup"])), q(&[path, b"\n"]));
        }
    }

    fn clear(&self) {
        let _ = remove_tree(&self.dir);
    }
}

/// The storage layer's moving freeze, held with this run's pid as its token, and released on
/// every exit. A killed run leaves a stale marker the next take reports and clears.
struct Freeze {
    resolver: Vec<u8>,
    root: Vec<u8>,
    pid: Vec<u8>,
    held: bool,
}

fn resolver(d: &Drawer) -> Option<Vec<u8>> {
    [
        placed(&q(&[&d.dir, b"/storage/scripts/driver-resolver"])),
        placed(&q(&[
            &d.root,
            b"/base/.contexture/storage/scripts/driver-resolver",
        ])),
    ]
    .into_iter()
    .find(|p| is_file(p) && searchable(p))
}

fn core(
    root: &[u8],
    resolver: &[u8],
    args: &[&[u8]],
    token: Option<&[u8]>,
) -> std::io::Result<std::process::Output> {
    let mut c = Command::new(path_of(resolver));
    for a in args {
        c.arg(path_of(a));
    }
    c.current_dir(path_of(root))
        .env("CTX_ROOT", path_of(root))
        .env("CTX_STORE_WORKSPACE", path_of(root))
        .env_remove("CTX_DIR")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    match token {
        Some(t) => {
            c.env("CTX_STORAGE_MOVE", path_of(t));
        }
        None => {
            c.env_remove("CTX_STORAGE_MOVE");
        }
    }
    ctx_storage::entry::child(&mut c);
    c.output()
}

/// The freeze state line: free, held <target>, or stale <target>.
fn freeze_state(root: &[u8], resolver: &[u8]) -> Option<Vec<u8>> {
    let out = core(root, resolver, &[b"move-state"], None).ok()?;
    if !out.status.success() {
        return None;
    }
    Some(
        out.stdout
            .split(|&c| c == b'\n')
            .next()
            .unwrap_or_default()
            .trim_ascii()
            .to_vec(),
    )
}

impl Freeze {
    fn take(d: &Drawer, configured: &[u8]) -> Result<Freeze, i32> {
        let Some(resolver) = resolver(d) else {
            return Err(refuse_now(
                2,
                b"ERR_DRIVER_NOT_FOUND",
                b"the storage core resolver is not installed, so the move's freeze cannot be held",
            ));
        };
        let pid = std::process::id().to_string().into_bytes();
        let flag = q(&[b"--driver=", configured]);
        let out = match core(
            &d.root,
            &resolver,
            &[&flag, b"move-freeze", &pid, configured],
            None,
        ) {
            Ok(o) => o,
            Err(e) => {
                return Err(refuse_now(
                    2,
                    b"ERR_STORAGE_WRITE",
                    &q(&[
                        b"the storage freeze cannot be taken: ",
                        e.to_string().as_bytes(),
                    ]),
                ))
            }
        };
        if !out.status.success() {
            return Err(relay_resolver(
                &out.stderr,
                b"the storage freeze cannot be taken",
            ));
        }
        if !out.stderr.is_empty() {
            put(To::Err, &out.stderr);
        }
        std::env::set_var("CTX_STORAGE_MOVE", path_of(&pid));
        Ok(Freeze {
            resolver,
            root: d.root.clone(),
            pid,
            held: true,
        })
    }

    fn release(&mut self) -> bool {
        if !self.held {
            return true;
        }
        let ok = match core(
            &self.root,
            &self.resolver,
            &[b"move-release", &self.pid],
            None,
        ) {
            Ok(o) if o.status.success() => true,
            Ok(o) => {
                if !o.stderr.is_empty() {
                    put(To::Err, &o.stderr);
                }
                false
            }
            Err(e) => {
                warn(&q(&[
                    b"the storage freeze cannot be released: ",
                    e.to_string().as_bytes(),
                ]));
                false
            }
        };
        if ok {
            self.held = false;
            std::env::remove_var("CTX_STORAGE_MOVE");
        }
        ok
    }
}

impl Drop for Freeze {
    fn drop(&mut self) {
        if self.held {
            let _ = self.release();
        }
    }
}

/// A resolver refusal's first line relayed under the migration's label, its code kept.
fn relay_resolver(stderr: &[u8], what: &[u8]) -> i32 {
    let line = stderr.split(|&c| c == b'\n').next().unwrap_or_default();
    let body = line
        .strip_prefix(b"driver-resolver: ERROR: ")
        .unwrap_or(line);
    put(
        To::Err,
        &q(&[b"ctx migrate: error: ", what, b": ", body, b"\n"]),
    );
    2
}

fn backup(d: &Drawer, store: &Store, state: &State, p: &Plan) -> Result<Vec<u8>, i32> {
    if let Some(prev) = state.backup() {
        if is_dir(&prev) {
            return Ok(prev);
        }
    }
    let stamp = q(&[
        &local_time("%Y%m%d-%H%M%S"),
        b"-",
        std::process::id().to_string().as_bytes(),
    ]);
    let dir = q(&[&d.root, b"/.contexture/backups/migrate-", &stamp]);
    if !mkdir_p(&dir) {
        return Err(refuse_now(
            2,
            WRITE,
            b"cannot create the migration's backup folder",
        ));
    }
    let mut manifest = q(&[
        b"ctx migrate backup\nctx: ",
        VERSION.as_bytes(),
        b"\nrecord.format: ",
        p.format.to_string().as_bytes(),
        b"\nwritten-by: ",
    ]);
    match &p.written {
        Some(v) => manifest.extend_from_slice(v),
        None => manifest.extend_from_slice(b"none"),
    }
    manifest.extend_from_slice(b"\nsteps:");
    for step in &p.steps {
        manifest.extend_from_slice(b" ");
        manifest.extend_from_slice(step.id());
    }
    manifest.push(b'\n');
    if std::fs::write(path_of(&q(&[&dir, b"/MANIFEST"])), manifest).is_err() {
        return Err(refuse_now(
            2,
            WRITE,
            b"cannot write the migration's backup manifest",
        ));
    }
    let conf = q(&[&d.dir, b"/config"]);
    if is_file(&conf) {
        let bytes = std::fs::read(path_of(&conf)).unwrap_or_default();
        if std::fs::write(path_of(&q(&[&dir, b"/config.before"])), bytes).is_err() {
            return Err(refuse_now(
                2,
                WRITE,
                b"cannot back the workspace configuration up",
            ));
        }
    }
    for h in &p.rewrites {
        let Ok(Some(bytes)) = store.get(&h.key) else {
            return Err(refuse_now(
                2,
                b"ERR_STORAGE_READ",
                &q(&[b"cannot read '", &h.key, b"' for the backup"]),
            ));
        };
        let rel = q(&[b"/files/", &h.key, b".md"]);
        let at = q(&[&dir, &rel]);
        if let Some(parent) = at
            .iter()
            .rposition(|&c| c == b'/')
            .map(|i| at[..i].to_vec())
        {
            if !mkdir_p(&parent) {
                return Err(refuse_now(2, WRITE, b"cannot create a backup folder"));
            }
        }
        if std::fs::write(path_of(&at), &bytes).is_err() {
            return Err(refuse_now(
                2,
                WRITE,
                &q(&[b"cannot back '", &h.key, b"' up"]),
            ));
        }
    }
    state.set_backup(&dir);
    Ok(dir)
}

fn run(d: &Drawer, store: &Store, p: Plan) -> i32 {
    if !p.both_roots.is_empty() {
        return both_refusal(&p.both_roots);
    }
    let state = State::new(d);
    let resuming = state.exists();
    put(
        To::Out,
        format!(
            "ctx migrate: {} step{}{}\n",
            p.steps.len(),
            if p.steps.len() == 1 { "" } else { "s" },
            if resuming {
                ", resuming from the last stamped step"
            } else {
                ""
            }
        )
        .as_bytes(),
    );
    if resuming {
        for step in [Step::RootMove, Step::PointerRewrite, Step::RecordFormat] {
            if let Some(stamp) = state.stamped(step) {
                put(
                    To::Out,
                    &q(&[
                        b"resume: ",
                        step.id(),
                        b" already stamped at ",
                        &stamp,
                        b"\n",
                    ]),
                );
            }
        }
    }
    let configured = ctx_storage::conf::driver(&d.dir).unwrap_or_else(|| b"posix".to_vec());
    let freeze_line = resolver(d).and_then(|r| freeze_state(&d.root, &r));
    if let Some(line) = &freeze_line {
        if line.starts_with(b"held") {
            return refuse_now(
                2,
                b"ERR_STORAGE_LOCKED",
                &q(&[
                    b"the storage layer is being moved by a live holder (",
                    line,
                    b"); retry after that move ends",
                ]),
            );
        }
        if line.starts_with(b"stale") {
            warn(&q(&[
                b"a dead holder left the storage freeze (",
                line,
                b"); the take clears it and the run resumes",
            ]));
        }
    }
    let freeze = if p.has_record_steps()
        || freeze_line
            .as_deref()
            .is_some_and(|l| l.starts_with(b"stale"))
    {
        match Freeze::take(d, &configured) {
            Ok(f) => Some(f),
            Err(rc) => return rc,
        }
    } else {
        None
    };
    if freeze.is_some() {
        put(
            To::Out,
            &q(&[
                b"ctx migrate: storage freeze taken with driver '",
                &configured,
                b"'\n",
            ]),
        );
    }
    if p.steps.is_empty() {
        if resuming {
            state.clear();
        }
        if let Some(mut f) = freeze {
            f.release();
        }
        put(
            To::Out,
            &q(&[
                b"ctx migrate: nothing left to migrate; record.format 1, written by ctx ",
                VERSION.as_bytes(),
                b"\nmigrated: 0\n",
            ]),
        );
        return 0;
    }
    let backup_dir = match backup(d, store, &state, &p) {
        Ok(b) => b,
        Err(rc) => return rc,
    };
    put(To::Out, &q(&[b"ctx migrate: backup ", &backup_dir, b"\n"]));
    let mut done_now = 0;
    for step in &p.steps {
        if state.stamped(*step).is_some() {
            continue;
        }
        let outcome = match step {
            Step::RootMove => root_move(store, &p),
            Step::PointerRewrite => pointer_rewrite(d, store, &p),
            Step::RecordFormat => record_format(d, &p),
        };
        if outcome != 0 {
            put(
                To::Err,
                &q(&[
                    b"ctx migrate: error: stopped at ",
                    step.id(),
                    b"; the steps stamped before it stay stamped, so a rerun resumes from it\n",
                ]),
            );
            if let Some(mut f) = freeze {
                f.release();
            }
            return outcome;
        }
        if state.stamp(*step) {
            put(To::Out, &q(&[b"step ", step.id(), b": done; stamped\n"]));
        } else {
            warn(&q(&[
                b"the step stamp of ",
                step.id(),
                b" cannot be written; a rerun repeats the step, which is safe",
            ]));
        }
        done_now += 1;
        if env_bytes("CTX_MIGRATE_TEST_STOP") == step.id() {
            put(
                To::Err,
                b"ctx migrate: error: stopped by CTX_MIGRATE_TEST_STOP after the step stamp (ERR_INVALID_ARGUMENT)\n",
            );
            if let Some(mut f) = freeze {
                f.release();
            }
            return 1;
        }
    }
    state.clear();
    if let Some(mut f) = freeze {
        if !f.release() {
            warn(b"the storage freeze could not be released; the next run clears the dead marker");
        }
    }
    put(
        To::Out,
        &q(&[
            b"migrated: ",
            done_now.to_string().as_bytes(),
            b" step",
            if done_now == 1 { b"" } else { b"s" },
            b"; record.format 1, written by ctx ",
            VERSION.as_bytes(),
            b"\n",
        ]),
    );
    0
}

fn root_move(store: &Store, p: &Plan) -> i32 {
    if !p.both_roots.is_empty() {
        return both_refusal(&p.both_roots);
    }
    let mut moved = 0usize;
    for unit in &p.units {
        let prefix = q(&[unit, b"/"]);
        match store.promote(&prefix) {
            Ok(answer) => {
                if answer
                    .windows(b"\"state\":\"moved\"".len())
                    .any(|w| w == b"\"state\":\"moved\"")
                {
                    moved += 1;
                }
            }
            Err(f) => return relay(&q(&[b"the root move of unit '", unit, b"' refused"]), &f),
        }
    }
    put(
        To::Out,
        &q(&[
            b"  root-move: ",
            p.units.len().to_string().as_bytes(),
            b" units checked, ",
            moved.to_string().as_bytes(),
            b" moved out of the deprecated root\n",
        ]),
    );
    0
}

fn pointer_rewrite(d: &Drawer, store: &Store, p: &Plan) -> i32 {
    let mut values = 0usize;
    for h in &p.rewrites {
        let Ok(Some(bytes)) = store.get(&h.key) else {
            return refuse_now(
                2,
                b"ERR_STORAGE_READ",
                &q(&[b"cannot read '", &h.key, b"' to rewrite its pointers"]),
            );
        };
        let (after, count) = rewrite_text(&bytes, &h.unit, &d.root);
        if count > 0 {
            if let Err(f) = store.put(&h.key, &after) {
                return relay(&q(&[b"cannot write '", &h.key, b"' rewritten"]), &f);
            }
            values += count;
        }
    }
    put(
        To::Out,
        &q(&[
            b"  pointer-rewrite: ",
            values.to_string().as_bytes(),
            b" pointer",
            if values == 1 { &b""[..] } else { &b"s"[..] },
            b" rewritten in ",
            p.rewrites.len().to_string().as_bytes(),
            b" artifacts\n",
        ]),
    );
    0
}

fn write_key(d: &Drawer, key: &[u8], value: &[u8]) -> Result<(), i32> {
    match crate::config::writer::apply(&d.dir, key, crate::config::writer::Mode::Set(value)) {
        Ok(()) => Ok(()),
        Err(f) => Err(refuse_now(
            f.rc,
            if f.rc == 2 { WRITE } else { INVALID },
            &q(&[b"cannot write '", key, b"' in the workspace configuration"]),
        )),
    }
}

fn record_format(d: &Drawer, p: &Plan) -> i32 {
    if let Err(rc) = write_key(d, WRITTEN_KEY, VERSION.as_bytes()) {
        return rc;
    }
    if let Err(rc) = write_key(d, FORMAT_KEY, b"1") {
        return rc;
    }
    put(
        To::Out,
        &q(&[
            b"  record-format: record.format 1 and record.written-by ctx ",
            VERSION.as_bytes(),
            b" (was ",
            &written_phrase(p.written.as_deref()),
            b")\n",
        ]),
    );
    0
}

/// The migration's one token rewrite: every REF and REFS value in an old form becomes its full
/// address, the rest of the line byte for byte. The token class table is the write check's own
/// suggestion, so a write's suggestion and the migration's rewrite name the same address.
fn rewrite_text(bytes: &[u8], unit: &[u8], root: &[u8]) -> (Vec<u8>, usize) {
    let mut out = Vec::with_capacity(bytes.len());
    let mut count = 0usize;
    let mut start = 0usize;
    while start < bytes.len() {
        let end = bytes[start..]
            .iter()
            .position(|&c| c == b'\n')
            .map(|i| start + i + 1)
            .unwrap_or(bytes.len());
        let line = &bytes[start..end];
        let (rewritten, n) = rewrite_line(line, unit, root);
        out.extend_from_slice(&rewritten);
        count += n;
        start = end;
    }
    (out, count)
}

fn rewrite_line(line: &[u8], unit: &[u8], root: &[u8]) -> (Vec<u8>, usize) {
    let (body, ending) = match line.strip_suffix(b"\n") {
        Some(b) => match b.strip_suffix(b"\r") {
            Some(x) => (x, &line[x.len()..]),
            None => (b, &line[b.len()..]),
        },
        None => (line, &line[line.len()..]),
    };
    if let Some(v) = body.strip_prefix(b"  REF:") {
        return rewrite_value(body, b"  REF:".len(), v, unit, root, ending);
    }
    if let Some(v) = body.strip_prefix(b"  REFS:") {
        return rewrite_refs(body, b"  REFS:".len(), v, unit, root, ending);
    }
    (line.to_vec(), 0)
}

/// A REF value: the whole trimmed value is one token, perhaps quoted; a value with prose or a
/// placeholder stays as it stands, as the shell's NOTE move is not ported here.
fn rewrite_value(
    body: &[u8],
    at: usize,
    value: &[u8],
    unit: &[u8],
    root: &[u8],
    ending: &[u8],
) -> (Vec<u8>, usize) {
    let lead = value.len() - value.trim_ascii_start().len();
    let v = value.trim_ascii_start();
    let v = v.trim_ascii_end();
    if v.is_empty() || v.iter().any(|&c| c == b' ' || c == b'\t') {
        return (q(&[body, ending]), 0);
    }
    let (quoted, token) = match (v.first(), v.last()) {
        (Some(b'"'), Some(b'"')) if v.len() >= 2 => (true, &v[1..v.len() - 1]),
        _ => (false, v),
    };
    if token.is_empty() {
        return (q(&[body, ending]), 0);
    }
    let Some(full) = crate::unit_verbs::refs_wire::suggest(root, token, unit) else {
        return (q(&[body, ending]), 0);
    };
    if full == token {
        return (q(&[body, ending]), 0);
    }
    let start = at + lead;
    let end = start + v.len();
    let replacement = if quoted {
        q(&[b"\"", &full, b"\""])
    } else {
        full
    };
    let mut out = body[..start].to_vec();
    out.extend_from_slice(&replacement);
    out.extend_from_slice(&body[end..]);
    out.extend_from_slice(ending);
    (out, 1)
}

/// A REFS value: an optional bracket, comma separated items; each item's first token is
/// rewritten and the rest of the item kept.
fn rewrite_refs(
    body: &[u8],
    at: usize,
    value: &[u8],
    unit: &[u8],
    root: &[u8],
    ending: &[u8],
) -> (Vec<u8>, usize) {
    let lead = value.len() - value.trim_ascii_start().len();
    let mut v = value.trim_ascii_start();
    let mut tail = &value[value.len()..];
    let bracketed = v.first() == Some(&b'[');
    if bracketed {
        let Some(close) = v.iter().rposition(|&c| c == b']') else {
            return (q(&[body, ending]), 0);
        };
        tail = &v[close..];
        v = &v[1..close];
    }
    let base = at + lead + usize::from(bracketed);
    let mut out = body[..base].to_vec();
    let mut count = 0usize;
    let mut pos = 0usize;
    let mut first = true;
    while pos <= v.len() {
        let end = v[pos..]
            .iter()
            .position(|&c| c == b',')
            .map(|i| pos + i)
            .unwrap_or(v.len());
        let item = &v[pos..end];
        if !first {
            out.push(b',');
        }
        first = false;
        let item_lead = item.len() - item.trim_ascii_start().len();
        let item_trim = item.trim_ascii();
        let token_len = item_trim
            .iter()
            .position(|&c| c == b' ' || c == b'\t')
            .unwrap_or(item_trim.len());
        let token = &item_trim[..token_len];
        let replaced = if token.is_empty() {
            None
        } else {
            crate::unit_verbs::refs_wire::suggest(root, token, unit)
                .filter(|full| full.as_slice() != token)
        };
        match replaced {
            Some(full) => {
                out.extend_from_slice(&item[..item_lead]);
                out.extend_from_slice(&full);
                out.extend_from_slice(&item[item_lead + token_len..]);
                count += 1;
            }
            None => out.extend_from_slice(item),
        }
        if end == v.len() {
            break;
        }
        pos = end + 1;
    }
    out.extend_from_slice(tail);
    out.extend_from_slice(ending);
    (out, count)
}

#[cfg(test)]
mod tests {
    use super::{rewrite_text, Step};

    #[test]
    fn a_ref_and_a_refs_value_take_their_full_addresses() {
        let body = b"@entry 2026-01-01-x\n  ANCHOR: A1\n  WHAT: \"text\"\n  REF: \"journal#old\"\n  REF: \"unit#u/task/kept\"\n  REF: \"a bare word\"\n";
        let (out, n) = rewrite_text(body, b"u", b"/w");
        assert_eq!(n, 1);
        let text = String::from_utf8_lossy(&out);
        assert!(text.contains("REF: \"unit#u/entry/old\""));
        assert!(text.contains("REF: \"unit#u/task/kept\""));
        assert!(text.contains("REF: \"a bare word\""));
        let refs = b"  REFS: [unit#u/task/a, backlog#t, file#./x.sh]\n";
        let (out, n) = rewrite_text(refs, b"u", b"/w");
        assert_eq!(n, 1);
        assert_eq!(
            String::from_utf8_lossy(&out),
            "  REFS: [unit#u/task/a, unit#u/task/t, file#./x.sh]\n"
        );
    }

    #[test]
    fn a_crlf_line_keeps_its_ending() {
        let (out, n) = rewrite_text(b"  REF: \"knowledge#K\"\r\n", b"u", b"/w");
        assert_eq!(n, 1);
        assert_eq!(out, b"  REF: \"unit#u/finding/K\"\r\n".to_vec());
    }

    #[test]
    fn the_step_ids_are_stable() {
        assert_eq!(Step::RootMove.id(), b"root-move");
        assert_eq!(Step::PointerRewrite.id(), b"pointer-rewrite");
        assert_eq!(Step::RecordFormat.id(), b"record-format");
    }
}
