//! ctx extension check: the conformance kit over an extension source folder, the five static rows
//! and the live run in a scratch workspace under the drawer's .contexture/tmp.

use std::collections::BTreeMap;
use std::process::{Command, Stdio};
use std::time::Duration;

use ctx_storage::datafile::{self, Declaration};
use ctx_storage::drawer::under;
use ctx_storage::keyrule;
use ctx_storage::sys::{
    dirname, env_bytes, exists, find, is_dir, is_file, logical, mkdir_p, mktemp, mktemp_dir, names,
    os_bytes, path_of, q, remove_tree, root_len, searchable, shell_pwd,
};

use super::super::install;
use super::super::manifest::{self, Manifest};
use super::super::needs;
use super::refuse;
use crate::children;
use crate::discovery;
use crate::listing::Drawer;
use crate::program;
use crate::stream::Output;

const USAGE_CHECK: &[u8] = b"extension check: usage: ctx extension check <folder>";

/// One pass or fail row of the check.
struct Row {
    name: &'static [u8],
    defects: Vec<Vec<u8>>,
}

/// One declared part and, for a module part whose module file is present, its parsed manifest.
struct Part<'a> {
    kind: &'a [u8],
    rel: &'a [u8],
    abs: Vec<u8>,
    module: Option<Result<discovery::Manifest, Vec<u8>>>,
}

/// One installed module, read back from a scratch workspace after the live install.
struct Live {
    name: Vec<u8>,
    dir: Vec<u8>,
    manifest: discovery::Manifest,
}

/// A spawned ctx or storage tool's answer.
struct Run {
    rc: i32,
    out: Vec<u8>,
    err: Vec<u8>,
}

/// The check's scratch root under the drawer's tmp: made first, removed however the check ends,
/// its root and ceiling pinned to it and the extension cache pointed inside it, so nothing
/// outside the scratch is written and no cache is made.
struct Scratch {
    root: Vec<u8>,
}

impl Scratch {
    fn new(d: &Drawer) -> Option<Scratch> {
        let tmp = d.tmp();
        if !mkdir_p(&tmp) {
            return None;
        }
        let root = mktemp_dir(&q(&[&tmp, b"/extension-check."]))?;
        Some(Scratch { root })
    }

    fn root(&self) -> &[u8] {
        &self.root
    }

    fn note(&self) -> Vec<u8> {
        let note = q(&[&self.root, b"/note"]);
        let _ = mkdir_p(&note);
        note
    }

    /// One scratch workspace: a copy of the running binary at every placed path, the core law
    /// source and the builtin module folders, and the workspace overlays when the drawer has
    /// them. Nothing of the caller's record, data, or installed extensions is copied.
    fn ws(&self, label: &[u8], d: &Drawer) -> Option<Vec<u8>> {
        let ws = q(&[&self.root, b"/", label]);
        let dir = under(&ws, b".contexture");
        if !mkdir_p(&q(&[&dir, b"/laws"])) {
            return None;
        }
        std::fs::write(path_of(&q(&[&dir, b"/config"])), b"record.format: 1\n").ok()?;
        let exe = std::env::current_exe()
            .ok()
            .map(|p| os_bytes(p.as_os_str()))?;
        for rel in [
            &b"storage/scripts/driver-resolver"[..],
            b"storage/scripts/store-data",
            b"storage/scripts/store-clear",
            b"storage/scripts/store-move",
            b"storage/scripts/driver-behavior",
            b"storage/drivers/posix/driver",
        ] {
            if !place_exe(&exe, &q(&[&dir, b"/", rel])) {
                return None;
            }
        }
        let core = q(&[&d.dir, b"/laws/core.md"]);
        if is_file(&core) {
            let body = std::fs::read(path_of(&core)).ok()?;
            std::fs::write(path_of(&q(&[&dir, b"/laws/core.md"])), body).ok()?;
        }
        if !copy_tree(&q(&[&d.dir, b"/modules"]), &q(&[&dir, b"/modules"])) {
            return None;
        }
        for f in [&b"AGENTS.workspace.md"[..], b"AGENTS.local.md"] {
            let from = q(&[&d.root, b"/", f]);
            if is_file(&from) {
                std::fs::copy(path_of(&from), path_of(&q(&[&ws, b"/", f]))).ok()?;
            }
        }
        Some(ws)
    }

    /// A child's clean environment: the scratch's root, ceiling, cache, and temp folders, the
    /// caller's PATH and language, and none of the record or extension variables a caller may
    /// carry.
    fn prepare(&self, c: &mut Command, ws: &[u8]) {
        // every CTX_ variable a caller may carry goes, record and extension roots, driver and
        // move state, installer tags and test seams alike: the scratch names its own
        for (k, _) in std::env::vars_os() {
            if os_bytes(&k).to_ascii_uppercase().starts_with(b"CTX_") {
                c.env_remove(&k);
            }
        }
        for v in [
            "COMPACT_DISABLE",
            "COMPACT_DEBUG",
            "COMPACT_EXIT",
            "GOCACHE",
            "GOMODCACHE",
        ] {
            c.env_remove(v);
        }
        let tmp = q(&[&self.root, b"/tmp"]);
        let home = q(&[&self.root, b"/home"]);
        let cache = q(&[&self.root, b"/cache"]);
        let _ = mkdir_p(&tmp);
        let _ = mkdir_p(&home);
        c.current_dir(path_of(ws))
            .env("CTX_ROOT", path_of(ws))
            .env("CTX_CEILING_DIRECTORIES", path_of(&self.root))
            .env("CTX_CACHE", path_of(&cache))
            .env("XDG_CACHE_HOME", path_of(&cache))
            .env("TMPDIR", path_of(&tmp))
            .env("HOME", path_of(&home))
            .env("LC_ALL", "C");
        let asked = env_bytes("CTX_PLATFORM");
        if !asked.is_empty() {
            c.env("CTX_PLATFORM", path_of(&asked));
        }
    }

