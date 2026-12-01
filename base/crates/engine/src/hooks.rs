//! The hook runner (ctx _hooks <point> [<NAME> <value>]...): every module's hooks for the point,
//! the workspace modules then the extension modules (each in byte order, no manifest needed),
//! each module's hook files in byte order, a file running when its leading header block's
//! '# ctx-hook:' line names the point; executable directly, else by sh; a failing hook warns
//! and the point continues, unless its '# ctx-hook-mode: block' line makes it stop the point
//! rc 1.
//!
//! Each hook runs from the workspace root with stdin, stdout, and stderr the caller's, the
//! point's context and CTX_HOOK_POINT, and its own identity, overwriting what the caller
//! exported: CTX_ROOT, CTX_BIN, LC_ALL=C, CTX_MODULE (its module's installed name, the alias
//! under --as) and CTX_MODULE_DIR (its module's folder); CTX_SCRATCH_ROOT is the firing verb's
//! (a fired hook inherits its verb root of this drawer), and otherwise the run's own, removed
//! after. No variable of another hook kind reaches it: the drawer a caller named (CTX_DIR), the
//! package hooks' identity and ctx package's private answers, the driver hooks' own.

use std::ffi::OsString;
use std::io::Write;
use std::process::Command;

use ctx_storage::sys::{env_bytes, is_dir, is_file, names, os_bytes, path_of, q, remove_scratch};

use crate::discovery::space;
use crate::listing::{header_field, module_dir, scan, Drawer};

/// The variables no point hook holds: the drawer a caller named, the package hooks' identity
/// and ctx package's private answers, the driver hooks' own.
const NOT_A_POINT_HOOKS: &[&str] = &[
    "CTX_DIR",
    "CTX_PACKAGE_NAME",
    "CTX_PACKAGE_ROOT",
    "CTX_PACKAGE_VERSION",
    "CTX_PACKAGE_AS",
    "CTX_PACKAGE_DATA",
    "CTX_PACKAGE_OLD",
    "CTX_PACKAGE_DRIVER_CONFIG",
    "CTX_DRIVER",
    "CTX_DRIVER_DIRECTION",
    "CTX_DRIVER_OLD_COPY",
    "CTX_DRIVER_BACKUP",
];

fn say(line: &[u8]) {
    let _ = std::io::stderr().write_all(&q(&[b"ctx: ", line, b"\n"]));
}

/// A context name: a letter or underscore, then letters, digits, and underscores.
fn name_ok(n: &[u8]) -> bool {
    n.first().is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_') && n.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'_')
}

/// A module's hook files: every file of its hooks folder, no hidden or blank holding name, in
/// byte order.
fn hook_files(hd: &[u8]) -> Vec<Vec<u8>> {
    let mut v: Vec<Vec<u8>> = names(hd)
        .unwrap_or_default()
        .into_iter()
        .filter(|n| !n.is_empty() && n[0] != b'.' && !n.iter().any(|&c| space(c)))
        .map(|n| q(&[hd, b"/", &n]))
        .filter(|f| is_file(f))
        .collect();
    v.sort();
    v
}

/// A firing verb's scratch root: a verb.<pid> folder directly under this drawer's tmp, as the
/// dispatch and the bounded children name theirs; any other value a caller exported names no
/// firing verb, so the run names its own.
fn fired_root(d: &Drawer, v: &[u8]) -> bool {
    let tmp = q(&[&d.tmp(), b"/verb."]);
    v.strip_prefix(tmp.as_slice()).is_some_and(|r| {
        let pid = r.split(|&c| c == b'.').next().unwrap_or_default();
        !pid.is_empty() && pid.iter().all(u8::is_ascii_digit) && !r.contains(&b'/')
    })
}

