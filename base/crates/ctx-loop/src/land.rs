//! The landing: a plan's writes as the module's one batch, in the plan's order, today's action
//! lines, all or nothing. The guard refuses a plan writing outside the job's turn set before
//! anything lands; a storage refusal stops the landing, lands none of the batch, and is reported
//! as the verb's function refusal.

use ctx_core::contract::{
    Function, Label, Landed, Plan, Refusal, Unit, Write, ERR_CAPABILITY_UNSUPPORTED,
    ERR_STORAGE_WRITE,
};
use ctx_core::text::{b64, escape, q_join};

use crate::run::Unsupported;
use crate::store::{Fail, Store};

/// Why a plan did not reach the storage: a write this build does not land, or a write outside the
/// units whose turn the job named. The loop refuses the second before anything lands.
#[derive(Debug)]
pub enum Stopped {
    Unsupported(Unsupported),
    OutOfTurn(Refusal),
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

/// The storage's refusal as the verb's function refusal: the driver's line exactly as today's
/// `store_fail` printed it, its own trailing code included, under the verb's function label; the
/// refusal's own code stays the storage write class, and the app settles the exit class from the
/// driver's code in the message.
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
        msg = b"the storage layer batch failed (ERR_STORAGE_WRITE)".to_vec();
    }
    Refusal::new(Label::Function(f), ERR_STORAGE_WRITE, &msg)
}

/// The guard: every write's key must lie under a unit whose turn the job named, or the loop
/// refuses the whole plan before anything lands. The key's first segment is the unit for the
/// record's keys.
fn guard(plan: &Plan, set: &[Unit], function: Function) -> Option<Refusal> {
    for w in &plan.writes {
        let key = match w {
            Write::Put { key, .. } | Write::Delete { key } | Write::Cond { key, .. } => key,
            Write::Promote { prefix } => prefix,
        };
        let unit = key.first_segment();
        if !set.iter().any(|u| u.as_bytes() == unit) {
            return Some(Refusal::new(
                Label::Function(function),
                ERR_CAPABILITY_UNSUPPORTED,
                &q_join(&[
                    b"the plan writes '",
                    key.as_bytes(),
                    b"' outside the units whose turn the job named",
                ]),
            ));
        }
    }
    None
}

/// Land a plan's writes: the module's one batch, in the plan's order, all or nothing. The store
/// names one namespace, so the plan's keys land together however many units they name, each
/// within the job's turn set; a refusal lands none of them and reports its one batch's outcome.
///
/// # Errors
///
/// Returns [`Stopped`] for a write outside the turn set or a write this build does not land.
pub fn land(
    store: &Store,
    plan: &Plan,
    function: Function,
    set: &[Unit],
) -> Result<Landed, Stopped> {
    if let Some(refusal) = guard(plan, set, function) {
        return Err(Stopped::OutOfTurn(refusal));
    }
    let writes: Vec<&Write> = plan.writes.iter().collect();
    let batch = encode(&writes).map_err(Stopped::Unsupported)?;
    if batch.is_empty() {
        return Ok(Landed::All);
    }
    match store.batch(&batch) {
        Ok(()) => Ok(Landed::All),
        Err(fail) => Ok(Landed::NotAtAll {
            refusal: refusal(function, &fail),
        }),
    }
}
