//! The listing rules the engine's pieces share, as the shell engine reads them: the drawer the
//! entry sits in, the module candidates of both roots in discovery order (the hook order), the
//! listed modules with discovery's warnings, a module's folder and verbs, the filter modules,
//! and an installed name's alias origin.

use ctx_storage::drawer;
use ctx_storage::sys::{is_dir, is_file, names, q, readable};

use crate::builtin;
use crate::discovery::{is_builtin, manifest, name_ok, space, Reserved};

/// The drawer the entry sits in and its workspace root, each as a logical cd reads it.
#[derive(Clone)]
pub struct Drawer {
    pub dir: Vec<u8>,
    pub root: Vec<u8>,
}

impl Drawer {
    /// The drawer the shared lookup finds above the logical working folder, and its record
    /// format; a format newer than this binary reads refuses in the lookup.
    ///
    /// # Errors
    ///
    /// [`drawer::LookupError`] when no drawer is found, a CTX_DIR names another one, the
    /// configuration cannot be read, or the format is newer than this binary reads.
    pub fn locate() -> Result<(Drawer, u64), drawer::LookupError> {
        let found = drawer::lookup(&ctx_storage::sys::shell_pwd())?;
        let root = drawer::workspace_root(&found.dir);
        Ok((
            Drawer {
                dir: found.dir,
                root,
            },
            found.format,
        ))
    }

    pub fn modules_root(&self) -> Vec<u8> {
        q(&[&self.dir, b"/modules"])
    }

    pub fn extension_root(&self) -> Vec<u8> {
        q(&[&self.dir, b"/extensions/modules"])
    }

    /// The engine's own path as the dispatch exports it, CTX_BIN: the drawer entry when the
    /// drawer carries one, else the running binary.
    pub fn ctx_bin(&self) -> Vec<u8> {
        drawer::engine_bin(&self.dir)
    }

    pub fn tmp(&self) -> Vec<u8> {
        drawer::under(&self.root, b".contexture/tmp")
    }

    pub fn reserved(&self) -> Reserved {
        Reserved::load()
    }
}

const PRIVATE: &[&[u8]] = &[
    b"_hooks",
    b"_data",
    b"_module",
    b"_package",
    b"_reserved",
    b"_builtin",
    b"_store",
];

/// The folders a glob `<root>/*/` lists, in byte order: no hidden name, no name holding a
/// blank, none of the private command names.
fn folders(root: &[u8]) -> Vec<Vec<u8>> {
    let mut v: Vec<Vec<u8>> = names(root)
        .unwrap_or_default()
        .into_iter()
        .filter(|n| {
            !n.is_empty()
                && n[0] != b'.'
                && !n.iter().any(|&c| space(c))
                && !PRIVATE.contains(&n.as_slice())
        })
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
    let ws: Vec<Vec<u8>> = folders(&mr)
        .into_iter()
        .filter(|n| name_ok(n) && (is_builtin(n) || !r.has(n)))
        .collect();
    let ext: Vec<Vec<u8>> = folders(&er)
        .into_iter()
        .filter(|n| name_ok(n) && !ws.contains(n) && !is_builtin(n) && !r.has(n))
        .collect();
    ws.into_iter().chain(ext).collect()
}

const NAME_RULE: &[u8] = b"a module name is lowercase letters, digits, dot, underscore, and dash, starting with a letter or digit";

/// The builtin module whose table answers for a module folder, when that folder is the
/// workspace's builtin folder (never an extension's folder of the same name).
pub fn builtin_at(d: &Drawer, md: &[u8]) -> Option<&'static builtin::Module> {
    let n = md.rsplit(|&c| c == b'/').next()?;
    let m = builtin::module(n)?;
    (q(&[&d.modules_root(), b"/", n]) == md).then_some(m)
}

