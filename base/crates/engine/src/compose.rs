//! compose: the core's composer, run in process by ctx compose and by the package installer,
//! answering the shell composer's arguments, lines, and exit codes byte for byte. It composes the generated law layer AGENTS.generated.md at the workspace root from the
//! core law source, the effective modules' manifests and laws fragments, and the standalone
//! law parts, or verifies it current under --check, which writes nothing. Every source reads
//! alike in LF and CRLF (a carriage return before a newline read away, the checksums taken
//! over the LF reading); the layer is written LF.
//!
//! Exit codes: 0 current or composed; 1 a usage or content refusal, or a stale layer under
//! --check; 2 an I/O refusal; 130, 143 an interrupt or termination while composing, a hangup
//! ending it by its signal, the scratch removed first; a broken pipe on stderr ends it by
//! SIGPIPE once the scratch is gone, every note printed after it.

use std::collections::HashMap;
use std::ffi::OsString;
use std::sync::Mutex;

use ctx_storage::sys::{
    alive_since, enter, env_bytes, exists, is_dir, is_file, is_link, mkdir_p, mktemp_dir,
    move_entry, names, os_bytes, path_of, q, readable, remove_tree,
};

use crate::discovery::{is_builtin, manifest, name_ok, space, Manifest, Reserved};
use crate::fail::Fail;
use crate::stream::Output;

const BLOCKS: &[&[u8]] = &[
    b"laws",
    b"layout",
    b"boot",
    b"record",
    b"journal",
    b"backlog",
    b"query",
    b"interact",
    b"rhythms",
    b"subagents",
    b"refresh",
    b"close",
    b"handoff",
    b"update",
];
const CORE: &[u8] = b"the core law source";
const LAYER: &[u8] = b"AGENTS.generated.md";
const EXT_LAWS: &[u8] = b".contexture/extensions/laws";
const SEAM: &str = "CTX_COMPOSE_LAW_SEAM";
const SEAM_AT: &str = "CTX_COMPOSE_LAW_SEAM_AT";

/// The scratch folder of a composing run, removed however the run ends.
static WORK: Mutex<Option<Vec<u8>>> = Mutex::new(None);

type Run<T> = Result<T, Fail>;

fn refuse<T>(rc: i32, msg: &[u8]) -> Run<T> {
    let stderr = if msg.is_empty() {
        Vec::new()
    } else {
        q(&[b"compose: error: ", msg, b"\n"])
    };
    Err(Fail::new(rc, stderr))
}

fn say(b: &[u8], sink: &mut Output) {
    sink.err(b);
}

/// ctx compose over the drawer's laws folder: the composition, or the check under --check. A
/// laws folder it cannot enter refuses naming the core law source, the line the loader stops on.
pub fn main(laws_dir: &[u8], args: &[OsString], sink: &mut Output) -> i32 {
    let check = match args {
        [] => false,
        [a] if a.is_empty() => false,
        [a] if a == "--check" => true,
        _ => {
            say(b"compose: error: usage: compose [--check]\n", sink);
            return 1;
        }
    };
    let Some(dir) = enter(laws_dir) else {
        let why: &[u8] = if is_dir(laws_dir) {
            b"unreadable"
        } else {
            b"missing"
        };
        say(&q(&[
            b"compose: error: ",
            why,
            b" core law source of this workspace; restore it or reinstall the base payload, then run ctx compose\n",
        ]), sink);
        return 2;
    };
    compose(&dir, check, true, sink)
}

/// The composition the package installer runs in process after it changes the installed set,
/// over the drawer's laws folder: the stderr notes and refusals as the composer prints them, the
/// run's own signal thread taking the place of the composer's.
pub fn embedded(laws_dir: &[u8]) -> i32 {
    let mut sink = Output::live();
    compose(laws_dir, false, false, &mut sink)
}

/// The in-process composition through a caller's sink.
pub fn embedded_in(laws_dir: &[u8], sink: &mut Output) -> i32 {
    compose(laws_dir, false, false, sink)
}

fn compose(dir: &[u8], check: bool, traps: bool, sink: &mut Output) -> i32 {
    let mut notes: Vec<&[u8]> = Vec::new();
    let r = run(dir, check, traps, &mut notes, sink);
    if let Some(w) = WORK.lock().ok().and_then(|mut w| w.take()) {
        remove_tree(&w);
    }
    for n in notes {
        say(n, sink);
    }
    match r {
        Ok(()) => 0,
        Err(f) if f.stderr.is_empty() => f.rc,
        Err(f) => f.print(sink),
    }
}

