//! The private readers the shell engine answered before discovery, each with its grammar,
//! refusal lines, and exit codes: ctx _module `<file>` `<field>` (the module manifest reader),
//! ctx _reserved `<name>`, ctx _builtin `<name>`, and ctx _owner `<name>` (the reference owner's
//! class the loop's address walk asks).

use std::ffi::OsString;
use std::io::Write;

use ctx_storage::sys::{os_bytes, q};

use crate::discovery::{is_builtin, manifest, Reserved};

fn say(rc: i32, line: &[u8]) -> i32 {
    let _ = std::io::stderr().write_all(&q(&[line, b"\n"]));
    rc
}

/// Bytes on stdout, a refused write passed over as the shell's printf was.
fn out(b: &[u8]) {
    if let Ok(mut o) = ctx_storage::sys::stdout_writer() {
        let _ = o.write_all(b);
    }
}

/// module_reader `<file>` `<field>`: the manifest read before the field is named, so a manifest
/// refusal answers whatever the field.
pub fn module(args: &[OsString]) -> i32 {
    let [file, field] = args else {
        return say(
            1,
            b"ctx: _module: usage: ctx _module <file> validate|summary|version|description|commands|hooks|filters|data-format|config",
        );
    };
    let m = match manifest(&os_bytes(file)) {
        Ok(m) => m,
        Err(e) => return say(1, &q(&[b"module-file: error: ", &e])),
    };
    let args_line = |o: &mut Vec<u8>, a: &[Vec<u8>]| {
        for x in a {
            o.push(b' ');
            o.extend_from_slice(x);
        }
        o.push(b'\n');
    };
    match os_bytes(field).as_slice() {
        b"validate" => {}
        b"summary" => out(&q(&[&m.summary, b"\n"])),
        b"version" => out(&q(&[&m.version, b"\n"])),
        b"description" => out(&m.description),
        b"commands" => {
            let mut o = Vec::new();
            for c in &m.commands {
                o.extend_from_slice(&q(&[&c.name, b" ", &c.program]));
                args_line(&mut o, &c.args);
            }
            out(&o);
        }
        b"hooks" => {
            let mut o = Vec::new();
            for h in &m.hooks {
                o.extend_from_slice(&q(&[
                    &h.point,
                    if h.block { b" block " } else { b" " },
                    &h.program,
                ]));
                args_line(&mut o, &h.args);
            }
            out(&o);
        }
        b"filters" => {
            let mut o = Vec::new();
            for f in &m.filters {
                o.extend_from_slice(&q(&[&f.name, b" ", &f.program]));
                args_line(&mut o, &f.args);
            }
            out(&o);
        }
        b"data-format" => out(&q(&[&m.data_format, b"\n"])),
        b"config" => out(if m.config.is_some() {
            &b"owner\n"[..]
        } else {
            &b""[..]
        }),
        other => return say(1, &q(&[b"ctx: _module: unknown field: ", other])),
    }
    0
}

/// ctx _reserved `<name>`: rc 0 for a name of the engine's reserved set, 1 otherwise; the set is
/// built in, so the reader answers without a drawer.
pub fn reserved(args: &[OsString]) -> i32 {
    let [name] = args else {
        return say(1, b"ctx: _reserved: usage: ctx _reserved <name>");
    };
    i32::from(!Reserved::load().has(&os_bytes(name)))
}

/// ctx _builtin `<name>`: rc 0 for a builtin module, 1 otherwise.
pub fn builtin(args: &[OsString]) -> i32 {
    let [name] = args else {
        return say(1, b"ctx: _builtin: usage: ctx _builtin <name>");
    };
    i32::from(!is_builtin(&os_bytes(name)))
}

/// ctx _owner `<name>`: the name's class as a reference's owner, `has` for a listed module with
/// a get verb, `noget` for a listed module without one or a builtin, `none` for a name no module
/// holds, on stdout rc 0. The loop's address walk asks this, so the one listing rule serves both
/// the old path's reference check and the moved walk.
pub fn owner(d: &crate::listing::Drawer, args: &[OsString]) -> i32 {
    let [name] = args else {
        return say(1, b"ctx: _owner: usage: ctx _owner <name>");
    };
    let r = d.reserved();
    let listed = crate::listing::modules(d, &r).0;
    out(&q(&[
        crate::listing::ref_owner(d, &r, &listed, &os_bytes(name)),
        b"\n",
    ]));
    0
}