/// One listed module's shape, or the warning that skips it; none for a folder with neither a
/// manifest nor scripts (a filter only or hook only folder, silent and unlisted). A module
/// lists only when its manifest declares a command; a manifest declaring none is silent and
/// unlisted, and a script's header declares nothing.
fn shape(folder: &[u8], n: &[u8]) -> Option<Result<(), Vec<u8>>> {
    let m = q(&[folder, b"/module"]);
    if is_file(&m) {
        return Some(match manifest(&m) {
            Err(e) => Err(q(&[b"skipping module ", n, b": ", &e])),
            Ok(man) => {
                if man.commands.is_empty() {
                    return None;
                }
                Ok(())
            }
        });
    }
    if is_dir(&q(&[folder, b"/scripts"])) {
        return Some(Err(q(&[
            b"skipping module ",
            n,
            b": scripts/ without a module file",
        ])));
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
            warn.push(q(&[
                b"skipping extension module ",
                &n,
                b": collides with a builtin",
            ]));
            continue;
        }
        if ws_all.contains(&n) {
            warn.push(q(&[
                b"skipping extension module ",
                &n,
                b": collides with a workspace module",
            ]));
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
    [d.modules_root(), d.extension_root()]
        .into_iter()
        .map(|r| q(&[&r, b"/", n]))
        .find(|p| is_dir(p))
}

/// ref_owner: whether a reference's owner answers a get, as the reference check classes it: the
/// core's own owners take the shared table (a builtin with a get verb has one, another builtin
/// has none, any other reserved name is not installed), else a listed module with a get verb has
/// one, a listed module without one has none, and no module of that name is not installed. The
/// walk asks this once per owner; the listing is the one [`modules`] returns.
pub fn ref_owner(d: &Drawer, r: &Reserved, listed: &[Vec<u8>], name: &[u8]) -> &'static [u8] {
    if let Some(class) = ctx_core::owners::core_owner(name) {
        return match class {
            ctx_core::owners::CoreOwnerClass::HasGet => b"has",
            ctx_core::owners::CoreOwnerClass::NoGetVerb => b"noget",
            ctx_core::owners::CoreOwnerClass::NoSuchOwner => b"none",
        };
    }
    debug_assert!(!r.has(name) && !is_builtin(name));
    let Some(md) = module_dir(d, name) else {
        return b"none";
    };
    if !listed.iter().any(|n| n == name) {
        return b"none";
    }
    if verb_exists(d, &md, b"get") {
        b"has"
    } else {
        b"noget"
    }
}

/// config_declared: the module manifest carries the '# config: owner' line, so the engine
/// answers its config verb.
pub fn config_declared(md: &[u8]) -> bool {
    manifest(&q(&[md, b"/module"])).is_ok_and(|m| m.config.is_some())
}

/// config_module: the folder of a module the commandless listing rule leaves unlisted but whose
/// manifest declares the config verb, the workspace module shadowing an extension module of its
/// name even without a config of its own.
pub fn config_module(d: &Drawer, r: &Reserved, name: &[u8]) -> Option<Vec<u8>> {
    if !name_ok(name) || is_builtin(name) || r.has(name) {
        return None;
    }
    let ws = q(&[&d.modules_root(), b"/", name]);
    if is_dir(&ws) {
        return config_declared(&ws).then_some(ws);
    }
    let ex = q(&[&d.extension_root(), b"/", name]);
    (is_dir(&ex) && config_declared(&ex)).then_some(ex)
}

/// verb_names: a module's verbs. A builtin module answers from the binary's table; any other
/// module answers its manifest's command lines in file order, then config when its manifest
/// declares the config verb.
pub fn verb_names(d: &Drawer, md: &[u8]) -> Vec<Vec<u8>> {
    if let Some(m) = builtin_at(d, md) {
        return m.verbs.iter().map(|v| v.name.to_vec()).collect();
    }
    let Ok(m) = manifest(&q(&[md, b"/module"])) else {
        return Vec::new();
    };
    let config = m.config.is_some();
    let mut v: Vec<Vec<u8>> = m.commands.into_iter().map(|c| c.name).collect();
    if config {
        v.push(b"config".to_vec());
    }
    v
}