    /// The tool at one placed path of the workspace, its streams files in the scratch, its run
    /// bounded and noted under the scratch's note folder.
    fn run_tool(&self, ws: &[u8], rel: &[u8], args: &[&[u8]], secs: u64) -> Option<Run> {
        let tool = under(ws, rel);
        self.run_bin(&tool, ws, args, secs)
    }

    /// One program with the scratch's streams files and stream bound.
    fn run_bin(&self, tool: &[u8], ws: &[u8], args: &[&[u8]], secs: u64) -> Option<Run> {
        if !searchable(tool) {
            return None;
        }
        let (op, of) = mktemp(&q(&[&self.root, b"/out."]))?;
        let (ep, ef) = mktemp(&q(&[&self.root, b"/err."]))?;
        let mut c = Command::new(path_of(tool));
        for a in args {
            c.arg(path_of(a));
        }
        self.prepare(&mut c, ws);
        c.stdin(Stdio::null())
            .stdout(Stdio::from(of))
            .stderr(Stdio::from(ef));
        let note = self.note();
        let rc = match children::bounded(&mut c, &note, Some(Duration::from_secs(secs))) {
            Ok(children::End::Rc(rc)) => rc,
            Ok(children::End::Over) => 124,
            Err(_) => 2,
        };
        let out = std::fs::read(path_of(&op)).unwrap_or_default();
        let err = std::fs::read(path_of(&ep)).unwrap_or_default();
        let _ = std::fs::remove_file(path_of(&op));
        let _ = std::fs::remove_file(path_of(&ep));
        Some(Run { rc, out, err })
    }

    fn ctx(&self, ws: &[u8], args: &[&[u8]], secs: u64) -> Option<Run> {
        let exe = std::env::current_exe()
            .ok()
            .map(|p| os_bytes(p.as_os_str()))?;
        self.run_bin(&exe, ws, args, secs)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = remove_tree(&self.root);
    }
}

/// The binary at a placed path: a plain copy with the executable mode.
fn place_exe(exe: &[u8], dest: &[u8]) -> bool {
    if !mkdir_p(&dirname(dest)) {
        return false;
    }
    if std::fs::copy(path_of(exe), path_of(dest)).is_err() {
        return false;
    }
    install::executable(dest);
    true
}

/// A folder copied whole: the modules and their laws and data, never a link's target outside it.
fn copy_tree(from: &[u8], to: &[u8]) -> bool {
    if !is_dir(from) {
        return true;
    }
    if !mkdir_p(to) {
        return false;
    }
    let Ok(rd) = std::fs::read_dir(path_of(from)) else {
        return false;
    };
    for e in rd.flatten() {
        let n = os_bytes(&e.file_name());
        let p = q(&[from, b"/", &n]);
        let t = q(&[to, b"/", &n]);
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_dir() {
            if !copy_tree(&p, &t) {
                return false;
            }
        } else if ft.is_file() && std::fs::copy(path_of(&p), path_of(&t)).is_err() {
            return false;
        }
    }
    true
}

fn one_line(b: &[u8]) -> Vec<u8> {
    b.split(|&c| c == b'\n')
        .map(|l| l.strip_suffix(b"\r").unwrap_or(l))
        .find(|l| !l.is_empty())
        .unwrap_or(b"")
        .to_vec()
}

fn line_around(text: &[u8], at: usize) -> Vec<u8> {
    let start = text[..at]
        .iter()
        .rposition(|&c| c == b'\n')
        .map(|i| i + 1)
        .unwrap_or(0);
    let end = text[at..]
        .iter()
        .position(|&c| c == b'\n')
        .map(|i| at + i)
        .unwrap_or(text.len());
    text[start..end].to_vec()
}