fn on_signal(code: i32) -> ! {
    if let Some(w) = WORK.lock().ok().and_then(|mut w| w.take()) {
        remove_tree(&w);
    }
    if code == 129 {
        ctx_storage::sys::die_by(1);
    }
    ctx_storage::sys::exit_now(code)
}

/// The text as read: each carriage return before a newline read away.
fn lf(b: &[u8]) -> Vec<u8> {
    let mut o = Vec::with_capacity(b.len());
    for (i, &c) in b.iter().enumerate() {
        if !(c == b'\r' && b.get(i + 1) == Some(&b'\n')) {
            o.push(c);
        }
    }
    o
}

/// A law fragment's text, read once at its check. The run stamps the file, the tests' seam
/// pauses, and the read refuses a fragment that vanished or changed since the stamp, so a
/// fragment found readable can never compose as an empty clause. `who` names the fragment in
/// the refusal: the module with its laws fragment, or the standalone law fragment by its leaf.
fn read_fragment(abs: &[u8], rel: &[u8], who: &[u8], sink: &mut Output) -> Run<Vec<u8>> {
    let Some(before) = std::fs::metadata(path_of(abs)).ok() else {
        return refuse(
            2,
            &q(&[who, b" vanished while composing; run ctx compose again"]),
        );
    };
    seam(rel, sink)?;
    let Ok(bytes) = std::fs::read(path_of(abs)) else {
        return refuse(
            2,
            &q(&[who, b" vanished while composing; run ctx compose again"]),
        );
    };
    let after = std::fs::metadata(path_of(abs)).ok();
    let same = after
        .is_some_and(|a| a.len() == before.len() && a.modified().ok() == before.modified().ok());
    if !same || bytes.len() as u64 != before.len() {
        return refuse(
            2,
            &q(&[who, b" changed while composing; run ctx compose again"]),
        );
    }
    Ok(lf(&bytes))
}

/// The compose test seam: with `CTX_COMPOSE_LAW_SEAM` set and `CTX_COMPOSE_LAW_SEAM_AT` the
/// fragment's path from the root, the run marks the check on stderr and waits for one line on
/// stdin, so the test's swap lands between a fragment's check and its read deterministically.
/// Without both variables it does nothing; the shipped composer sets neither.
fn seam(rel: &[u8], sink: &mut Output) -> Run<()> {
    if env_bytes(SEAM).is_empty() || env_bytes(SEAM_AT) != rel {
        return Ok(());
    }
    say(&q(&[b"compose: seam: ", rel, b"\n"]), sink);
    let (done, wait) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let mut line = String::new();
        let _ = std::io::stdin().read_line(&mut line);
        let _ = done.send(());
    });
    if wait
        .recv_timeout(std::time::Duration::from_secs(10))
        .is_err()
    {
        return refuse(
            2,
            b"the compose test seam timed out waiting for the swap; run the test again",
        );
    }
    Ok(())
}

/// awk's records of a text: split at newlines, a last record without one still read.
fn records(b: &[u8]) -> Vec<&[u8]> {
    let mut v: Vec<&[u8]> = b.split(|&c| c == b'\n').collect();
    if v.last().is_some_and(|l| l.is_empty()) {
        v.pop();
    }
    v
}

fn rel<'a>(root: &[u8], abs: &'a [u8]) -> &'a [u8] {
    abs.strip_prefix(root)
        .and_then(|r| r.strip_prefix(b"/"))
        .unwrap_or(abs)
}

/// A folder's entries a shell glob `<dir>/*` lists: no hidden name, in byte order.
fn listed(dir: &[u8]) -> Vec<Vec<u8>> {
    let mut v: Vec<Vec<u8>> = names(dir)
        .unwrap_or_default()
        .into_iter()
        .filter(|n| n.first() != Some(&b'.'))
        .collect();
    v.sort();
    v
}

