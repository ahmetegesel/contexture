//! The hook runner (ctx _hooks `<point>` [`<NAME>` `<value>`]...): every module's hook lines for the
//! point, the workspace modules then the extension modules (each in byte order), a module's lines
//! in manifest line order, the declared program run directly; a failing hook warns and the point
//! continues, unless the line's block word makes it stop the point rc 1.
//!
//! Each hook runs from the workspace root with stdin, stdout, and stderr the caller's, the
//! point's context and CTX_HOOK_POINT, and its own identity, overwriting what the caller
//! exported: CTX_ROOT, CTX_BIN, LC_ALL=C, CTX_MODULE (its module's installed name, the alias
//! under --as) and CTX_MODULE_DIR (its module's folder); CTX_SCRATCH_ROOT is the firing verb's
//! (a fired hook inherits its verb root of this drawer), and otherwise the run's own, removed
//! after. No variable of another hook kind reaches it: the drawer a caller named (CTX_DIR), the
//! extension hooks' identity and ctx extension's private answers, the driver hooks' own.

use std::ffi::OsString;
use std::process::Command;

use ctx_storage::sys::{env_bytes, is_file, os_bytes, path_of, q, remove_scratch};

use crate::listing::{module_dir, scan, Drawer};
use crate::stream::Output;

/// The variables no point hook holds: the drawer a caller named, the extension hooks' identity
/// and ctx extension's private answers, the driver hooks' own.
const NOT_A_POINT_HOOKS: &[&str] = &[
    "CTX_DIR",
    "CTX_EXTENSION_NAME",
    "CTX_EXTENSION_ROOT",
    "CTX_EXTENSION_VERSION",
    "CTX_PACKAGE_AS",
    "CTX_PACKAGE_DATA",
    "CTX_PACKAGE_OLD",
    "CTX_PACKAGE_DRIVER_CONFIG",
    "CTX_DRIVER",
    "CTX_DRIVER_DIRECTION",
    "CTX_DRIVER_OLD_COPY",
    "CTX_DRIVER_BACKUP",
    "CTX_STORAGE_MOVE",
];

fn say(line: &[u8], sink: &mut Output) {
    sink.err(&q(&[b"ctx: ", line, b"\n"]));
}

/// A context name: a letter or underscore, then letters, digits, and underscores.
fn name_ok(n: &[u8]) -> bool {
    n.first()
        .is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_')
        && n.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'_')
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

pub fn main(d: &Drawer, args: &[OsString], sink: &mut Output) -> i32 {
    let a: Vec<Vec<u8>> = args.iter().map(|s| os_bytes(s)).collect();
    let Some((point, mut rest)) = a.split_first() else {
        say(b"_hooks: missing point", sink);
        return 1;
    };
    let mut pairs: Vec<(&[u8], &[u8])> = Vec::new();
    while let Some((name, more)) = rest.split_first() {
        let Some((value, more)) = more.split_first() else {
            say(&q(&[b"_hooks: context name without value: ", name]), sink);
            return 1;
        };
        if !name_ok(name) {
            say(&q(&[b"_hooks: malformed context name: ", name]), sink);
            return 1;
        }
        pairs.push((name, value));
        rest = more;
    }
    if ctx_storage::sys::enter(&d.root).is_none() {
        say(&q(&[b"cannot enter workspace root: ", &d.root]), sink);
        return 1;
    }
    let inherited = env_bytes("CTX_SCRATCH_ROOT");
    let own = if fired_root(d, &inherited) {
        None
    } else {
        crate::children::scratch_root(&d.tmp(), sink)
    };
    let scratch = own.clone().unwrap_or(inherited);
    let rc = run(d, point, &pairs, &scratch, sink);
    if let Some(o) = own {
        remove_scratch(&o);
    }
    rc
}

