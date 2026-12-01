//! The listing rules the engine's pieces share, as the shell engine reads them: the drawer the
//! entry sits in, the module candidates of both roots in discovery order (the hook order), the
//! listed modules with discovery's warnings, a module's folder and verbs, the filter modules,
//! and an installed name's alias origin.

use std::ffi::OsString;

use ctx_storage::sys::{dirname, enter, is_dir, is_file, names, path_of, placed, q, readable, self_path};

use crate::builtin;
use crate::discovery::{is_builtin, manifest, name_ok, space, Reserved};

/// The drawer the entry sits in and its workspace root, each as a logical cd reads it.
pub struct Drawer {
    pub dir: Vec<u8>,
    pub root: Vec<u8>,
}

impl Drawer {
    /// dir=$(cd "$(dirname "$0")" && pwd); root=$(cd "$dir/.." && pwd), the entry's own path.
    pub fn of_entry(argv0: &OsString) -> Option<Drawer> {
        let dir = enter(&dirname(&self_path(argv0)))?;
        let root = enter(&q(&[&dir, b"/.."]))?;
        Some(Drawer { dir, root })
    }

    pub fn modules_root(&self) -> Vec<u8> {
        q(&[&self.dir, b"/modules"])
    }

    pub fn extension_root(&self) -> Vec<u8> {
        q(&[&self.dir, b"/extensions/modules"])
    }

    /// The engine's own path as the dispatch exports it, CTX_BIN.
    pub fn ctx_bin(&self) -> Vec<u8> {
        placed(&q(&[&self.dir, b"/ctx"]))
    }

    pub fn tmp(&self) -> Vec<u8> {
        q(&[&self.root, b"/.contexture/tmp"])
    }

    pub fn reserved(&self) -> Reserved {
        Reserved::load()
    }
}

const PRIVATE: &[&[u8]] = &[b"_hooks", b"_module", b"_package", b"_reserved", b"_builtin"];

/// The folders a glob `<root>/*/` lists, in byte order: no hidden name, no name holding a
/// blank, none of the private command names.
fn folders(root: &[u8]) -> Vec<Vec<u8>> {
    let mut v: Vec<Vec<u8>> = names(root)
        .unwrap_or_default()
        .into_iter()
        .filter(|n| !n.is_empty() && n[0] != b'.' && !n.iter().any(|&c| space(c)) && !PRIVATE.contains(&n.as_slice()))
        .filter(|n| is_dir(&q(&[root, b"/", n])))
        .collect();
    v.sort();
    v
}

/// scan_module_dirs: every module candidate in discovery order, the workspace modules then the
/// extension modules, each in byte order; a broken name, a reserved workspace name that is no
/// builtin, and an extension name a workspace module, a builtin, or the reserved set holds stay
/// out silently.
pub fn scan(d: &Drawer, r: &Reserved) -> Vec<Vec<u8>> {
    let (mr, er) = (d.modules_root(), d.extension_root());
    if !is_dir(&mr) && !is_dir(&er) {
        return Vec::new();
    }
    let ws: Vec<Vec<u8>> = folders(&mr).into_iter().filter(|n| name_ok(n) && !(r.has(n) && !is_builtin(n))).collect();
    let ext: Vec<Vec<u8>> = folders(&er).into_iter().filter(|n| name_ok(n) && !ws.contains(n) && !is_builtin(n) && !r.has(n)).collect();
    ws.into_iter().chain(ext).collect()
}

const NAME_RULE: &[u8] = b"a module name is lowercase letters, digits, dot, underscore, and dash, starting with a letter or digit";

/// header_field <file> <key>: the first '# <key>: ' line's value in the leading header block,
/// trimmed of its blanks; empty when none.
pub fn header_field(file: &[u8], key: &[u8]) -> Vec<u8> {
    let Ok(b) = std::fs::read(path_of(file)) else { return Vec::new() };
    crate::discovery::field(&b, key)
}

