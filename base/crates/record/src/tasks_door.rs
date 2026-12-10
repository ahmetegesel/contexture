//! The eight task functions' door: the record's data protocol for them, answered from the same
//! pure core and shared loop as the command line. The door keeps today's argument checks, payload
//! reading, answer bytes, and refusals; a module's own data program lands a caller-supplied
//! address unchecked and tells no hook, as the record engine did before the loop existed.

use std::collections::HashMap;
use std::sync::Once;

use ctx_core::job::{Add, Complete, Drop, Job, List, Move, Show, Update};
use ctx_core::text::q_join;
use ctx_loop::run::{Loop, Outcome};
use ctx_loop::store::{Fail, Store};

static TRAPS: Once = Once::new();

fn on_signal(code: i32) -> ! {
    ctx_loop::clean::clean_now();
    ctx_storage::sys::exit_now(code)
}

/// Arm the turn's cleanup for the data program, as the record engine's Work did.
fn arm() {
    TRAPS.call_once(|| ctx_storage::sys::on_signals(on_signal));
}

/// One answered task function: the data protocol's bytes, and whether the storage relayed its
/// deprecated root notice.
pub struct Answered {
    pub out: Vec<u8>,
    pub warning: bool,
}

fn refuse(label: &[u8], code: &[u8], msg: &[u8]) -> Fail {
    Fail::refuse(label, 1, code, msg)
}

/// The eight task functions' answer, or the refusal today's record engine printed.
///
/// # Errors
///
/// Returns [`Fail`] for an argument or payload check of the door, a refusal of the core, a
/// storage read or the turn failing, or a landing the storage refused; its stderr bytes are the
/// caller's contract.
pub fn task_call(
    store: Store,
    fn_name: &[u8],
    unit: &[u8],
    args: &[Vec<u8>],
    payload: &HashMap<Vec<u8>, Vec<u8>>,
) -> Result<Answered, Fail> {
    argument_checks(fn_name, unit, args)?;
    let job = job(fn_name, unit, args, payload)?;
    arm();
    let outcome = Loop::door(store, std::process::id()).run(&job);
    match outcome {
        Outcome::Answered {
            answer, landing, ..
        } => Ok(Answered {
            out: answer.wire(),
            warning: landing.notice.is_some(),
        }),
        Outcome::Refused(r) => Err(Fail {
            rc: code_class(r.code.as_bytes()),
            stderr: q_join(&[
                &r.label.bytes(),
                b": error: ",
                &r.reason,
                b" (",
                r.code.as_bytes(),
                b")\n",
            ]),
        }),
        Outcome::LandingRefused { refusal, .. } => Err(Fail {
            rc: landing_class(&refusal.reason),
            stderr: q_join(&[&refusal.label.bytes(), b": error: ", &refusal.reason, b"\n"]),
        }),
        Outcome::FetchFailed(f) => Err(store_fail(
            fn_name,
            f,
            b"store.get",
            b"the storage layer read failed (ERR_STORAGE_READ)",
        )),
        Outcome::TurnFailed(f) => Err(turn_fail(fn_name, f)),
        Outcome::Unsupported(_) | Outcome::Unanswered(_) => Err(refuse(
            fn_name,
            b"ERR_CAPABILITY_UNSUPPORTED",
            b"the shared loop left no answer for this function",
        )),
    }
}

/// Today's dispatch checks for the eight: at most one argument, the unit present, its one
/// argument present.
fn argument_checks(fn_name: &[u8], unit: &[u8], args: &[Vec<u8>]) -> Result<(), Fail> {
    if args.len() >= 2 {
        return Err(refuse(
            fn_name,
            b"ERR_INVALID_ARGUMENT",
            &q_join(&[b"unexpected argument '", &args[1], b"'"]),
        ));
    }
    if unit.is_empty() {
        return Err(refuse(
            fn_name,
            b"ERR_INVALID_ARGUMENT",
            b"missing the unit",
        ));
    }
    if args.first().is_none_or(|a| a.is_empty()) {
        return Err(refuse(
            fn_name,
            b"ERR_INVALID_ARGUMENT",
            b"missing the task slug",
        ));
    }
    Ok(())
}

