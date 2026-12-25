//! The doorway to the module's own data: `ctx _data` calls, their answers, and the one refusal
//! shape the module re-frames under its own verb name.

use crate::json::{self, Value};
use crate::text::{b64decode, os_from_bytes};
use std::io::{Read, Write};
use std::process::{Child, Command, ExitStatus, Stdio};

/// The doorway's one call and its streams.
pub struct Raw {
    pub rc: i32,
    pub out: Vec<u8>,
    pub err: Vec<u8>,
    /// Why the child had no exit code, when it ended by a signal.
    pub note: Option<Vec<u8>>,
}

/// The caller's own namespace, served by the engine's hidden doorway.
pub struct Door {
    pub bin: Vec<u8>,
    pub root: Vec<u8>,
}

impl Door {
    /// Run one `ctx _data` call from the workspace root, its stdin the given bytes.
    pub fn call(&self, args: &[&[u8]], input: &[u8]) -> std::io::Result<Raw> {
        let mut c = Command::new(os_from_bytes(&self.bin));
        c.arg("_data");
        for a in args {
            c.arg(os_from_bytes(a));
        }
        let mut child: Child = c
            .current_dir(os_from_bytes(&self.root))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        if let Some(mut si) = child.stdin.take() {
            // a doorway that refused before reading leaves the pipe closed; the wait reads its line
            let _ = si.write_all(input);
        }
        let out = child.wait_with_output()?;
        let (rc, note) = match out.status.code() {
            Some(rc) => (rc, None),
            None => (2, Some(no_code_note(&out.status))),
        };
        Ok(Raw {
            rc,
            out: out.stdout,
            err: out.stderr,
            note,
        })
    }
}

#[cfg(unix)]
fn no_code_note(status: &ExitStatus) -> Vec<u8> {
    use std::os::unix::process::ExitStatusExt;
    match status.signal() {
        Some(sig) => {
            format!("the ideas doorway ended by signal {sig} without an error line").into_bytes()
        }
        None => b"the ideas doorway ended without an exit code or an error line".to_vec(),
    }
}

#[cfg(not(unix))]
fn no_code_note(_status: &ExitStatus) -> Vec<u8> {
    b"the ideas doorway ended without an exit code or an error line".to_vec()
}

/// One key and its stored bytes.
pub type Row = (Vec<u8>, Vec<u8>);

/// One item of a batched read: its key and its bytes, `None` when marked missing.
pub type MaybeRow = (Vec<u8>, Option<Vec<u8>>);

/// The listing's keys in the driver's order: the compact JSON `{namespace, keys}` answer.
pub fn list_keys(out: &[u8]) -> Option<Vec<Vec<u8>>> {
    let v = json::parse(out)?;
    let keys = v.get(b"keys").and_then(Value::as_arr)?;
    let mut rows = Vec::with_capacity(keys.len());
    for k in keys {
        rows.push(k.as_str()?.to_vec());
    }
    Some(rows)
}

/// One item of the batched read: its key and its bytes, `None` when marked missing. The compact
/// JSON `{namespace, items}` answer carries a plain `value` or a `value_b64` for bytes holding NUL.
pub fn get_many(out: &[u8]) -> Option<Vec<MaybeRow>> {
    let v = json::parse(out)?;
    let items = v.get(b"items").and_then(Value::as_arr)?;
    let mut rows = Vec::with_capacity(items.len());
    for it in items {
        let key = it.get(b"key").and_then(Value::as_str)?.to_vec();
        if it.get(b"missing").and_then(Value::as_bool) == Some(true) {
            rows.push((key, None));
            continue;
        }
        let value = if let Some(s) = it.get(b"value").and_then(Value::as_str) {
            s.to_vec()
        } else if let Some(b64) = it.get(b"value_b64").and_then(Value::as_str) {
            b64decode(b64)?
        } else {
            return None;
        };
        rows.push((key, Some(value)));
    }
    Some(rows)
}

/// The first stderr line's message, its outer prefix and code set aside: a refusal re-framed
/// under the module's verb.
pub struct Reframed {
    pub rc: i32,
    pub msg: Vec<u8>,
    pub code: Option<Vec<u8>>,
}

pub fn reframe(raw: &Raw) -> Reframed {
    let first = raw
        .err
        .split(|&c| c == b'\n')
        .next()
        .unwrap_or_default()
        .to_vec();
    let mut msg = match first.windows(9).position(|w| w == b": error: ") {
        Some(p) => first[p + 9..].to_vec(),
        None => first,
    };
    for pfx in [b"record.write: ".as_slice(), b"record.get: ".as_slice()] {
        if let Some(rest) = msg.strip_prefix(pfx) {
            msg = rest.to_vec();
            break;
        }
    }
    let mut code = None;
    if let Some(p) = msg.windows(5).position(|w| w == b"(ERR_") {
        if msg.ends_with(b")") {
            code = Some(msg[p + 1..msg.len() - 1].to_vec());
            msg.truncate(p);
            while msg.last().is_some_and(|&c| c == b' ') {
                msg.pop();
            }
        }
    }
    if msg.is_empty() || msg.iter().all(|&c| c == b' ' || c == b'\t') {
        msg = match raw.note.as_deref() {
            Some(note) if !note.is_empty() => note.to_vec(),
            _ => format!("the ideas doorway answered no error line (rc {})", raw.rc).into_bytes(),
        };
    }
    Reframed {
        rc: raw.rc,
        msg,
        code,
    }
}

/// Write bytes to stdout; a closed output is the caller's pipe, not a module failure.
pub fn out(b: &[u8]) {
    let _ = std::io::stdout().write_all(b);
}

/// Read all of this program's stdin, NUL bytes kept.
pub fn stdin_bytes() -> std::io::Result<Vec<u8>> {
    let mut b = Vec::new();
    std::io::stdin().lock().read_to_end(&mut b)?;
    Ok(b)
}