/// The builtin module whose table answers for a module folder, when that folder is the
/// workspace's builtin folder (never an extension's folder of the same name).
pub fn builtin_at(d: &Drawer, md: &[u8]) -> Option<&'static builtin::Module> {
    let n = md.rsplit(|&c| c == b'/').next()?;
    let m = builtin::module(n)?;
    (q(&[&d.modules_root(), b"/", n]) == md).then_some(m)
}

/// One listed module's shape, or the warning that skips it; none for a folder with neither a
/// manifest nor scripts (a filter only or hook only folder, silent and unlisted). A manifest
/// that declares lines beyond the old fields lists only when it declares a command; one that
/// declares none keeps the old summary rule, and the script header path still answers it.
fn shape(folder: &[u8], n: &[u8]) -> Option<Result<(), Vec<u8>>> {
    let m = q(&[folder, b"/module"]);
    if is_file(&m) {
        return Some(match manifest(&m) {
            Err(e) => Err(q(&[b"skipping module ", n, b": ", &e])),
            Ok(man) => {
                if !man.commands.is_empty() {
                    Ok(())
                } else if man.declares() {
                    return None;
                } else if man.summary.is_empty() {
                    Err(q(&[b"skipping module ", n, b": module file has no summary"]))
                } else {
                    Ok(())
                }
            }
        });
    }
    if is_dir(&q(&[folder, b"/scripts"])) {
        return Some(Err(q(&[b"skipping module ", n, b": scripts/ without a module file"])));
    }
    None
}

/// module_names: the listed modules in discovery order and discovery's warnings in the order
/// the shell prints them (each without its 'ctx: ' label).
pub fn modules(d: &Drawer, r: &Reserved) -> (Vec<Vec<u8>>, Vec<Vec<u8>>) {
    let (mr, er) = (d.modules_root(), d.extension_root());
    let (mut ws, mut ws_all, mut ext, mut warn) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    if !is_dir(&mr) && !is_dir(&er) {
        return (ws, warn);
    }
    for n in folders(&mr) {
        if !name_ok(&n) {
            warn.push(q(&[b"skipping module ", &n, b": ", NAME_RULE]));
            continue;
        }
        if r.has(&n) && !is_builtin(&n) {
            warn.push(q(&[b"reserved name refused (shadow): ", &n]));
            continue;
        }
        ws_all.push(n.clone());
        if is_builtin(&n) && builtin::module(&n).is_some() {
            ws.push(n.clone());
            continue;
        }
        match shape(&q(&[&mr, b"/", &n]), &n) {
            Some(Ok(())) => ws.push(n),
            Some(Err(w)) => warn.push(w),
            None => {}
        }
    }
    for n in folders(&er) {
        if !name_ok(&n) {
            warn.push(q(&[b"skipping module ", &n, b": ", NAME_RULE]));
            continue;
        }
        if is_builtin(&n) {
            warn.push(q(&[b"skipping extension module ", &n, b": collides with a builtin"]));
            continue;
        }
        if ws_all.contains(&n) {
            warn.push(q(&[b"skipping extension module ", &n, b": collides with a workspace module"]));
            continue;
        }
        if r.has(&n) {
            warn.push(q(&[b"reserved name refused (shadow): ", &n]));
            continue;
        }
        match shape(&q(&[&er, b"/", &n]), &n) {
            Some(Ok(())) => ext.push(n),
            Some(Err(w)) => warn.push(w),
            None => {}
        }
    }
    ws.extend(ext);
    (ws, warn)
}

/// module_dir: a listed module's folder, the workspace root shadowing the extension root.
pub fn module_dir(d: &Drawer, n: &[u8]) -> Option<Vec<u8>> {
    [d.modules_root(), d.extension_root()].into_iter().map(|r| q(&[&r, b"/", n])).find(|p| is_dir(p))
}

/// summary_files: the script names of a folder carrying a summary line in their leading header
/// block, in byte order; hidden and blank holding names never form.
pub fn summary_files(dir: &[u8]) -> Vec<Vec<u8>> {
    let mut v: Vec<Vec<u8>> = names(dir)
        .unwrap_or_default()
        .into_iter()
        .filter(|n| !n.is_empty() && n[0] != b'.' && !n.iter().any(|&c| space(c)))
        .filter(|n| {
            let f = q(&[dir, b"/", n]);
            is_file(&f) && std::fs::read(path_of(&f)).is_ok_and(|b| crate::discovery::summary_verb(&b))
        })
        .collect();
    v.sort();
    v
}

