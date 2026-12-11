//! The record data program's two moved doors share one outcome mapping: the shared loop's answer
//! as the function's data-protocol bytes, or the refusal line and exit code today's record engine
//! printed. Each door keeps its own argument and payload rules; this is the one place a loop
//! outcome becomes a program answer.

use std::sync::Once;

use ctx_loop::run::Outcome;
use ctx_loop::store::Fail;

static TRAPS: Once = Once::new();

fn on_signal(code: i32) -> ! {
    ctx_loop::clean::clean_now();
    ctx_storage::sys::exit_now(code)
}

/// Arm the turn's cleanup for the data program, as the record engine's Work did.
pub fn arm() {
    TRAPS.call_once(|| ctx_storage::sys::on_signals(on_signal));
}

/// One answered function: the data protocol's bytes, and whether the storage relayed its
/// deprecated root notice.
pub struct Answered {
    pub out: Vec<u8>,
    pub warning: bool,
}

/// The loop's outcome as the function's answer or refusal; [`read_fn`] and [`read_fallback`] name
/// the read call today's store_fail read the driver's message from.
///
/// # Errors
///
/// Returns [`Fail`] for a refusal of the core, a storage read or the turn failing, or a landing
/// the storage refused; its stderr bytes are the caller's contract.
pub fn result(
    outcome: Outcome,
    fn_name: &[u8],
    read_fn: &[u8],
    read_fallback: &[u8],
) -> Result<Answered, Fail> {
    match outcome {
        Outcome::Answered {
            answer, landing, ..
        } => Ok(Answered {
            out: answer.wire(),
            warning: landing.notice.is_some(),
        }),
        Outcome::Refused(r) => match &r.read {
            Some(f) => Err(store_fail(fn_name, f.code, &f.line, read_fn, read_fallback)),
            None => Err(Fail {
                rc: code_class(r.code.as_bytes()),
                stderr: ctx_core::text::q_join(&[
                    &r.label.bytes(),
                    b": error: ",
                    &r.reason,
                    b" (",
                    r.code.as_bytes(),
                    b")\n",
                ]),
            }),
        },
        Outcome::LandingRefused { refusal, .. } => Err(Fail {
            rc: landing_class(&refusal.reason),
            stderr: ctx_core::text::q_join(&[
                &refusal.label.bytes(),
                b": error: ",
                &refusal.reason,
                b"\n",
            ]),
        }),
        Outcome::TurnFailed(f) => Err(turn_fail(fn_name, f)),
        Outcome::Unsupported(_) | Outcome::Unanswered(_) => Err(Fail::refuse(
            fn_name,
            1,
            b"ERR_CAPABILITY_UNSUPPORTED",
            b"the shared loop left no answer for this function",
        )),
    }
}

/// The exit class a code names: the storage, driver, and capability failures are 2, the rest 1.
fn code_class(code: &[u8]) -> i32 {
    if code.starts_with(b"ERR_STORAGE_")
        || code.starts_with(b"ERR_DRIVER_")
        || code.starts_with(b"ERR_CAPABILITY_")
    {
        2
    } else {
        1
    }
}

/// The exit class of a landing refusal: the driver's own trailing code when its message carries
/// one, else the storage write class.
fn landing_class(msg: &[u8]) -> i32 {
    let Some(body) = msg.strip_suffix(b")") else {
        return 2;
    };
    let Some(open) = body.iter().rposition(|&c| c == b'(') else {
        return 2;
    };
    if open > 0 && body[open - 1] == b' ' && body[open + 1..].starts_with(b"ERR_") {
        code_class(&body[open + 1..])
    } else {
        2
    }
}

/// Today's store_fail: the store call's own message, the driver resolver's line, or the fixed
/// fallback, under the function's label, with the storage's own exit code.
fn store_fail(fn_name: &[u8], rc: i32, stderr: &[u8], store_fn: &[u8], fallback: &[u8]) -> Fail {
    let mut msg: Vec<u8> = Vec::new();
    let prefix = ctx_core::text::q_join(&[store_fn, b": error: "]);
    for line in stderr.split(|&c| c == b'\n') {
        if let Some(m) = line.strip_prefix(prefix.as_slice()) {
            msg = m.to_vec();
            break;
        }
    }
    if msg.is_empty() {
        if let Some(first) = stderr.split(|&c| c == b'\n').next() {
            if first.starts_with(b"driver-resolver: ") {
                msg = first.to_vec();
            }
        }
    }
    if msg.is_empty() {
        msg = fallback.to_vec();
    }
    Fail {
        rc,
        stderr: ctx_core::text::q_join(&[fn_name, b": error: ", &msg, b"\n"]),
    }
}

/// Today's lock_unit: the turn's failure line under the function's label, its code kept.
fn turn_fail(fn_name: &[u8], f: Fail) -> Fail {
    let msg = f.stderr.strip_prefix(b"unit: error: ").unwrap_or(&f.stderr);
    Fail {
        rc: f.rc,
        stderr: ctx_core::text::q_join(&[fn_name, b": error: ", msg]),
    }
}

#[cfg(test)]
mod tests {
    use super::{landing_class, store_fail};

    #[test]
    fn a_landing_refusal_reads_the_drivers_code_class() {
        assert_eq!(landing_class(b"the key is bad (ERR_INVALID_ARGUMENT)"), 1);
        assert_eq!(landing_class(b"held (ERR_STORAGE_LOCKED)"), 2);
        assert_eq!(
            landing_class(b"the storage layer batch failed (ERR_STORAGE_WRITE)"),
            2
        );
        assert_eq!(landing_class(b"driver-resolver: gone"), 2);
    }

    #[test]
    fn a_store_failure_takes_the_calls_message_under_the_function() {
        let line = b"store.get: error: cannot read key 'u/state' (ERR_STORAGE_READ)\n";
        let out = store_fail(
            b"task.add",
            2,
            line,
            b"store.get",
            b"the storage layer read failed (ERR_STORAGE_READ)",
        );
        assert_eq!(out.rc, 2);
        assert_eq!(
            out.stderr,
            b"task.add: error: cannot read key 'u/state' (ERR_STORAGE_READ)\n"
        );
    }
}