/// The composition; its stderr notes are printed by the caller once the scratch is gone, so a
/// broken pipe that ends the run on a note leaves no scratch behind.
fn run(dir: &[u8], check: bool, traps: bool, notes: &mut Vec<&[u8]>, sink: &mut Output) -> Run<()> {
    let Some(root) = enter(&q(&[dir, b"/../.."])) else {
        return refuse(2, b"");
    };
    let core = q(&[dir, b"/core.md"]);
    let out = q(&[&root, b"/", LAYER]);
    let legacy = q(&[dir, b"/", LAYER]);
    if !is_file(&core) {
        return refuse(2, b"missing core law source of this workspace; restore it or reinstall the base payload, then run ctx compose");
    }
    let Some(core_text) = readable(&core)
        .then(|| std::fs::read(path_of(&core)).ok())
        .flatten()
        .map(|b| lf(&b))
    else {
        return refuse(2, b"unreadable core law source of this workspace; restore it or reinstall the base payload, then run ctx compose");
    };
    let Some(version) = core_version(&core_text) else {
        return refuse(
            1,
            &q(&[
                CORE,
                b" carries no version; restore it or reinstall the base payload, then run ctx compose",
            ]),
        );
    };
    if !check {
        scratch(&root, traps)?;
    }

    let mut blocks: Vec<Vec<u8>> = Vec::new();
    let mut core_clauses: HashMap<Vec<u8>, Vec<Vec<u8>>> = HashMap::new();
    match parse_stream(&core_text, true) {
        Ok(items) => {
            for it in items {
                match it {
                    Item::Block(kw) => {
                        core_clauses.insert(kw.clone(), Vec::new());
                        blocks.push(kw);
                    }
                    Item::Clause(kw, c) => core_clauses.entry(kw).or_default().push(c),
                    Item::Append(_) => {}
                }
            }
        }
        Err(ParseFail::Unexpected(l)) => {
            return refuse(
                1,
                &q(&[
                    CORE,
                    b" is malformed: ",
                    field(&l),
                    b"; fix the field or reinstall the base payload, then run ctx compose",
                ]),
            )
        }
        Err(ParseFail::Replace) => {
            return refuse(
                1,
                &q(&[
                    CORE,
                    b" is malformed; reinstall the base payload, then run ctx compose",
                ]),
            )
        }
    }
    if blocks.join(&b' ') != BLOCKS.join(&b' ') {
        return refuse(
            1,
            &q(&[
                CORE,
                b" has a broken block skeleton: expected '",
                &BLOCKS.join(&b' '),
                b"', found '",
                &blocks.join(&b' '),
                b"'; restore the standard sections or reinstall the base payload, then run ctx compose",
            ]),
        );
    }

    let drawer = q(&[&root, b"/.contexture"]);
    let (cands, records) = standalone(&root, &drawer)?;
    let mut renamed: HashMap<Vec<u8>, Vec<u8>> = HashMap::new();
    for (_, lines) in &records {
        for f in lines {
            if f.len() == 3 && f[0] == b"module" && f[1] != f[2] {
                renamed.insert(f[1].clone(), f[2].clone());
            }
        }
    }
    let modules = effective_modules(&drawer);
    let mut laws: Vec<Law> = Vec::new();
    let mut module_law_paths: Vec<Vec<u8>> = Vec::new();
    let mut read: Vec<(Vec<u8>, Manifest)> = Vec::new();
    for (name, moddir) in modules {
        let m = manifest(&q(&[&moddir, b"/module"]))
            .or_else(|e| refuse(1, &q(&[b"module '", &name, b"': module-file: error: ", &e])))?;
        let lawfile = q(&[&moddir, b"/laws"]);
        if exists(&lawfile) || is_link(&lawfile) {
            let r = rel(&root, &lawfile).to_vec();
            if !is_file(&lawfile) {
                return refuse(
                    2,
                    &q(&[
                        b"module '",
                        &name,
                        b"': the laws fragment is not a file; restore it or reinstall the extension that ships it",
                    ]),
                );
            }
            if !readable(&lawfile) {
                return refuse(
                    2,
                    &q(&[
                        b"module '",
                        &name,
                        b"': unreadable laws fragment; check its permissions or reinstall the extension that ships it",
                    ]),
                );
            }
            let who = q(&[b"module '", &name, b"': the laws fragment"]);
            let text = read_fragment(&lawfile, &r, &who, sink)?;
            laws.push(Law {
                name: name.clone(),
                renamed: renamed.get(&name).cloned(),
                label: q(&[b"module:", &name]),
                rel: r.clone(),
                text,
            });
            module_law_paths.push(r);
        }
        read.push((name, m));
    }

    for (r, abs) in cands {
        if module_law_paths.contains(&r)
            || laws
                .iter()
                .any(|l| l.rel == r && l.label.starts_with(b"law:"))
        {
            continue;
        }
        if !(is_file(&abs) && readable(&abs)) {
            return refuse(
                2,
                &q(&[
                    b"missing or unreadable standalone law fragment '",
                    leaf(&r),
                    b"'; reinstall the extension that ships it",
                ]),
            );
        }
        let who = q(&[b"standalone law fragment '", leaf(&r), b"'"]);
        let text = read_fragment(&abs, &r, &who, sink)?;
        laws.push(Law {
            name: Vec::new(),
            renamed: None,
            label: q(&[b"law:", &r]),
            rel: r,
            text,
        });
    }
    let packages: Vec<(Vec<u8>, Vec<u8>)> = records
        .iter()
        .filter_map(|(file, lines)| {
            let first = |key: &[u8]| {
                lines
                    .iter()
                    .find(|f| f.first().map(|k| k.as_slice()) == Some(key))
                    .map(|f| f.get(1).cloned().unwrap_or_default())
            };
            let mut pkg = first(b"package")
                .filter(|p| !p.is_empty())
                .unwrap_or_else(|| file.clone());
            if let Some(p) = pkg.strip_suffix(b".files") {
                pkg = p.to_vec();
            }
            let ver = first(b"version").unwrap_or_default();
            (!ver.is_empty()).then_some((pkg, ver))
        })
        .collect();

    let mut hash = q(&[b"core\n", &core_text]);
    for (name, m) in &read {
        hash.extend_from_slice(&q(&[
            b"module ",
            name,
            b" ",
            &m.version,
            b"\n",
            &m.description,
        ]));
    }
    for (pkg, ver) in &packages {
        hash.extend_from_slice(&q(&[b"package ", pkg, b" ", ver, b"\n"]));
    }
    for l in &laws {
        hash.extend_from_slice(&q(&[b"law ", &l.label, b"\n", &l.text]));
    }

    let mut custom: Vec<Vec<u8>> = Vec::new();
    let mut app: HashMap<Vec<u8>, Vec<Vec<u8>>> = HashMap::new();
    for l in &laws {
        let who = if l.name.is_empty() {
            q(&[b"standalone law fragment '", leaf(&l.rel), b"'"])
        } else {
            q(&[b"module '", &l.name, b"'"])
        };
        let items = match parse_stream(&l.text, false) {
            Ok(items) => items,
            Err(ParseFail::Replace) => {
                return refuse(
                    1,
                    &q(&[&who, b": a law fragment may only @append; @replace refuses"]),
                )
            }
            Err(ParseFail::Unexpected(x)) => {
                return refuse(
                    1,
                    &q(&[&who, b": a law fragment is malformed: ", field(&x)]),
                )
            }
        };
        let frame = |c: Vec<u8>| -> Vec<u8> {
            match &l.renamed {
                Some(orig) => q(&[&c, b" (module ", &l.name, b", originally ", orig, b")"]),
                None => c,
            }
        };
        for it in items {
            match it {
                Item::Append(kw) => {
                    if !blocks.contains(&kw) && !custom.contains(&kw) {
                        custom.push(kw);
                    }
                }
                Item::Clause(kw, c) => app.entry(kw).or_default().push(frame(c)),
                Item::Block(_) => {}
            }
        }
    }

    let header = q(&[
        b"# contexture ",
        version,
        b": generated law layer; core cksum ",
        &cksum(&core_text),
        b"; sources ",
        &cksum(&hash),
        b"; never edit\n",
    ]);
    let mut g = header;
    let clauses = |g: &mut Vec<u8>, cs: Option<&Vec<Vec<u8>>>| {
        for c in cs.into_iter().flatten() {
            g.extend_from_slice(c);
            g.push(b'\n');
        }
    };
    for (i, kw) in blocks.iter().enumerate() {
        if i > 0 {
            g.push(b'\n');
        }
        g.extend_from_slice(&q(&[b"@", kw, b"\n"]));
        clauses(&mut g, core_clauses.get(kw));
        clauses(&mut g, app.get(kw));
        if kw == b"layout" {
            for (name, m) in &read {
                if m.summary.is_empty() {
                    continue;
                }
                g.extend_from_slice(&q(&[b"\n@module ", name, b"\n"]));
                if let Some(orig) = renamed.get(name) {
                    g.extend_from_slice(&q(&[b"  (module ", name, b", originally ", orig, b")\n"]));
                }
                g.extend_from_slice(&q(&[b"  summary: ", &m.summary, b"\n"]));
                for dl in records_of(&m.description) {
                    if dl.is_empty() {
                        g.push(b'\n');
                    } else {
                        g.extend_from_slice(&q(&[b"  ", dl, b"\n"]));
                    }
                }
                g.extend_from_slice(&q(&[b"  help: ctx ", name, b" help\n"]));
            }
        }
    }
    for kw in &custom {
        g.extend_from_slice(&q(&[b"\n@", kw, b"\n"]));
        clauses(&mut g, app.get(kw));
    }

    duplicate_slugs(&root, &g)?;

    if check {
        if !is_link(&out) && is_file(&out) && std::fs::read(path_of(&out)).is_ok_and(|b| b == g) {
            return Ok(());
        }
        notes.push(b"compose: stale: AGENTS.generated.md\n");
        return Err(Fail::new(1, Vec::new()));
    }
    if is_link(&out) || !is_file(&out) || std::fs::read(path_of(&out)).map_or(true, |b| b != g) {
        if is_link(&out) && std::fs::remove_file(path_of(&out)).is_err() {
            return refuse(2, b"cannot write AGENTS.generated.md");
        }
        let work = WORK.lock().ok().and_then(|w| w.clone()).unwrap_or_default();
        let generated = q(&[&work, b"/generated"]);
        if std::fs::write(path_of(&generated), &g).is_err() || !move_entry(&generated, &out) {
            return refuse(2, b"cannot write AGENTS.generated.md");
        }
        notes.push(b"compose: composed AGENTS.generated.md\n");
    }
    if exists(&legacy) || is_link(&legacy) {
        if std::fs::remove_file(path_of(&legacy)).is_err() {
            return refuse(2, b"cannot remove the legacy generated law layer, the root layer already written; check its permissions or remove it, then run ctx compose again");
        }
        notes.push(b"compose: removed legacy .contexture/laws/AGENTS.generated.md\n");
    }
    Ok(())
}