fn fingerprint(b: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &c in b {
        h ^= c as u64;
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    h
}

/// The files below dir, relative paths; links are never followed.
fn walk_files(dir: &[u8], rel: &[u8], out: &mut Vec<Vec<u8>>) {
    let Ok(rd) = std::fs::read_dir(path_of(dir)) else {
        return;
    };
    for e in rd.flatten() {
        let n = os_bytes(&e.file_name());
        let p = q(&[dir, b"/", &n]);
        let r = if rel.is_empty() {
            n.clone()
        } else {
            q(&[rel, b"/", &n])
        };
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_dir() {
            walk_files(&p, &r, out);
        } else if ft.is_file() {
            out.push(r);
        }
    }
}

/// The paths and content of a workspace tree: a relative path to its length and a hash.
fn snapshot(root: &[u8]) -> BTreeMap<Vec<u8>, (u64, u64)> {
    fn walk(dir: &[u8], rel: &[u8], out: &mut BTreeMap<Vec<u8>, (u64, u64)>) {
        let Ok(rd) = std::fs::read_dir(path_of(dir)) else {
            return;
        };
        for e in rd.flatten() {
            let n = os_bytes(&e.file_name());
            let p = q(&[dir, b"/", &n]);
            let r = if rel.is_empty() {
                n.clone()
            } else {
                q(&[rel, b"/", &n])
            };
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() {
                walk(&p, &r, out);
            } else if ft.is_file() {
                if let Ok(b) = std::fs::read(path_of(&p)) {
                    out.insert(r, (b.len() as u64, fingerprint(&b)));
                }
            }
        }
    }
    let mut out = BTreeMap::new();
    walk(root, b"", &mut out);
    out
}

/// The data roots the installed modules declare, relative to the workspace.
fn data_roots(modules: &[Live]) -> Vec<Vec<u8>> {
    let mut roots: Vec<Vec<u8>> = Vec::new();
    for lm in modules {
        let data = q(&[&lm.dir, b"/data"]);
        if !is_file(&data) {
            continue;
        }
        let bytes = std::fs::read(path_of(&data)).unwrap_or_default();
        if let Ok(d) = datafile::parse(&bytes, &q(&[&lm.name, b"/data"]), &lm.name, false) {
            for r in [&d.root, &d.fallback] {
                if !r.is_empty() && !roots.iter().any(|x| x == r) {
                    roots.push(r.clone());
                }
            }
        }
    }
    roots
}

/// A path a module command may write without the doorway: its declared data roots, its
/// extension tree, the drawer's scratch and record, and the composed law layer.
fn allowed(p: &[u8], roots: &[Vec<u8>]) -> bool {
    const OK: &[&[u8]] = &[
        b".contexture/tmp/",
        b".contexture/extensions/",
        b".contexture/units/",
        b".contexture/sessions/",
        b".contexture/laws/",
        b"AGENTS.generated.md",
    ];
    OK.iter().any(|pre| p == *pre || p.starts_with(pre))
        || roots
            .iter()
            .any(|r| p == r || p.starts_with(&q(&[r, b"/"])))
}

/// Whether a host '# binary:' line installs this module program: the line's installed path,
/// relative to .contexture/extensions, is the module part's own folder plus the program. Such a
/// program is absent from the source module tree by design and arrives at install, so the
/// declared files row reads the line, never the source tree alone.
fn binary_installs(part: &[u8], program: &[u8], m: &Manifest, triple: &[u8]) -> bool {
    let rel = q(&[part, b"/", program]);
    m.binaries
        .iter()
        .any(|b| b.platform == triple && b.installed == rel)
}

fn installed(ws: &[u8]) -> Vec<Live> {
    let root = under(ws, b".contexture/extensions/modules");
    let mut out: Vec<Live> = Vec::new();
    for n in names(&root).unwrap_or_default() {
        let dir = q(&[&root, b"/", &n]);
        if !is_dir(&dir) {
            continue;
        }
        let Ok(m) = discovery::manifest(&q(&[&dir, b"/module"])) else {
            continue;
        };
        if m.commands.is_empty() && m.hooks.is_empty() && m.filters.is_empty() {
            continue;
        }
        out.push(Live {
            name: n,
            dir,
            manifest: m,
        });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

fn fail_row(name: &'static [u8], what: &[u8], r: &Run) -> Row {
    let line = one_line(&r.err);
    let line = if line.is_empty() {
        one_line(&r.out)
    } else {
        line
    };
    Row {
        name,
        defects: vec![q(&[what, b": ", &line])],
    }
}

fn pass_row(name: &'static [u8]) -> Row {
    Row {
        name,
        defects: Vec::new(),
    }
}

fn install_ws(scratch: &Scratch, ws: &[u8], full: &[u8], driver: bool) -> Option<Run> {
    if driver {
        scratch.ctx(ws, &[b"extension", b"install", full, b"--delete-old"], 300)
    } else {
        scratch.ctx(ws, &[b"extension", b"install", full], 300)
    }
}

fn uninstall_ws(scratch: &Scratch, ws: &[u8], pkg: &[u8], driver: bool) -> Option<Run> {
    if driver {
        scratch.ctx(ws, &[b"extension", b"uninstall", pkg, b"--delete-old"], 300)
    } else {
        scratch.ctx(ws, &[b"extension", b"uninstall", pkg, b"--keep-data"], 300)
    }
}

/// The live run: the static rows held, so install the candidate in a scratch workspace and
/// exercise its parts at their points.
fn live(scratch: &Scratch, d: &Drawer, full: &[u8], m: &Manifest) -> Vec<Row> {
    if m.kind == b"driver" {
        return vec![driver_behavior(scratch, d, full, &m.driver)];
    }
    let mut rows: Vec<Row> = Vec::new();
    let Some(ws) = scratch.ws(b"live", d) else {
        return vec![Row {
            name: b"live install",
            defects: vec![b"cannot make the check workspace under the scratch drawer".to_vec()],
        }];
    };
    match install_ws(scratch, &ws, full, false) {
        Some(r) if r.rc == 0 => rows.push(pass_row(b"live install")),
        Some(r) => {
            rows.push(fail_row(b"live install", b"the install failed", &r));
            return rows;
        }
        None => {
            rows.push(Row {
                name: b"live install",
                defects: vec![b"the check's install could not run".to_vec()],
            });
            return rows;
        }
    }
    let modules = installed(&ws);
    rows.push(command_help(scratch, &ws, &modules));
    rows.push(hooks(scratch, &ws, &modules));
    rows.push(filter_sample(scratch, &ws, &modules));
    rows.push(data_outside(scratch, &ws, &modules));
    rows.push(uninstall_row(scratch, d, full));
    rows.push(kept_row(scratch, d, full));
    rows
}

fn command_help(scratch: &Scratch, ws: &[u8], modules: &[Live]) -> Row {
    let mut defects: Vec<Vec<u8>> = Vec::new();
    for lm in modules {
        for c in &lm.manifest.commands {
            match scratch.ctx(ws, &[&lm.name, b"help", &c.name], 60) {
                Some(r) if r.rc == 0 && !r.out.is_empty() => {}
                Some(r) => defects.push(q(&[
                    b"the command '",
                    &lm.name,
                    b" ",
                    &c.name,
                    b"' has no working help (rc ",
                    r.rc.to_string().as_bytes(),
                    b"; ",
                    &one_line(&r.err),
                    b")",
                ])),
                None => defects.push(q(&[
                    b"the command '",
                    &lm.name,
                    b" ",
                    &c.name,
                    b"' could not be asked for help",
                ])),
            }
        }
    }
    Row {
        name: b"command help",
        defects,
    }
}

fn point_run(scratch: &Scratch, ws: &[u8], step: &[&[u8]]) -> Result<Run, Row> {
    let Some(r) = scratch.ctx(ws, step, 120) else {
        return Err(Row {
            name: b"hooks at their points",
            defects: vec![q(&[
                b"the point run '",
                &step.join(&b" "[..]),
                b"' could not start",
            ])],
        });
    };
    let text = q(&[&r.out, b"\n", &r.err]);
    for marker in [&b"hook failed at "[..], b"hook blocked", b"point failed"] {
        if let Some(at) = find(&text, marker) {
            return Err(Row {
                name: b"hooks at their points",
                defects: vec![line_around(&text, at)],
            });
        }
    }
    if r.rc != 0 {
        return Err(fail_row(
            b"hooks at their points",
            b"the point run failed",
            &r,
        ));
    }
    Ok(r)
}

fn hooks(scratch: &Scratch, ws: &[u8], modules: &[Live]) -> Row {
    let mut points: Vec<&[u8]> = Vec::new();
    for lm in modules {
        for h in &lm.manifest.hooks {
            if matches!(h.point.as_slice(), b"install" | b"uninstall" | b"upgrade") {
                continue;
            }
            if !points.contains(&h.point.as_slice()) {
                points.push(&h.point);
            }
        }
    }
    if points.is_empty() {
        return pass_row(b"hooks at their points");
    }
    let setup: Vec<Vec<&[u8]>> = vec![
        vec![
            b"unit",
            b"bootstrap",
            b"check",
            b"the extension check's unit",
        ],
        vec![
            b"unit",
            b"task",
            b"add",
            b"check",
            b"smoke",
            b"--objective=the extension check's task",
        ],
    ];
    for step in &setup {
        if let Err(row) = point_run(scratch, ws, step) {
            return row;
        }
    }
    let mut page = 1u32;
    loop {
        let p = page.to_string();
        let step: Vec<&[u8]> = vec![b"unit", b"load", b"check", p.as_bytes()];
        let r = match point_run(scratch, ws, &step) {
            Ok(r) => r,
            Err(row) => return row,
        };
        if find(&r.out, b"LOAD COMPLETE").is_some() || page >= 12 {
            break;
        }
        page += 1;
    }
    let tail: Vec<Vec<&[u8]>> = vec![
        vec![b"unit", b"stamp", b"check"],
        vec![b"unit", b"refresh", b"check"],
        vec![b"unit", b"close", b"check"],
    ];
    for step in &tail {
        if let Err(row) = point_run(scratch, ws, step) {
            return row;
        }
    }
    pass_row(b"hooks at their points")
}

fn filter_sample(scratch: &Scratch, ws: &[u8], modules: &[Live]) -> Row {
    let mut defects: Vec<Vec<u8>> = Vec::new();
    let sample = b"sample line one\nsample line two\n";
    for lm in modules {
        for f in &lm.manifest.filters {
            let mut c = match program::command(&lm.dir, &f.program, &f.args) {
                Ok(c) => c,
                Err(e) => {
                    defects.push(q(&[b"the filter '", &f.name, b"' cannot start: ", &e]));
                    continue;
                }
            };
            let (sp, _sf) = match mktemp(&q(&[&scratch.root, b"/sample."])) {
                Some(x) => x,
                None => {
                    defects.push(b"the filter sample could not be written".to_vec());
                    continue;
                }
            };
            if std::fs::write(path_of(&sp), sample).is_err() {
                defects.push(b"the filter sample could not be written".to_vec());
                continue;
            }
            let Ok(sf) = std::fs::File::open(path_of(&sp)) else {
                defects.push(b"the filter sample could not be read".to_vec());
                continue;
            };
            let (op, of) = match mktemp(&q(&[&scratch.root, b"/fout."])) {
                Some(x) => x,
                None => {
                    defects.push(b"the filter output could not be made".to_vec());
                    continue;
                }
            };
            let (ep, ef) = match mktemp(&q(&[&scratch.root, b"/ferr."])) {
                Some(x) => x,
                None => {
                    defects.push(b"the filter stderr could not be made".to_vec());
                    continue;
                }
            };
            scratch.prepare(&mut c, ws);
            c.env("COMPACT_EXIT", "0")
                .stdin(Stdio::from(sf))
                .stdout(Stdio::from(of))
                .stderr(Stdio::from(ef));
            let note = scratch.note();
            let rc = match children::bounded(&mut c, &note, Some(Duration::from_secs(60))) {
                Ok(children::End::Rc(rc)) => rc,
                Ok(children::End::Over) => 124,
                Err(_) => 2,
            };
            let err = std::fs::read(path_of(&ep)).unwrap_or_default();
            let _ = std::fs::remove_file(path_of(&sp));
            let _ = std::fs::remove_file(path_of(&op));
            let _ = std::fs::remove_file(path_of(&ep));
            if rc != 0 {
                defects.push(q(&[
                    b"the filter '",
                    &f.name,
                    b"' failed on the sample stream (rc ",
                    rc.to_string().as_bytes(),
                    b"; ",
                    &one_line(&err),
                    b")",
                ]));
            }
        }
    }
    Row {
        name: b"filter sample",
        defects,
    }
}

fn data_outside(scratch: &Scratch, ws: &[u8], modules: &[Live]) -> Row {
    let roots = data_roots(modules);
    let mut defects: Vec<Vec<u8>> = Vec::new();
    for lm in modules {
        for c in &lm.manifest.commands {
            let before = snapshot(ws);
            let _ = scratch.ctx(ws, &[&lm.name, &c.name], 60);
            let after = snapshot(ws);
            for (p, fp) in &after {
                if allowed(p, &roots) || before.get(p) == Some(fp) {
                    continue;
                }
                defects.push(q(&[
                    b"the command '",
                    &lm.name,
                    b" ",
                    &c.name,
                    b"' writes '",
                    p,
                    b"' outside its declared data roots and its scratch; write durable data through ctx _data",
                ]));
                break;
            }
        }
    }
    Row {
        name: b"data outside ctx _data",
        defects,
    }
}

fn clean_ext(ws: &[u8]) {
    let ext = under(ws, b".contexture/extensions");
    for n in names(&ext).unwrap_or_default() {
        if n == b".state" {
            continue;
        }
        let _ = remove_tree(&q(&[&ext, b"/", &n]));
    }
}

fn roots_snapshot(ws: &[u8], roots: &[Vec<u8>]) -> BTreeMap<Vec<u8>, (u64, u64)> {
    let mut out = BTreeMap::new();
    for r in roots {
        let mut files = Vec::new();
        walk_files(&under(ws, r), r, &mut files);
        for p in files {
            if let Ok(b) = std::fs::read(path_of(&under(ws, &p))) {
                out.insert(p, (b.len() as u64, fingerprint(&b)));
            }
        }
    }
    out
}

fn uninstall_row(scratch: &Scratch, d: &Drawer, full: &[u8]) -> Row {
    let Some(ws) = scratch.ws(b"uninstall", d) else {
        return Row {
            name: b"uninstall leaves no file",
            defects: vec![b"cannot make the uninstall check workspace".to_vec()],
        };
    };
    match install_ws(scratch, &ws, full, false) {
        Some(r) if r.rc == 0 => {}
        Some(r) => {
            return fail_row(
                b"uninstall leaves no file",
                b"the uninstall check's install failed",
                &r,
            )
        }
        None => {
            return Row {
                name: b"uninstall leaves no file",
                defects: vec![b"the uninstall check's install could not run".to_vec()],
            }
        }
    }
    let pkg = full.rsplit(|&c| c == b'/').next().unwrap_or_default();
    match uninstall_ws(scratch, &ws, pkg, false) {
        Some(r) if r.rc == 0 => {}
        Some(r) => return fail_row(b"uninstall leaves no file", b"the uninstall failed", &r),
        None => {
            return Row {
                name: b"uninstall leaves no file",
                defects: vec![b"the uninstall could not run".to_vec()],
            }
        }
    }
    let mut left = Vec::new();
    walk_files(&under(&ws, b".contexture/extensions"), b"", &mut left);
    let left: Vec<Vec<u8>> = left
        .into_iter()
        .filter(|p| !p.starts_with(b".state/") && p != b".state")
        .collect();
    if let Some(p) = left.first() {
        return Row {
            name: b"uninstall leaves no file",
            defects: vec![q(&[
                b"the uninstall left '",
                p,
                b"' behind (an unrecorded file a package hook wrote into the extension tree; the next reinstall refuses on it)",
            ])],
        };
    }
    pass_row(b"uninstall leaves no file")
}

fn kept_row(scratch: &Scratch, d: &Drawer, full: &[u8]) -> Row {
    let Some(ws) = scratch.ws(b"keep", d) else {
        return Row {
            name: b"kept data on reinstall",
            defects: vec![b"cannot make the kept data check workspace".to_vec()],
        };
    };
    match install_ws(scratch, &ws, full, false) {
        Some(r) if r.rc == 0 => {}
        Some(r) => {
            return fail_row(
                b"kept data on reinstall",
                b"the kept data check's install failed",
                &r,
            )
        }
        None => {
            return Row {
                name: b"kept data on reinstall",
                defects: vec![b"the kept data check's install could not run".to_vec()],
            }
        }
    }
    let modules = installed(&ws);
    let roots = data_roots(&modules);
    for lm in &modules {
        for c in &lm.manifest.commands {
            let _ = scratch.ctx(&ws, &[&lm.name, &c.name], 60);
        }
    }
    let before = roots_snapshot(&ws, &roots);
    if before.is_empty() {
        return pass_row(b"kept data on reinstall");
    }
    let pkg = full.rsplit(|&c| c == b'/').next().unwrap_or_default();
    match uninstall_ws(scratch, &ws, pkg, false) {
        Some(r) if r.rc == 0 => {}
        Some(r) => return fail_row(b"kept data on reinstall", b"the keep uninstall failed", &r),
        None => {
            return Row {
                name: b"kept data on reinstall",
                defects: vec![b"the keep uninstall could not run".to_vec()],
            }
        }
    }
    clean_ext(&ws);
    match install_ws(scratch, &ws, full, false) {
        Some(r) if r.rc == 0 => {}
        Some(r) => {
            return fail_row(
                b"kept data on reinstall",
                b"the reinstall failed after the keep",
                &r,
            )
        }
        None => {
            return Row {
                name: b"kept data on reinstall",
                defects: vec![b"the reinstall after the keep could not run".to_vec()],
            }
        }
    }
    let after = roots_snapshot(&ws, &roots);
    if after != before {
        let p = before
            .keys()
            .find(|p| after.get(*p) != before.get(*p))
            .or_else(|| after.keys().find(|p| before.get(*p) != after.get(*p)));
        let p = p.cloned().unwrap_or_default();
        return Row {
            name: b"kept data on reinstall",
            defects: vec![q(&[
                b"the kept data did not come back on reinstall: '",
                &p,
                b"' ",
                if before.contains_key(&p) && !after.contains_key(&p) {
                    b"is missing"
                } else {
                    b"differs"
                },
            ])],
        };
    }
    match scratch.ctx(
        &ws,
        &[b"extension", b"uninstall", pkg, b"--delete-data"],
        300,
    ) {
        Some(r) if r.rc == 0 => {}
        Some(r) => {
            return fail_row(
                b"kept data on reinstall",
                b"the delete uninstall failed",
                &r,
            )
        }
        None => {
            return Row {
                name: b"kept data on reinstall",
                defects: vec![b"the delete uninstall could not run".to_vec()],
            }
        }
    }
    let deleted = roots_snapshot(&ws, &roots);
    if let Some(p) = deleted.keys().next() {
        return Row {
            name: b"kept data on reinstall",
            defects: vec![q(&[b"the delete answer left '", p, b"' behind"])],
        };
    }
    pass_row(b"kept data on reinstall")
}

fn driver_behavior(scratch: &Scratch, d: &Drawer, full: &[u8], driver: &[u8]) -> Row {
    let Some(ws) = scratch.ws(b"driver", d) else {
        return Row {
            name: b"driver behavior",
            defects: vec![b"cannot make the driver check workspace".to_vec()],
        };
    };
    let part = q(&[full, b"/.contexture/extensions/storage/drivers/", driver]);
    let Some(r) = scratch.run_tool(
        &ws,
        b".contexture/storage/scripts/driver-behavior",
        &[&part, b"--all"],
        300,
    ) else {
        return Row {
            name: b"driver behavior",
            defects: vec![b"the shipped driver behavior test could not run".to_vec()],
        };
    };
    if r.rc == 0 {
        return pass_row(b"driver behavior");
    }
    let line = one_line(&r.out);
    let line = if line.is_empty() {
        one_line(&r.err)
    } else {
        line
    };
    Row {
        name: b"driver behavior",
        defects: vec![q(&[
            b"the shipped differential behavior test failed (rc ",
            r.rc.to_string().as_bytes(),
            b"): ",
            &line,
        ])],
    }
}

/// The Windows data file warning: a declared root, namespace, or suffix that yields a file name
/// Windows cannot store warns rather than refuses, since the native reader refuses none and a
/// refusal would lock existing data.
fn windows_warnings(fname: &[u8], d: &Declaration) -> Vec<Vec<u8>> {
    let bad = |v: &[u8]| v.contains(&b':') || keyrule::reserved(v);
    let mut out = Vec::new();
    if bad(&d.namespace) {
        out.push(q(&[
            b"warning data file names: ",
            fname,
            b": the namespace '",
            &d.namespace,
            b"' is a file name Windows cannot store (a reserved device name, a trailing dot, or a colon); the reader refuses none, so this only warns",
        ]));
    }
    for (what, value) in [(&b"root"[..], &d.root), (b"fallback root", &d.fallback)] {
        if value.is_empty() {
            continue;
        }
        if let Some(seg) = value
            .split(|&c| c == b'/')
            .find(|seg| !seg.is_empty() && bad(seg))
        {
            out.push(q(&[
                b"warning data file names: ",
                fname,
                b": the ",
                what,
                b" '",
                value,
                b"' puts '",
                seg,
                b"' in a file name Windows cannot store (a reserved device name, a trailing dot, or a colon); the reader refuses none, so this only warns",
            ]));
        }
    }
    if !d.suffix.is_empty() && (d.suffix.contains(&b':') || d.suffix.ends_with(b".")) {
        out.push(q(&[
            b"warning data file names: ",
            fname,
            b": the suffix '",
            &d.suffix,
            b"' ends a file name with a dot or holds a colon, so Windows cannot store it; the reader refuses none, so this only warns",
        ]));
    }
    out
}

pub fn check(d: &Drawer, args: &[Vec<u8>], sink: &mut Output) -> i32 {
    if args.len() != 1 || args[0].is_empty() || args[0].first() == Some(&b'-') {
        return refuse(1, USAGE_CHECK, sink);
    }
    let shown = args[0].as_slice();
    let pwd = shell_pwd();
    let full = if root_len(shown) > 0 {
        logical(shown)
    } else {
        logical(&q(&[&pwd, b"/", shown]))
    };
    if !is_dir(&full) {
        return refuse(
            1,
            &q(&[b"extension check: no extension folder at ", shown]),
            sink,
        );
    }
    let Some(scratch) = Scratch::new(d) else {
        return refuse(
            2,
            b"extension check: cannot make the check scratch folder under .contexture/tmp",
            sink,
        );
    };
    let mpath = q(&[&full, b"/manifest"]);
    if !is_file(&mpath) {
        return report(
            shown,
            &[Row {
                name: b"manifest grammar",
                defects: vec![b"the folder holds no manifest".to_vec()],
            }],
            &[],
            sink,
        );
    }
    let m: Manifest = match manifest::parse(&mpath) {
        Ok(m) => m,
        Err(e) => {
            return report(
                shown,
                &[Row {
                    name: b"manifest grammar",
                    defects: vec![e],
                }],
                &[],
                sink,
            )
        }
    };
    let ext = q(&[&full, b"/.contexture/extensions"]);
    let asked = env_bytes("CTX_PLATFORM");
    let triple = if asked.is_empty() {
        needs::triple().to_vec()
    } else {
        asked
    };
    let mut parts: Vec<Part<'_>> = Vec::new();
    for (kind, rel) in &m.parts {
        let abs = q(&[&ext, b"/", rel]);
        let module = if kind == b"module" && is_file(&q(&[&abs, b"/module"])) {
            Some(discovery::manifest(&q(&[&abs, b"/module"])))
        } else {
            None
        };
        parts.push(Part {
            kind,
            rel,
            abs,
            module,
        });
    }
    let mut rows: Vec<Row> = Vec::new();
    let mut warnings: Vec<Vec<u8>> = Vec::new();
    let mut manifest_defects: Vec<Vec<u8>> = Vec::new();
    for p in &parts {
        if let Some(Err(e)) = &p.module {
            manifest_defects.push(q(&[
                b"the module '",
                p.rel,
                b"' has a malformed module manifest: ",
                e,
            ]));
        }
    }
    rows.push(Row {
        name: b"manifest grammar",
        defects: manifest_defects,
    });
    let mut file_defects: Vec<Vec<u8>> = Vec::new();
    for p in &parts {
        if !exists(&p.abs) {
            file_defects.push(q(&[b"the declared part '", p.rel, b"' is absent"]));
            continue;
        }
        if p.kind == b"driver" {
            let driver = q(&[&p.abs, b"/driver"]);
            if !is_file(&driver) {
                file_defects.push(q(&[
                    b"the driver part '",
                    p.rel,
                    b"' has no driver executable",
                ]));
            } else if !searchable(&driver) {
                file_defects.push(q(&[
                    b"the driver part '",
                    p.rel,
                    b"' driver is not executable",
                ]));
            }
            continue;
        }
        if p.kind != b"module" {
            continue;
        }
        if !is_dir(&p.abs) {
            file_defects.push(q(&[b"the module part '", p.rel, b"' is not a folder"]));
            continue;
        }
        if !is_file(&q(&[&p.abs, b"/module"])) {
            file_defects.push(q(&[b"the module part '", p.rel, b"' has no module file"]));
            continue;
        }
        if let Some(Ok(pm)) = &p.module {
            let present = |program: &[u8]| {
                is_file(&q(&[&p.abs, b"/", program]))
                    || binary_installs(p.rel, program, &m, &triple)
            };
            for c in &pm.commands {
                if c.program.contains(&b'/') && !present(&c.program) {
                    file_defects.push(q(&[
                        b"the command '",
                        &c.name,
                        b"' names '",
                        &c.program,
                        b"', which is absent",
                    ]));
                }
            }
            for h in &pm.hooks {
                if h.program.contains(&b'/') && !present(&h.program) {
                    file_defects.push(q(&[
                        b"the hook '",
                        &h.point,
                        b"' names '",
                        &h.program,
                        b"', which is absent",
                    ]));
                }
            }
            for f in &pm.filters {
                if f.program.contains(&b'/') && !present(&f.program) {
                    file_defects.push(q(&[
                        b"the filter '",
                        &f.name,
                        b"' names '",
                        &f.program,
                        b"', which is absent",
                    ]));
                }
            }
        }
    }
    for c in &m.containers {
        let f = q(&[&full, b"/", &c.file]);
        if !is_file(&f) {
            file_defects.push(q(&[
                b"the container declaration file '",
                &c.file,
                b"' is missing from the extension folder",
            ]));
            continue;
        }
        let bytes = std::fs::read(path_of(&f)).unwrap_or_default();
        if let Err(e) = crate::store_verbs::declaration::declaration(&bytes) {
            file_defects.push(q(&[
                b"the container declaration file '",
                &c.file,
                b"' is malformed: ",
                &e,
            ]));
        }
    }
    rows.push(Row {
        name: b"declared files",
        defects: file_defects,
    });
    let mut need_defects: Vec<Vec<u8>> = Vec::new();
    let host = needs::platform();
    if !m.os.is_empty() && !m.os.iter().any(|t| t == host) {
        let list: Vec<&[u8]> = m.os.iter().map(Vec::as_slice).collect();
        need_defects.push(q(&[
            b"this host runs ",
            host,
            b", and the extension supports ",
            &list.join(&b", "[..]),
            b" (its # os: line)",
        ]));
    }
    let probe = q(&[scratch.root(), b"/probe"]);
    let _ = mkdir_p(&probe);
    for a in needs::resolve(&m.needs, &probe).iter().filter(|a| !a.met) {
        need_defects.push(needs::unmet(a));
    }
    if !m.binaries.is_empty() {
        let host: Vec<&manifest::Binary> =
            m.binaries.iter().filter(|b| b.platform == triple).collect();
        if host.is_empty() {
            let mut platforms: Vec<&[u8]> = Vec::new();
            for b in &m.binaries {
                if !platforms.contains(&b.platform.as_slice()) {
                    platforms.push(&b.platform);
                }
            }
            need_defects.push(q(&[
                b"the extension ships no binary for ",
                &triple,
                b" (its # binary: lines name ",
                &platforms.join(&b", "[..]),
                b")",
            ]));
        } else {
            // Only the host's lines land here: another triple's source is not read at this
            // install, so its absence is not this host's defect, and a fresh source folder
            // built per platform carries no other triple's file until the build makes it.
            for b in host {
                if !is_file(&q(&[&full, b"/", &b.file])) {
                    need_defects.push(q(&[
                        b"the binary file '",
                        &b.file,
                        b"' is missing from the extension folder",
                    ]));
                }
            }
        }
    }
    rows.push(Row {
        name: b"needs and binaries",
        defects: need_defects,
    });
    let mut data_defects: Vec<Vec<u8>> = Vec::new();
    for p in &parts {
        if p.kind != b"module" || !is_dir(&p.abs) {
            continue;
        }
        let data = q(&[&p.abs, b"/data"]);
        if !exists(&data) {
            continue;
        }
        if !is_file(&data) {
            data_defects.push(q(&[b"the data file '", p.rel, b"/data' is not a file"]));
            continue;
        }
        let bytes = std::fs::read(path_of(&data)).unwrap_or_default();
        let ns = p.rel.rsplit(|&c| c == b'/').next().unwrap_or(b"");
        match datafile::parse(&bytes, &q(&[p.rel, b"/data"]), ns, false) {
            Ok(d) => {
                if let Err(e) = datafile::check_field_lines(&d) {
                    data_defects.push(e);
                }
                warnings.extend(windows_warnings(&q(&[p.rel, b"/data"]), &d));
            }
            Err(e) => data_defects.push(e),
        }
    }
    rows.push(Row {
        name: b"data file grammar",
        defects: data_defects,
    });
    let mut help_defects: Vec<Vec<u8>> = Vec::new();
    for p in &parts {
        if p.kind != b"module" {
            continue;
        }
        if let Some(Ok(pm)) = &p.module {
            for c in &pm.commands {
                if !is_file(&q(&[&p.abs, b"/help/", &c.name])) {
                    help_defects.push(q(&[
                        b"the command '",
                        &c.name,
                        b"' has no help file (help/",
                        &c.name,
                        b")",
                    ]));
                }
            }
        }
    }
    rows.push(Row {
        name: b"command without help",
        defects: help_defects,
    });
    if rows.iter().any(|r| !r.defects.is_empty()) {
        return report(shown, &rows, &warnings, sink);
    }
    rows.extend(live(&scratch, d, &full, &m));
    report(shown, &rows, &warnings, sink)
}

fn report(shown: &[u8], rows: &[Row], warnings: &[Vec<u8>], sink: &mut Output) -> i32 {
    let mut o = Vec::new();
    let mut failed = 0usize;
    for r in rows {
        if r.defects.is_empty() {
            o.extend_from_slice(&q(&[b"pass ", r.name, b"\n"]));
        } else {
            failed += 1;
            o.extend_from_slice(&q(&[
                b"fail ",
                r.name,
                b": ",
                &r.defects.join(&b"; "[..]),
                b"\n",
            ]));
        }
    }
    for w in warnings {
        o.extend_from_slice(&q(&[w, b"\n"]));
    }
    let n = rows.len().to_string();
    if failed == 0 {
        o.extend_from_slice(&q(&[
            b"extension check: ",
            shown,
            b": pass (",
            n.as_bytes(),
            b" checks)\n",
        ]));
    } else {
        o.extend_from_slice(&q(&[
            b"extension check: ",
            shown,
            b": fail (",
            failed.to_string().as_bytes(),
            b" of ",
            n.as_bytes(),
            b" checks)\n",
        ]));
    }
    super::super::answer(&o, sink);
    if failed == 0 {
        0
    } else {
        1
    }
}

#[cfg(test)]
mod tests {
    use super::place_exe;
    use ctx_storage::sys::os_bytes;
    use std::io::Write;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};

    static N: AtomicU64 = AtomicU64::new(0);

    struct Scratch(PathBuf);

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn scratch() -> Scratch {
        let n = N.fetch_add(1, Ordering::SeqCst);
        let root = std::env::temp_dir().join(format!(
            "ctx-authoring-place-exe-{}-{n}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("the scratch folder is creatable");
        Scratch(root)
    }

    fn place(src: &Path, dest: &Path) -> bool {
        let exe = os_bytes(src.as_os_str());
        let at = os_bytes(dest.as_os_str());
        place_exe(&exe, &at)
    }

    /// Append a byte through the destination and report whether the source stayed unchanged.
    fn independence_holds(source: &Path, dest: &Path) -> bool {
        let before = std::fs::read(source).expect("the source is readable");
        {
            let mut f = std::fs::OpenOptions::new()
                .append(true)
                .open(dest)
                .expect("the destination opens for append");
            f.write_all(b"x").expect("the destination is writable");
        }
        std::fs::read(source).expect("the source is readable") == before
    }

    #[test]
    fn places_a_copy_of_the_program_that_shares_no_file_with_the_source() {
        let scratch = scratch();
        let source = scratch.0.join("ctx");
        let dest = scratch
            .0
            .join("ws/.contexture/storage/scripts/driver-resolver");
        std::fs::write(&source, b"ctx binary\n").expect("the source is writable");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&source, std::fs::Permissions::from_mode(0o755))
                .expect("the source is executable");
        }
        assert!(place(&source, &dest));
        assert_eq!(
            std::fs::read(&dest).expect("the destination is readable"),
            b"ctx binary\n"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::MetadataExt;
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&dest)
                .expect("the destination metadata is readable")
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(mode, 0o755);
            let src = std::fs::metadata(&source).expect("the source metadata is readable");
            let dst = std::fs::metadata(&dest).expect("the destination metadata is readable");
            assert_eq!(src.nlink(), 1);
            assert_eq!(dst.nlink(), 1);
            assert_ne!((src.dev(), src.ino()), (dst.dev(), dst.ino()));
        }
        assert!(independence_holds(&source, &dest));
        assert_eq!(
            std::fs::read(&source).expect("the source is readable"),
            b"ctx binary\n"
        );

        std::fs::remove_file(&dest).expect("the destination is removable");
        std::fs::hard_link(&source, &dest).expect("the test filesystem takes a hard link");
        assert!(!independence_holds(&source, &dest));
    }
}