pub fn main(argv0: &OsString, args: &[OsString]) -> i32 {
    let a: Vec<Vec<u8>> = args.iter().map(|s| os_bytes(s)).collect();
    let Some((point, mut rest)) = a.split_first() else {
        say(b"_hooks: missing point");
        return 1;
    };
    let mut pairs: Vec<(&[u8], &[u8])> = Vec::new();
    while let Some((name, more)) = rest.split_first() {
        let Some((value, more)) = more.split_first() else {
            say(&q(&[b"_hooks: context name without value: ", name]));
            return 1;
        };
        if !name_ok(name) {
            say(&q(&[b"_hooks: malformed context name: ", name]));
            return 1;
        }
        pairs.push((name, value));
        rest = more;
    }
    let Some(d) = Drawer::of_entry(argv0) else {
        say(b"_hooks: cannot enter the drawer");
        return 2;
    };
    if ctx_storage::sys::enter(&d.root).is_none() {
        say(&q(&[b"cannot enter workspace root: ", &d.root]));
        return 1;
    }
    let inherited = env_bytes("CTX_SCRATCH_ROOT");
    let own = if fired_root(&d, &inherited) { None } else { crate::children::scratch_root(&d.tmp()) };
    let scratch = own.clone().unwrap_or(inherited);
    let rc = run(&d, point, &pairs, &scratch);
    if let Some(o) = own {
        remove_scratch(&o);
    }
    rc
}

fn hook_env(c: &mut Command, d: &Drawer, n: &[u8], nd: &[u8], point: &[u8], pairs: &[(&[u8], &[u8])], scratch: &[u8]) {
    for v in NOT_A_POINT_HOOKS {
        c.env_remove(v);
    }
    for (k, v) in pairs {
        c.env(path_of(k), path_of(v));
    }
    c.env("CTX_HOOK_POINT", path_of(point))
        .current_dir(path_of(&d.root))
        .env("PWD", path_of(&d.root))
        .env("CTX_ROOT", path_of(&d.root))
        .env("CTX_BIN", path_of(&d.ctx_bin()))
        .env("LC_ALL", "C")
        .env("CTX_MODULE", path_of(n))
        .env("CTX_MODULE_DIR", path_of(nd));
    if scratch.is_empty() {
        c.env_remove("CTX_SCRATCH_ROOT");
    } else {
        c.env("CTX_SCRATCH_ROOT", path_of(scratch));
    }
}

/// One hook's failure: a block hook stops the point rc 1, any other warns and the point goes on.
fn failed(point: &[u8], n: &[u8], label: &[u8], rc: i32, block: bool) -> Option<i32> {
    if rc == 0 {
        return None;
    }
    let tail = q(&[point, b": ", n, b": ", label, b" (rc=", rc.to_string().as_bytes(), b")"]);
    if block {
        say(&q(&[b"hook blocked the point at ", &tail]));
        return Some(1);
    }
    say(&q(&[b"hook failed at ", &tail, b"; continuing"]));
    None
}

fn run(d: &Drawer, point: &[u8], pairs: &[(&[u8], &[u8])], scratch: &[u8]) -> i32 {
    let r = d.reserved();
    for n in scan(d, &r) {
        let Some(nd) = module_dir(d, &n) else { continue };
        let mf = q(&[&nd, b"/module"]);
        let declared = if is_file(&mf) {
            match crate::discovery::manifest(&mf) {
                Ok(m) if !m.hooks.is_empty() => m.hooks,
                Ok(_) => Vec::new(),
                Err(_) => continue,
            }
        } else {
            Vec::new()
        };
        if !declared.is_empty() {
            for h in declared.into_iter().filter(|h| h.point == point) {
                let setup = |c: &mut Command| hook_env(c, d, &n, &nd, point, pairs, scratch);
                let rc = crate::program::run(&nd, &h.program, &h.args, false, &setup);
                if let Some(rc) = failed(point, &n, &h.program, rc, h.block) {
                    return rc;
                }
            }
            continue;
        }
        let hd = q(&[&nd, b"/hooks"]);
        if !is_dir(&hd) {
            continue;
        }
        for h in hook_files(&hd) {
            let hp = header_field(&h, b"ctx-hook");
            if hp.is_empty() || hp != point {
                continue;
            }
            let block = header_field(&h, b"ctx-hook-mode") == b"block";
            let setup = |c: &mut Command| hook_env(c, d, &n, &nd, point, pairs, scratch);
            let rc = crate::package::foreground(crate::package::part_command(&h, false, &setup), false);
            let file = h.rsplit(|&c| c == b'/').next().unwrap_or(&h);
            if let Some(rc) = failed(point, &n, file, rc, block) {
                return rc;
            }
        }
    }
    0
}
