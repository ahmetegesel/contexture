//! ctx _data: the private doorway a module's own programs reach their drawer through, answered
//! before module discovery and named in no help, law, or list. The caller is the module ctx
//! started the program for: CTX_MODULE names it and CTX_MODULE_DIR its folder, and a program ctx
//! did not start carries neither and is refused. The namespace is the caller's own, its data file
//! beside the manifest declares it, and every operation lands at the storage core's resolver with
//! that namespace, so every storage gate, the uninstall answer, and the storage move cover the
//! drawer unchanged.

use std::ffi::OsString;
use std::io::Write;

use ctx_storage::datafile::Declaration;
use ctx_storage::sys::{env_bytes, os_bytes, path_of, q};

use crate::listing::Drawer;

mod cond;
mod ops;
mod record;

pub const LABEL: &[u8] = b"ctx _data";

pub const USAGE: &[u8] = b"usage: ctx _data get <key>... [--fingerprint | --raw] | put <key> [--if-match=<fingerprint>|absent] | list [<prefix>] | delete <key> [--if-match=<fingerprint>] | batch | scan | search <text> | root | fields | record-get <key> [--json] | record-put <key> [write forms] | record-set <key> [--if-match=<fingerprint>] [write forms] | record-check <key> [write forms]";

/// The refusal a call ends with, its exit code and the one line already worded.
pub use crate::fail::Fail;

pub fn out(b: &[u8]) {
    if let Err(e) = ctx_storage::sys::stdout_writer().and_then(|mut o| o.write_all(b)) {
        if e.kind() == std::io::ErrorKind::BrokenPipe && ctx_storage::entry::pipe_kills() {
            ctx_storage::sys::die_by(13);
        }
    }
}

/// The call's own refusal: `ctx _data: error: <message>`, rc 1 or 2.
pub fn fail(rc: i32, message: &[u8]) -> i32 {
    let _ = std::io::stderr().write_all(&crate::refuse::line(LABEL, None, message));
    rc
}

pub fn usage() -> i32 {
    let _ = std::io::stderr().write_all(&q(&[USAGE, b"\n"]));
    1
}

/// The refusal printed as the driver worded it, its exit code the command's.
fn printed(f: Fail) -> i32 {
    f.print()
}

/// The caller's module, what the door's edge read once, and the declaration beside its manifest.
pub struct Call {
    /// What the door's edge read once: the root it works from and the drawer's configuration.
    pub inputs: crate::inputs::Inputs,
    pub ns: Vec<u8>,
    pub decl: Declaration,
    pub fields: Vec<Vec<u8>>,
    /// the configured driver's name: `posix` when the built in layout serves the drawer
    pub driver: Vec<u8>,
}

impl Call {
    /// The built in posix layout serves the drawer, so a conditional write's check and write run
    /// under the namespace lock in one call.
    pub fn builtin(&self) -> bool {
        self.driver == b"posix"
    }
}

/// The configured driver's name in the resolver's precedence: CTX_STORAGE_DRIVER, then the
/// drawer's configuration, then its legacy storage.conf, else the built in posix layout; every
/// text read by the door's edge.
fn driver_name(inputs: &crate::inputs::Inputs) -> Vec<u8> {
    if !inputs.storage_driver.is_empty() {
        return inputs.storage_driver.clone();
    }
    crate::config::assembly::driver_from(&inputs.config.text, &inputs.legacy)
        .unwrap_or_else(|| b"posix".to_vec())
}

/// The caller's module and folder: neither inherited nor defaulted, and the folder must be the
/// module's own.
fn identity() -> Result<(Vec<u8>, Vec<u8>), i32> {
    let ns = env_bytes("CTX_MODULE");
    if ns.is_empty() {
        return Err(fail(
            1,
            b"no caller module: ctx _data serves a module's own programs, and ctx names the module it starts one for in CTX_MODULE",
        ));
    }
    let dir = env_bytes("CTX_MODULE_DIR");
    if dir.is_empty() {
        return Err(fail(1, &q(&[b"module '", &ns, b"' has no folder: ctx names the folder it starts a module's program in CTX_MODULE_DIR"])));
    }
    let base = path_of(&dir).file_name().map(os_bytes).unwrap_or_default();
    if base != ns {
        return Err(fail(
            1,
            &q(&[
                b"the folder CTX_MODULE_DIR names is not module '",
                &ns,
                b"': ctx names the module's own folder",
            ]),
        ));
    }
    Ok((ns, dir))
}

/// The caller's data file read through the storage core's reader, with the field lines its
/// declaration carries.
fn declaration(root: &[u8], ns: &[u8]) -> Result<(Declaration, Vec<Vec<u8>>), i32> {
    let (rc, answer, stderr) = ctx_storage::store_data::call(root, &[ns, b"--with-fields"]);
    if rc != 0 {
        let first = stderr.split(|&c| c == b'\n').next().unwrap_or_default();
        let line = first.strip_prefix(b"store-data: ").unwrap_or(first);
        if rc == 3 {
            return Err(fail(
                1,
                b"the module declares no data file: put one beside its manifest, declaring its key pattern, its root, and its fields",
            ));
        }
        let _ = std::io::stderr().write_all(&q(&[LABEL, b": error: ", line, b"\n"]));
        return Err(if rc == 2 { 2 } else { 1 });
    }
    let mut lines = answer
        .split(|&c| c == b'\n')
        .map(|l| l.to_vec())
        .collect::<Vec<_>>();
    if lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    let mut decl = Declaration::default();
    let mut fields = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        if let Some(f) = l.strip_prefix(b"@field\t") {
            fields.push(f.to_vec());
            continue;
        }
        match i {
            0 => decl.namespace = l.clone(),
            1 => decl.root = l.clone(),
            2 => decl.suffix = l.clone(),
            3 => decl.key = l.clone(),
            _ => {}
        }
    }
    if decl.key.is_empty() {
        return Err(fail(1, b"the data file declares no key pattern"));
    }
    Ok((decl, fields))
}

pub fn main(d: &Drawer, args: &[OsString]) -> i32 {
    let a: Vec<Vec<u8>> = args.iter().map(|s| os_bytes(s)).collect();
    let (ns, _dir) = match identity() {
        Ok(v) => v,
        Err(rc) => return rc,
    };
    let (decl, fields) = match declaration(&d.root, &ns) {
        Ok(v) => v,
        Err(rc) => return rc,
    };
    let inputs = crate::inputs::gather(&d.root, &d.dir);
    let driver = driver_name(&inputs);
    let c = Call {
        inputs,
        ns,
        decl,
        fields,
        driver,
    };
    let Some((op, rest)) = a.split_first() else {
        return usage();
    };
    match op.as_slice() {
        b"get" => ops::get(&c, rest),
        b"put" => ops::put(&c, rest),
        b"list" => ops::list(&c, rest),
        b"delete" => ops::delete(&c, rest),
        b"batch" => ops::batch(&c, rest),
        b"scan" => ops::scan(&c, rest),
        b"search" => ops::search(&c, rest),
        b"root" => ops::root(&c, rest),
        b"fields" => ops::fields(&c, rest),
        b"record-get" => record::get(&c, rest),
        b"record-put" => record::put(&c, rest),
        b"record-set" => record::set(&c, rest),
        b"record-check" => record::check(&c, rest),
        b"--help" | b"-h" => {
            out(&q(&[USAGE, b"\n"]));
            0
        }
        _ => usage(),
    }
}
