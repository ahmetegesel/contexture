//! The record data program's two moved doors share one outcome mapping: the shared loop's answer
//! as the function's data-protocol bytes, or the refusal line and exit code today's record engine
//! printed. Each door keeps its own argument and payload rules; this is the one place a loop
//! outcome becomes a program answer, and every refusal line comes from the one renderer.

use std::sync::Once;

use ctx_core::contract::Refusal;
use ctx_loop::run::Outcome;
use ctx_loop::store::Fail;

use crate::refusal::{self, Form};

static TRAPS: Once = Once::new();

fn on_signal(code: i32) -> ! {
    ctx_loop::clean::clean_now();
    ctx_storage::sys::exit_now(code)
}

/// Arm the turn's cleanup for the data program, as the record engine's Work did.
pub fn arm() {
    TRAPS.call_once(|| {
        ctx_storage::registry::declare_app_handler();
        ctx_storage::sys::on_signals(on_signal);
    });
}

/// One answered function: the data protocol's bytes, and whether the storage relayed its
/// deprecated root notice.
pub struct Answered {
    pub out: Vec<u8>,
    pub warning: bool,
}

/// The loop's outcome as the function's answer or refusal.
///
/// # Errors
///
/// Returns [`Fail`] for a refusal of the core, a storage read or the turn failing, or a landing
/// the storage refused; its stderr bytes are the caller's contract.
pub fn result(outcome: Outcome, fn_name: &[u8]) -> Result<Answered, Fail> {
    match outcome {
        Outcome::Answered {
            answer, landing, ..
        } => Ok(Answered {
            out: answer.wire(),
            warning: landing.notice.is_some(),
        }),
        Outcome::Refused(r) => Err(refused(&r)),
        Outcome::LandingRefused { refusal, .. } => Err(refused(&refusal)),
        Outcome::TurnFailed(f) => Err(turn_fail(fn_name, f)),
        Outcome::Unsupported(_) | Outcome::Unanswered(_) => Err(Fail::refuse(
            fn_name,
            1,
            b"ERR_CAPABILITY_UNSUPPORTED",
            b"the shared loop left no answer for this function",
        )),
    }
}

/// A refusal's line and exit class through the one renderer, in the door's function-name form.
fn refused(r: &Refusal) -> Fail {
    Fail {
        rc: refusal::exit_class(r),
        stderr: refusal::line(r, Form::Door),
    }
}

/// A refusal a door's own check makes: the same renderer, its function-name form.
pub fn refuse(
    function: ctx_core::contract::Function,
    code: ctx_core::contract::Code,
    kind: ctx_core::contract::RefusalKind,
) -> Fail {
    refused(&Refusal::new(function, code, kind))
}

/// Today's lock_unit: the turn's failure line under the function's label, its code kept.
fn turn_fail(fn_name: &[u8], f: Fail) -> Fail {
    let msg = f.stderr.strip_prefix(b"unit: error: ").unwrap_or(&f.stderr);
    Fail {
        rc: f.rc,
        stderr: ctx_core::text::q_join(&[fn_name, b": error: ", msg]),
    }
}
