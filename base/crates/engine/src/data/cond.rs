//! The conditions a batch's wire carries: the fingerprint the value was read at, or the word
//! `absent` for a create only write. The driver checks the condition and writes in one call under
//! the namespace lock its own put and delete take: the built in posix layout in process, an
//! external driver through contract 4's optional `store.cond` capability. A driver that serves no
//! condition answers its unknown function line rc 2, never a silent overwrite, and the core holds
//! no lock of its own around the read and the write. The record operations' one conditional call
//! is the core's plan landed by the loop; the shape check here answers a batch's wire.

use ctx_storage::text::unescape;

use super::Fail;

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
