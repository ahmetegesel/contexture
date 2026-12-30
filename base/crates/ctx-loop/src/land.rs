//! The landing: a plan's writes as the module's one batch, in the plan's order, today's action
//! lines, all or nothing. The guard refuses a plan writing outside the job's turn set before
//! anything lands; a storage refusal stops the landing, lands none of the batch, and is reported
//! as the verb's function refusal.

use ctx_core::contract::{
    Function, Landed, Plan, Refusal, RefusalKind, TurnSet, Write, ERR_CAPABILITY_UNSUPPORTED,
    ERR_STORAGE_WRITE,
};
use ctx_core::text::{b64, escape, q_join};

use crate::run::Unsupported;
use crate::store::{Fail, Store};

/// Why a plan did not reach the storage: a write this build does not land, a write outside the
/// units whose turn the job named (the loop refuses it before anything lands), or a workspace
/// file the writer could not put in place.
#[derive(Debug)]
pub enum Stopped {
    Unsupported(Unsupported),
    OutOfTurn(Box<Refusal>),
    Failed(Fail),
}

/// One batch's bytes in today's commit grammar: `action=put`, the escaped key, the value in base
/// 64; a delete carries no value. A conditional put or delete carries its `if-match=` line
/// (`absent` or the fingerprint it must stand at). A promotion and the doorway's whole-call
/// writes are the store contract's other calls, not this lane's.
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
            Write::PutIf { key, value, expect } => {
                batch.extend_from_slice(b"action=put\n");
                batch.extend_from_slice(&q_join(&[b"key=", &escape(key.as_bytes()), b"\n"]));
                batch.extend_from_slice(&q_join(&[b"value_b64=", &b64(value), b"\n"]));
                batch.extend_from_slice(&q_join(&[b"if-match=", expect.as_bytes(), b"\n"]));
            }
            Write::DeleteIf { key, expect } => {
                batch.extend_from_slice(b"action=delete\n");
                batch.extend_from_slice(&q_join(&[b"key=", &escape(key.as_bytes()), b"\n"]));
                batch.extend_from_slice(&q_join(&[b"if-match=", expect.as_bytes(), b"\n"]));
            }
            Write::Cond { .. }
            | Write::Promote { .. }
            | Write::Batch { .. }
            | Write::File { .. } => return Err(Unsupported::Write),
        }
    }
    Ok(batch)
}

/// The storage's refusal as the verb's function refusal: the driver's whole line, byte for byte,
/// travels as a value and the renderer makes today's body from it; the refusal's own code stays
/// the storage write class, and the renderer settles the exit class from the driver's code in the
/// line.
fn refusal(f: Function, fail: &Fail) -> Refusal {
    Refusal::new(
        f,
        ERR_STORAGE_WRITE,
        RefusalKind::LandingFailed {
            line: fail.stderr.clone(),
        },
    )
}

/// The guard: a unit set's every write must lie under a unit whose turn the job named, or be a
/// well-formed reserved trace key `_trace/<record-name>/<version|removed>` whose record name
/// starts with that unit; a namespace set's writes all lie in the store handle's one namespace,
/// so the guard checks the handle answers for the namespace the job named. A plan cannot widen
/// either set. The loop refuses the whole plan before anything lands.
/// The plan's writes outside the set its job named: the loop's refusal before anything lands.
fn out_of_turn(function: Function, key: Vec<u8>) -> Refusal {
    Refusal::new(
        function,
        ERR_CAPABILITY_UNSUPPORTED,
        RefusalKind::OutOfTurn { key },
    )
}

/// The unit a reserved trace key belongs to: for `_trace/<record-name>/<version|removed>`, the
/// first segment of the record name after `_trace`. A declaration trace (`_trace/_decl/...`) is
/// module-scoped and belongs to no unit, and any key outside the trace shape names none.
fn trace_owner(key: &[u8]) -> Option<&[u8]> {
    let rest = key.strip_prefix(b"_trace/")?;
    let slash = rest.iter().position(|&c| c == b'/')?;
    let owner = &rest[..slash];
    let remainder = &rest[slash + 1..];
    if owner.is_empty()
        || owner == b"_decl"
        || owner == b"_trace"
        || remainder.is_empty()
        || remainder.ends_with(b"/")
    {
        return None;
    }
    let leaf = remainder.rsplit(|&c| c == b'/').next().unwrap_or(remainder);
    let leaf_ok =
        leaf == b"removed" || (!leaf.is_empty() && leaf.iter().all(|c| c.is_ascii_digit()));
    leaf_ok.then_some(owner)
}

/// The unit whose turn a key needs under a unit set, or `None` when no unit turn admits it:
/// declarations are module-scoped, so a unit turn refuses every `_decl/` key and its trace.
fn unit_owner(key: &[u8]) -> Option<&[u8]> {
    if key == b"_decl" || key.starts_with(b"_decl/") {
        return None;
    }
    if key == b"_trace" {
        return None;
    }
    if key.starts_with(b"_trace/") {
        return trace_owner(key);
    }
    let first = key
        .iter()
        .position(|&c| c == b'/')
        .map_or(key, |i| &key[..i]);
    Some(first)
}

