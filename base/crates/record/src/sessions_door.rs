//! The session functions' door: the record's data protocol for the unit's first write, the load
//! and its reference units, the stamp, the objective, the refs, the close, and the reopen, all
//! answered from the same pure core and shared loop as the command line. The door keeps today's
//! argument and payload reading and the answer bytes, and tells no hook because the data program
//! never did; the loop's door policy lands a caller-supplied address unchecked.

use std::collections::HashMap;

use ctx_core::contract::{Function, RefusalKind, ERR_INVALID_ARGUMENT};
use ctx_core::job::{
    Attention, Audit, Board, Bootstrap, Caller, Close, Job, ListForm, Listed, Load, LoadRefs,
    Objective, RefsTo, Repos, SetRefs, Stamp, UnitReopen, Units,
};
use ctx_core::text::q_join;
use ctx_loop::run::Loop;
use ctx_loop::store::{Fail, Store};

use crate::door;

pub use crate::door::Answered;

/// session.create's answer, or the refusal today's record engine printed.
///
/// # Errors
///
/// Returns [`Fail`] for an argument check of the door, a refusal of the core, a storage read or
/// the turn failing, or a landing the storage refused; its stderr bytes are the caller's contract.
pub fn create_call(
    store: Store,
    unit: &[u8],
    args: &[Vec<u8>],
    payload: &HashMap<Vec<u8>, Vec<u8>>,
) -> Result<Answered, Fail> {
    // today's dispatch: session.create takes no argument after the unit, which it needs
    if let Some(a) = args.first() {
        return Err(door::refuse(
            Function::SessionCreate,
            ERR_INVALID_ARGUMENT,
            RefusalKind::UnexpectedArgument {
                argument: a.clone(),
            },
        ));
    }
    if unit.is_empty() {
        return Err(door::refuse(
            Function::SessionCreate,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MissingUnit,
        ));
    }
    let job = Job::Bootstrap(Bootstrap {
        caller: Caller::default(),
        unit: unit.to_vec(),
        objective: payload.get(b"objective".as_slice()).cloned(),
        attention: Attention::Given(payload.get(b"attention".as_slice()).cloned()),
        repos: door_repos(payload),
    });
    door::arm();
    let outcome = Loop::door(store, std::process::id(), ctx_storage::LOCK_WAIT).run(&job);
    door::result(outcome, b"session.create")
}

/// Today's payload repos list left for the core to read at its point: the `repos.count` line and
/// the elements the payload holds before the first it lacks. An absent count is no list at all,
/// as today's `plist` answered it.
fn door_repos(payload: &HashMap<Vec<u8>, Vec<u8>>) -> Repos {
    let Some(count) = payload.get(b"repos.count".as_slice()).cloned() else {
        return Repos::Handed(Vec::new());
    };
    let mut items = Vec::new();
    if !count.is_empty() && count.iter().all(u8::is_ascii_digit) {
        let n: usize = String::from_utf8_lossy(&count).parse().unwrap_or(0);
        for i in 1..=n {
            let key = q_join(&[b"repos.", i.to_string().as_bytes()]);
            let Some(x) = payload.get(key.as_slice()) else {
                break;
            };
            items.push(x.clone());
        }
    }
    Repos::Listed(Listed { count, items })
}

/// session.load's answer, or the refusal today's record engine printed.
///
/// # Errors
///
/// Returns [`Fail`] for an argument check of the door, a refusal of the core, a storage read or
/// the turn failing, or a landing the storage refused; its stderr bytes are the caller's contract.
pub fn load_call(store: Store, unit: &[u8], args: &[Vec<u8>]) -> Result<Answered, Fail> {
    // today's dispatch: session.load takes no argument after the unit, one more refusing by name
    if let Some(a) = args.first() {
        return Err(door::refuse(
            Function::SessionLoad,
            ERR_INVALID_ARGUMENT,
            RefusalKind::UnexpectedArgument {
                argument: a.clone(),
            },
        ));
    }
    if unit.is_empty() {
        return Err(door::refuse(
            Function::SessionLoad,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MissingUnit,
        ));
    }
    let job = Job::Load(Load {
        caller: Caller::default(),
        unit: unit.to_vec(),
    });
    door::arm();
    let outcome = Loop::door(store, std::process::id(), ctx_storage::LOCK_WAIT).run(&job);
    door::result(outcome, b"session.load")
}

