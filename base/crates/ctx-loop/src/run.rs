//! The run: one job through the loop. It takes the turn set the job names before the first read,
//! starts with no data, calls the job's decision, fetches what it lacks and calls it again from
//! the top, lands the plan's writes within that set, carries the plan's upkeep call, gives the set
//! back, and answers from the landed plan, handing the app the points to tell after it printed the
//! answer, so the hooks keep today's place in the output. Nothing here prints, chooses an exit
//! code, or tells a hook before the app's answer, and nothing here matches on a case of the job.

use std::time::Duration;

use ctx_core::contract::{
    AddressOutcome, Answer, Ask, Data, DataCall, DataReadAnswer, Decision, HookTell, Key, Lacked,
    Landed, Landing, Notice, Refusal, UpkeepAnswer,
};
use ctx_core::job::{Job, Mode};

use crate::fetch;
use crate::land;
use crate::store::{Fail, Store};
use crate::turn::Turns;
use crate::upkeep;

/// How a caller treats the addresses a decision asks about. The command line owns the check
/// (today's app walked every target); a module's own data door lands a caller-supplied address
/// as today, with no target check (the unit module's data contract keeps that rule at the verbs).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Addresses {
    Checked,
    Given,
}

/// Whether a run tells the plan's hooks after the landing. The command line does; a module's own
/// data door and the private record door never did, so they keep telling none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Telling {
    Hooks,
    NoHooks,
}

/// The rules a caller hands the loop when it is made, a value and never a case of the job: the
/// command line walks every address through its owner and tells the hooks; a module's own data
/// door answers a caller-supplied address as seen and tells none, as its contract always did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Policy {
    addresses: Addresses,
    telling: Telling,
}

impl Policy {
    /// The command line's policy: every address walked through its owner, the hooks told.
    pub const fn line() -> Policy {
        Policy {
            addresses: Addresses::Checked,
            telling: Telling::Hooks,
        }
    }
    /// A module's own data door's policy: a caller-supplied address lands unchecked, no hook told.
    pub const fn door() -> Policy {
        Policy {
            addresses: Addresses::Given,
            telling: Telling::NoHooks,
        }
    }
    /// The private record door's policy: references are walked in the core's decision, no hook
    /// told.
    pub const fn record_door() -> Policy {
        Policy {
            addresses: Addresses::Checked,
            telling: Telling::NoHooks,
        }
    }
}

/// A shape this build does not carry out yet: a write the store contract names but no family here
/// uses, or a lack no verb asks yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unsupported {
    Write,
    Lack,
}

/// What a run left: the answer and the landing, a refusal before any write, a landing the storage
/// refused, the turn failing, or a shape this build does not carry out.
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
    TurnFailed(Fail),
    Unsupported(Unsupported),
    Unanswered(Landing),
}

/// The loop for one caller: the store it answers through, the who handed in as the turn's
/// holder, the drawer's ctx the address walk and the hooks start, the wait its caller hands in
/// for a lock or a turn, and the policy its maker handed in.
pub struct Loop {
    store: Store,
    who: u32,
    bin: Vec<u8>,
    wait: Duration,
    policy: Policy,
}

impl Loop {
    /// The command line's loop: every address walked, the hooks told, the wait handed in.
    pub fn new(store: Store, who: u32, bin: Vec<u8>, wait: Duration) -> Loop {
        Loop {
            store,
            who,
            bin,
            wait,
            policy: Policy::line(),
        }
    }

    /// The loop a module's own data door runs: a caller-supplied address lands unchecked and no
    /// hook is told, as the data program answered before the loop existed.
    pub fn door(store: Store, who: u32, wait: Duration) -> Loop {
        Loop {
            store,
            who,
            bin: Vec::new(),
            wait,
            policy: Policy::door(),
        }
    }

    /// The loop the private record door runs: every reference walked through the drawer's ctx,
    /// and no hook told.
    pub fn record_door(store: Store, who: u32, bin: Vec<u8>, wait: Duration) -> Loop {
        Loop {
            store,
            who,
            bin,
            wait,
            policy: Policy::record_door(),
        }
    }

