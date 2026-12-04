//! The wire the unit module's write verbs share: the payload a record function takes with the
//! shell's UTF-8 and one-line checks, the field an answer prints, the point hooks a write fires,
//! and the day and second a write stamps.

use std::collections::HashMap;
use std::process::{Command, Stdio};

use ctx_record::views::Flat;
use ctx_storage::sys::{path_of, placed};

use super::wire::{self, cat, line};

/// The payload a record function takes: `key=value` pairs staged in the script's order, each
/// value refused before any call when it is not UTF-8 or the key takes one line.
pub struct Payload {
    label: Vec<u8>,
    map: HashMap<Vec<u8>, Vec<u8>>,
    started: bool,
}

impl Payload {
    pub fn new(label: &[u8]) -> Payload {
        Payload {
            label: label.to_vec(),
            map: HashMap::new(),
            started: false,
        }
    }

    /// vb_kv: one payload line, the verb's scratch made on the first; a value that is not valid
    /// UTF-8 refuses rc 1 naming its field.
    ///
    /// # Errors
    ///
    /// The refusal's exit code, its line printed: the scratch cannot be made, or the value is not
    /// valid UTF-8.
    pub fn kv(&mut self, root: &[u8], key: &[u8], value: &[u8]) -> Result<(), i32> {
        if !self.started {
            if let Some(rc) = scratch(root) {
                return Err(rc);
            }
            self.started = true;
        }
        if !wire::utf8_ok(value) {
            line(&cat(&[
                &self.label,
                b": error: ",
                key,
                b" is not valid UTF-8 (ERR_INVALID_ARGUMENT)",
            ]));
            return Err(1);
        }
        self.map.insert(key.to_vec(), value.to_vec());
        Ok(())
    }

    /// vb_list: a list payload, its count then its elements.
    ///
    /// # Errors
    ///
    /// The refusal's exit code, its line printed, from [`Payload::kv`] over the count or one
    /// element.
    pub fn list(&mut self, root: &[u8], key: &[u8], values: &[&[u8]]) -> Result<(), i32> {
        self.kv(
            root,
            &cat(&[key, b".count"]),
            values.len().to_string().as_bytes(),
        )?;
        for (i, v) in values.iter().enumerate() {
            self.kv(root, &cat(&[key, b".", (i + 1).to_string().as_bytes()]), v)?;
        }
        Ok(())
    }

    pub fn into_map(self) -> HashMap<Vec<u8>, Vec<u8>> {
        self.map
    }
}

/// vb_tmp: the verb's scratch under the drawer; a drawer that cannot hold it refuses rc 2.
pub fn scratch(root: &[u8]) -> Option<i32> {
    let dir = cat(&[root, b"/.contexture/tmp"]);
    if ctx_storage::sys::mkdir_p(&dir) && ctx_storage::sys::writable(&dir) {
        return None;
    }
    line(b"ERROR: cannot create a scratch folder under .contexture/tmp");
    Some(2)
}

/// The text of one answer path, as the field view prints it.
pub fn field(answer: &[u8], path: &[u8]) -> Vec<u8> {
    match ctx_storage::json::flatten(answer) {
        Ok(flat) => Flat::new(&flat).field(path),
        Err(_) => Vec::new(),
    }
}

/// vb_hook: the point's hooks through the drawer's own ctx, when it is at hand; false on a failing
/// block hook.
pub fn point(root: &[u8], name: &[u8], pairs: &[(&[u8], &[u8])]) -> bool {
    let bin = placed(&cat(&[root, b"/.contexture/ctx"]));
    if !ctx_storage::sys::is_file(&bin) {
        return true;
    }
    let mut c = Command::new(path_of(&bin));
    ctx_storage::entry::child(&mut c);
    c.arg("_hooks").arg(String::from_utf8_lossy(name).as_ref());
    for (k, v) in pairs {
        c.arg(String::from_utf8_lossy(k).as_ref())
            .arg(String::from_utf8_lossy(v).as_ref());
    }
    let status = c.current_dir(path_of(root)).stdin(Stdio::null()).status();
    matches!(status, Ok(s) if s.success())
}

/// vb_today: the local calendar day.
pub fn today() -> Vec<u8> {
    ctx_storage::sys::local_time("%Y-%m-%d")
}

/// vb_epoch: the second the verb stamps, the shell's `date +%s`; its fallback is the pid.
pub fn epoch() -> Vec<u8> {
    let e = ctx_storage::sys::local_time("%s");
    if e.is_empty() {
        return std::process::id().to_string().into_bytes();
    }
    e
}

/// vb_want_objective: one line, neither empty nor blank; a defect refuses rc 1 naming it.
pub fn want_objective(v: &[u8]) -> Option<i32> {
    if v.is_empty() {
        line(b"ERROR: empty objective");
        return Some(1);
    }
    if v.contains(&b'\n') {
        line(b"ERROR: embedded newline in objective");
        return Some(1);
    }
    if v.contains(&b'\r') {
        line(b"ERROR: embedded carriage return in objective (the dialect is LF)");
        return Some(1);
    }
    if !v.iter().any(|&c| !matches!(c, b'\r' | b' ' | b'\t')) {
        line(b"ERROR: whitespace-only objective");
        return Some(1);
    }
    None
}

/// vb_refuse_nl: a one-line field takes no newline.
pub fn no_nl(field: &[u8], v: &[u8]) -> Option<i32> {
    if v.contains(&b'\n') {
        line(&cat(&[
            b"ERROR: embedded newline in ",
            field,
            b" (one line)",
        ]));
        return Some(1);
    }
    None
}

/// vb_refuse_cr: the dialect is LF, a carriage return refuses before any call.
pub fn no_cr(v: &[u8], what: &[u8]) -> Option<i32> {
    if v.contains(&b'\r') {
        line(&cat(&[
            b"ERROR: embedded carriage return in ",
            what,
            b" (the dialect is LF)",
        ]));
        return Some(1);
    }
    None
}
