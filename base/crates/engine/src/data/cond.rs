//! The conditions a write carries: the fingerprint the value was read at, or the word `absent`
//! for a create only write. Under the built in posix layout the driver checks the condition and
//! writes in one call under the namespace lock; under an external driver the core holds a
//! conditional write lock of its own family for the namespace around its read, its compare, and
//! its write, apart from the driver's own lock, which its put takes.

use std::io::Write;

use ctx_storage::sys::q;

use super::{Call, Fail, LABEL};

/// The driver's refusal of a missing key, whose condition reads `absent`.
pub fn absent(f: &Fail) -> bool {
    f.rc == 1 && ctx_storage::sys::find(&f.stderr, b"(ERR_ENTITY_NOT_FOUND)").is_some()
}

fn own(rc: i32, text: &[u8]) -> Fail {
    Fail {
        rc,
        stderr: q(&[LABEL, b": error: ", text, b"\n"]),
    }
}

fn conflict(key: &[u8]) -> Fail {
    Fail {
        rc: 1,
        stderr: q(&[
            b"store.cond: error: key '",
            key,
            b"' changed since the read (ERR_CONFLICT)\n",
        ]),
    }
}

fn exists(key: &[u8], ns: &[u8]) -> Fail {
    Fail {
        rc: 1,
        stderr: q(&[
            b"store.cond: error: key '",
            key,
            b"' already exists in namespace '",
            ns,
            b"' (ERR_ENTITY_EXISTS)\n",
        ]),
    }
}

/// The conditional write lock: `<drawer>/tmp/locks/data/<namespace>.lock`, its own family, held
/// across the core's read, compare, and write, and given back owner checked.
struct Held {
    path: Vec<u8>,
}

impl Held {
    fn take(c: &Call) -> Result<Held, Fail> {
        let dir = q(&[&c.root, b"/.contexture/tmp/locks/data"]);
        if !ctx_storage::sys::mkdir_p(&dir) {
            return Err(own(
                2,
                b"cannot make the conditional write lock's folder (ERR_STORAGE_WRITE)",
            ));
        }
        let path = q(&[&dir, b"/", &c.ns, b".lock"]);
        let pid = std::process::id().to_string().into_bytes();
        match ctx_storage::lockdir::take(&path, &pid) {
            Ok(()) => Ok(Held { path }),
            Err(ctx_storage::lockdir::Fail::HolderPid) => Err(own(
                2,
                b"cannot write the conditional write lock's holder pid (ERR_STORAGE_WRITE)",
            )),
            Err(ctx_storage::lockdir::Fail::Timeout) => Err(own(
                2,
                &q(&[
                    b"the conditional write lock of '",
                    &c.ns,
                    b"' is held (60 s timeout) (ERR_STORAGE_LOCKED)",
                ]),
            )),
        }
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        ctx_storage::lockdir::release(&self.path, std::process::id().to_string().as_bytes());
    }
}

/// The current value of the key, absent when the driver refuses it as missing.
fn current(c: &Call, key: &[u8]) -> Result<Option<Vec<u8>>, Fail> {
    match c.store(b"store.get", &[key], b"") {
        Ok(v) => Ok(Some(v)),
        Err(f) if absent(&f) => Ok(None),
        Err(f) => Err(f),
    }
}

/// The condition compared: false when the expected fingerprint no longer names the stored value.
fn holds(expect: &[u8], now: Option<&[u8]>) -> bool {
    match now {
        Some(v) if expect != b"absent" => ctx_storage::sha256::hex(v) == expect,
        None => expect == b"absent",
        _ => false,
    }
}

/// The condition checked and the write made, the driver's answer returned. Under the built in
/// layout one store.cond call does both under the namespace lock; under an external driver the
/// core's lock spans its read, its compare, and its write.
pub fn write(
    c: &Call,
    op: &[u8],
    key: &[u8],
    expect: &[u8],
    value: &[u8],
) -> Result<Vec<u8>, Fail> {
    if c.builtin() {
        return c.store(b"store.cond", &[op, key, expect], value);
    }
    let _held = Held::take(c)?;
    let now = current(c, key)?;
    if !holds(expect, now.as_deref()) {
        if expect == b"absent" && op == b"put" {
            return Err(exists(key, &c.ns));
        }
        return Err(conflict(key));
    }
    let method: &[u8] = if op == b"put" {
        b"store.put"
    } else {
        b"store.delete"
    };
    c.store(method, &[key], value)
}

/// The same condition with this program's own stdin as the value, so a put flows through the
/// doorway without being held.
pub fn write_stdin(c: &Call, op: &[u8], key: &[u8], expect: &[u8]) -> Result<Vec<u8>, Fail> {
    if c.builtin() {
        return c.store_stdin(b"store.cond", &[op, key, expect]);
    }
    let _held = Held::take(c)?;
    let now = current(c, key)?;
    if !holds(expect, now.as_deref()) {
        if expect == b"absent" {
            return Err(exists(key, &c.ns));
        }
        return Err(conflict(key));
    }
    c.store_stdin(b"store.put", &[key])
}

/// One action of the batch wire a condition names: its 1 based number, its operation, its key,
/// and the fingerprint it was read at.
pub struct Condition {
    pub n: usize,
    pub op: Vec<u8>,
    pub key: Vec<u8>,
    pub expect: Vec<u8>,
}

