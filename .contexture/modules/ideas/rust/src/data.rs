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

/// One raw record read: its fingerprint and its bytes.
pub struct Got {
    pub fingerprint: Vec<u8>,
    pub record: Vec<u8>,
}

/// The raw read's answer: the fingerprint header line, then the record's bytes.
pub fn split_raw(out: &[u8]) -> Option<Got> {
    let nl = out.iter().position(|&c| c == b'\n')?;
    let head = &out[..nl];
    let rest = &out[nl + 1..];
    let fp = head.strip_prefix(b"fingerprint: ")?;
    if fp.is_empty() {
        return None;
    }
    Some(Got {
        fingerprint: fp.to_vec(),
        record: rest.to_vec(),
    })
}

/// The scan answer's items in order: each key and its raw value.
pub fn scan(out: &[u8]) -> Option<Vec<(Vec<u8>, Vec<u8>)>> {
    let v = json::parse(out)?;
    let items = v.get(b"items").and_then(Value::as_arr)?;
    let mut rows = Vec::new();
    for it in items {
        let key = it.get(b"key").and_then(Value::as_str)?;
        let b64 = it.get(b"value_b64").and_then(Value::as_str)?;
        let value = b64decode(b64)?;
        rows.push((key.to_vec(), value));
    }
    Some(rows)
}

/// The search answer: its total and its results' key and snippet.
pub struct Found {
    pub total: i64,
    pub rows: Vec<(Vec<u8>, Vec<u8>)>,
}

pub fn search(out: &[u8]) -> Option<Found> {
    let v = json::parse(out)?;
    let total = v.get(b"total_matches").and_then(Value::as_int)?;
    let results = v.get(b"results").and_then(Value::as_arr)?;
    let mut rows = Vec::new();
    for r in results {
        let key = r.get(b"key").and_then(Value::as_str)?;
        let snippet = r.get(b"snippet").and_then(Value::as_str)?;
        rows.push((key.to_vec(), snippet.to_vec()));
    }
    Some(Found { total, rows })
}

/// The fingerprint a write answer carries.
pub fn answer_fp(out: &[u8]) -> Option<Vec<u8>> {
    let v = json::parse(out)?;
    v.get(b"fingerprint")
        .and_then(Value::as_str)
        .map(<[u8]>::to_vec)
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
    for pfx in [
        b"record-put: ".as_slice(),
        b"record-set: ".as_slice(),
        b"record-check: ".as_slice(),
        b"record-get: ".as_slice(),
    ] {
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
