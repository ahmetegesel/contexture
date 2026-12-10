//! The landing: a plan's writes grouped by the first key segment, one batch per module in the
//! order the plan names them, each batch today's action lines and all or nothing. A storage
//! refusal stops the landing and is reported as the verb's function refusal.

use ctx_core::contract::{Function, Label, Landed, Plan, Refusal, Write, ERR_STORAGE_WRITE};
use ctx_core::text::{b64, escape, q_join};

use crate::run::Unsupported;
use crate::store::{Fail, Store};

/// One namespace's writes, in the order the plan named them.
type Batch<'a> = (Vec<u8>, Vec<&'a Write>);

/// The writes grouped by module namespace, the namespaces in the plan's first-seen order.
fn grouped(writes: &[Write]) -> Vec<Batch<'_>> {
    let mut out: Vec<Batch<'_>> = Vec::new();
    for w in writes {
        let key = match w {
            Write::Put { key, .. } | Write::Delete { key } | Write::Cond { key, .. } => key,
            Write::Promote { prefix } => prefix,
        };
        let ns = key.namespace().to_vec();
        match out.iter_mut().find(|(n, _)| *n == ns) {
            Some((_, batch)) => batch.push(w),
            None => out.push((ns, vec![w])),
        }
    }
    out
}

/// One batch's bytes in today's commit grammar: `action=put`, the escaped key, the value in base
/// 64; a delete carries no value. A conditional write and a promotion are the store contract's
/// other calls, not this lane's.
///
/// # Errors
///
/// Returns [`Unsupported`] for a write this build does not land yet.
pub fn encode(writes: &[&Write]) -> Result<Vec<u8>, Unsupported> {
    let mut batch = Vec::new();
    for w in writes {
        match w {
            Write::Put { key, value } => {
                batch.extend_from_slice(b"action=put\n");
                batch.extend_from_slice(&q_join(&[b"key=", &escape(key.as_bytes()), b"\n"]));
                batch.extend_from_slice(&q_join(&[b"value_b64=", &b64(value), b"\n"]));
            }
            Write::Delete { key } => {
                batch.extend_from_slice(b"action=delete\n");
                batch.extend_from_slice(&q_join(&[b"key=", &escape(key.as_bytes()), b"\n"]));
            }
            Write::Cond { .. } | Write::Promote { .. } => return Err(Unsupported::Write),
        }
    }
    Ok(batch)
}

/// The storage's refusal as the verb's function refusal: the driver's line without its own code,
/// under the verb's function label and the storage write class.
fn refusal(f: Function, fail: &Fail) -> Refusal {
    let prefix = b"store.batch: error: ";
    let mut msg: Vec<u8> = Vec::new();
    for line in fail.stderr.split(|&c| c == b'\n') {
        if let Some(m) = line.strip_prefix(prefix.as_slice()) {
            msg = m.to_vec();
            break;
        }
    }
    if msg.is_empty() {
        if let Some(first) = fail.stderr.split(|&c| c == b'\n').next() {
            if first.starts_with(b"driver-resolver: ") {
                msg = first.to_vec();
            }
        }
    }
    if msg.is_empty() {
        msg = b"the storage layer batch failed".to_vec();
    }
    if msg.ends_with(b")") {
        if let Some(open) = msg.iter().rposition(|&c| c == b'(') {
            if open > 1 && msg[open - 1] == b' ' && msg[open + 1..].starts_with(b"ERR_") {
                msg.truncate(open - 1);
            }
        }
    }
    Refusal::new(Label::Function(f), ERR_STORAGE_WRITE, &msg)
}

/// Land a plan's writes: one batch per module, all or nothing for each; the first refusal stops
/// the landing and reports its batch's outcome.
///
/// # Errors
///
/// Returns [`Unsupported`] for a write this build does not land.
pub fn land(store: &Store, plan: &Plan, function: Function) -> Result<Landed, Unsupported> {
    let batches = grouped(&plan.writes);
    let mut encoded: Vec<Vec<u8>> = Vec::with_capacity(batches.len());
    for (_, writes) in &batches {
        encoded.push(encode(writes)?);
    }
    for batch in encoded {
        if let Err(fail) = store.batch(&batch) {
            return Ok(Landed::NotAtAll {
                refusal: refusal(function, &fail),
            });
        }
    }
    Ok(Landed::All)
}
