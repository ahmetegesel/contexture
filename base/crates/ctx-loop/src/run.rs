//! The run: one job through the loop. It takes the turn for a write, starts with no data, calls
//! the job's decision, fetches what it lacks and calls it again from the top, takes the turn the
//! plan names, lands the plan's writes, gives the turn back, tells the hooks, and answers from
//! the landed plan. Nothing here prints, chooses an exit code, or tells a hook it did not land.

use ctx_core::contract::{
    ident_valid, Answer, Data, Decision, Function, HookOutcome, Landed, Landing, Notice, Refusal,
};
use ctx_core::job::{Job, Mode};

use crate::fetch::{self, FetchError};
use crate::store::{Fail, Store};
use crate::turn::Turn;
use crate::{hooks, land};

/// A shape this build does not carry out yet: the upkeep call, or a write the store contract
/// names but no family here uses.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unsupported {
    Upkeep,
    Write,
}

/// What a run left: the answer and the landing, a refusal before any write, a landing the storage
/// refused, a storage read or the turn failing, or a shape this build does not carry out.
#[expect(
    clippy::large_enum_variant,
    reason = "one outcome is built per verb and moved once to the app, never held in a collection or a loop, and the answer rides unboxed so the app destructures the core's type as it is"
)]
#[derive(Debug)]
pub enum Outcome {
    Answered { answer: Answer, landing: Landing },
    Refused(Refusal),
    LandingRefused { refusal: Refusal, landing: Landing },
    FetchFailed(Fail),
    TurnFailed(Fail),
    Unsupported(Unsupported),
    Unanswered(Landing),
}

/// The loop for one caller: the store it answers through, the who handed in as the turn's
/// holder, and the drawer's ctx the address walk and the hooks start.
pub struct Loop {
    store: Store,
    who: u32,
    bin: Vec<u8>,
}

impl Loop {
    pub fn new(store: Store, who: u32, bin: Vec<u8>) -> Loop {
        Loop { store, who, bin }
    }

    /// Carry one job out: decide, fetch, take the turn, land, give it back, tell the hooks,
    /// answer.
    pub fn run(&self, job: &Job) -> Outcome {
        self.store.notice.borrow_mut().clear();
        let mut turns: Vec<Turn> = Vec::new();
        if job.mode() == Mode::Write {
            let unit = job_unit(job);
            if ident_valid(unit) {
                match Turn::take(&self.store.root, unit, self.who) {
                    Ok(t) => turns.push(t),
                    Err(f) => return Outcome::TurnFailed(f),
                }
            }
        }
        let mut data = Data::new();
        let plan = loop {
            match job.decide(&data) {
                Decision::Refused(r) => return Outcome::Refused(r),
                Decision::Lacked(lack) => match fetch::answer(&self.store, &self.bin, &lack) {
                    Ok(ask) => data.add(ask),
                    Err(FetchError::Storage(f)) => return Outcome::FetchFailed(f),
                    Err(FetchError::Unsupported(u)) => return Outcome::Unsupported(u),
                },
                Decision::Planned(plan) => break plan,
            }
        };
        for u in &plan.turn {
            if turns.iter().any(|t| t.unit() == u.as_bytes()) {
                continue;
            }
            match Turn::take(&self.store.root, u.as_bytes(), self.who) {
                Ok(t) => turns.push(t),
                Err(f) => return Outcome::TurnFailed(f),
            }
        }
        if plan.upkeep.is_some() {
            return Outcome::Unsupported(Unsupported::Upkeep);
        }
        let landed = match land::land(&self.store, &plan, job_function(job)) {
            Ok(l) => l,
            Err(u) => return Outcome::Unsupported(u),
        };
        let all = matches!(landed, Landed::All);
        drop(turns);
        let hooks: Vec<HookOutcome> = if all {
            hooks::tell(&self.bin, &self.store.root, &plan.hooks)
        } else {
            Vec::new()
        };
        let landing = Landing {
            writes: landed,
            upkeep: None,
            hooks,
            notice: notice(&self.store),
        };
        if let Landed::NotAtAll { refusal } = &landing.writes {
            return Outcome::LandingRefused {
                refusal: refusal.clone(),
                landing,
            };
        }
        match job.answer(&data, &plan, &landing) {
            Some(answer) => Outcome::Answered { answer, landing },
            None => Outcome::Unanswered(landing),
        }
    }
}

/// The unit a job names, the unit whose turn it takes before the first read.
fn job_unit(job: &Job) -> &[u8] {
    match job {
        Job::Add(j) => &j.unit,
        Job::Update(j) => &j.unit,
        Job::Start(j) | Job::Reopen(j) => &j.unit,
        Job::Complete(j) => &j.unit,
        Job::Drop(j) => &j.unit,
        Job::List(j) => &j.unit,
        Job::Show(j) => &j.unit,
    }
}

/// The record's function name a job answers, the label a landing refusal carries.
fn job_function(job: &Job) -> Function {
    match job {
        Job::Add(_) => Function::TaskAdd,
        Job::Update(_) => Function::TaskUpdate,
        Job::Start(_) => Function::TaskStart,
        Job::Complete(_) => Function::TaskComplete,
        Job::Reopen(_) => Function::TaskReopen,
        Job::Drop(_) => Function::TaskDrop,
        Job::List(_) => Function::TaskList,
        Job::Show(_) => Function::TaskGet,
    }
}

/// The storage's deprecated root notice, read from the calls the run made.
fn notice(store: &Store) -> Option<Notice> {
    const DEPRECATED: &[u8] = b"was read from its deprecated fallback root";
    let n = store.notice.borrow();
    if n.as_slice()
        .windows(DEPRECATED.len())
        .any(|w| w == DEPRECATED)
    {
        Some(Notice::DeprecatedRoot)
    } else {
        None
    }
}
