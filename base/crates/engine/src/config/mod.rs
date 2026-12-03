//! The configuration owner: one function serving ctx config and the owner config verbs (ctx
//! search config, ctx store config), over the reader grammar the storage core's resolver shares.
//! A drawer argument left out is the one the environment names: CTX_DIR, else CTX_ROOT's, else
//! the nearest above the working folder.

pub(crate) mod answer;
pub(crate) mod assembly;
pub(crate) mod schema;
mod storage;
pub(crate) mod writer;

use std::io::Write;

use ctx_storage::sys::{dirname, enter, env_bytes, is_dir, is_root, names, q, shell_pwd};

/// The line on stderr, then the exit code.
pub(crate) fn say(rc: i32, line: &[u8]) -> i32 {
    let _ = std::io::stderr().write_all(&q(&[line, b"\n"]));
    rc
}

/// The answer on stdout: rc 0, or rc 2 when it cannot be written.
pub(crate) fn emit(b: &[u8]) -> i32 {
    if b.is_empty() {
        return 0;
    }
    match ctx_storage::sys::stdout_writer().and_then(|mut o| o.write_all(b)) {
        Ok(()) => 0,
        Err(_) => say(
            2,
            b"config: error: the answer cannot be written (ERR_STORAGE_WRITE)",
        ),
    }
}

/// cfg_ctx_dir: the drawer given, else CTX_DIR, else CTX_ROOT's, else the nearest .contexture
/// folder walking up from the working folder (the root never tested), else the working
/// folder's.
fn ctx_dir(given: &[u8]) -> Vec<u8> {
    if !given.is_empty() {
        return given.to_vec();
    }
    let d = env_bytes("CTX_DIR");
    if !d.is_empty() {
        return d;
    }
    let r = env_bytes("CTX_ROOT");
    if !r.is_empty() {
        return q(&[&r, b"/.contexture"]);
    }
    let pwd = shell_pwd();
    let mut cur = pwd.clone();
    while !cur.is_empty() && !is_root(&cur) {
        let c = q(&[&cur, b"/.contexture"]);
        if is_dir(&c) {
            return c;
        }
        cur = dirname(&cur);
    }
    q(&[&pwd, b"/.contexture"])
}

/// cfg_root_dir: the workspace root of a drawer.
fn root_dir(ctx: &[u8]) -> Vec<u8> {
    if let Some(r) = ctx.strip_suffix(b"/.contexture") {
        if r.is_empty() {
            return b"/".to_vec();
        }
        if r.len() == 2 && r[1] == b':' {
            return q(&[r, b"/"]);
        }
        if is_root(r) && r.last() != Some(&b'/') {
            return q(&[r, b"/"]);
        }
        return r.to_vec();
    }
    enter(&q(&[ctx, b"/.."])).unwrap_or_else(|| {
        let r = env_bytes("CTX_ROOT");
        if r.is_empty() {
            shell_pwd()
        } else {
            r
        }
    })
}

/// The configuration owner embedded in a run that takes the signals itself.
pub(crate) fn embed() {
    writer::embed();
}

/// cfg_effective_driver: the configured storage driver, else posix.
pub(crate) fn effective_driver(ctx: &[u8]) -> Vec<u8> {
    ctx_storage::conf::driver(ctx).unwrap_or_else(|| b"posix".to_vec())
}

/// cfg_official_catalog: the official catalog's address, pinned to the release tag this binary
/// was built from; a workspace turns it off with catalog.official: none.
pub(crate) fn official_catalog() -> Vec<u8> {
    q(&[
        b"ahmetegesel/contexture/extensions@v",
        env!("CARGO_PKG_VERSION").as_bytes(),
    ])
}

/// cfg_catalog_schema: the core catalog schema, the one declared key the official catalog's
/// address reads as; the other catalog.<name> lines are declarations the extension verbs read.
pub(crate) fn catalog_schema() -> Vec<u8> {
    q(&[
        b"official: optional string default ",
        &official_catalog(),
        b"\n  The official extension catalog's address, pinned to the release tag this ctx was built from; set none to turn it off.\n",
    ])
}

/// The install records a glob `<state>/*.files` lists, in byte order.
fn state_files(dir: &[u8]) -> Vec<Vec<u8>> {
    let mut v: Vec<Vec<u8>> = names(dir)
        .unwrap_or_default()
        .into_iter()
        .filter(|n| n.first() != Some(&b'.') && n.ends_with(b".files"))
        .map(|n| q(&[dir, b"/", &n]))
        .collect();
    v.sort();
    v.retain(|f| ctx_storage::sys::is_file(f));
    v
}

/// An install record's lines, each read alike in LF and CRLF.
fn record_lines(b: &[u8]) -> Vec<&[u8]> {
    ctx_storage::conf::records(b)
        .into_iter()
        .map(|l| l.strip_suffix(b"\r").unwrap_or(l))
        .collect()
}