/// session.refload's answer, or the refusal today's record engine printed.
///
/// # Errors
///
/// Returns [`Fail`] for an argument check of the door, a refusal of the core, a storage read or
/// the turn failing, or a landing the storage refused; its stderr bytes are the caller's contract.
pub fn refload_call(store: Store, unit: &[u8], args: &[Vec<u8>]) -> Result<Answered, Fail> {
    // today's dispatch: session.refload takes the unit and every reference unit it names
    if unit.is_empty() {
        return Err(door::refuse(
            Function::SessionRefLoad,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MissingUnit,
        ));
    }
    let mut units = Vec::with_capacity(args.len() + 1);
    units.push(unit.to_vec());
    units.extend(args.iter().cloned());
    let job = Job::LoadRefs(LoadRefs {
        caller: Caller::default(),
        units,
    });
    door::arm();
    let outcome = Loop::door(store, std::process::id(), ctx_storage::LOCK_WAIT).run(&job);
    door::result(outcome, b"session.refload")
}

/// session.board's answer, or the refusal today's record engine printed.
///
/// # Errors
///
/// Returns [`Fail`] for an argument check of the door, a refusal of the core, a storage read or
/// the turn failing, or a landing the storage refused; its stderr bytes are the caller's contract.
pub fn board_call(store: Store, unit: &[u8], args: &[Vec<u8>]) -> Result<Answered, Fail> {
    // today's dispatch: session.board takes no argument after the unit
    if let Some(a) = args.first() {
        return Err(door::refuse(
            Function::SessionBoard,
            ERR_INVALID_ARGUMENT,
            RefusalKind::UnexpectedArgument {
                argument: a.clone(),
            },
        ));
    }
    if unit.is_empty() {
        return Err(door::refuse(
            Function::SessionBoard,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MissingUnit,
        ));
    }
    let job = Job::Board(Board {
        caller: Caller::default(),
        unit: unit.to_vec(),
    });
    door::arm();
    let outcome = Loop::door(store, std::process::id(), ctx_storage::LOCK_WAIT).run(&job);
    door::result(outcome, b"session.board")
}

/// session.audit's answer, or the refusal today's record engine printed.
///
/// # Errors
///
/// Returns [`Fail`] for an argument check of the door, a refusal of the core, a storage read or
/// the turn failing, or a landing the storage refused; its stderr bytes are the caller's contract.
pub fn audit_call(store: Store, unit: &[u8], args: &[Vec<u8>]) -> Result<Answered, Fail> {
    // today's dispatch: session.audit takes no argument after the unit
    if let Some(a) = args.first() {
        return Err(door::refuse(
            Function::SessionAudit,
            ERR_INVALID_ARGUMENT,
            RefusalKind::UnexpectedArgument {
                argument: a.clone(),
            },
        ));
    }
    if unit.is_empty() {
        return Err(door::refuse(
            Function::SessionAudit,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MissingUnit,
        ));
    }
    let job = Job::Audit(Audit {
        caller: Caller::default(),
        unit: unit.to_vec(),
    });
    door::arm();
    let outcome = Loop::door(store, std::process::id(), ctx_storage::LOCK_WAIT).run(&job);
    door::result(outcome, b"session.audit")
}

/// session.list's answer, or the refusal today's record engine printed.
///
/// # Errors
///
/// Returns [`Fail`] for an argument check of the door, a refusal of the core, a storage read or
/// the turn failing, or a landing the storage refused; its stderr bytes are the caller's contract.
pub fn list_call(store: Store, unit: &[u8], _args: &[Vec<u8>]) -> Result<Answered, Fail> {
    // today's dispatch: session.list takes no unit and no argument
    if !unit.is_empty() {
        return Err(door::refuse(
            Function::SessionList,
            ERR_INVALID_ARGUMENT,
            RefusalKind::UnexpectedArgument {
                argument: unit.to_vec(),
            },
        ));
    }
    let job = Job::Units(Units {
        caller: Caller::default(),
        form: ListForm::List,
        record: false,
    });
    door::arm();
    let outcome = Loop::door(store, std::process::id(), ctx_storage::LOCK_WAIT).run(&job);
    door::result(outcome, b"session.list")
}