    /// Carry one job out: take the turn set, decide, fetch, land within the set, give it back,
    /// tell the hooks, answer.
    pub fn run(&self, job: &Job) -> Outcome {
        self.run_seeded(job, Vec::new())
    }

    /// Carry one job out over data seeded with asks the caller already answered: the seed asks
    /// enter the run's data before the first decision, so a value the app read once answers the
    /// job's lack without another storage call.
    pub fn run_seeded(&self, job: &Job, seed: Vec<Ask>) -> Outcome {
        self.store.notice.borrow_mut().clear();
        let set = if job.mode() == Mode::Write {
            job.turn_set()
        } else {
            ctx_core::contract::TurnSet::none()
        };
        let turns = match Turns::take(&self.store, &set, self.who, self.wait) {
            Ok(t) => t,
            Err(f) => return Outcome::TurnFailed(f),
        };
        let mut data = Data::with(seed);
        let plan = loop {
            match job.decide(&data) {
                Decision::Refused(r) => return Outcome::Refused(*r),
                Decision::Lacked(lack) => {
                    let answered = match &lack {
                        Lacked::Fingerprint { key } => fingerprint(&data, key).map(|a| vec![a]),
                        _ => {
                            if self.policy.addresses == Addresses::Given {
                                match &lack {
                                    Lacked::Address { address } => Ok(vec![Ask::Address {
                                        address: address.clone(),
                                        answer: Ok(AddressOutcome::Seen),
                                    }]),
                                    _ => fetch::answers(&self.store, &self.bin, &lack),
                                }
                            } else {
                                fetch::answers(&self.store, &self.bin, &lack)
                            }
                        }
                    };
                    match answered {
                        Ok(asks) => {
                            for ask in asks {
                                data.add(ask);
                            }
                        }
                        Err(u) => return Outcome::Unsupported(u),
                    }
                }
                Decision::Planned(plan) => break plan,
            }
        };
        let landed = match land::land(&self.store, &plan, job.function(), &set, self.who) {
            Ok(l) => l,
            Err(land::Stopped::Unsupported(u)) => return Outcome::Unsupported(u),
            Err(land::Stopped::OutOfTurn(r)) => return Outcome::Refused(*r),
            Err(land::Stopped::Failed(f)) => {
                drop(turns);
                return Outcome::TurnFailed(f);
            }
        };
        if let Landed::NotAtAll { refusal } = &landed {
            let refusal = refusal.clone();
            drop(turns);
            let landing = Landing {
                writes: landed,
                upkeep: None,
                notice: notice(&self.store),
            };
            return Outcome::LandingRefused { refusal, landing };
        }
        let upkeep = plan
            .upkeep
            .as_ref()
            .map(|ask| match upkeep::call(&self.store, ask) {
                Ok(answer) => UpkeepAnswer {
                    ok: true,
                    code: 0,
                    answer,
                },
                Err(f) => UpkeepAnswer {
                    ok: false,
                    code: f.rc,
                    answer: f.stderr,
                },
            });
        let all = matches!(landed, Landed::All);
        drop(turns);
        let tells: Vec<HookTell> = if all && self.policy.telling == Telling::Hooks {
            plan.hooks.clone()
        } else {
            Vec::new()
        };
        let landing = Landing {
            writes: landed,
            upkeep,
            notice: notice(&self.store),
        };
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

/// The fingerprint of the value a read already answered at this key: the hash of the very bytes
/// the loop fetched, so a conditional write's expectation is the value the decision saw. It is
/// answered from the run's data alone and makes no call of its own; a decision asking before its
/// read is a build order the core's own tests catch.
fn fingerprint(data: &Data, key: &Key) -> Result<Ask, Unsupported> {
    let call = DataCall::Get {
        keys: vec![key.clone()],
    };
    match data.data(&call) {
        Some(DataReadAnswer::Bytes(bytes)) => Ok(Ask::Fingerprint {
            key: key.clone(),
            hex: ctx_storage::sha256::hex(bytes),
        }),
        _ => Err(Unsupported::Lack),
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
