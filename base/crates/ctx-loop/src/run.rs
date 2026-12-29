//! The run: one job through the loop. It takes the turn set the job names before the first read,
//! starts with no data, calls the job's decision, fetches what it lacks and calls it again from
//! the top, stops when the decision asks again for a lack already answered (carrying the answer's
//! failure or refusing the repeated lack), lands the plan's writes within that set, carries the
//! plan's upkeep call, gives the set back, and answers from the landed plan, handing the app the
//! points to tell after it printed the answer, so the hooks keep today's place in the output.
//! Nothing here prints, chooses an exit code, or tells a hook before the app's answer, and
//! nothing here matches on a case of the job.

use std::time::Duration;

use ctx_core::contract::{
    AddressOutcome, Answer, Ask, Data, DataCall, DataReadAnswer, Decision, Function, GroupAnswer,
    HookTell, Key, Lacked, Landed, Landing, ListAnswer, Notice, Plan, ReadCall, ReadFailure,
    Refusal, RefusalKind, SearchAnswer, TurnSet, UpkeepAnswer, ERR_CAPABILITY_UNSUPPORTED,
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
            TurnSet::none()
        };
        let Planned { turns, data, plan } = match self.decide_and_fetch(
            |data| job.decide(data),
            job.function(),
            job.mode(),
            &set,
            seed,
        ) {
            Ok(planned) => planned,
            Err(outcome) => return *outcome,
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

    /// The decide-and-fetch loop: take the job's turn set before the first read, answer every
    /// lack once, and stop when the decision asks again for a lack already answered, naming the
    /// answer's failure when that answer was a failed read and the repeated lack otherwise.
    fn decide_and_fetch<D>(
        &self,
        decide: D,
        function: Function,
        mode: Mode,
        set: &TurnSet,
        seed: Vec<Ask>,
    ) -> Result<Planned, Box<Outcome>>
    where
        D: Fn(&Data) -> Decision,
    {
        let held = if mode == Mode::Write {
            set.clone()
        } else {
            TurnSet::none()
        };
        let turns = match Turns::take(&self.store, &held, self.who, self.wait) {
            Ok(t) => t,
            Err(f) => return Err(Box::new(Outcome::TurnFailed(f))),
        };
        let mut data = Data::with(seed);
        let mut answered: Vec<(Lacked, Option<ReadFailure>)> = Vec::new();
        let plan = loop {
            match decide(&data) {
                Decision::Refused(r) => return Err(Box::new(Outcome::Refused(*r))),
                Decision::Lacked(lack) => {
                    if let Some((_, failure)) = answered.iter().find(|(seen, _)| seen == &lack) {
                        let refusal = match failure {
                            Some(f) => Refusal::unreadable(function, f.call, f.failed.clone()),
                            None => Refusal::new(
                                function,
                                ERR_CAPABILITY_UNSUPPORTED,
                                RefusalKind::RepeatedLack {
                                    lack: lack.describe(),
                                },
                            ),
                        };
                        return Err(Box::new(Outcome::Refused(refusal)));
                    }
                    let fetched = match &lack {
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
                    match fetched {
                        Ok(asks) => {
                            let failure = failure_of(&asks);
                            answered.push((lack, failure));
                            for ask in asks {
                                data.add(ask);
                            }
                        }
                        Err(u) => return Err(Box::new(Outcome::Unsupported(u))),
                    }
                }
                Decision::Planned(plan) => break plan,
            }
        };
        Ok(Planned { turns, data, plan })
    }
}

/// What the decide-and-fetch loop reached when a plan's landing follows: the plan with its data
/// and the turn set taken before the first read.
struct Planned {
    turns: Turns,
    data: Data,
    plan: Plan,
}

/// The read failure the asks of one fetched round carry, if any: the first failed group's storage
/// line, a failed listing or search, a failed store mode registry, or a rhythm or address read's
/// own failure.
fn failure_of(asks: &[Ask]) -> Option<ReadFailure> {
    asks.iter().find_map(|ask| match ask {
        Ask::Group {
            answer: GroupAnswer::Failed(failed),
            ..
        } => Some(ReadFailure {
            call: ReadCall::Get,
            failed: failed.clone(),
        }),
        Ask::Prefix {
            answer: ListAnswer::Failed(failed),
            ..
        }
        | Ask::PrefixChecked {
            answer: ListAnswer::Failed(failed),
            ..
        } => Some(ReadFailure {
            call: ReadCall::List,
            failed: failed.clone(),
        }),
        Ask::Data {
            call,
            answer: DataReadAnswer::Failed(failed),
        } => Some(ReadFailure {
            call: match call {
                DataCall::Get { .. } => ReadCall::Get,
                DataCall::List { .. } => ReadCall::List,
                DataCall::Scan => ReadCall::Scan,
                DataCall::Search { .. } => ReadCall::Search,
                DataCall::Place => ReadCall::Place,
            },
            failed: failed.clone(),
        }),
        Ask::Search {
            answer: SearchAnswer::Failed(failed),
            ..
        } => Some(ReadFailure {
            call: ReadCall::Search,
            failed: failed.clone(),
        }),
        Ask::StoreModes {
            answer: Err(failed),
        } => Some(ReadFailure {
            call: ReadCall::StoreSearch,
            failed: failed.clone(),
        }),
        Ask::Rhythm {
            answer: Err(failure),
            ..
        }
        | Ask::RhythmInForce {
            answer: Err(failure),
            ..
        }
        | Ask::RhythmText {
            text: Err(failure), ..
        }
        | Ask::RhythmCatalog {
            catalog: Err(failure),
        } => Some(failure.clone()),
        Ask::Address {
            answer: Err(failure),
            ..
        } => Some(failure.clone()),
        _ => None,
    })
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

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    use ctx_core::contract::{ValueRead, ERR_STORAGE_READ};
    use ctx_storage::front::{DriverCall, DriverSeam, DriverValue, EnvPaths, FrontEdge, Opened};
    use ctx_storage::posix::{Answer as PosixAnswer, Waits};
    use ctx_storage::stop::Stop;
    use ctx_storage::sys::{mkdir_p, path_of, q, remove_tree};

    use super::*;

    fn fixed_time(_format: &str) -> Vec<u8> {
        b"20260101-000000".to_vec()
    }

    fn scratch(name: &str) -> Vec<u8> {
        let root = q(&[
            env!("CARGO_MANIFEST_DIR").as_bytes(),
            b"/../../../.contexture/tmp/t3-build-loop/run-",
            name.as_bytes(),
            b"-",
            std::process::id().to_string().as_bytes(),
        ]);
        remove_tree(&root);
        mkdir_p(&root);
        mkdir_p(&q(&[&root, b"/.contexture/tmp"]));
        let modules = q(&[&root, b"/.contexture/modules/unit"]);
        mkdir_p(&modules);
        std::fs::write(
            path_of(&q(&[&modules, b"/module"])),
            b"# summary: unit\n# data-format: 1\n",
        )
        .expect("the module manifest");
        std::fs::write(
            path_of(&q(&[&modules, b"/data"])),
            b"root: .contexture/units\nsuffix: .md\nkey: <unit...>\n",
        )
        .expect("the data file");
        std::fs::write(
            path_of(&q(&[&root, b"/.contexture/config"])),
            b"record.format: 2\n",
        )
        .expect("the config");
        let drivers = q(&[&root, b"/.contexture/storage/drivers/posix"]);
        mkdir_p(&drivers);
        let driver = q(&[
            &drivers,
            b"/driver",
            ctx_storage::sys::EXE_SUFFIX.as_bytes(),
        ]);
        std::fs::write(path_of(&driver), b"").expect("the driver file");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(path_of(&driver), std::fs::Permissions::from_mode(0o755))
                .expect("the driver mode");
        }
        root
    }

    fn opened(root: &[u8]) -> (Opened, FrontEdge) {
        let drawer = q(&[root, b"/.contexture"]);
        let tmp = q(&[root, b"/.contexture/tmp"]);
        let opened = Opened::new(
            root.to_vec(),
            drawer,
            tmp.clone(),
            Waits::product(),
            Vec::new(),
        );
        let edge = FrontEdge {
            pwd: root.to_vec(),
            me: q(&[root, b"/me"]),
            help: false,
            env_driver: Vec::new(),
            scratch_root: tmp,
            stop: Stop::none(),
            move_token: Vec::new(),
            pid: b"4242".to_vec(),
            start_token: None,
            local_time: fixed_time,
            env_paths: EnvPaths::default(),
            nonce_seed: 4242,
            driver: None,
        };
        (opened, edge)
    }

    struct FailingDriver {
        calls: Arc<AtomicUsize>,
    }

    impl DriverValue for FailingDriver {
        fn call(&self, call: DriverCall<'_>) -> PosixAnswer {
            self.calls.fetch_add(1, Ordering::Relaxed);
            let method = call.args.first().cloned().unwrap_or_default();
            let mut stderr = method;
            stderr.extend_from_slice(b": error: driver refused (ERR_STORAGE_READ)\n");
            PosixAnswer {
                rc: 2,
                stdout: Vec::new(),
                stderr,
            }
        }
    }

    fn asks_for_u_a() -> Decision {
        Decision::Lacked(Lacked::Group {
            keys: vec![Key::new(b"u/a".to_vec())],
        })
    }

    #[test]
    fn a_repeated_lack_answered_without_failure_stops_and_names_the_lack() {
        let root = scratch("repeat-answered");
        let (opened, edge) = opened(&root);
        let store = Store::open(&opened, &edge, b"unit");
        let run = Loop::new(store, 4242, Vec::new(), ctx_storage::LOCK_WAIT);
        let calls = Cell::new(0usize);
        let decide = |data: &Data| {
            let n = calls.get() + 1;
            calls.set(n);
            if n == 2 {
                assert_eq!(
                    data.value_state(&Key::new(b"u/a".to_vec())),
                    ValueRead::Absent,
                    "the first fetch answered the group with the key absent"
                );
            }
            assert!(
                n < 3,
                "the loop called the decision again at call {n} after answering this lack"
            );
            asks_for_u_a()
        };
        let set = TurnSet::none();
        let gathered =
            run.decide_and_fetch(decide, Function::RecordLoad, Mode::Read, &set, Vec::new());
        match gathered {
            Ok(_) => panic!("expected the repeated-lack refusal, got a plan"),
            Err(outcome) => match *outcome {
                Outcome::Refused(r) => {
                    assert_eq!(r.function, Function::RecordLoad);
                    assert_eq!(r.code, ERR_CAPABILITY_UNSUPPORTED);
                    assert_eq!(
                        r.kind,
                        RefusalKind::RepeatedLack {
                            lack: b"get u/a".to_vec(),
                        }
                    );
                }
                other => panic!("expected the repeated-lack refusal, got {other:?}"),
            },
        }
        assert_eq!(
            calls.get(),
            2,
            "the decision runs once per distinct lack answer"
        );
        remove_tree(&root);
    }

    #[test]
    fn a_repeated_lack_answered_as_a_failure_stops_with_the_storage_line() {
        let root = scratch("repeat-failed");
        let (opened, edge) = opened(&root);
        let driver_calls = Arc::new(AtomicUsize::new(0));
        let edge = edge.with_driver(DriverSeam(Arc::new(FailingDriver {
            calls: Arc::clone(&driver_calls),
        })));
        let store = Store::open(&opened, &edge, b"unit");
        let run = Loop::new(store, 4242, Vec::new(), ctx_storage::LOCK_WAIT);
        let calls = Cell::new(0usize);
        let fetched = Cell::new(0usize);
        let decide = |data: &Data| {
            let n = calls.get() + 1;
            calls.set(n);
            if n == 2 {
                match data.value_state(&Key::new(b"u/a".to_vec())) {
                    ValueRead::Failed(failed) => {
                        assert_eq!(failed.code, 2);
                        assert_eq!(
                            failed.line,
                            b"store.get: error: driver refused (ERR_STORAGE_READ)\n"
                        );
                    }
                    other => panic!("a failed group is never read as absent: {other:?}"),
                }
                fetched.set(driver_calls.load(Ordering::Relaxed));
            }
            assert!(
                n < 3,
                "the loop called the decision again at call {n} after answering this lack"
            );
            asks_for_u_a()
        };
        let set = TurnSet::none();
        let gathered =
            run.decide_and_fetch(decide, Function::RecordLoad, Mode::Read, &set, Vec::new());
        match gathered {
            Ok(_) => panic!("expected the failed-read refusal, got a plan"),
            Err(outcome) => match *outcome {
                Outcome::Refused(r) => {
                    assert_eq!(r.function, Function::RecordLoad);
                    assert_eq!(r.code, ERR_STORAGE_READ);
                    assert_eq!(
                        r.kind,
                        RefusalKind::ReadFailed {
                            call: ReadCall::Get,
                            code: 2,
                            line: b"store.get: error: driver refused (ERR_STORAGE_READ)\n".to_vec(),
                        }
                    );
                }
                other => panic!("expected the failed-read refusal, got {other:?}"),
            },
        }
        assert_eq!(
            calls.get(),
            2,
            "the decision runs once per distinct lack answer"
        );
        assert_eq!(
            driver_calls.load(Ordering::Relaxed),
            fetched.get(),
            "the repeated lack makes no fetch and no driver call"
        );
        assert_eq!(
            fetched.get(),
            1,
            "the first fetch made the one store.get call"
        );
        remove_tree(&root);
    }
}