/// The job a function's arguments and payload name.
fn job(
    fn_name: &[u8],
    unit: &[u8],
    args: &[Vec<u8>],
    payload: &HashMap<Vec<u8>, Vec<u8>>,
) -> Result<Job, Fail> {
    let slug = args.first().cloned().unwrap_or_default();
    Ok(match fn_name {
        b"task.add" => Job::Add(Add {
            unit: unit.to_vec(),
            slug,
            objective: payload.get(b"objective".as_slice()).cloned(),
            description: payload.get(b"desc".as_slice()).cloned(),
            criteria: payload.get(b"criteria".as_slice()).cloned(),
            details: payload.get(b"details".as_slice()).cloned(),
            refs: door_list(payload, b"refs", fn_name)?,
        }),
        b"task.update" => Job::Update(Update {
            unit: unit.to_vec(),
            slug,
            objective: payload.get(b"objective".as_slice()).cloned(),
            description: payload.get(b"desc".as_slice()).cloned(),
            criteria: payload.get(b"criteria".as_slice()).cloned(),
            details: payload.get(b"details".as_slice()).cloned(),
            refs: door_list(payload, b"refs", fn_name)?,
        }),
        b"task.start" => Job::Start(Move {
            unit: unit.to_vec(),
            slug,
        }),
        b"task.reopen" => Job::Reopen(Move {
            unit: unit.to_vec(),
            slug,
        }),
        b"task.complete" => Job::Complete(Complete {
            unit: unit.to_vec(),
            slug,
            evidence: payload.get(b"evidence".as_slice()).cloned(),
            date: payload.get(b"date".as_slice()).cloned(),
        }),
        b"task.drop" => Job::Drop(Drop {
            unit: unit.to_vec(),
            slug,
            reason: payload.get(b"reason".as_slice()).cloned(),
            date: payload.get(b"date".as_slice()).cloned(),
        }),
        b"task.list" => Job::List(List {
            unit: unit.to_vec(),
            status: slug,
        }),
        _ => Job::Show(Show {
            unit: unit.to_vec(),
            slug,
        }),
    })
}

/// Today's payload list: `<key>.count` and its elements, a malformed count or a missing element
/// refused under the function's label.
fn door_list(
    payload: &HashMap<Vec<u8>, Vec<u8>>,
    key: &[u8],
    fn_name: &[u8],
) -> Result<Option<Vec<Vec<u8>>>, Fail> {
    let Some(c) = payload.get(q_join(&[key, b".count"]).as_slice()) else {
        return Ok(None);
    };
    if c.is_empty() || !c.iter().all(u8::is_ascii_digit) {
        return Err(refuse(
            fn_name,
            b"ERR_INVALID_ARGUMENT",
            &q_join(&[b"malformed list count ", key, b".count"]),
        ));
    }
    let n: usize = String::from_utf8_lossy(c).parse().unwrap_or(0);
    let mut v = Vec::new();
    for i in 1..=n {
        match payload.get(q_join(&[key, b".", i.to_string().as_bytes()]).as_slice()) {
            Some(x) => v.push(x.clone()),
            None => {
                return Err(refuse(
                    fn_name,
                    b"ERR_INVALID_ARGUMENT",
                    &q_join(&[
                        b"the list ",
                        key,
                        b" lacks element ",
                        i.to_string().as_bytes(),
                    ]),
                ))
            }
        }
    }
    Ok(Some(v))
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
/// fallback, under the function's label.
fn store_fail(fn_name: &[u8], f: Fail, store_fn: &[u8], fallback: &[u8]) -> Fail {
    let mut msg: Vec<u8> = Vec::new();
    let prefix = q_join(&[store_fn, b": error: "]);
    for line in f.stderr.split(|&c| c == b'\n') {
        if let Some(m) = line.strip_prefix(prefix.as_slice()) {
            msg = m.to_vec();
            break;
        }
    }
    if msg.is_empty() {
        if let Some(first) = f.stderr.split(|&c| c == b'\n').next() {
            if first.starts_with(b"driver-resolver: ") {
                msg = first.to_vec();
            }
        }
    }
    if msg.is_empty() {
        msg = fallback.to_vec();
    }
    Fail {
        rc: f.rc,
        stderr: q_join(&[fn_name, b": error: ", &msg, b"\n"]),
    }
}

/// Today's lock_unit: the turn's failure line under the function's label, its code kept.
fn turn_fail(fn_name: &[u8], f: Fail) -> Fail {
    let msg = f.stderr.strip_prefix(b"unit: error: ").unwrap_or(&f.stderr);
    Fail {
        rc: f.rc,
        stderr: q_join(&[fn_name, b": error: ", msg]),
    }
}

/// Whether a name is one of the eight functions this door answers.
pub fn is_task(f: &[u8]) -> bool {
    matches!(
        f,
        b"task.add"
            | b"task.update"
            | b"task.start"
            | b"task.complete"
            | b"task.reopen"
            | b"task.drop"
            | b"task.list"
            | b"task.get"
    )
}

#[cfg(test)]
mod tests {
    use super::{landing_class, store_fail};
    use ctx_loop::store::Fail;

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
        let f = Fail {
            rc: 2,
            stderr: b"store.get: error: cannot read key 'u/state' (ERR_STORAGE_READ)\n".to_vec(),
        };
        let out = store_fail(
            b"task.add",
            f,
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
