//! store-data: the storage core's private reader of a module's data file, answering the
//! shell reader's calling convention byte for byte (its arguments, its ten line answer and
//! tagged families, its listings, its refusal lines under `store-data: `, and its exit codes:
//! 0 the answer, 1 a malformed declaration or argument or a listing that left one out, 2 an
//! unreadable drawer, install record area, or data file, or an answer the output refused, 3
//! no data file declares the namespace).

use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};

use crate::datafile::{self, awk_fields, records, RawFacts, Want};
use crate::drawer::under;
use crate::flags;
use crate::keyrule::namespace_ok;
use crate::posix::Answer;
use crate::sys::{
    cat, dirname, env_bytes, exists, glob_names, is_dir, is_file, is_root, os_bytes, path_of, q,
    readable, searchable, shell_pwd, stdout_writer,
};

struct Out {
    stdout: Vec<u8>,
    stderr: Vec<u8>,
}

impl Out {
    fn new() -> Out {
        Out {
            stdout: Vec::new(),
            stderr: Vec::new(),
        }
    }

    fn put(&mut self, b: &[u8]) {
        self.stdout.extend_from_slice(b);
    }

    /// One refusal line, after whatever the answer printed so far, as the shell's streams
    /// interleave.
    fn err(&mut self, m: &[u8]) {
        self.stderr.extend_from_slice(b"store-data: ");
        self.stderr.extend_from_slice(m);
        self.stderr.push(b'\n');
    }
}

struct Drawer {
    modules: Vec<u8>,
    extension_modules: Vec<u8>,
    state: Vec<u8>,
    retained: Vec<u8>,
}

impl Drawer {
    fn new(ws: &[u8]) -> Self {
        let state = cat(ws, b"/.contexture/extensions/.state");
        Drawer {
            modules: cat(ws, b"/.contexture/modules"),
            extension_modules: cat(ws, b"/.contexture/extensions/modules"),
            retained: cat(&state, b"/retained"),
            state,
        }
    }

    /// The kept data's folder can be walked or does not exist; else its one line, when loud.
    fn retained_ok(&self, out: &mut Out, loud: bool) -> bool {
        let walkable = |p: &[u8]| is_dir(p) && readable(p) && searchable(p);
        if exists(&self.state) && !walkable(&self.state) {
            if loud {
                out.err(b"the install record area cannot be read, so the kept data declarations are unknown");
            }
            return false;
        }
        if exists(&self.retained) && !walkable(&self.retained) {
            if loud {
                out.err(b"the kept data declarations cannot be read");
            }
            return false;
        }
        true
    }

    /// A module root holds a data carrying module of that name, which then serves it.
    fn shadowed(&self, ns: &[u8]) -> bool {
        is_file(&q(&[&self.modules, b"/", ns, b"/data"]))
            || is_file(&q(&[&self.extension_modules, b"/", ns, b"/data"]))
    }