/// The lines of a description block, each ending with its newline.
fn records_of(b: &[u8]) -> Vec<&[u8]> {
    records(b)
}

/// The scratch drawer made, the scratch folders of dead composing runs swept, and this run's
/// folder held; from here a hangup, interrupt, or termination removes it first.
fn scratch(root: &[u8], traps: bool) -> Run<()> {
    let tmp = q(&[root, b"/.contexture/tmp"]);
    if !mkdir_p(&tmp) {
        return refuse(2, b"cannot create the workspace scratch drawer");
    }
    for n in listed(&tmp) {
        let Some(rest) = n.strip_prefix(b"law-compose.") else {
            continue;
        };
        let pid = rest.split(|&c| c == b'.').next().unwrap_or_default();
        let d = q(&[&tmp, b"/", &n]);
        if is_dir(&d)
            && !pid.is_empty()
            && pid.iter().all(u8::is_ascii_digit)
            && !alive_since(pid, &d)
        {
            remove_tree(&d);
        }
    }
    let Some(w) = mktemp_dir(&q(&[
        &tmp,
        b"/law-compose.",
        std::process::id().to_string().as_bytes(),
        b".",
    ])) else {
        return refuse(2, b"cannot create the compose scratch");
    };
    if let Ok(mut held) = WORK.lock() {
        *held = Some(w);
    }
    if traps {
        ctx_storage::sys::on_signals(on_signal);
    }
    Ok(())
}