/// session.active's answer, or the refusal today's record engine printed.
///
/// # Errors
///
/// Returns [`Fail`] for an argument check of the door, a refusal of the core, a storage read or
/// the turn failing, or a landing the storage refused; its stderr bytes are the caller's contract.
pub fn active_call(store: Store, unit: &[u8], args: &[Vec<u8>]) -> Result<Answered, Fail> {
    // today's dispatch: session.active takes the unit and one more argument at most
    if let Some(a) = args.first() {
        return Err(door::refuse(
            Function::SessionActive,
            ERR_INVALID_ARGUMENT,
            RefusalKind::UnexpectedArgument {
                argument: a.clone(),
            },
        ));
    }
    let form = if unit.is_empty() {
        ListForm::Active
    } else {
        ListForm::One(unit.to_vec())
    };
    let job = Job::Units(Units {
        caller: Caller::default(),
        form,
        record: false,
    });
    door::arm();
    let outcome = Loop::door(store, std::process::id(), ctx_storage::LOCK_WAIT).run(&job);
    door::result(outcome, b"session.active")
}

/// session.units' answer, or the refusal today's record engine printed.
///
/// # Errors
///
/// Returns [`Fail`] for an argument check of the door, a refusal of the core, a storage read or
/// the turn failing, or a landing the storage refused; its stderr bytes are the caller's contract.
pub fn units_call(store: Store, unit: &[u8], args: &[Vec<u8>]) -> Result<Answered, Fail> {
    // today's dispatch: session.units takes the repo in the unit slot and one more at most
    if let Some(a) = args.first() {
        return Err(door::refuse(
            Function::SessionUnits,
            ERR_INVALID_ARGUMENT,
            RefusalKind::UnexpectedArgument {
                argument: a.clone(),
            },
        ));
    }
    let job = Job::Units(Units {
        caller: Caller::default(),
        form: ListForm::Repo(unit.to_vec()),
        record: false,
    });
    door::arm();
    let outcome = Loop::door(store, std::process::id(), ctx_storage::LOCK_WAIT).run(&job);
    door::result(outcome, b"session.units")
}

/// session.refs_to's answer, or the refusal today's record engine printed.
///
/// # Errors
///
/// Returns [`Fail`] for an argument check of the door, a refusal of the core, a storage read or
/// the turn failing, or a landing the storage refused.
pub fn refs_to_call(store: Store, target: &[u8], args: &[Vec<u8>]) -> Result<Answered, Fail> {
    let job = Job::RefsTo(RefsTo {
        caller: Caller::default(),
        target: target.to_vec(),
        args: args.to_vec(),
    });
    door::arm();
    let outcome = Loop::door(store, std::process::id(), ctx_storage::LOCK_WAIT).run(&job);
    door::result(outcome, b"session.refs_to")
}

/// session.stamp's answer, or the refusal today's record engine printed.
///
/// # Errors
///
/// Returns [`Fail`] for an argument check of the door, a refusal of the core, a storage read or
/// the turn failing, or a landing the storage refused.
pub fn stamp_call(
    store: Store,
    unit: &[u8],
    args: &[Vec<u8>],
    payload: &HashMap<Vec<u8>, Vec<u8>>,
) -> Result<Answered, Fail> {
    // today's dispatch: session.stamp takes no argument after the unit
    if let Some(a) = args.first() {
        return Err(door::refuse(
            Function::SessionStamp,
            ERR_INVALID_ARGUMENT,
            RefusalKind::UnexpectedArgument {
                argument: a.clone(),
            },
        ));
    }
    if unit.is_empty() {
        return Err(door::refuse(
            Function::SessionStamp,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MissingUnit,
        ));
    }
    let job = Job::Stamp(Stamp {
        caller: Caller::default(),
        unit: unit.to_vec(),
        date: payload.get(b"date".as_slice()).cloned(),
    });
    door::arm();
    let outcome = Loop::door(store, std::process::id(), ctx_storage::LOCK_WAIT).run(&job);
    door::result(outcome, b"session.stamp")
}