    /// The parse of the namespace's data file at path, with the alias read from the install
    /// records (an extension module) or the kept data's origin; Err carries the exit code and
    /// the refusal.
    fn parse(&self, ns: &[u8], path: &[u8]) -> Result<datafile::Declaration, (i32, Vec<u8>)> {
        let mut recs: Vec<Vec<u8>> = Vec::new();
        let unknown_root = || {
            (
                2,
                q(&[
                    b"the install record area cannot be read, so the storage root of namespace '",
                    ns,
                    b"' is unknown",
                ]),
            )
        };
        let origin_unread = || {
            (
                2,
                q(&[
                    b"the origin of the kept data of namespace '",
                    ns,
                    b"' cannot be read, so its storage root is unknown",
                ]),
            )
        };
        if path.starts_with(&cat(&self.extension_modules, b"/")) {
            if exists(&self.state) {
                if !is_dir(&self.state) || !readable(&self.state) || !searchable(&self.state) {
                    return Err(unknown_root());
                }
                let Ok(rd) = fs::read_dir(path_of(&self.state)) else {
                    return Err(unknown_root());
                };
                let mut names: Vec<Vec<u8>> = rd
                    .filter_map(|e| e.ok())
                    .map(|e| os_bytes(&e.file_name()))
                    .filter(|n| n.first() != Some(&b'.') && n.ends_with(b".files"))
                    .collect();
                names.sort();
                for n in names {
                    let rec = q(&[&self.state, b"/", &n]);
                    if !is_file(&rec) {
                        continue;
                    }
                    if !readable(&rec) {
                        return Err(unknown_root());
                    }
                    recs.push(rec);
                }
            }
        } else if path.starts_with(&cat(&self.retained, b"/")) {
            let origin = cat(path.strip_suffix(b"/data").unwrap_or(path), b"/origin");
            if !is_file(&origin) || !readable(&origin) {
                return Err(origin_unread());
            }
            recs.push(origin);
        }
        let mut aliased = false;
        for r in &recs {
            let Ok(content) = fs::read(path_of(r)) else {
                return Err(if path.starts_with(&cat(&self.retained, b"/")) {
                    origin_unread()
                } else {
                    unknown_root()
                });
            };
            for line in records(&content) {
                let f = awk_fields(line.strip_suffix(b"\r").unwrap_or(line));
                if f.len() == 3 && f[0] == b"module" && f[1] == ns && f[2] != ns {
                    aliased = true;
                }
            }
        }
        let Ok(content) = fs::read(path_of(path)) else {
            return Err((
                2,
                q(&[b"the data file of namespace '", ns, b"' cannot be read"]),
            ));
        };
        let fname = path.rsplit(|&c| c == b'/').next().unwrap_or(path);
        let decl = datafile::parse(&content, fname, ns, aliased).map_err(|m| (1, m))?;
        datafile::check_field_lines(&decl).map_err(|m| (1, m))?;
        Ok(decl)
    }
}

/// The validated declaration of one namespace read in process from `ws`: its data file bytes,
/// the alias rule, and the pure core parse and field check, with the same messages and codes the
/// reader maps (1 malformed declaration or namespace, 2 unreadable area or file, 3 undeclared).
///
/// # Errors
///
/// Returns the reader's exit code and message bytes for the dispatch gate to render under its
/// function label.
pub fn read_declaration(
    ws: &[u8],
    ns: &[u8],
) -> Result<(datafile::Declaration, Vec<u8>), (i32, Vec<u8>)> {
    if !namespace_ok(ns) {
        return Err((1, q(&[b"malformed namespace '", ns, b"'"])));
    }
    let d = Drawer::new(ws);
    if !is_dir(&d.modules) {
        return Err((2, b"no module drawer at the workspace root".to_vec()));
    }
    let mut found: Option<Vec<u8>> = None;
    for root in [&d.modules, &d.extension_modules] {
        let f = q(&[root, b"/", ns, b"/data"]);
        if is_file(&f) {
            found = Some(f);
            break;
        }
    }
    if found.is_none() {
        let walkable = |p: &[u8]| is_dir(p) && readable(p) && searchable(p);
        if (exists(&d.state) && !walkable(&d.state))
            || (exists(&d.retained) && !walkable(&d.retained))
        {
            return Err((
                2,
                q(&[
                    b"the install record area cannot be read, so whether namespace '",
                    ns,
                    b"' is kept data is unknown",
                ]),
            ));
        }
        let f = q(&[&d.retained, b"/", ns, b"/data"]);
        if is_file(&f) {
            found = Some(f);
        }
    }
    let Some(path) = found else {
        return Err((
            3,
            q(&[b"namespace '", ns, b"' is declared by no module data file"]),
        ));
    };
    let decl = d.parse(ns, &path)?;
    Ok((decl, path))
}