/// The modules whose manifests and laws compose: the workspace modules, then the extension
/// modules, each in byte order, a module folder holding a manifest; a reserved name, an
/// extension module a builtin or a workspace folder shadows, and a name outside the rule left
/// out.
fn effective_modules(drawer: &[u8]) -> Vec<(Vec<u8>, Vec<u8>)> {
    let reserved = Reserved::load();
    let mut mods: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    let mut ws_names: Vec<Vec<u8>> = Vec::new();
    let ws = q(&[drawer, b"/modules"]);
    for n in listed(&ws) {
        let d = q(&[&ws, b"/", &n]);
        if !is_dir(&d) || !name_ok(&n) || (reserved.has(&n) && !is_builtin(&n)) {
            continue;
        }
        ws_names.push(n.clone());
        if is_file(&q(&[&d, b"/module"])) {
            mods.push((n, d));
        }
    }
    let ext = q(&[drawer, b"/extensions/modules"]);
    for n in listed(&ext) {
        let d = q(&[&ext, b"/", &n]);
        if !is_dir(&d)
            || !name_ok(&n)
            || ws_names.contains(&n)
            || is_builtin(&n)
            || reserved.has(&n)
        {
            continue;
        }
        if is_file(&q(&[&d, b"/module"])) && !mods.iter().any(|(m, _)| *m == n) {
            mods.push((n, d));
        }
    }
    mods
}

