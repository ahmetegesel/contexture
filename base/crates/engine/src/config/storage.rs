//! The store config hook (cfg_validate_storage_driver): storage.driver belongs to the driver
//! package lifecycle, so a set or an unset of driver refuses, an unset landing only while the
//! configured driver resolves nothing; a setting an installed driver package's config declares
//! refuses a change while the move state reads held (rc 2) or while that driver holds data in
//! any namespace the declaration listing names (rc 1), a listing that fails refusing rc 2.

use std::process::{Command, Stdio};

use ctx_storage::datafile::awk_fields;
use ctx_storage::sys::{
    dirname, env_bytes, glob_names, is_file, os_bytes, path_of, placed, q, searchable,
};

use super::{root_dir, schema};
use crate::inputs::ConfigText;

const LABEL: &[u8] = b"ctx store config";

/// cfg_find_resolver: CTX_STORE_RESOLVER when it is executable, else the drawer's storage core,
/// else the base mirror's.
fn resolver(ctx: &[u8]) -> Option<Vec<u8>> {
    let given = env_bytes("CTX_STORE_RESOLVER");
    if !given.is_empty() && searchable(&given) && is_file(&given) {
        return Some(given);
    }
    let root = root_dir(ctx);
    [
        placed(&q(&[ctx, b"/storage/scripts/driver-resolver"])),
        placed(&q(&[
            &root,
            b"/base/.contexture/storage/scripts/driver-resolver",
        ])),
    ]
    .into_iter()
    .find(|c| is_file(c) && searchable(c))
}

/// cfg_storage_core <ctx> <tool> <argument>...: a storage core tool run from the workspace root
/// with no CTX_STORAGE_ variable and no CTX_DIR, so a driver reads the place its configuration
/// names; its stdout when it answers rc 0, its stderr dropped.
fn core(ctx: &[u8], tool: &[u8], args: &[&[u8]], null_stdin: bool) -> Option<Vec<u8>> {
    let rsv = resolver(ctx)?;
    let root = root_dir(ctx);
    let mut c = Command::new(path_of(&placed(&q(&[&dirname(&rsv), b"/", tool]))));
    for a in args {
        c.arg(path_of(a));
    }
    for (k, _) in std::env::vars_os() {
        let k = os_bytes(&k);
        if k.strip_prefix(b"CTX_STORAGE_")
            .is_some_and(|r| r.iter().all(|&b| b.is_ascii_alphanumeric() || b == b'_'))
        {
            c.env_remove(path_of(&k));
        }
    }
    c.env_remove("CTX_DIR")
        .env("CTX_ROOT", path_of(&root))
        .env("CTX_STORE_WORKSPACE", path_of(&root))
        .current_dir(path_of(&root));
    c.stdin(if null_stdin {
        Stdio::null()
    } else {
        Stdio::inherit()
    })
    .stdout(Stdio::piped())
    .stderr(Stdio::null());
    ctx_storage::entry::child(&mut c);
    let out = c.output().ok()?;
    out.status.success().then_some(out.stdout)
}

/// cfg_storage_key_driver: the driver whose config, at the extension root, declares the key.
fn key_driver(ctx: &[u8], key: &[u8]) -> Option<Vec<u8>> {
    let dir = q(&[ctx, b"/extensions/storage/drivers"]);
    glob_names(&dir, b"config").into_iter().find(|d| {
        let f = q(&[&dir, b"/", d, b"/config"]);
        d != b"posix"
            && is_file(&f)
            && schema::parse_file(&f, b"config").is_ok_and(|ks| ks.iter().any(|k| k.key == key))
    })
}

/// cfg_storage_driver_pkg: the installed package whose record names the driver, else the
/// placeholder.
fn driver_pkg(ctx: &[u8], drv: &[u8]) -> Vec<u8> {
    type Field<'a> = (Option<&'a [u8]>, Option<&'a [u8]>, Option<&'a [u8]>);
    let dir = q(&[ctx, b"/extensions/.state"]);
    for f in super::state_files(&dir) {
        let b = std::fs::read(path_of(&f)).unwrap_or_default();
        let (mut p, mut k, mut v): Field<'_> = (None, None, None);
        for l in super::record_lines(&b) {
            match awk_fields(l).as_slice() {
                [b"package", x] => p = p.or(Some(*x)),
                [b"kind", x] => k = k.or(Some(*x)),
                [b"driver", x] => v = v.or(Some(*x)),
                _ => {}
            }
        }
        if k == Some(b"driver") && v == Some(drv) {
            if let Some(p) = p.filter(|p| !p.is_empty()) {
                return p.to_vec();
            }
        }
    }
    b"<extension>".to_vec()
}

