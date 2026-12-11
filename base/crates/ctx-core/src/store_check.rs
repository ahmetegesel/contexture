//! ctx store check's two sweep forms: the leftovers probe and the sweep are the plan's one upkeep
//! call, carried after the landing and read back as the answer. A failed upkeep is answered as the
//! storage's refusal, its call, exit code, and line carried as values; the app renders today's
//! line. Nothing here reads a file, the clock, the environment, or a stream, and nothing starts a
//! program.

use crate::contract::{
    Answer, Data, Decision, Function, Landing, Plan, ReadCall, ReadFailed, Refusal, StoreCheckForm,
    Upkeep,
};
use crate::job::StoreCheck;

/// The form's upkeep call: the probe, or the sweep with the flags the app handed in today's order.
fn upkeep(form: StoreCheckForm, args: &[Vec<u8>]) -> Upkeep {
    match form {
        StoreCheckForm::Leftovers => Upkeep::Leftovers,
        StoreCheckForm::Sweep => Upkeep::Sweep {
            args: args.to_vec(),
        },
    }
}

/// The failed upkeep's call, whose word the renderer drops from the storage's line.
fn call(form: StoreCheckForm) -> ReadCall {
    match form {
        StoreCheckForm::Leftovers => ReadCall::Leftovers,
        StoreCheckForm::Sweep => ReadCall::Sweep,
    }
}

/// ctx store check's decision: no write and one upkeep call, each form at its place.
pub fn decide_store_check(job: &StoreCheck, _data: &Data) -> Decision {
    Decision::Planned(Plan {
        writes: Vec::new(),
        upkeep: Some(upkeep(job.form, &job.sweep_args)),
        hooks: Vec::new(),
    })
}

/// The answer after the landing: the upkeep's answer as the app's bytes, or the storage's refusal
/// of the upkeep as the values the one renderer makes today's line of.
pub fn answer_store_check(
    job: &StoreCheck,
    _data: &Data,
    _plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let upkeep = landing.upkeep.as_ref()?;
    if upkeep.ok {
        return Some(Answer::Checked {
            form: job.form,
            upkeep: upkeep.clone(),
        });
    }
    Some(Answer::UpkeepRefused {
        refusal: Refusal::unreadable(
            Function::StoreCheck,
            call(job.form),
            ReadFailed {
                code: upkeep.code,
                line: upkeep.answer.clone(),
            },
        ),
    })
}