fn hook_env(
    c: &mut Command,
    d: &Drawer,
    n: &[u8],
    nd: &[u8],
    point: &[u8],
    pairs: &[(&[u8], &[u8])],
    scratch: &[u8],
) {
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
fn failed(
    point: &[u8],
    n: &[u8],
    label: &[u8],
    rc: i32,
    block: bool,
    sink: &mut Output,
) -> Option<i32> {
    if rc == 0 {
        return None;
    }
    let tail = q(&[
        point,
        b": ",
        n,
        b": ",
        label,
        b" (rc=",
        rc.to_string().as_bytes(),
        b")",
    ]);
    if block {
        say(&q(&[b"hook blocked the point at ", &tail]), sink);
        return Some(1);
    }
    say(&q(&[b"hook failed at ", &tail, b"; continuing"]), sink);
    None
}

/// The preview copy's own config reads as the current record format 2 so a format-1 workspace's
/// gate does not refuse the hook's private read of the copy: the copy is scratch (never the live
/// drawer), and the hook's read sees the same old documents at the same paths.
fn promote_preview_config(preview_dir: &[u8]) -> bool {
    let at = q(&[preview_dir, b"/config"]);
    let Ok(body) = std::fs::read(path_of(&at)) else {
        return false;
    };
    let mut out = Vec::new();
    let mut wrote = false;
    for raw in body.split_inclusive(|&c| c == b'\n') {
        let line = raw.strip_suffix(b"\n").unwrap_or(raw);
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        if line.starts_with(b"record.format:") {
            out.extend_from_slice(b"record.format: 2\n");
            wrote = true;
        } else {
            out.extend_from_slice(raw);
        }
    }
    if !wrote {
        out.extend_from_slice(b"record.format: 2\n");
    }
    std::fs::write(path_of(&at), &out).is_ok()
}

/// One module's own upgrade hooks run for a dry-run preview in a scratch copy of the drawer's
/// `.contexture`: each hook gets `CTX_MIGRATE_DRY_RUN=1`, its standard output is discarded
/// (nothing lands), and its standard error is relayed to the sink, so a hook that names what it
/// would convert or fix shows those names in the dry run. The copy is removed before return, so
/// the live drawer writes nothing even when a hook ignores the dry-run setting.
pub(crate) fn run_upgrade_preview(d: &Drawer, n: &[u8], nd: &[u8], sink: &mut Output) -> i32 {
    let _ = nd;
    let parent = q(&[&d.root, b"/.contexture/tmp"]);
    let parent_existed = ctx_storage::sys::lstat(&parent).is_some();
    let preview = q(&[
        &parent,
        b"/migrate-preview-",
        std::process::id().to_string().as_bytes(),
        b"-",
        n,
    ]);
    let _ = ctx_storage::sys::remove_tree(&preview);
    if !ctx_storage::sys::mkdir_p(&preview) {
        return 0;
    }
    let preview_dir = q(&[&preview, b"/.contexture"]);
    if !ctx_storage::sys::mkdir_p(&preview_dir) {
        let _ = ctx_storage::sys::remove_tree(&preview);
        if !parent_existed {
            let _ = ctx_storage::sys::remove_tree(&parent);
        }
        return 0;
    }
    let copy_ok = ctx_storage::sys::names(&d.dir).is_some_and(|list| {
        list.into_iter()
            .filter(|name| name.as_slice() != b"tmp" && name.as_slice() != b"backups")
            .all(|name| {
                ctx_storage::sys::copy_tree(
                    &q(&[&d.dir, b"/", &name]),
                    &q(&[&preview_dir, b"/", &name]),
                )
            })
    });
    if !copy_ok
        || !promote_preview_config(&preview_dir)
        || !ctx_storage::sys::mkdir_p(&q(&[&preview_dir, b"/tmp"]))
    {
        let _ = ctx_storage::sys::remove_tree(&preview);
        if !parent_existed {
            let _ = ctx_storage::sys::remove_tree(&parent);
        }
        return 0;
    }
    let preview_nd = q(&[&preview_dir, b"/extensions/modules/", n]);
    let mut failed_rc = 0;
    for h in crate::program::lifecycle(nd, b"upgrade") {
        let setup = |c: &mut Command| {
            for v in NOT_A_POINT_HOOKS {
                c.env_remove(v);
            }
            c.env("CTX_HOOK_POINT", path_of(b"upgrade"))
                .current_dir(path_of(&preview))
                .env("PWD", path_of(&preview))
                .env("CTX_ROOT", path_of(&preview))
                .env("CTX_BIN", path_of(&d.ctx_bin()))
                .env("LC_ALL", "C")
                .env("CTX_MODULE", path_of(n))
                .env("CTX_MODULE_DIR", path_of(&preview_nd))
                .env("CTX_MIGRATE_DRY_RUN", "1");
            c.env_remove("CTX_SCRATCH_ROOT");
        };
        let (rc, _stdout) =
            crate::program::run_capture(nd, &h.program, &h.args, true, &setup, sink);
        if rc != 0 && failed_rc == 0 {
            failed_rc = rc;
        }
    }
    let _ = ctx_storage::sys::remove_tree(&preview);
    if !parent_existed {
        let _ = ctx_storage::sys::remove_tree(&parent);
    }
    failed_rc
}

/// One module's own upgrade hook lines, run in manifest line order for ctx migrate: the module's
/// installed name and folder in the environment as every module part hook carries them, standard
/// input closed, standard error relayed unchanged, and each hook's standard output collected as
/// the record-write wire lists the migration lands. The first nonzero answer returns its code
/// and the output so far, so the migration stops before it stamps the new data format.
pub(crate) fn run_upgrade_capture(
    d: &Drawer,
    n: &[u8],
    nd: &[u8],
    sink: &mut Output,
) -> (i32, Vec<u8>) {
    let mut out = Vec::new();
    for h in crate::program::lifecycle(nd, b"upgrade") {
        let setup = |c: &mut Command| hook_env(c, d, n, nd, b"upgrade", &[], b"");
        let (rc, stdout) = crate::program::run_capture(nd, &h.program, &h.args, true, &setup, sink);
        out.extend_from_slice(&stdout);
        if rc != 0 {
            return (rc, out);
        }
    }
    (0, out)
}

fn run(
    d: &Drawer,
    point: &[u8],
    pairs: &[(&[u8], &[u8])],
    scratch: &[u8],
    sink: &mut Output,
) -> i32 {
    let r = d.reserved();
    for n in scan(d, &r) {
        let Some(nd) = module_dir(d, &n) else {
            continue;
        };
        let mf = q(&[&nd, b"/module"]);
        if !is_file(&mf) {
            continue;
        }
        let Ok(m) = crate::discovery::manifest(&mf) else {
            continue;
        };
        for h in m.hooks.into_iter().filter(|h| h.point == point) {
            let setup = |c: &mut Command| hook_env(c, d, &n, &nd, point, pairs, scratch);
            let rc = crate::program::run_sink(&nd, &h.program, &h.args, false, &setup, sink);
            if let Some(rc) = failed(point, &n, &h.program, rc, h.block, sink) {
                return rc;
            }
        }
    }
    0
}