/// The wire's own unescape, as the driver reads a `key=` line.
fn unescape(s: &[u8]) -> Vec<u8> {
    let mut o = Vec::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        if s[i] == b'\\' {
            i += 1;
            match s.get(i) {
                Some(b'n') => o.push(b'\n'),
                Some(b't') => o.push(b'\t'),
                Some(b'r') => o.push(b'\r'),
                Some(&c) => o.push(c),
                None => {}
            }
        } else {
            o.push(s[i]);
        }
        i += 1;
    }
    o
}

fn close(n: &mut usize, op: &[u8], key: &[u8], expect: &[u8], out: &mut Vec<Condition>) {
    if op.is_empty() {
        return;
    }
    *n += 1;
    if !expect.is_empty() && !key.is_empty() {
        out.push(Condition {
            n: *n,
            op: op.to_vec(),
            key: key.to_vec(),
            expect: expect.to_vec(),
        });
    }
}

/// Every action of the wire that carries an `if-match` line, in action order; a condition line
/// naming no fingerprint, a second one for the same action, or one outside an action refuses the
/// wire as the built in driver's parser does, so an external driver that knows no condition is
/// handed only a wire whose one condition per action the core checked and stripped.
pub fn wire_conditions(wire: &[u8]) -> Result<Vec<Condition>, Fail> {
    let mut out = Vec::new();
    let (mut n, mut op, mut key, mut expect) = (0usize, Vec::new(), Vec::new(), Vec::new());
    let mut open = false;
    let body = wire.strip_suffix(b"\n").unwrap_or(wire);
    for raw in body.split(|&c| c == b'\n') {
        let l = raw.strip_suffix(b"\r").unwrap_or(raw);
        if l.is_empty() {
            continue;
        }
        if let Some(o) = l.strip_prefix(b"action=") {
            close(&mut n, &op, &key, &expect, &mut out);
            open = true;
            op = o.to_vec();
            key.clear();
            expect.clear();
        } else if let Some(k) = l.strip_prefix(b"key=") {
            key = unescape(k);
            while key.last() == Some(&b'\n') {
                key.pop();
            }
        } else if let Some(f) = l.strip_prefix(b"if-match=") {
            if !open {
                return Err(batch_fail(1, b"", b"", b"a payload line outside an action"));
            }
            if !expect.is_empty() {
                return Err(batch_fail(
                    n + 1,
                    &op,
                    &key,
                    b"duplicate payload line 'if-match='",
                ));
            }
            if f.is_empty() {
                return Err(batch_fail(
                    n + 1,
                    &op,
                    &key,
                    b"an empty if-match (name a fingerprint or absent)",
                ));
            }
            expect = f.to_vec();
        }
    }
    close(&mut n, &op, &key, &expect, &mut out);
    Ok(out)
}

/// The condition lines' shape refusal, worded as the built in driver's batch line.
fn batch_fail(n: usize, op: &[u8], key: &[u8], text: &[u8]) -> Fail {
    let op: &[u8] = if op.is_empty() { b"?" } else { op };
    let key: &[u8] = if key.is_empty() { b"?" } else { key };
    Fail {
        rc: 1,
        stderr: q(&[
            b"store.batch: error: action ",
            n.to_string().as_bytes(),
            b" (",
            op,
            b" '",
            key,
            b"'): ",
            text,
            b" (ERR_INVALID_ARGUMENT)\n",
        ]),
    }
}

/// The wire with its `if-match` lines removed, so an external driver takes the same actions
/// without a condition it does not know.
fn stripped(wire: &[u8]) -> Vec<u8> {
    let mut o = Vec::with_capacity(wire.len());
    let body = wire.strip_suffix(b"\n").unwrap_or(wire);
    for raw in body.split(|&c| c == b'\n') {
        let l = raw.strip_suffix(b"\r").unwrap_or(raw);
        if l.strip_prefix(b"if-match=").is_some() {
            continue;
        }
        o.extend_from_slice(l);
        o.push(b'\n');
    }
    o
}

fn batch_line(n: usize, op: &[u8], key: &[u8], text: &[u8], code: &[u8]) -> i32 {
    let _ = std::io::stderr().write_all(&q(&[
        b"store.batch: error: action ",
        n.to_string().as_bytes(),
        b" (",
        op,
        b" '",
        key,
        b"'): ",
        text,
        b" (",
        code,
        b")\n",
    ]));
    1
}

/// A conditioned batch under an external driver: the core's lock around the read of every
/// conditioned key, the compare, and the batch that writes them, refused whole when any changed.
pub fn batch_external(c: &Call, wire: &[u8], conditions: &[Condition]) -> i32 {
    let _held = match Held::take(c) {
        Ok(h) => h,
        Err(f) => return super::printed(f),
    };
    for x in conditions {
        let now = match current(c, &x.key) {
            Ok(v) => v,
            Err(f) => return super::printed(f),
        };
        if !holds(&x.expect, now.as_deref()) {
            if x.expect == b"absent" && x.op == b"put" {
                return batch_line(
                    x.n,
                    &x.op,
                    &x.key,
                    &q(&[
                        b"key '",
                        &x.key,
                        b"' already exists in namespace '",
                        &c.ns,
                        b"'",
                    ]),
                    b"ERR_ENTITY_EXISTS",
                );
            }
            return batch_line(
                x.n,
                &x.op,
                &x.key,
                &q(&[b"key '", &x.key, b"' changed since the read"]),
                b"ERR_CONFLICT",
            );
        }
    }
    match c.store(b"store.batch", &[], &stripped(wire)) {
        Ok(v) => {
            super::out(&v);
            0
        }
        Err(f) => super::printed(f),
    }
}
