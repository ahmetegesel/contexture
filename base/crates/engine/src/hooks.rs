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

use ctx_core::contract::{HookOutcome, HookTell};
use ctx_storage::sys::{env_bytes, is_dir, is_file, os_bytes, path_of, q, remove_scratch};

use crate::listing::{module_dir, scan, Drawer};
use crate::stream::{Output, To};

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
    run_checked(d, point, &pairs, false, sink)
}

/// Run one point's hooks in this process by its bytes and pairs, with the point's hook programs
/// started on a null standard input, as a started `_hooks` child's null input handed them.
pub fn run_point(d: &Drawer, point: &[u8], pairs: &[(&[u8], &[u8])], sink: &mut Output) -> i32 {
    for (name, _) in pairs {
        if !name_ok(name) {
            say(&q(&[b"_hooks: malformed context name: ", name]), sink);
            return 1;
        }
    }
    run_checked(d, point, pairs, true, sink)
}

/// Tell every point the plan names in this process, one after another in the plan's order:
/// the point and pair bytes converted as a started `_hooks` child's argument vector converted
/// them, the point's hooks told with a null standard input, and the outcome told only on rc 0.
pub fn tell_in_process(d: &Drawer, tells: &[HookTell], sink: &mut Output) -> Vec<HookOutcome> {
    tells
        .iter()
        .map(|t| {
            let point = String::from_utf8_lossy(t.point.name())
                .into_owned()
                .into_bytes();
            let pairs: Vec<(Vec<u8>, Vec<u8>)> = t
                .pairs
                .iter()
                .map(|(k, v)| {
                    (
                        String::from_utf8_lossy(k).into_owned().into_bytes(),
                        String::from_utf8_lossy(v).into_owned().into_bytes(),
                    )
                })
                .collect();
            let refs: Vec<(&[u8], &[u8])> = pairs
                .iter()
                .map(|(k, v)| (k.as_slice(), v.as_slice()))
                .collect();
            HookOutcome {
                point: t.point,
                told: run_point(d, &point, &refs, sink) == 0,
            }
        })
        .collect()
}