/// The install records under .contexture/extensions/.state, in byte order of their file names:
/// each line's blank separated fields, a carriage return before the newline read away.
fn install_records(drawer: &[u8]) -> Run<Records> {
    let state = q(&[drawer, b"/extensions/.state"]);
    let mut out = Vec::new();
    if !is_dir(&state) {
        return Ok(out);
    }
    if !readable(&state) {
        return refuse(
            2,
            b"unreadable install record folder of this workspace's extensions; check its permissions, then retry",
        );
    }
    for n in listed(&state)
        .into_iter()
        .filter(|n| n.ends_with(b".files"))
    {
        let f = q(&[&state, b"/", &n]);
        if !is_file(&f) {
            continue;
        }
        if !readable(&f) {
            return refuse(2, &q(&[b"unreadable install record: ", &n]));
        }
        let Ok(b) = std::fs::read(path_of(&f)) else {
            return refuse(2, &q(&[b"cannot read install record: ", &n]));
        };
        let lines = records(&lf(&b))
            .into_iter()
            .map(|l| {
                l.strip_suffix(b"\r")
                    .unwrap_or(l)
                    .split(|&c| c == b' ' || c == b'\t')
                    .filter(|f| !f.is_empty())
                    .map(<[u8]>::to_vec)
                    .collect()
            })
            .collect();
        out.push((n, lines));
    }
    Ok(out)
}

/// The install records, read once for their law lines and again, by the caller, for their
/// package and version lines.
type Records = Vec<(Vec<u8>, Vec<Vec<Vec<u8>>>)>;

/// The standalone law parts as (path from the root, absolute path), sorted and unique, with the
/// install records: the extension root's laws file, or every regular file under its laws
/// folder, then every law line of the install records, read in the shell composer's order.
type Parts = Vec<(Vec<u8>, Vec<u8>)>;

fn standalone(root: &[u8], drawer: &[u8]) -> Run<(Parts, Records)> {
    let mut cands: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    let el = q(&[root, b"/", EXT_LAWS]);
    if exists(&el) || is_link(&el) {
        if is_file(&el) {
            cands.push((EXT_LAWS.to_vec(), el.clone()));
        } else if is_dir(&el) {
            if !readable(&el) {
                return refuse(
                    2,
                    b"unreadable standalone law folder of the installed extensions; check its permissions or reinstall the extension that ships it",
                );
            }
            let mut files = Vec::new();
            if !is_link(&el) && !walk_files(&el, &mut files) {
                return refuse(
                    2,
                    b"cannot read the standalone law folder of the installed extensions; check its permissions or reinstall the extension that ships it",
                );
            }
            files.sort();
            for abs in files {
                cands.push((rel(root, &abs).to_vec(), abs));
            }
        } else {
            return refuse(2, b"the standalone laws part of the installed extensions is neither a file nor a folder; remove it or reinstall the extension that ships it");
        }
    }
    let records = install_records(drawer)?;
    if !records.is_empty() {
        let mut paths: Vec<Vec<u8>> = records
            .iter()
            .flat_map(|(_, ls)| ls.iter())
            .filter(|f| f.first().is_some_and(|k| k == b"law"))
            .map(|f| f.get(1).cloned().unwrap_or_default())
            .filter(|p| !p.is_empty())
            .collect();
        paths.sort();
        paths.dedup();
        for r in paths {
            let segs: Vec<&[u8]> = r.split(|&c| c == b'/').collect();
            if r.first() == Some(&b'/') || segs.contains(&&b".."[..]) {
                return refuse(2, &q(&[b"malformed law path in the install record: ", &r]));
            }
            cands.push((r.clone(), q(&[root, b"/", &r])));
        }
    }
    cands.sort_by_cached_key(|a| q(&[&a.0, b"\t", &a.1]));
    cands.dedup();
    Ok((cands, records))
}

/// find <dir> -type f: every regular file below the folder, links never followed; false when
/// a folder cannot be read.
fn walk_files(dir: &[u8], out: &mut Vec<Vec<u8>>) -> bool {
    let Ok(rd) = std::fs::read_dir(path_of(dir)) else {
        return false;
    };
    let mut ok = true;
    for e in rd {
        let Ok(e) = e else {
            ok = false;
            continue;
        };
        let p = q(&[dir, b"/", &os_bytes(&e.file_name())]);
        match e.file_type() {
            Ok(t) if t.is_dir() => ok &= walk_files(&p, out),
            Ok(t) if t.is_file() => out.push(p),
            Ok(_) => {}
            Err(_) => ok = false,
        }
    }
    ok
}