/// verb_names: a module's verbs, help left out (with its warning). A builtin module answers from
/// the binary's table; a manifest declaring commands answers them in line order; any other
/// module answers by the old script header path.
pub fn verb_names(d: &Drawer, md: &[u8]) -> (Vec<Vec<u8>>, Vec<Vec<u8>>) {
    if let Some(m) = builtin_at(d, md) {
        return (m.verbs.iter().map(|v| v.name.to_vec()).collect(), Vec::new());
    }
    if let Ok(m) = manifest(&q(&[md, b"/module"])) {
        if !m.commands.is_empty() {
            return (m.commands.iter().map(|c| c.name.clone()).collect(), Vec::new());
        }
    }
    let base = md.rsplit(|&c| c == b'/').next().unwrap_or(md);
    let mut warn = Vec::new();
    let verbs = summary_files(&q(&[md, b"/scripts"]))
        .into_iter()
        .filter(|v| {
            if v == b"help" {
                warn.push(q(&[b"help is engine-owned; ignoring scripts/help in ", base]));
                return false;
            }
            true
        })
        .collect();
    (verbs, warn)
}

/// verb_exists: a builtin's table, else a module's declared commands, else its own scripts.
pub fn verb_exists(d: &Drawer, r: &Reserved, md: &[u8], verb: &[u8]) -> bool {
    if let Some(b) = builtin_at(d, md) {
        return verb != b"help" && b.verb(verb).is_some();
    }
    if md.rsplit(|&c| c == b'/').next() == Some(b"unit") {
        return verb != b"help" && r.has_unit_verb(verb);
    }
    if let Ok(m) = manifest(&q(&[md, b"/module"])) {
        if !m.commands.is_empty() {
            return m.commands.iter().any(|c| c.name == verb);
        }
    }
    verb_names(d, md).0.iter().any(|v| v == verb)
}

/// filter_module_names: the modules whose filters merge after the run module's own, the
/// workspace modules then the extension modules, each in byte order; the reserved names and
/// the run module stay out, and an extension name a workspace module or a builtin holds.
pub fn filter_modules(d: &Drawer, r: &Reserved) -> Vec<Vec<u8>> {
    let (mr, er) = (d.modules_root(), d.extension_root());
    if !is_dir(&mr) && !is_dir(&er) {
        return Vec::new();
    }
    let ws: Vec<Vec<u8>> = folders(&mr).into_iter().filter(|n| n != b"run" && !r.has(n)).collect();
    let ext: Vec<Vec<u8>> = folders(&er).into_iter().filter(|n| !ws.contains(n) && !is_builtin(n) && !r.has(n)).collect();
    ws.into_iter().chain(ext).collect()
}

/// module_alias_of: the original name and the package of a module installed under an alias of
/// it (an install record's 'module <installed> <original>' line, read alike in LF and CRLF);
/// none otherwise or when no record can be read.
pub fn alias_of(d: &Drawer, n: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    let state = q(&[&d.dir, b"/extensions/.state"]);
    if !is_dir(&state) {
        return None;
    }
    for f in crate::package::state_records(&state).into_iter().filter(|f| readable(f)) {
        let lines = crate::package::rec_file(&f);
        let Some(orig) = lines.iter().find(|r| r.f.len() == 3 && r.f[0] == b"module" && r.f[1] == n && r.f[2] != n).map(|r| r.f[2].clone()) else {
            continue;
        };
        let mut pkg = lines.iter().find(|r| r.f.first().is_some_and(|w| w == b"package")).and_then(|r| r.f.get(1).cloned()).unwrap_or_default();
        if pkg.is_empty() {
            let base = f.rsplit(|&c| c == b'/').next().unwrap_or(&f);
            pkg = base.strip_suffix(b".files").unwrap_or(base).to_vec();
        }
        return Some((orig, pkg));
    }
    None
}
