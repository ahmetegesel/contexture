//! The conditions a write carries: the fingerprint the value was read at, or the word `absent`
//! for a create only write. The driver checks the condition and writes in one call under the
//! namespace lock its own put and delete take: the built in posix layout in process, an external
//! driver through contract 4's optional `store.cond` capability. A driver that serves no
//! condition answers its unknown function line rc 2, never a silent overwrite, and the core holds
//! no lock of its own around the read and the write.

use ctx_storage::text::unescape;

use super::{Call, Fail};

/// The driver's refusal of a missing key, whose condition reads `absent`.
pub fn absent(f: &Fail) -> bool {
    f.rc == 1 && ctx_storage::sys::find(&f.stderr, b"(ERR_ENTITY_NOT_FOUND)").is_some()
}

/// The condition and the write made as one driver call under the namespace lock.
///
/// # Errors
///
/// The driver's refusal line and exit code: a stale fingerprint, an absent key, a stored key the
/// driver cannot read, or a driver that serves no condition.
pub fn write(
    c: &Call,
    op: &[u8],
    key: &[u8],
    expect: &[u8],
    value: &[u8],
) -> Result<Vec<u8>, Fail> {
    c.store(b"store.cond", &[op, key, expect], value)
}

/// The same condition with this program's own stdin as the value, so a put flows through the
/// doorway without being held. The stdin form of [`write`].
///
/// # Errors
///
/// The driver's refusal line and exit code: a stale fingerprint, an absent key, a stored key the
/// driver cannot read, or a driver that serves no condition.
pub fn write_stdin(c: &Call, op: &[u8], key: &[u8], expect: &[u8]) -> Result<Vec<u8>, Fail> {
    c.store_stdin(b"store.cond", &[op, key, expect])
}

/// The condition lines' shape refusal, worded as the built in driver's batch line.
fn batch_fail(n: usize, op: &[u8], key: &[u8], text: &[u8]) -> Fail {
    let op: &[u8] = if op.is_empty() { b"?" } else { op };
    let key: &[u8] = if key.is_empty() { b"?" } else { key };
    Fail {
        rc: 1,
        stderr: ctx_storage::sys::q(&[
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

/// A conditioned batch's wire checked in shape before the driver reads it: a condition line
/// naming no fingerprint, a second one for the same action, or one outside an action refuses as
/// the built in driver's parser does, so one line answers on every driver. The wire itself passes
/// on unchanged: the condition is the driver's to check under its namespace lock, and a driver
/// that serves no condition refuses the line rather than landing the batch without it.
///
/// # Errors
///
/// The refusal line naming the malformed condition line, with `ERR_INVALID_ARGUMENT`.
pub fn wire_conditions(wire: &[u8]) -> Result<(), Fail> {
    let (mut n, mut op, mut key) = (0usize, Vec::new(), Vec::new());
    let (mut open, mut seen) = (false, false);
    let body = wire.strip_suffix(b"\n").unwrap_or(wire);
    for raw in body.split(|&c| c == b'\n') {
        let l = raw.strip_suffix(b"\r").unwrap_or(raw);
        if l.is_empty() {
            continue;
        }
        if let Some(o) = l.strip_prefix(b"action=") {
            if open && !op.is_empty() {
                n += 1;
            }
            open = true;
            op = o.to_vec();
            key.clear();
            seen = false;
        } else if let Some(k) = l.strip_prefix(b"key=") {
            key = unescape(k);
            while key.last() == Some(&b'\n') {
                key.pop();
            }
        } else if let Some(f) = l.strip_prefix(b"if-match=") {
            if !open {
                return Err(batch_fail(1, b"", b"", b"a payload line outside an action"));
            }
            if seen {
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
            seen = true;
        }
    }
    Ok(())
}