/// The raw declaration facts one namespace's data file carries, for a driver's own nature: the
/// file is located and read without validating or refusing anything; an absent or unreadable
/// file answers defaults. The front door validates before any driver runs.
pub fn raw_facts(ws: &[u8], ns: &[u8], with_unsearched: bool) -> RawFacts {
    let d = Drawer::new(ws);
    let mut found: Option<Vec<u8>> = None;
    for root in [&d.modules, &d.extension_modules] {
        let f = q(&[root, b"/", ns, b"/data"]);
        if is_file(&f) {
            found = Some(f);
            break;
        }
    }
    if found.is_none() {
        let f = q(&[&d.retained, b"/", ns, b"/data"]);
        if is_file(&f) {
            found = Some(f);
        }
    }
    let Some(path) = found else {
        return datafile::raw_facts(&[], ns, false, with_unsearched);
    };
    let mut aliased = false;
    if path.starts_with(&cat(&d.extension_modules, b"/")) {
        if is_dir(&d.state) && readable(&d.state) && searchable(&d.state) {
            if let Ok(rd) = fs::read_dir(path_of(&d.state)) {
                for e in rd.filter_map(|e| e.ok()) {
                    let n = os_bytes(&e.file_name());
                    if n.first() == Some(&b'.') || !n.ends_with(b".files") {
                        continue;
                    }
                    let rec = q(&[&d.state, b"/", &n]);
                    if !is_file(&rec) || !readable(&rec) {
                        continue;
                    }
                    let Ok(content) = fs::read(path_of(&rec)) else {
                        continue;
                    };
                    for line in records(&content) {
                        let f = awk_fields(line.strip_suffix(b"\r").unwrap_or(line));
                        if f.len() == 3 && f[0] == b"module" && f[1] == ns && f[2] != ns {
                            aliased = true;
                        }
                    }
                }
            }
        }
    } else if path.starts_with(&cat(&d.retained, b"/")) {
        let origin = cat(path.strip_suffix(b"/data").unwrap_or(&path), b"/origin");
        if let Ok(content) = fs::read(path_of(&origin)) {
            for line in records(&content) {
                let f = awk_fields(line.strip_suffix(b"\r").unwrap_or(line));
                if f.len() == 3 && f[0] == b"module" && f[1] == ns && f[2] != ns {
                    aliased = true;
                }
            }
        }
    }
    let content = fs::read(path_of(&path)).unwrap_or_default();
    datafile::raw_facts(&content, ns, aliased, with_unsearched)
}

/// The workspace root: the one given (CTX_STORE_WORKSPACE), else the nearest folder holding
/// .contexture walking up from the working folder value, the walk's root tested before it stops,
/// else that working folder.
fn resolve_workspace(given: Option<&[u8]>, pwd: &[u8]) -> Vec<u8> {
    if let Some(ws) = given {
        if !ws.is_empty() {
            return ws.to_vec();
        }
    }
    let mut cur = pwd.to_vec();
    loop {
        if !cur.is_empty() && is_dir(&under(&cur, b".contexture")) {
            return cur;
        }
        if cur.is_empty() || is_root(&cur) {
            break;
        }
        let up = dirname(&cur);
        if up == cur {
            break;
        }
        cur = up;
    }
    pwd.to_vec()
}

/// The store-data reader as a value function: one namespace's declaration, records, and search
/// answered under the data reader's calling convention into a captured answer, with no environment
/// read inside. `workspace` is the given workspace root, else the walk runs from `pwd`.
pub fn answer(workspace: Option<&[u8]>, pwd: &[u8], args: &[&[u8]]) -> Answer {
    let mut out = Out::new();
    let a: Vec<Vec<u8>> = args.iter().map(|s| s.to_vec()).collect();
    let rc = run(&a, &mut out, workspace, pwd);
    Answer {
        rc,
        stdout: out.stdout,
        stderr: out.stderr,
    }
}

/// The `--list` listing as a value answer.
pub fn list(workspace: &[u8]) -> Answer {
    let args: [&[u8]; 1] = [b"--list"];
    answer(Some(workspace), b"", &args)
}

/// The `--retained` listing as a value answer.
pub fn retained(workspace: &[u8]) -> Answer {
    let args: [&[u8]; 1] = [b"--retained"];
    answer(Some(workspace), b"", &args)
}

/// Writes a reader's captured answer to the live streams: its answer bytes to `out`, its refusal
/// lines to `err`, and when the answer cannot be written one `store-data: the answer cannot be
/// written` line and exit code 2.
pub fn present(answer: Answer, out: io::Result<Box<dyn Write>>, err: &mut dyn Write) -> i32 {
    let written = if answer.stdout.is_empty() {
        Ok(())
    } else {
        out.and_then(|mut w| w.write_all(&answer.stdout).and_then(|_| w.flush()))
    };
    if !answer.stderr.is_empty() {
        let _ = err.write_all(&answer.stderr);
    }
    if written.is_err() {
        let _ = err.write_all(b"store-data: the answer cannot be written\n");
        return 2;
    }
    answer.rc
}