/// session.objective's answer, or the refusal today's record engine printed.
///
/// # Errors
///
/// Returns [`Fail`] for an argument check of the door, a refusal of the core, a storage read or
/// the turn failing, or a landing the storage refused.
pub fn objective_call(
    store: Store,
    unit: &[u8],
    args: &[Vec<u8>],
    payload: &HashMap<Vec<u8>, Vec<u8>>,
) -> Result<Answered, Fail> {
    // today's dispatch: session.objective takes no argument after the unit
    if let Some(a) = args.first() {
        return Err(door::refuse(
            Function::SessionObjective,
            ERR_INVALID_ARGUMENT,
            RefusalKind::UnexpectedArgument {
                argument: a.clone(),
            },
        ));
    }
    if unit.is_empty() {
        return Err(door::refuse(
            Function::SessionObjective,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MissingUnit,
        ));
    }
    let job = Job::Objective(Objective {
        caller: Caller::default(),
        unit: unit.to_vec(),
        objective: payload.get(b"objective".as_slice()).cloned(),
        date: payload.get(b"date".as_slice()).cloned(),
    });
    door::arm();
    let outcome = Loop::door(store, std::process::id(), ctx_storage::LOCK_WAIT).run(&job);
    door::result(outcome, b"session.objective")
}

/// session.refs's answer, or the refusal today's record engine printed.
///
/// # Errors
///
/// Returns [`Fail`] for an argument check of the door, a refusal of the core, a storage read or
/// the turn failing, or a landing the storage refused.
pub fn refs_call(
    store: Store,
    unit: &[u8],
    args: &[Vec<u8>],
    _payload: &HashMap<Vec<u8>, Vec<u8>>,
) -> Result<Answered, Fail> {
    // today's dispatch: session.refs takes at most ninety-nine reference units
    if args.len() >= 99 {
        return Err(door::refuse(
            Function::SessionRefs,
            ERR_INVALID_ARGUMENT,
            RefusalKind::UnexpectedArgument {
                argument: args[98].clone(),
            },
        ));
    }
    if unit.is_empty() {
        return Err(door::refuse(
            Function::SessionRefs,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MissingUnit,
        ));
    }
    let job = Job::Refs(SetRefs {
        caller: Caller::default(),
        unit: unit.to_vec(),
        units: args.to_vec(),
    });
    door::arm();
    let outcome = Loop::door(store, std::process::id(), ctx_storage::LOCK_WAIT).run(&job);
    door::result(outcome, b"session.refs")
}

/// session.close's answer, or the refusal today's record engine printed.
///
/// # Errors
///
/// Returns [`Fail`] for an argument check of the door, a refusal of the core, a storage read or
/// the turn failing, or a landing the storage refused.
pub fn close_call(
    store: Store,
    unit: &[u8],
    args: &[Vec<u8>],
    _payload: &HashMap<Vec<u8>, Vec<u8>>,
) -> Result<Answered, Fail> {
    // today's dispatch: session.close takes no argument after the unit
    if let Some(a) = args.first() {
        return Err(door::refuse(
            Function::SessionClose,
            ERR_INVALID_ARGUMENT,
            RefusalKind::UnexpectedArgument {
                argument: a.clone(),
            },
        ));
    }
    if unit.is_empty() {
        return Err(door::refuse(
            Function::SessionClose,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MissingUnit,
        ));
    }
    let job = Job::Close(Close {
        caller: Caller::default(),
        unit: unit.to_vec(),
    });
    door::arm();
    let outcome = Loop::door(store, std::process::id(), ctx_storage::LOCK_WAIT).run(&job);
    door::result(outcome, b"session.close")
}

/// session.reopen's answer, or the refusal today's record engine printed.
///
/// # Errors
///
/// Returns [`Fail`] for an argument check of the door, a refusal of the core, a storage read or
/// the turn failing, or a landing the storage refused.
pub fn reopen_call(
    store: Store,
    unit: &[u8],
    args: &[Vec<u8>],
    _payload: &HashMap<Vec<u8>, Vec<u8>>,
) -> Result<Answered, Fail> {
    // today's dispatch: session.reopen takes no argument after the unit
    if let Some(a) = args.first() {
        return Err(door::refuse(
            Function::SessionReopen,
            ERR_INVALID_ARGUMENT,
            RefusalKind::UnexpectedArgument {
                argument: a.clone(),
            },
        ));
    }
    if unit.is_empty() {
        return Err(door::refuse(
            Function::SessionReopen,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MissingUnit,
        ));
    }
    let job = Job::UnitReopen(UnitReopen {
        caller: Caller::default(),
        unit: unit.to_vec(),
    });
    door::arm();
    let outcome = Loop::door(store, std::process::id(), ctx_storage::LOCK_WAIT).run(&job);
    door::result(outcome, b"session.reopen")
}
