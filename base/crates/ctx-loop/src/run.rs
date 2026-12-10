//! The run: one job through the loop. It takes the turn for a write, starts with no data, calls
//! the job's decision, fetches what it lacks and calls it again from the top, takes the turn the
//! plan names, lands the plan's writes, gives the turn back, and answers from the landed plan,
//! handing the app the points to tell after it printed the answer, so the hooks keep today's
//! place in the output. Nothing here prints, chooses an exit code, or tells a hook before the
//! app's answer.

use ctx_core::contract::{
    ident_valid, AddressOutcome, Answer, Ask, Data, Decision, Function, HookTell, Lacked, Landed,
    Landing, Notice, Refusal,
};
use ctx_core::job::{Job, Mode};

use crate::fetch::{self, FetchError};
use crate::land;
use crate::store::{Fail, Store};
use crate::turn::Turn;

/// How a caller treats the addresses a decision asks about. The command line owns the check
/// (today's app walked every target); a module's own data door lands a caller-supplied address
/// as today, with no target check (the unit module's data contract keeps that rule at the verbs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Addresses {
    Checked,
    Given,
}

/// Whether a run tells the plan's hooks after the landing. The command line does; a module's own
/// data door never did, so it keeps telling none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Telling {
    Hooks,
    None,
}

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
    /// The plan landed and the core answered; the hook points the app tells after it prints
    /// the answer, with the loop's telling, ride beside the landing.
    Answered {
        answer: Answer,
        landing: Landing,
        tells: Vec<HookTell>,
    },
    Refused(Refusal),
    LandingRefused {
        refusal: Refusal,
        landing: Landing,
    },
    FetchFailed(Fail),
    TurnFailed(Fail),
    Unsupported(Unsupported),
    Unanswered(Landing),
}

/// The loop for one caller: the store it answers through, the who handed in as the turn's
/// holder, the drawer's ctx the address walk and the hooks start, and the two rules a caller
/// that is not the command line keeps as today.
pub struct Loop {
    store: Store,
    who: u32,
    bin: Vec<u8>,
    addresses: Addresses,
    telling: Telling,
}

impl Loop {
    pub fn new(store: Store, who: u32, bin: Vec<u8>) -> Loop {
        Loop {
            store,
            who,
            bin,
            addresses: Addresses::Checked,
            telling: Telling::Hooks,
        }
    }

    /// The loop a module's own data door runs: a caller-supplied address lands unchecked and no
    /// hook is told, as the data program answered before the loop existed.
    pub fn door(store: Store, who: u32) -> Loop {
        Loop {
            store,
            who,
            bin: Vec::new(),
            addresses: Addresses::Given,
            telling: Telling::None,
        }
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
                Decision::Lacked(lack) => {
                    let answered = if self.addresses == Addresses::Given {
                        match &lack {
                            Lacked::Address { address } => Ok(Ask::Address {
                                address: address.clone(),
                                outcome: AddressOutcome::Seen,
                            }),
                            _ => fetch::answer(&self.store, &self.bin, &lack),
                        }
                    } else {
                        fetch::answer(&self.store, &self.bin, &lack)
                    };
                    match answered {
                        Ok(ask) => data.add(ask),
                        Err(FetchError::Storage(f)) => return Outcome::FetchFailed(f),
                        Err(FetchError::Unsupported(u)) => return Outcome::Unsupported(u),
                    }
                }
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
        let tells: Vec<HookTell> = if all && self.telling == Telling::Hooks {
            plan.hooks.clone()
        } else {
            Vec::new()
        };
        let landing = Landing {
            writes: landed,
            upkeep: None,
            notice: notice(&self.store),
        };
        if let Landed::NotAtAll { refusal } = &landing.writes {
            return Outcome::LandingRefused {
                refusal: refusal.clone(),
                landing,
            };
        }
        match job.answer(&data, &plan, &landing) {
            Some(answer) => Outcome::Answered {
                answer,
                landing,
                tells,
            },
            None => Outcome::Unanswered(landing),
        }
    }
}

/// The unit a job names, the unit whose turn it takes before the first read.
fn job_unit(job: &Job) -> &[u8] {
    match job {
        Job::Bootstrap(j) => &j.unit,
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
        Job::Bootstrap(_) => Function::SessionCreate,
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