/// verb_exists: a builtin's table, else a module's own declaration (its commands and config
/// verb). A folder answers by its own declaration; only the workspace's builtin folder answers
/// the binary's table.
pub fn verb_exists(d: &Drawer, md: &[u8], verb: &[u8]) -> bool {
    if let Some(b) = builtin_at(d, md) {
        return verb != b"help" && b.verb(verb).is_some();
    }
    manifest(&q(&[md, b"/module"])).is_ok_and(|m| {
        m.commands.iter().any(|c| c.name == verb) || (verb == b"config" && m.config.is_some())
    })
}

/// filter_module_names: the modules whose filters merge after the run module's own, the
/// workspace modules then the extension modules, each in byte order; the reserved names and
/// the run module stay out, and an extension name a workspace module or a builtin holds.
pub fn filter_modules(d: &Drawer, r: &Reserved) -> Vec<Vec<u8>> {
    let (mr, er) = (d.modules_root(), d.extension_root());
    if !is_dir(&mr) && !is_dir(&er) {
        return Vec::new();
    }
    let ws: Vec<Vec<u8>> = folders(&mr)
        .into_iter()
        .filter(|n| n != b"run" && !r.has(n))
        .collect();
    let ext: Vec<Vec<u8>> = folders(&er)
        .into_iter()
        .filter(|n| !ws.contains(n) && !is_builtin(n) && !r.has(n))
        .collect();
    ws.into_iter().chain(ext).collect()
}

