//! The private readers the shell engine answered before discovery, each with its grammar,
//! refusal lines, and exit codes: ctx _module <file> <field> (the module manifest reader),
//! ctx _reserved <name>, and ctx _builtin <name>.

use std::ffi::OsString;
use std::io::Write;

use ctx_storage::sys::{os_bytes, q};

use crate::discovery::{is_builtin, manifest};
use crate::listing::Drawer;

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

/// module_reader <file> <field>: the manifest read before the field is named, so a manifest
/// refusal answers whatever the field.
pub fn module(args: &[OsString]) -> i32 {
    let [file, field] = args else { return say(1, b"ctx: _module: usage: ctx _module <file> validate|summary|version|description") };
    let m = match manifest(&os_bytes(file)) {
        Ok(m) => m,
        Err(e) => return say(1, &q(&[b"module-file: error: ", &e])),
    };
    match os_bytes(field).as_slice() {
        b"validate" => {}
        b"summary" => out(&q(&[&m.summary, b"\n"])),
        b"version" => out(&q(&[&m.version, b"\n"])),
        b"description" => out(&m.description),
        other => return say(1, &q(&[b"ctx: _module: unknown field: ", other])),
    }
    0
}

/// ctx _reserved <name>: rc 0 for a name of the engine's reserved set, 1 otherwise.
pub fn reserved(argv0: &OsString, args: &[OsString]) -> i32 {
    let [name] = args else { return say(1, b"ctx: _reserved: usage: ctx _reserved <name>") };
    let Some(d) = Drawer::of_entry(argv0) else { return say(2, b"ctx: _reserved: cannot enter the drawer") };
    i32::from(!d.reserved().has(&os_bytes(name)))
}

/// ctx _builtin <name>: rc 0 for a builtin module, 1 otherwise.
pub fn builtin(args: &[OsString]) -> i32 {
    let [name] = args else { return say(1, b"ctx: _builtin: usage: ctx _builtin <name>") };
    i32::from(!is_builtin(&os_bytes(name)))
}