fn guard(plan: &Plan, set: &TurnSet, store: &Store, function: Function) -> Option<Refusal> {
    match set {
        TurnSet::Units(units) => {
            for w in &plan.writes {
                let key = match w {
                    Write::Put { key, .. }
                    | Write::Delete { key }
                    | Write::PutIf { key, .. }
                    | Write::DeleteIf { key, .. }
                    | Write::Cond { key, .. } => key,
                    Write::Promote { prefix } => prefix,
                    // a workspace file is not a unit's, and the wire's keys are the driver's to
                    // read: no unit set can guard either
                    Write::File { path, .. } => return Some(out_of_turn(function, path.clone())),
                    Write::Batch { .. } => return Some(out_of_turn(function, Vec::new())),
                };
                let bytes = key.as_bytes();
                let admitted = unit_owner(bytes)
                    .is_some_and(|unit| units.iter().any(|u| u.as_bytes() == unit));
                if !admitted {
                    return Some(out_of_turn(function, bytes.to_vec()));
                }
            }
            None
        }
        TurnSet::Namespace(namespace) | TurnSet::Door(namespace) => {
            if let Some(Write::File { path, .. }) =
                plan.writes.iter().find(|w| matches!(w, Write::File { .. }))
            {
                return Some(out_of_turn(function, path.clone()));
            }
            if namespace.as_slice() == store.ns.as_slice() {
                return None;
            }
            Some(Refusal::new(
                function,
                ERR_CAPABILITY_UNSUPPORTED,
                RefusalKind::OutOfNamespace {
                    namespace: store.ns.clone(),
                },
            ))
        }
        TurnSet::File(path) => {
            for w in &plan.writes {
                let stray = match w {
                    Write::File { path: p, .. } if p == path => None,
                    Write::File { path: p, .. } => Some(p.clone()),
                    Write::Put { key, .. }
                    | Write::Delete { key }
                    | Write::PutIf { key, .. }
                    | Write::DeleteIf { key, .. }
                    | Write::Cond { key, .. } => Some(key.as_bytes().to_vec()),
                    Write::Promote { prefix } => Some(prefix.as_bytes().to_vec()),
                    Write::Batch { .. } => Some(Vec::new()),
                };
                if let Some(key) = stray {
                    return Some(out_of_turn(function, key));
                }
            }
            None
        }
    }
}

/// Land a plan's writes: the module's one batch, in the plan's order, all or nothing; or the one
/// workspace file's whole text through its locked writer, the turn already holding the lock. The
/// store names one namespace, so the plan's keys land together however many units they name, each
/// within the job's turn set; a refusal lands none of them and reports its one batch's outcome.
///
/// # Errors
///
/// Returns [`Stopped`] for a write outside the turn set, a write this build does not land, or a
/// workspace file the writer could not put in place.
pub fn land(
    store: &Store,
    plan: &Plan,
    function: Function,
    set: &TurnSet,
    who: u32,
) -> Result<Landed, Stopped> {
    if let Some(refusal) = guard(plan, set, store, function) {
        return Err(Stopped::OutOfTurn(Box::new(refusal)));
    }
    let writes: Vec<&Write> = plan.writes.iter().collect();
    // a workspace file's own writer: the stage beside it and the rename, under the turn's lock
    if let [Write::File { path, text }] = writes.as_slice() {
        return match crate::file::write(store.root(), path, text, who) {
            Ok(()) => Ok(Landed::All),
            Err(f) => Err(Stopped::Failed(f)),
        };
    }
    // the shared logic's conditional record path: a plan carrying conditional puts or deletes
    // lands as the record path's one batch, so storage's reserved areas are admitted for it
    let conditional = plan
        .writes
        .iter()
        .any(|w| matches!(w, Write::PutIf { .. } | Write::DeleteIf { .. }));
    // the doorway's two whole-call writes: the driver's own batch wire, and one conditional write
    // as the single call the doorway promises, each landed as itself and nothing else beside it
    let result = match writes.as_slice() {
        _ if conditional => {
            let batch = encode(&writes).map_err(Stopped::Unsupported)?;
            store.record_batch(&batch)
        }
        [Write::Batch { wire }] => store.batch(wire),
        [Write::Cond {
            key,
            expect,
            op,
            value,
        }] => store.cond(op.as_bytes(), key.as_bytes(), expect.as_bytes(), value),
        _ => {
            let batch = encode(&writes).map_err(Stopped::Unsupported)?;
            if batch.is_empty() {
                return Ok(Landed::All);
            }
            store.batch(&batch)
        }
    };
    match result {
        Ok(()) => Ok(Landed::All),
        Err(fail) => Ok(Landed::NotAtAll {
            refusal: refusal(function, &fail),
        }),
    }
}