/// A law slug named twice across the layer's @laws block and the overlays' @append or @replace
/// @laws blocks refuses, naming the first two homes.
fn duplicate_slugs(root: &[u8], g: &[u8]) -> Run<()> {
    let mut slugs: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    collect_slugs(g, b"generated", |l| l == b"@laws", &mut slugs);
    for ov in [&b"AGENTS.workspace.md"[..], b"AGENTS.local.md"] {
        let p = q(&[root, b"/", ov]);
        if !(exists(&p) || is_link(&p)) {
            continue;
        }
        if !is_file(&p) {
            return refuse(2, &q(&[b"the overlay is not a file: ", ov]));
        }
        if !readable(&p) {
            return refuse(2, &q(&[b"unreadable overlay: ", ov]));
        }
        let Ok(b) = std::fs::read(path_of(&p)) else {
            return refuse(2, &q(&[b"cannot read overlay: ", ov]));
        };
        collect_slugs(
            &lf(&b),
            ov,
            |l| l == b"@append @laws" || l == b"@replace @laws",
            &mut slugs,
        );
    }
    let mut seen: HashMap<&[u8], &[u8]> = HashMap::new();
    for (slug, src) in &slugs {
        if let Some(first) = seen.get(slug.as_slice()) {
            return refuse(
                1,
                &q(&[
                    b"duplicate law slug '",
                    slug,
                    b"' in ",
                    first,
                    b" and ",
                    src,
                ]),
            );
        }
        seen.insert(slug, src);
    }
    Ok(())
}

/// The slugs of a text's laws blocks: a two space indented clause opening with a letter or
/// digit, then letters, digits, underscore, or dash, up to a colon.
fn collect_slugs(
    text: &[u8],
    src: &[u8],
    opens: impl Fn(&[u8]) -> bool,
    into: &mut Vec<(Vec<u8>, Vec<u8>)>,
) {
    let mut inlaws = false;
    for raw in records(text) {
        let l = raw.strip_suffix(b"\r").unwrap_or(raw);
        if l.first() == Some(&b'@') {
            inlaws = opens(l);
            continue;
        }
        let Some(rest) = l.strip_prefix(b"  ") else {
            continue;
        };
        let end = rest
            .iter()
            .position(|&c| !(c.is_ascii_alphanumeric() || c == b'_' || c == b'-'))
            .unwrap_or(rest.len());
        if inlaws && end > 0 && rest[0].is_ascii_alphanumeric() && rest.get(end) == Some(&b':') {
            into.push((rest[..end].to_vec(), src.to_vec()));
        }
    }
}

struct Law {
    name: Vec<u8>,
    renamed: Option<Vec<u8>>,
    label: Vec<u8>,
    rel: Vec<u8>,
    text: Vec<u8>,
}

enum Item {
    Block(Vec<u8>),
    Append(Vec<u8>),
    Clause(Vec<u8>, Vec<u8>),
}

enum ParseFail {
    Unexpected(Vec<u8>),
    Replace,
}

/// The second tab separated field of a stream line as `awk -F'\t' '{ print $2 }'` reads it:
/// the line's text up to its first tab.
fn field(l: &[u8]) -> &[u8] {
    l.split(|&c| c == b'\t').next().unwrap_or_default()
}

/// The last segment of a path: the name a fragment is known by, never its layout.
fn leaf(p: &[u8]) -> &[u8] {
    p.rsplit(|&c| c == b'/').next().unwrap_or(p)
}

/// A block keyword: letters, digits, dot, underscore, dash, at least one.
fn keyword(b: &[u8]) -> bool {
    !b.is_empty()
        && b.iter()
            .all(|&c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
}

/// parse_stream: a law source's lines as the shell composer's awk reads them. The core opens
/// blocks with @<block>; a fragment appends with @append @<block>; a clause is a line indented
/// two spaces; blank and # lines are skipped; @replace and any other line refuse.
fn parse_stream(text: &[u8], core: bool) -> Result<Vec<Item>, ParseFail> {
    let mut items = Vec::new();
    let mut cur: Option<Vec<u8>> = None;
    for raw in records(text) {
        let l = raw.strip_suffix(b"\r").unwrap_or(raw);
        if l.iter().all(|&c| space(c)) || l.first() == Some(&b'#') {
            continue;
        }
        if l.first() == Some(&b'@') {
            if let Some(kw) = l.strip_prefix(b"@append @").filter(|k| keyword(k)) {
                if core {
                    return Err(ParseFail::Unexpected(l.to_vec()));
                }
                cur = Some(kw.to_vec());
                items.push(Item::Append(kw.to_vec()));
                continue;
            }
            if l.starts_with(b"@replace") {
                return Err(ParseFail::Replace);
            }
            if keyword(&l[1..]) {
                if !core {
                    return Err(ParseFail::Unexpected(l.to_vec()));
                }
                cur = Some(l[1..].to_vec());
                items.push(Item::Block(l[1..].to_vec()));
                continue;
            }
            return Err(ParseFail::Unexpected(l.to_vec()));
        }
        match (&cur, l.starts_with(b"  ")) {
            (Some(kw), true) => items.push(Item::Clause(kw.clone(), l.to_vec())),
            _ => return Err(ParseFail::Unexpected(l.to_vec())),
        }
    }
    Ok(items)
}

/// The first vX.Y.Z on the core law source's first line, as awk's match finds it.
fn core_version(core: &[u8]) -> Option<&[u8]> {
    let line = core.split(|&c| c == b'\n').next()?;
    (0..line.len()).find_map(|i| {
        if line[i] != b'v' {
            return None;
        }
        let mut j = i + 1;
        for part in 0..3 {
            let s = j;
            while line.get(j).is_some_and(u8::is_ascii_digit) {
                j += 1;
            }
            if j == s || (part < 2 && line.get(j) != Some(&b'.')) {
                return None;
            }
            if part < 2 {
                j += 1;
            }
        }
        Some(&line[i..j])
    })
}

const fn crc_table() -> [u32; 256] {
    let mut t = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = (i as u32) << 24;
        let mut k = 0;
        while k < 8 {
            c = if c & 0x8000_0000 != 0 {
                (c << 1) ^ 0x04c1_1db7
            } else {
                c << 1
            };
            k += 1;
        }
        t[i] = c;
        i += 1;
    }
    t
}