/// The hook's verdict before a write: Ok with the dangling driver's name when an unset of a
/// driver that resolves nothing lands (its notice follows the write), Ok(None) when the write
/// lands plainly, else the refusal's rc, its line printed.
///
/// # Errors
///
/// The refusal's exit code, its line printed: the driver key is managed by the extension verbs,
/// the storage is being moved and the write must wait, the namespace listing cannot be read, or
/// the driver holds data and its extension must be reinstalled with the new setting.
pub fn hook(
    unset: bool,
    key: &[u8],
    val: &[u8],
    ctx: &[u8],
    text: &ConfigText,
) -> Result<Option<Vec<u8>>, i32> {
    let fail = |rc: i32, m: &[u8]| Err(super::say(rc, &q(&[LABEL, b": error: ", m])));
    if key == b"driver" {
        if unset {
            let old = super::effective_driver(ctx);
            if core(ctx, b"driver-resolver", &[b"resolve", &old], false).is_none() {
                return Ok(Some(old));
            }
        }
        return fail(1, b"storage.driver belongs to the driver extension lifecycle: install a driver extension (ctx extension install <extension>) or uninstall it (ctx extension uninstall <extension>) to change it (ERR_INVALID_ARGUMENT)");
    }
    let Some(drv) = key_driver(ctx, key) else {
        return Ok(None);
    };
    let full = q(&[b"storage.", key]);
    if unset && !matches!(super::assembly::config_get(text, &full), Ok(Some(_))) {
        return Ok(None);
    }
    if !unset && super::assembly::get_value(ctx, text, &full).as_deref() == Some(val) {
        return Ok(None);
    }
    if core(ctx, b"driver-resolver", &[b"move-state"], false)
        .unwrap_or_default()
        .starts_with(b"held")
    {
        return fail(2, b"storage is being moved to another driver; retry after the move ends (ERR_STORAGE_LOCKED)");
    }
    let Some(list) = core(ctx, b"store-data", &[b"--list"], false) else {
        return fail(
            2,
            &q(&[
                b"the declaration listing failed, so whether the driver '",
                &drv,
                b"' holds data cannot be read (ERR_STORAGE_READ)",
            ]),
        );
    };
    for l in ctx_storage::conf::records(&list) {
        let ns = l.split(|&c| c == b'\t').next().unwrap_or_default();
        if ns.is_empty() {
            continue;
        }
        let opt = q(&[b"--driver=", &drv]);
        let Some(keys) = core(ctx, b"driver-resolver", &[&opt, b"store.list", ns], true) else {
            return fail(
                2,
                &q(&[
                    b"listing the namespace '",
                    ns,
                    b"' through the driver '",
                    &drv,
                    b"' failed, so whether it holds data cannot be read (ERR_STORAGE_READ)",
                ]),
            );
        };
        if ctx_storage::sys::find(&keys, br#""keys":[]"#).is_some() {
            continue;
        }
        if ctx_storage::sys::find(&keys, br#""keys":[""#).is_some() {
            let pkg = driver_pkg(ctx, &drv);
            return fail(1, &q(&[b"storage.", key, b" belongs to the driver '", &drv, b"', which holds data; to change it, uninstall its extension (ctx extension uninstall ", &pkg, b"), then install it again with the new setting (ctx extension install ", &pkg, b" --driver-config=", key, b"=<value>) (ERR_INVALID_ARGUMENT)"]));
        }
        return fail(2, &q(&[b"listing the namespace '", ns, b"' through the driver '", &drv, b"' answered no key list, so whether it holds data cannot be read (ERR_STORAGE_READ)"]));
    }
    Ok(None)
}
