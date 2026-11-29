//! The configuration owner: one function serving ctx config, the owner config verbs (ctx search
//! config, ctx store config), and the private forms the shell callers reach through the private
//! engine entry (engine config <form> ...), the reader grammar the storage core's resolver
//! shares. The forms:
//!
//!   verb [<argument>...]                         ctx config, over the entry's own drawer
//!   owner <ns> <label> <validator> [<argument>...] an owner config verb (validator storage or empty)
//!   get <key> [<drawer>]                         one key's first non empty value (cfg_get)
//!   get-file <file> <key>                        the same from a file (cfg_get_file)
//!   set|set-raw <key> <value> [<drawer>]         the locked writer, a quoted or a raw value
//!   unset <key> [<drawer>]                       the locked writer's removal
//!   restore <saved|-> <expected> [<drawer>]      the saved bytes put back while unchanged
//!   driver [<drawer>]                            the configured storage driver, else posix
//!   schema-parse <file> [<label>]                the schema's nine column rows
//!   setting-check <file> <key> <value> <label>   a driver setting's value against its schema
//!   answer <label> <subject> <w1> <f1> <w2> <f2> the human's choice between two words
//!   answer-value <label> <subject> <flag>        the human's value
//!
//! A drawer argument left out is the one the environment names: CTX_DIR, else CTX_ROOT's, else
//! the nearest above the working folder.

pub(crate) mod answer;
pub(crate) mod assembly;
pub(crate) mod schema;
mod storage;
pub(crate) mod writer;

use std::ffi::OsString;
use std::io::Write;

use ctx_storage::sys::{dirname, enter, env_bytes, is_dir, names, os_bytes, q, self_path, shell_pwd};

/// The line on stderr, then the exit code.
pub(crate) fn say(rc: i32, line: &[u8]) -> i32 {
    let _ = std::io::stderr().write_all(&q(&[line, b"\n"]));
    rc
}

/// The answer on stdout: rc 0, or rc 2 when it cannot be written.
fn emit(b: &[u8]) -> i32 {
    if b.is_empty() {
        return 0;
    }
    match ctx_storage::sys::stdout_writer().and_then(|mut o| o.write_all(b)) {
        Ok(()) => 0,
        Err(_) => say(2, b"config: error: the answer cannot be written (ERR_STORAGE_WRITE)"),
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
    while !cur.is_empty() && cur != b"/" {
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
    if ctx == b"/.contexture" {
        return b"/".to_vec();
    }
    if let Some(r) = ctx.strip_suffix(b"/.contexture") {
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

/// The install records a glob `<state>/*.files` lists, in byte order.
fn state_files(dir: &[u8]) -> Vec<Vec<u8>> {
    let mut v: Vec<Vec<u8>> = names(dir).unwrap_or_default().into_iter().filter(|n| n.first() != Some(&b'.') && n.ends_with(b".files")).map(|n| q(&[dir, b"/", &n])).collect();
    v.sort();
    v.retain(|f| ctx_storage::sys::is_file(f));
    v
}

/// An install record's lines, each read alike in LF and CRLF.
fn record_lines(b: &[u8]) -> Vec<&[u8]> {
    ctx_storage::conf::records(b).into_iter().map(|l| l.strip_suffix(b"\r").unwrap_or(l)).collect()
}

fn usage(form: &[u8]) -> i32 {
    say(1, &q(&[b"engine: config: usage: engine config ", form]))
}

fn print_value(r: Result<Option<Vec<u8>>, Vec<u8>>) -> i32 {
    match r {
        Ok(Some(v)) => emit(&q(&[&v, b"\n"])),
        Ok(None) => 1,
        Err(l) => say(2, &l),
    }
}

/// engine config <form> ...
pub fn main(argv0: &OsString, args: &[OsString]) -> i32 {
    let a: Vec<Vec<u8>> = args.iter().map(|s| os_bytes(s)).collect();
    let Some((form, rest)) = a.split_first() else { return usage(b"<form> [<argument>...]") };
    let at = |i: usize| rest.get(i).map(Vec::as_slice).unwrap_or_default();
    match (form.as_slice(), rest.len()) {
        (b"verb", _) => match enter(&dirname(&self_path(argv0))) {
            Some(drawer) => assembly::verb(&drawer, rest),
            None => say(2, b"ctx: config: cannot enter the drawer"),
        },
        (b"owner", 3..) => assembly::owner(at(0), at(1), at(2), &rest[3..]),
        (b"get", 1 | 2) => print_value(ctx_storage::conf::get_file(&q(&[&ctx_dir(at(1)), b"/config"]), at(0))),
        (b"get-file", 2) => print_value(ctx_storage::conf::get_file(at(0), at(1))),
        (b"set", 2 | 3) => writer::write(&ctx_dir(at(2)), at(0), writer::Mode::Set(at(1))),
        (b"set-raw", 2 | 3) => writer::write(&ctx_dir(at(2)), at(0), writer::Mode::Raw(at(1))),
        (b"unset", 1 | 2) => writer::write(&ctx_dir(at(1)), at(0), writer::Mode::Unset),
        (b"restore", 2 | 3) => writer::write(&ctx_dir(at(2)), at(0), writer::Mode::Restore(at(1))),
        (b"driver", 0 | 1) => emit(&q(&[&effective_driver(&ctx_dir(at(0))), b"\n"])),
        (b"schema-parse", 1 | 2) => {
            let label = if at(1).is_empty() { &b"schema"[..] } else { at(1) };
            match schema::parse_file(at(0), label) {
                Ok(keys) => emit(&keys.iter().flat_map(schema::row).collect::<Vec<u8>>()),
                Err((rc, l)) => say(rc, &l),
            }
        }
        (b"setting-check", 4) => assembly::setting_check(at(0), at(1), at(2), at(3)),
        (b"answer", 6) => answer::choice(at(0), at(1), at(2), at(3), at(4), at(5)),
        (b"answer-value", 3) => answer::value(at(0), at(1), at(2)),
        _ => usage(&q(&[form, b" ..."])),
    }
}