const CRC: [u32; 256] = crc_table();

/// POSIX cksum's checksum and size.
pub(crate) fn posix_cksum(b: &[u8]) -> (u32, usize) {
    let step = |c: u32, byte: u8| (c << 8) ^ CRC[(((c >> 24) as u8) ^ byte) as usize];
    let mut c = b.iter().fold(0u32, |c, &x| step(c, x));
    let mut n = b.len() as u64;
    while n != 0 {
        c = step(c, n as u8);
        n >>= 8;
    }
    (!c, b.len())
}

/// POSIX cksum's checksum and size, as '<crc>-<size>'.
fn cksum(b: &[u8]) -> Vec<u8> {
    let (c, n) = posix_cksum(b);
    format!("{c}-{n}").into_bytes()
}

#[cfg(test)]
mod tests {
    // The composed layer's version header and its CRLF reading are proven at the command by
    // laws/compose-base and laws/crlf; the @replace refusal by laws/compose-refusals-native. The
    // rows kept here are the parser's own grammar edges no outside case asserts: the version
    // search's odd inputs, a core carrying an append, a fragment opening a block, a clause
    // before any block, and a tab-led clause.
    use super::{cksum, core_version, lf, parse_stream, Item, ParseFail};

    // The composer's own normalization invariant: only a carriage return before a newline is
    // read away, so a doubled CR keeps one and a lone trailing CR stays. The outside laws/crlf
    // test turns clean LF sources into CRLF and cannot see either edge.
    #[test]
    fn reads_away_only_a_carriage_return_before_a_newline() {
        assert_eq!(lf(b"a\r\nb\r\r\nc\r"), b"a\nb\r\nc\r");
    }

    #[test]
    fn checksums_as_posix_cksum() {
        assert_eq!(cksum(b""), b"4294967295-0");
        assert_eq!(cksum(b"a"), b"1220704766-1");
        assert_eq!(cksum(b"hello\n"), b"3015617425-6");
    }

    #[test]
    fn finds_the_version_in_its_odd_inputs() {
        assert_eq!(
            core_version(b"# contexture vv1.22.3.4: x\r\nv9.9.9"),
            Some(&b"v1.22.3"[..])
        );
        assert_eq!(core_version(b"# v1.2 only\nv1.2.3\n"), None);
    }

    #[test]
    fn parses_as_the_shell_awk() {
        let items = parse_stream(b"# c\n@laws\r\n  a: x\r\n \t\n@boot\n  b: y", true)
            .ok()
            .unwrap();
        assert_eq!(items.len(), 4);
        assert!(matches!(&items[1], Item::Clause(k, c) if k == b"laws" && c == b"  a: x"));
        assert!(matches!(
            parse_stream(b"@append @laws\n", true),
            Err(ParseFail::Unexpected(_))
        ));
        assert!(matches!(
            parse_stream(b"@laws\n", false),
            Err(ParseFail::Unexpected(_))
        ));
        assert!(matches!(
            parse_stream(b"  x: before any block\n", false),
            Err(ParseFail::Unexpected(_))
        ));
        assert!(matches!(
            parse_stream(b"@append @laws\n\tx\n", false),
            Err(ParseFail::Unexpected(_))
        ));
    }
}