/// The store-data entry: the shell reads `CTX_STORE_WORKSPACE` and the working folder once, calls
/// the value function, and presents the answer on the live streams.
pub fn main(args: &[OsString]) -> i32 {
    let a: Vec<Vec<u8>> = args.iter().map(|s| os_bytes(s)).collect();
    let given = env_bytes("CTX_STORE_WORKSPACE");
    let given = (!given.is_empty()).then_some(given);
    let pwd = shell_pwd();
    let refs: Vec<&[u8]> = a.iter().map(Vec::as_slice).collect();
    let ans = answer(given.as_deref(), &pwd, &refs);
    let mut err = io::stderr();
    present(ans, stdout_writer(), &mut err)
}

/// The reader called in process as CTX_STORE_WORKSPACE=`<ws>` store-data `<args>`: its exit
/// code, its answer, and its refusal lines, each opening "store-data: ".
pub fn call(ws: &[u8], args: &[&[u8]]) -> (i32, Vec<u8>, Vec<u8>) {
    let pwd = if ws.is_empty() {
        shell_pwd()
    } else {
        Vec::new()
    };
    let ans = answer(Some(ws), &pwd, args);
    (ans.rc, ans.stdout, ans.stderr)
}

fn run(a: &[Vec<u8>], out: &mut Out, workspace: Option<&[u8]>, pwd: &[u8]) -> i32 {
    let first = a.first().cloned().unwrap_or_default();
    let listing = matches!(
        flags::classify(&first),
        flags::Kind::Flag {
            name: b"list" | b"retained",
            value: None
        }
    );
    let mut want = Want::default();
    if listing {
        if a.len() > 1 {
            out.err(&q(&[
                b"unexpected argument '",
                &a[1],
                b"' (store-data ",
                &first,
                b" takes no argument)",
            ]));
            return 1;
        }
    } else {
        for arg in &a[a.len().min(1)..] {
            match flags::classify(arg) {
                flags::Kind::Flag {
                    name: b"with-fallback",
                    value: None,
                } if !want.fallback => want.fallback = true,
                flags::Kind::Flag {
                    name: b"with-fields",
                    value: None,
                } if !want.fields => want.fields = true,
                flags::Kind::Flag {
                    name: b"with-unsearched",
                    value: None,
                } if !want.unsearched => want.unsearched = true,
                _ => {
                    out.err(&q(&[
                        b"unexpected argument '",
                        arg,
                        b"' (store-data <namespace> [--with-fallback] [--with-fields] [--with-unsearched], store-data --list, or store-data --retained)",
                    ]));
                    return 1;
                }
            }
        }
        if !namespace_ok(&first) {
            out.err(&q(&[b"malformed namespace '", &first, b"'"]));
            return 1;
        }
    }

    let ws = resolve_workspace(workspace, pwd);
    let d = Drawer::new(&ws);
    if !is_dir(&d.modules) {
        out.err(b"no module drawer at the workspace root");
        return 2;
    }

    if matches!(
        flags::classify(&first),
        flags::Kind::Flag {
            name: b"retained",
            value: None
        }
    ) {
        return retained_reader(&d, out);
    }
    if matches!(
        flags::classify(&first),
        flags::Kind::Flag {
            name: b"list",
            value: None
        }
    ) {
        return list_reader(&d, out);
    }

    let ns = first;
    let mut found: Option<Vec<u8>> = None;
    for root in [&d.modules, &d.extension_modules] {
        let f = q(&[root, b"/", &ns, b"/data"]);
        if is_file(&f) {
            found = Some(f);
            break;
        }
    }
    if found.is_none() {
        if !d.retained_ok(out, false) {
            out.err(&q(&[
                b"the install record area cannot be read, so whether namespace '",
                &ns,
                b"' is kept data is unknown",
            ]));
            return 2;
        }
        let f = q(&[&d.retained, b"/", &ns, b"/data"]);
        if is_file(&f) {
            found = Some(f);
        }
    }
    let Some(path) = found else {
        out.err(&q(&[
            b"namespace '",
            &ns,
            b"' is declared by no module data file",
        ]));
        return 3;
    };
    match d.parse(&ns, &path) {
        Ok(decl) => {
            out.put(&datafile::answer(&decl, &path, want));
            0
        }
        Err((code, m)) => {
            out.err(&m);
            code
        }
    }
}