fn run_checked(
    d: &Drawer,
    point: &[u8],
    pairs: &[(&[u8], &[u8])],
    stdin_null: bool,
    sink: &mut Output,
) -> i32 {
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
    let rc = run(d, point, pairs, &scratch, stdin_null, sink);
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

/// Whether stored bytes are a migrated record: structurally the record grammar parses them and
/// they carry the mechanical `_change` word and a positive `_version` line. An old format-1
/// document that merely holds a line beginning `_version:` or `_change:` (for example inside a
/// code block) does not parse as a record, or lacks the mechanical lines, so it is never
/// misclassified as already migrated.
pub(crate) fn is_migrated_record(bytes: &[u8]) -> bool {
    let Ok(record) = ctx_core::store_text::parse(bytes) else {
        return false;
    };
    let change_ok = record
        .field(ctx_core::record_write::mechanical::CHANGE)
        .is_some_and(|f| {
            f.shape == ctx_core::store_text::Shape::Line
                && f.values.len() == 1
                && ctx_core::record_write::mechanical::Change::parse(&f.values[0]).is_some()
        });
    let version_ok = record
        .field(ctx_core::record_write::mechanical::VERSION)
        .is_some_and(|f| {
            f.shape == ctx_core::store_text::Shape::Line
                && f.values.len() == 1
                && std::str::from_utf8(&f.values[0])
                    .ok()
                    .and_then(|s| s.parse::<u64>().ok())
                    .is_some_and(|n| n >= 1)
        });
    change_ok && version_ok
}

/// The workspace scratch folder holding one module's captured old documents while their replacement
/// landing is in flight: each capture is kept as `<index>.path` and `<index>.bytes` before the old
/// document is removed, so a refusal or a crash restores it byte for byte.
fn pending_dir(d: &Drawer, module: &[u8]) -> Vec<u8> {
    q(&[&d.tmp(), b"/upgrade-pending/", module])
}

/// Persist one removed old document's path and bytes under the module's pending folder before it
/// leaves the live drawer; a failure leaves the caller's old document in place.
pub(crate) fn hold_upgrade_capture(
    d: &Drawer,
    module: &[u8],
    index: usize,
    at: &[u8],
    bytes: &[u8],
) -> Result<(), ()> {
    let dir = pending_dir(d, module);
    if !ctx_storage::sys::mkdir_p(&dir) {
        return Err(());
    }
    let base = q(&[&dir, b"/", index.to_string().as_bytes()]);
    let path_file = q(&[&base, b".path"]);
    let bytes_file = q(&[&base, b".bytes"]);
    std::fs::write(path_of(&path_file), at).map_err(|_| ())?;
    std::fs::write(path_of(&bytes_file), bytes).map_err(|_| ())?;
    Ok(())
}

/// Drop every pending capture for one module after its landing landed whole.
pub(crate) fn drop_upgrade_pending(d: &Drawer, module: &[u8]) {
    let _ = ctx_storage::sys::remove_tree(&pending_dir(d, module));
}

fn parent_of(at: &[u8]) -> Vec<u8> {
    match at.iter().rposition(|&c| c == b'/') {
        Some(pos) => at[..pos].to_vec(),
        None => Vec::new(),
    }
}

/// Restore every pending captured old document byte for byte unless a migrated record already
/// stands at its path (a crash after landing landed whole never overwrites the new record). Runs
/// before a module's upgrade hooks on a rerun, and on a refusal before the migration returns, so
/// the old document is never lost from the live drawer and a rerun re-detects it as a collision.
pub(crate) fn restore_upgrade_pending(d: &Drawer, module: &[u8]) -> Result<(), Vec<u8>> {
    let dir = pending_dir(d, module);
    if !is_dir(&dir) {
        return Ok(());
    }
    let mut list = ctx_storage::sys::names(&dir).unwrap_or_default();
    list.sort();
    for name in &list {
        let Some(base) = name.strip_suffix(b".path") else {
            continue;
        };
        let path_file = q(&[&dir, b"/", name]);
        let bytes_file = q(&[&dir, b"/", base, b".bytes"]);
        let Ok(at) = std::fs::read(path_of(&path_file)) else {
            continue;
        };
        let Ok(bytes) = std::fs::read(path_of(&bytes_file)) else {
            continue;
        };
        let live = if is_file(&at) {
            std::fs::read(path_of(&at)).ok()
        } else {
            None
        };
        if !live.as_deref().is_some_and(is_migrated_record) {
            let parent = parent_of(&at);
            if !parent.is_empty() && !ctx_storage::sys::mkdir_p(&parent) {
                return Err(q(&[
                    b"cannot restore the old document '",
                    &at,
                    b"' after a refused landing",
                ]));
            }
            if std::fs::write(path_of(&at), &bytes).is_err() {
                return Err(q(&[
                    b"cannot restore the old document '",
                    &at,
                    b"' after a refused landing",
                ]));
            }
        }
        let _ = std::fs::remove_file(path_of(&path_file));
        let _ = std::fs::remove_file(path_of(&bytes_file));
    }
    let _ = ctx_storage::sys::remove_tree(&dir);
    Ok(())
}

/// One module's own upgrade hook lines, run in manifest line order for ctx migrate: the module's
/// installed name and folder in the environment as every module part hook carries them, standard
/// input closed, standard error relayed unchanged, and each hook's standard output collected as
/// the record-write wire lists the migration lands. Non-empty outputs are separated by a blank
/// line so split_lists never merges the last list of one hook with the first list of the next. A
/// pending collision capture left by a crashed run is restored before any hook runs, so the hook
/// sees the old document again. The first nonzero answer returns its code and the output so far,
/// so the migration stops before it stamps the new data format.
pub(crate) fn run_upgrade_capture(
    d: &Drawer,
    n: &[u8],
    nd: &[u8],
    sink: &mut Output,
) -> (i32, Vec<u8>) {
    if let Err(line) = restore_upgrade_pending(d, n) {
        sink.put(To::Err, &q(&[&line, b"\n"]));
        return (1, Vec::new());
    }
    let mut out = Vec::new();
    for h in crate::program::lifecycle(nd, b"upgrade") {
        let setup = |c: &mut Command| hook_env(c, d, n, nd, b"upgrade", &[], b"");
        let (rc, stdout) = crate::program::run_capture(nd, &h.program, &h.args, true, &setup, sink);
        if !stdout.is_empty() {
            if !out.is_empty() && !out.ends_with(b"\n\n") {
                if out.ends_with(b"\n") {
                    out.push(b'\n');
                } else {
                    out.extend_from_slice(b"\n\n");
                }
            }
            out.extend_from_slice(&stdout);
        }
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
    stdin_null: bool,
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
            let rc = crate::program::run_sink(&nd, &h.program, &h.args, stdin_null, &setup, sink);
            if let Some(rc) = failed(point, &n, &h.program, rc, h.block, sink) {
                return rc;
            }
        }
    }
    0
}

#[cfg(test)]
mod tests {
    use super::is_migrated_record;

    #[test]
    fn old_doc_with_mechanical_lines_in_a_code_block_is_not_a_migrated_record() {
        let old_doc = b"@doc capability demo\n  repo: r\n  description: \"A demo\"\n  sources: [src/**]\n\n@contract\n  - rule: \"A\"\n    evidence: \"a\"\n\n```text\n_version: \"1\"\n_change: \"not_said\"\n```\n";
        assert!(!is_migrated_record(old_doc));
        assert!(!is_migrated_record(b"_version: \"1\"\n"));
        assert!(!is_migrated_record(b"text ::\n  new\n"));
        assert!(!is_migrated_record(
            b"_change: \"not_said\"\n_version: \"not-a-number\"\n"
        ));
        let migrated = b"text ::\n  new\n_change: \"not_said\"\n_version: \"1\"\n";
        assert!(is_migrated_record(migrated));
    }
}