/// module_alias_of: the original name and the package of a module installed under an alias of
/// it (an install record's `module <installed> <original>` line, read alike in LF and CRLF);
/// none otherwise or when no record can be read.
pub fn alias_of(d: &Drawer, n: &[u8]) -> Option<(Vec<u8>, Vec<u8>)> {
    let state = q(&[&d.dir, b"/extensions/.state"]);
    if !is_dir(&state) {
        return None;
    }
    for f in crate::install_state::state_records(&state)
        .into_iter()
        .filter(|f| readable(f))
    {
        let lines = crate::install_state::rec_file(&f);
        let Some(orig) = lines
            .iter()
            .find(|r| r.f.len() == 3 && r.f[0] == b"module" && r.f[1] == n && r.f[2] != n)
            .map(|r| r.f[2].clone())
        else {
            continue;
        };
        let mut pkg = lines
            .iter()
            .find(|r| r.f.first().is_some_and(|w| w == b"package"))
            .and_then(|r| r.f.get(1).cloned())
            .unwrap_or_default();
        if pkg.is_empty() {
            let base = f.rsplit(|&c| c == b'/').next().unwrap_or(&f);
            pkg = base.strip_suffix(b".files").unwrap_or(base).to_vec();
        }
        return Some((orig, pkg));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{modules, ref_owner, verb_exists, Drawer};
    use crate::discovery::Reserved;
    use ctx_storage::sys::{mkdir_p, path_of, q, remove_tree};

    #[test]
    fn a_drive_root_drawers_tmp_keeps_one_separator() {
        let drawer = |root: &[u8]| Drawer {
            dir: b"unused/.contexture".to_vec(),
            root: root.to_vec(),
        };
        assert_eq!(drawer(b"X:/").tmp(), b"X:/.contexture/tmp");
        assert_eq!(drawer(b"/").tmp(), b"/.contexture/tmp");
        assert_eq!(drawer(b"/a/b").tmp(), b"/a/b/.contexture/tmp");
    }

    fn scratch(name: &str) -> Vec<u8> {
        let root = q(&[
            env!("CARGO_MANIFEST_DIR").as_bytes(),
            b"/../../../.contexture/tmp/trial-address-hooks/",
            name.as_bytes(),
            b"-",
            std::process::id().to_string().as_bytes(),
        ]);
        remove_tree(&root);
        mkdir_p(&root);
        root
    }

    fn module(root: &[u8], at: &[u8], line: &str) {
        let dir = q(&[root, b"/.contexture/", at]);
        mkdir_p(&dir);
        std::fs::write(path_of(&q(&[&dir, b"/module"])), line.as_bytes()).expect("the manifest");
    }

    #[test]
    fn a_builtin_folder_answers_the_binarys_table_not_its_own_manifest() {
        let root = scratch("builtin-table");
        module(
            &root,
            b"modules/unit",
            "# summary: a planted unit\n# command: only scripts/only\n",
        );
        let d = Drawer {
            dir: q(&[&root, b"/.contexture"]),
            root: root.clone(),
        };
        let md = q(&[&root, b"/.contexture/modules/unit"]);
        assert!(verb_exists(&d, &md, b"get"));
        assert!(!verb_exists(&d, &md, b"only"));
        assert!(!verb_exists(&d, &md, b"help"));
        remove_tree(&root);
    }

    #[test]
    fn the_owner_class_reads_the_one_listing_rule() {
        let root = scratch("owner-class");
        module(
            &root,
            b"modules/withget",
            "# summary: a get owner\n# command: get scripts/get\n",
        );
        module(
            &root,
            b"modules/noget",
            "# summary: no get\n# command: show scripts/show\n",
        );
        module(
            &root,
            b"extensions/modules/extget",
            "# summary: an extension get\n# command: get scripts/get\n",
        );
        module(
            &root,
            b"modules/task",
            "# summary: a reserved workspace name\n# command: get scripts/get\n",
        );
        mkdir_p(&q(&[&root, b"/.contexture/modules/unit"]));
        let d = Drawer {
            dir: q(&[&root, b"/.contexture"]),
            root: root.clone(),
        };
        let r = Reserved::load();
        let listed = modules(&d, &r).0;
        assert_eq!(ref_owner(&d, &r, &listed, b"withget"), b"has");
        assert_eq!(ref_owner(&d, &r, &listed, b"extget"), b"has");
        assert_eq!(ref_owner(&d, &r, &listed, b"noget"), b"noget");
        assert_eq!(ref_owner(&d, &r, &listed, b"absent"), b"none");
        assert_eq!(ref_owner(&d, &r, &listed, b"task"), b"none");
        assert_eq!(ref_owner(&d, &r, &listed, b"unit"), b"has");
        assert_eq!(ref_owner(&d, &r, &listed, b"run"), b"noget");
        assert_eq!(ref_owner(&d, &r, &listed, b"lane"), b"noget");
        remove_tree(&root);
    }

    #[test]
    fn the_core_owner_table_matches_the_listing_lists_and_builtin_tables() {
        let root = scratch("owner-parity");
        for m in [b"unit".as_slice(), b"lane", b"rhythm", b"store"] {
            mkdir_p(&q(&[&root, b"/.contexture/modules/", m]));
        }
        let d = Drawer {
            dir: q(&[&root, b"/.contexture"]),
            root: root.clone(),
        };
        let r = Reserved::load();
        let listed = modules(&d, &r).0;
        assert_eq!(ctx_core::owners::BUILTINS, crate::discovery::BUILTINS);
        assert_eq!(r.names(), ctx_core::owners::reserved_names());
        let expected = |name: &[u8]| match ctx_core::owners::core_owner(name) {
            Some(ctx_core::owners::CoreOwnerClass::HasGet) => b"has".as_slice(),
            Some(ctx_core::owners::CoreOwnerClass::NoGetVerb) => b"noget",
            Some(ctx_core::owners::CoreOwnerClass::NoSuchOwner) => b"none",
            None => panic!("not a core owner: {name:?}"),
        };
        for name in ctx_core::owners::BUILTINS
            .iter()
            .copied()
            .chain(r.names().iter().map(Vec::as_slice))
        {
            assert_eq!(
                ref_owner(&d, &r, &listed, name),
                expected(name),
                "{}",
                String::from_utf8_lossy(name)
            );
        }
        for m in crate::builtin::modules() {
            assert_eq!(
                m.verb(b"get").is_some(),
                matches!(
                    ctx_core::owners::core_owner(m.name),
                    Some(ctx_core::owners::CoreOwnerClass::HasGet)
                ),
                "{}",
                String::from_utf8_lossy(m.name)
            );
        }
        for name in [b"docs".as_slice(), b"memos", b"absent"] {
            assert_eq!(ctx_core::owners::core_owner(name), None);
            assert_eq!(ref_owner(&d, &r, &listed, name), b"none");
        }
        remove_tree(&root);
    }
}
