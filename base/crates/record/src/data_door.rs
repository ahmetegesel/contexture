//! The private doorway's plain data operations through the pure core and the shared loop: the
//! doorway opens the store of the caller's namespace and runs the job under the door's policy,
//! and the storage's own refusal line travels back byte for byte, as the doorway always printed
//! it. The app makes the answer's bytes and its exit code; this module is the door's one run.

use ctx_core::contract::{Answer, Function, Refusal, RefusalKind};
use ctx_loop::run::{Loop, Outcome};
use ctx_loop::store::{Fail, Store};

use crate::refusal;

/// One answered data operation: the core's answer as data, its text the app's.
pub struct Done {
    pub answer: Answer,
}

/// Carry one data job through the loop under the door's policy; the private record-write and the
/// migrated record landing jobs run under the checked, no-hooks record door with the drawer's
/// ctx binary.
///
/// # Errors
///
/// Returns [`Fail`] for a refusal of the core, a storage read or the turn failing, or a landing
/// the storage refused; a storage refusal keeps its own line and its own exit code.
pub fn run(store: Store, who: u32, bin: &[u8], job: &ctx_core::job::Job) -> Result<Done, Fail> {
    let run = if matches!(
        job.function(),
        Function::RecordWrite | Function::RecordMigrate
    ) {
        Loop::record_door(store, who, bin.to_vec(), ctx_storage::LOCK_WAIT)
    } else {
        Loop::door(store, who, ctx_storage::LOCK_WAIT)
    };
    match run.run(job) {
        Outcome::Answered { answer, .. } => Ok(Done { answer }),
        Outcome::Refused(r) => Err(verbatim(&r)),
        Outcome::LandingRefused { refusal, .. } => Err(verbatim(&refusal)),
        Outcome::TurnFailed(f) => Err(f),
        Outcome::Unsupported(_) | Outcome::Unanswered(_) => Err(Fail::refuse(
            job.function().name(),
            2,
            b"ERR_CAPABILITY_UNSUPPORTED",
            b"the shared loop left no answer for this function",
        )),
    }
}

/// Land one upgrade hook's wire list as migrated records in `namespace` under the record door's
/// policy (references checked through the drawer's ctx binary, no hook told), through a store
/// handle the caller already froze with [`Store::with_freeze`]: the freeze token reaches the
/// resolver child alone. The caller answers a record-verb answer whose `out` holds one JSON line
/// per item in request order (`key`, `state` created or unchanged, `version` one, `fingerprint`,
/// and an empty `trace`); a refusal comes back as [`Fail`] with its code class and its one line.
///
/// # Errors
///
/// Returns [`Fail`] as [`run`] does: a core refusal, a read or turn failure, or a landing the
/// storage refused.
pub fn migrate(
    store: Store,
    who: u32,
    bin: &[u8],
    namespace: &[u8],
    wire: Vec<u8>,
) -> Result<Done, Fail> {
    let job = ctx_core::job::Job::Data(ctx_core::job::DataJob {
        caller: ctx_core::job::Caller::module(namespace.to_vec()),
        namespace: namespace.to_vec(),
        op: ctx_core::job::DataOp::RecordMigrate { wire },
    });
    run(store, who, bin, &job)
}

/// A refusal whose sentence the storage wrote: its own line, its own exit code. A refusal the core
/// made renders through the one renderer, in the door's function-name form.
fn verbatim(r: &Refusal) -> Fail {
    match &r.kind {
        RefusalKind::ReadFailed { code, line, .. } => Fail {
            rc: *code,
            stderr: line.clone(),
        },
        RefusalKind::LandingFailed { line } => Fail {
            rc: refusal::exit_class(r),
            stderr: line.clone(),
        },
        _ => Fail {
            rc: refusal::exit_class(r),
            stderr: refusal::line(r, refusal::Form::Door),
        },
    }
}