/// store-data --retained: namespace TAB package TAB original module name per kept
/// declaration no module root shadows.
fn retained_reader(d: &Drawer, out: &mut Out) -> i32 {
    let mut left = 0;
    if !d.retained_ok(out, true) {
        return 1;
    }
    let mut rows: Vec<Vec<u8>> = Vec::new();
    for ns in glob_names(&d.retained, b"data") {
        if !is_file(&q(&[&d.retained, b"/", &ns, b"/data"])) {
            continue;
        }
        if !namespace_ok(&ns) {
            out.err(&q(&[
                b"the kept data folder '",
                &ns,
                b"' names no namespace",
            ]));
            left = 1;
            continue;
        }
        if d.shadowed(&ns) {
            out.err(&q(&[
                b"the kept data of namespace '",
                &ns,
                b"' is shadowed by a module of that name, so it is left out",
            ]));
            left = 1;
            continue;
        }
        let origin = fs::read(path_of(&q(&[&d.retained, b"/", &ns, b"/origin"]))).ok();
        let (mut p, mut m): (Vec<u8>, Vec<u8>) = (Vec::new(), Vec::new());
        for line in origin.as_deref().map(records).unwrap_or_default() {
            let f = awk_fields(line.strip_suffix(b"\r").unwrap_or(line));
            if f.len() == 2 && f[0] == b"package" && p.is_empty() {
                p = f[1].to_vec();
            }
            if f.len() == 3 && f[0] == b"module" && f[1] == ns.as_slice() && m.is_empty() {
                m = f[2].to_vec();
            }
        }
        if p.is_empty() || m.is_empty() {
            out.err(&q(&[
                b"the origin of the kept data of namespace '",
                &ns,
                b"' cannot be read",
            ]));
            left = 1;
            continue;
        }
        rows.push(q(&[&ns, b"\t", &p, b"\t", &m, b"\n"]));
    }
    rows.sort();
    for r in rows {
        out.put(&r);
    }
    left
}

/// store-data --list: namespace TAB root [TAB fallback root] per valid declaration of both
/// module roots and the kept data, the workspace module serving a name both roots hold.
fn list_reader(d: &Drawer, out: &mut Out) -> i32 {
    let mut left = 0;
    let mut seen = b" ".to_vec();
    let mut rows: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    for (root, kept) in [
        (&d.modules, false),
        (&d.extension_modules, false),
        (&d.retained, true),
    ] {
        for ns in glob_names(root, b"data") {
            let path = q(&[root, b"/", &ns, b"/data"]);
            if !is_file(&path) {
                continue;
            }
            let probe = q(&[b" ", &ns, b" "]);
            if crate::sys::find(&seen, &probe).is_some() {
                if kept {
                    out.err(&q(&[
                        b"the kept data of namespace '",
                        &ns,
                        b"' is shadowed by a module of that name, so it is left out",
                    ]));
                    left = 1;
                }
                continue;
            }
            seen.extend_from_slice(&ns);
            seen.push(b' ');
            if !namespace_ok(&ns) {
                out.err(&q(&[
                    b"the module folder '",
                    &ns,
                    b"' names no namespace: a module name is lowercase letters, digits, dot, underscore, and dash, starting with a letter or digit",
                ]));
                left = 1;
                continue;
            }
            rows.push((ns, path));
        }
    }
    rows.sort_by_cached_key(|a| q(&[&a.0, b"\t", &a.1]));
    for (ns, path) in rows {
        match d.parse(&ns, &path) {
            Ok(decl) => {
                let mut row = q(&[&ns, b"\t", &decl.root]);
                if !decl.fallback.is_empty() {
                    row = q(&[&row, b"\t", &decl.fallback]);
                }
                row.push(b'\n');
                out.put(&row);
            }
            Err((_, m)) => {
                out.err(&q(&[b"namespace '", &ns, b"': ", &m]));
                left = 1;
            }
        }
    }
    if left == 0 && !d.retained_ok(out, true) {
        left = 1;
    }
    left
}
