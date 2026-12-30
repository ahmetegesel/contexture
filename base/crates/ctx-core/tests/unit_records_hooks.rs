//! Direct tests of the hook tells the record commands emit in their plans: the point, the
//! context pairs, the acts that fire each point, and the acts that fire none.

#![cfg(test)]

use std::collections::{HashMap, HashSet};

use ctx_core::contract::{
    AddressOutcome, Ask, Data, Decision, GroupAnswer, HookPoint, HookTell, Lacked, ListAnswer,
    Plan, RhythmInForce, RhythmStep, Write,
};
use ctx_core::job::{Caller, Job, RecordFlag, RecordJob};
use ctx_core::unit_records::declarations::unit_declarations;

const NOW: &str = "2026-12-25T10:00:00.000001Z";
const TODAY: &str = "2026-12-25";

struct Fake {
    keys: HashMap<Vec<u8>, Vec<u8>>,
    rhythms: HashMap<Vec<u8>, Vec<RhythmStep>>,
    seen: HashSet<Vec<u8>>,
}

impl Fake {
    fn new() -> Fake {
        let mut f = Fake {
            keys: HashMap::new(),
            rhythms: HashMap::new(),
            seen: HashSet::new(),
        };
        for d in unit_declarations(NOW.as_bytes()) {
            f.keys.insert(d.key().expect("key"), d.emit());
        }
        f
    }
    fn put(&mut self, key: &str, value: &str) {
        self.keys
            .insert(key.as_bytes().to_vec(), value.as_bytes().to_vec());
    }
    fn rhythm(&mut self, name: &str, steps: &[(&str, &str)]) {
        let steps = steps
            .iter()
            .enumerate()
            .map(|(i, (gate, outcome))| RhythmStep {
                step: (i + 1) as u64,
                gate: gate.as_bytes().to_vec(),
                outcome: outcome.as_bytes().to_vec(),
            })
            .collect();
        self.rhythms.insert(name.as_bytes().to_vec(), steps);
    }
    fn answer(&self, lack: &Lacked) -> Ask {
        match lack {
            Lacked::Group { keys } => {
                let vals = keys
                    .iter()
                    .map(|k| self.keys.get(k.as_bytes()).cloned())
                    .collect();
                Ask::Group {
                    keys: keys.clone(),
                    answer: GroupAnswer::Keys(vals),
                }
            }
            Lacked::Prefix { prefix } => {
                let mut keys: Vec<Vec<u8>> = self
                    .keys
                    .keys()
                    .filter(|k| {
                        k.starts_with(prefix.as_bytes())
                            && !k.starts_with(b"_decl")
                            && !k.starts_with(b"_trace")
                    })
                    .cloned()
                    .collect();
                keys.sort();
                Ask::Prefix {
                    prefix: prefix.clone(),
                    answer: ListAnswer::Keys(keys),
                }
            }
            Lacked::Address { address } => {
                let a = address.as_bytes();
                let seen = self.seen.contains(a)
                    || match a.strip_prefix(b"unit#") {
                        Some(rest) => self.keys.contains_key(rest),
                        None => self.rhythms.contains_key(a),
                    };
                Ask::Address {
                    address: address.clone(),
                    answer: Ok(if seen {
                        AddressOutcome::Seen
                    } else {
                        AddressOutcome::Missing
                    }),
                }
            }
            Lacked::RhythmInForce { name } => {
                let answer = match name {
                    Some(n) => match self.rhythms.get(n.as_slice()) {
                        Some(steps) => RhythmInForce::Steps {
                            declared: n.clone(),
                            steps: steps.clone(),
                        },
                        None => RhythmInForce::Missing,
                    },
                    None => RhythmInForce::Present,
                };
                Ask::RhythmInForce {
                    name: name.clone(),
                    answer: Ok(answer),
                }
            }
            other => panic!("unsupported lack {other:?}"),
        }
    }
}

fn rj(operands: &[&str], flags: &[(&str, Option<&str>)], stdin: &str) -> RecordJob {
    RecordJob {
        caller: Caller::module(b"test".to_vec()),
        operands: operands.iter().map(|s| s.as_bytes().to_vec()).collect(),
        flags: flags
            .iter()
            .map(|(n, v)| RecordFlag {
                name: n.as_bytes().to_vec(),
                value: v.map(|s| s.as_bytes().to_vec()),
            })
            .collect(),
        stdin: stdin.as_bytes().to_vec(),
        now: NOW.as_bytes().to_vec(),
        today: TODAY.as_bytes().to_vec(),
        lane: None,
        json: false,
    }
}

fn job_of(variant: fn(RecordJob) -> Job, operands: &[&str], flags: &[(&str, Option<&str>)]) -> Job {
    variant(rj(operands, flags, ""))
}

fn run(fake: &Fake, job: Job) -> (Decision, Data) {
    let mut data = Data::new();
    loop {
        match job.decide(&data) {
            Decision::Lacked(lack) => data.add(fake.answer(&lack)),
            d => return (d, data),
        }
    }
}

fn planned(fake: &Fake, job: Job) -> Plan {
    match run(fake, job).0 {
        Decision::Planned(p) => p,
        other => panic!("expected planned, got {other:?}"),
    }
}

fn pairs(t: &HookTell) -> Vec<(String, String)> {
    t.pairs
        .iter()
        .map(|(k, v)| {
            (
                String::from_utf8_lossy(k).into_owned(),
                String::from_utf8_lossy(v).into_owned(),
            )
        })
        .collect()
}

fn tells(plan: &Plan) -> Vec<(String, Vec<(String, String)>)> {
    plan.hooks
        .iter()
        .map(|t| {
            (
                String::from_utf8_lossy(t.point.name()).into_owned(),
                pairs(t),
            )
        })
        .collect()
}

fn scope_tell(point: &str, unit: &str, scope: &str) -> (String, Vec<(String, String)>) {
    (
        point.to_string(),
        vec![
            ("CTX_UNIT".to_string(), unit.to_string()),
            ("CTX_SCOPE".to_string(), scope.to_string()),
        ],
    )
}

fn put_value(plan: &Plan, key: &str) -> Option<String> {
    for w in &plan.writes {
        if let Write::PutIf { key: k, value, .. } = w {
            if k.as_bytes() == key.as_bytes() {
                return Some(String::from_utf8(value.clone()).expect("utf8"));
            }
        }
    }
    None
}

fn apply_plan(fake: &mut Fake, plan: &Plan) {
    for w in &plan.writes {
        if let Write::PutIf { key, value, .. } = w {
            fake.keys.insert(key.as_bytes().to_vec(), value.clone());
        }
    }
}

fn unit_record(unit: &str, objective: &str, status: &str) -> String {
    format!("title: \"{unit}\"\nobjective: \"{objective}\"\nstatus: \"{status}\"\n_born: \"2026-12-25T09:00:00.000001Z\"\n_changed: \"2026-12-25T09:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n")
}

fn scope_record(objective: &str, status: &str, part_of: &str) -> String {
    format!(
        "objective: \"{objective}\"\nstatus: \"{status}\"\npart_of: \"{part_of}\"\ntitle: \"Scope\"\n_born: \"2026-12-25T09:01:00.000002Z\"\n_changed: \"2026-12-25T09:01:00.000002Z\"\n_change: \"not_said\"\n_version: \"1\"\n"
    )
}

fn scope_with_plan(status: &str, line: &str) -> String {
    format!(
        "objective: \"Scope\"\nplan ::\n  {line}\nstatus: \"{status}\"\npart_of: \"unit#u\"\ntitle: \"Scope\"\n_born: \"2026-12-25T09:01:00.000002Z\"\n_changed: \"2026-12-25T09:01:00.000002Z\"\n_change: \"not_said\"\n_version: \"1\"\n"
    )
}

fn wait_record(about: &[&str]) -> String {
    let mut s = String::from("on: \"human\"\nfor: \"something\"\n");
    for a in about {
        s.push_str(&format!("about: \"{a}\"\n"));
    }
    s.push_str("status: \"open\"\n_born: \"2026-12-25T09:04:00.000004Z\"\n_changed: \"2026-12-25T09:04:00.000004Z\"\n_change: \"not_said\"\n_version: \"1\"\n");
    s
}

fn finding_record(statement: &str, status: &str) -> String {
    format!("statement: \"{statement}\"\nstatus: \"{status}\"\n_born: \"2026-12-25T09:08:00.000006Z\"\n_changed: \"2026-12-25T09:08:00.000006Z\"\n_change: \"not_said\"\n_version: \"1\"\n")
}

fn base() -> Fake {
    let mut f = Fake::new();
    f.put("u", &unit_record("u", "Objective", "active"));
    f
}

const LANE_FLAGS: &[(&str, Option<&str>)] = &[
    ("goal", Some("Write the export")),
    ("branch", Some("main")),
    ("writes", Some("src/lib.rs")),
    ("scope", Some("write the export")),
    ("report", Some("CHANGED :: what changed")),
];

// ---------------------------------------------------------------- close

#[test]
fn unit_close_emits_the_close_tell_with_the_unit_only() {
    let f = base();
    let job = job_of(Job::RecordUnitClose, &["u"], &[("outcome", Some("Done"))]);
    let plan = planned(&f, job);
    assert_eq!(
        tells(&plan),
        vec![(
            "close".to_string(),
            vec![("CTX_UNIT".to_string(), "u".to_string())]
        )]
    );
    assert_eq!(plan.hooks[0].point, HookPoint::Close);
}

// ---------------------------------------------------------------- scope begin and turn-to

#[test]
fn scope_begin_in_hand_emits_scope_in_hand_and_waiting_emits_none() {
    let mut f = base();
    let in_hand = planned(
        &f,
        job_of(
            Job::RecordScopeBegin,
            &["u", "s"],
            &[("objective", Some("One"))],
        ),
    );
    assert_eq!(tells(&in_hand), vec![scope_tell("scope-in-hand", "u", "s")]);

    let waiting = planned(
        &f,
        job_of(
            Job::RecordScopeBegin,
            &["u", "w"],
            &[
                ("objective", Some("Two")),
                ("later", None),
                ("part-of", Some("none")),
            ],
        ),
    );
    assert!(waiting.hooks.is_empty());

    f.put("u/scope/p", &scope_record("Parent", "waiting", "unit#u"));
    f.put(
        "u/scope/p2",
        &scope_record("Parent two", "waiting", "unit#u"),
    );
    let child = planned(
        &f,
        job_of(
            Job::RecordScopeBegin,
            &["u", "c"],
            &[
                ("objective", Some("Child")),
                ("part-of", Some("unit#u/scope/p")),
            ],
        ),
    );
    assert_eq!(
        tells(&child),
        vec![
            scope_tell("scope-in-hand", "u", "c"),
            scope_tell("scope-in-hand", "u", "p"),
        ]
    );
    assert!(put_value(&child, "u/scope/p")
        .expect("parent put")
        .contains("status: \"in_hand\"\n"));

    let later_child = planned(
        &f,
        job_of(
            Job::RecordScopeBegin,
            &["u", "c2"],
            &[
                ("objective", Some("Child for later")),
                ("later", None),
                ("part-of", Some("unit#u/scope/p2")),
            ],
        ),
    );
    assert_eq!(
        tells(&later_child),
        vec![scope_tell("scope-in-hand", "u", "p2")]
    );
    assert!(put_value(&later_child, "u/scope/p2")
        .expect("parent put")
        .contains("status: \"in_hand\"\n"));
}

#[test]
fn scope_turn_to_emits_scope_in_hand_and_park_emits_none() {
    let mut f = base();
    f.put("u/scope/s", &scope_record("Waiting", "waiting", "unit#u"));
    f.put("u/scope/h", &scope_record("Running", "in_hand", "unit#u"));
    let turned = planned(&f, job_of(Job::RecordScopeTurnTo, &["u", "s"], &[]));
    assert_eq!(tells(&turned), vec![scope_tell("scope-in-hand", "u", "s")]);
    let parked = planned(&f, job_of(Job::RecordScopePark, &["u", "h"], &[]));
    assert!(parked.hooks.is_empty());
}

// ---------------------------------------------------------------- plan edits

#[test]
fn plan_add_and_tick_emit_scope_in_hand_only_when_they_turn_a_waiting_scope() {
    let mut f = base();
    f.put("u/scope/s", &scope_with_plan("waiting", "[ ] One"));
    f.put("u/scope/h", &scope_with_plan("in_hand", "[ ] One"));
    f.put("u/scope/t", &scope_with_plan("waiting", "[x] One"));

    let add_waiting = planned(
        &f,
        job_of(Job::RecordPlanAdd, &["u", "s"], &[("line", Some("Two"))]),
    );
    assert_eq!(
        tells(&add_waiting),
        vec![scope_tell("scope-in-hand", "u", "s")]
    );

    let add_running = planned(
        &f,
        job_of(Job::RecordPlanAdd, &["u", "h"], &[("line", Some("Two"))]),
    );
    assert!(add_running.hooks.is_empty());

    let tick_waiting = planned(
        &f,
        job_of(Job::RecordPlanTick, &["u", "s"], &[("line", Some("1"))]),
    );
    assert_eq!(
        tells(&tick_waiting),
        vec![scope_tell("scope-in-hand", "u", "s")]
    );

    let tick_running = planned(
        &f,
        job_of(Job::RecordPlanTick, &["u", "h"], &[("line", Some("1"))]),
    );
    assert!(tick_running.hooks.is_empty());

    let tick_already = planned(
        &f,
        job_of(Job::RecordPlanTick, &["u", "t"], &[("line", Some("1"))]),
    );
    assert!(tick_already.hooks.is_empty());
    assert!(tick_already.writes.is_empty());
}

// ---------------------------------------------------------------- scope update

#[test]
fn scope_update_unticking_a_waiting_scope_turns_it_and_emits_scope_in_hand() {
    let mut f = base();
    f.put("u/scope/s", &scope_with_plan("waiting", "[x] One"));
    f.put("u/scope/w", &scope_record("Waiting", "waiting", "unit#u"));
    let unticked = planned(
        &f,
        job_of(
            Job::RecordScopeUpdate,
            &["u", "s"],
            &[
                ("part", Some("plan")),
                ("line", Some("1")),
                ("set", Some("unticked")),
                ("changed", Some("done too early")),
            ],
        ),
    );
    assert_eq!(
        tells(&unticked),
        vec![scope_tell("scope-in-hand", "u", "s")]
    );
    assert!(put_value(&unticked, "u/scope/s")
        .expect("scope put")
        .contains("status: \"in_hand\"\n"));

    let other = planned(
        &f,
        job_of(
            Job::RecordScopeUpdate,
            &["u", "w"],
            &[
                ("part", Some("objective")),
                ("set", Some("New objective")),
                ("changed", Some("clearer")),
            ],
        ),
    );
    assert!(other.hooks.is_empty());
    assert!(put_value(&other, "u/scope/w")
        .expect("scope put")
        .contains("status: \"waiting\"\n"));
}

// ---------------------------------------------------------------- conclude, drop, reopen

#[test]
fn scope_conclude_drop_and_reopen_emit_their_points() {
    let mut f = base();
    f.put("u/scope/c", &scope_record("Waiting", "waiting", "unit#u"));
    f.put("u/scope/i", &scope_record("Running", "in_hand", "unit#u"));
    f.put("u/scope/x", &scope_record("Droppable", "waiting", "unit#u"));
    f.put("u/scope/y", &scope_record("Closed", "concluded", "unit#u"));

    let concluded_waiting = planned(
        &f,
        job_of(
            Job::RecordScopeConclude,
            &["u", "c"],
            &[("outcome", Some("Done"))],
        ),
    );
    assert_eq!(
        tells(&concluded_waiting),
        vec![scope_tell("scope-concluded", "u", "c")]
    );

    let concluded_running = planned(
        &f,
        job_of(
            Job::RecordScopeConclude,
            &["u", "i"],
            &[("outcome", Some("Done"))],
        ),
    );
    assert_eq!(
        tells(&concluded_running),
        vec![scope_tell("scope-concluded", "u", "i")]
    );

    let dropped = planned(
        &f,
        job_of(
            Job::RecordScopeDrop,
            &["u", "x"],
            &[("why", Some("not needed"))],
        ),
    );
    assert_eq!(tells(&dropped), vec![scope_tell("scope-dropped", "u", "x")]);

    let reopened = planned(
        &f,
        job_of(
            Job::RecordScopeReopen,
            &["u", "y"],
            &[("changed", Some("one more pass"))],
        ),
    );
    assert_eq!(
        tells(&reopened),
        vec![scope_tell("scope-reopened", "u", "y")]
    );
}

// ---------------------------------------------------------------- findings

#[test]
fn finding_settle_and_replace_turn_a_waiting_scope_and_tell_scope_in_hand() {
    let mut f = base();
    f.put("u/scope/s", &scope_record("Waiting", "waiting", "unit#u"));
    f.put("u/scope/h", &scope_record("Running", "in_hand", "unit#u"));
    f.put(
        "u/scope/s2",
        &scope_record("Waiting two", "waiting", "unit#u"),
    );
    f.put("u/finding/F1", &finding_record("Old statement", "stands"));

    let settled_waiting = planned(
        &f,
        job_of(
            Job::RecordFindingSettle,
            &["u", "F2"],
            &[
                ("statement", Some("The form posts city")),
                ("reason", Some("checked")),
                ("in", Some("s")),
            ],
        ),
    );
    assert_eq!(
        tells(&settled_waiting),
        vec![scope_tell("scope-in-hand", "u", "s")]
    );
    assert!(put_value(&settled_waiting, "u/scope/s")
        .expect("scope put")
        .contains("status: \"in_hand\"\n"));

    let settled_running = planned(
        &f,
        job_of(
            Job::RecordFindingSettle,
            &["u", "F3"],
            &[
                ("statement", Some("Another truth")),
                ("reason", Some("checked")),
            ],
        ),
    );
    assert!(settled_running.hooks.is_empty());

    let replaced = planned(
        &f,
        job_of(
            Job::RecordFindingReplace,
            &["u", "F4"],
            &[
                ("replaces", Some("F1")),
                ("statement", Some("New statement")),
                ("reason", Some("superseded")),
                ("in", Some("s2")),
            ],
        ),
    );
    assert_eq!(
        tells(&replaced),
        vec![scope_tell("scope-in-hand", "u", "s2")]
    );
}

// ---------------------------------------------------------------- joined wait arrived + settle

#[test]
fn wait_arrived_riding_a_finding_settle_turns_a_waiting_scope_and_tells() {
    let mut f = base();
    f.put("u/scope/w", &scope_record("Waiting", "waiting", "unit#u"));
    f.put("u/wait/w1", &wait_record(&[]));
    let joined = planned(
        &f,
        job_of(
            Job::RecordWaitArrived,
            &["u", "w1", "F1"],
            &[
                ("statement", Some("The form posts city")),
                ("reason", Some("checked")),
                ("in", Some("w")),
            ],
        ),
    );
    assert_eq!(tells(&joined), vec![scope_tell("scope-in-hand", "u", "w")]);
    assert!(put_value(&joined, "u/scope/w")
        .expect("scope put")
        .contains("status: \"in_hand\"\n"));
}

// ---------------------------------------------------------------- lanes

#[test]
fn lane_delegate_from_a_waiting_scope_turns_it_and_tells_and_lane_report_tells_none() {
    let mut f = base();
    f.put("u/scope/s", &scope_record("Waiting", "waiting", "unit#u"));
    f.put("u/scope/h", &scope_record("Running", "in_hand", "unit#u"));
    let fresh_flags = [
        LANE_FLAGS[0],
        LANE_FLAGS[1],
        LANE_FLAGS[2],
        LANE_FLAGS[3],
        LANE_FLAGS[4],
        ("part-of", Some("s")),
    ];
    let delegated = planned(
        &f,
        job_of(Job::RecordLaneDelegate, &["u", "w"], &fresh_flags),
    );
    assert_eq!(
        tells(&delegated),
        vec![scope_tell("scope-in-hand", "u", "s")]
    );
    assert!(put_value(&delegated, "u/scope/s")
        .expect("scope put")
        .contains("status: \"in_hand\"\n"));
    apply_plan(&mut f, &delegated);

    let running_flags = [
        LANE_FLAGS[0],
        LANE_FLAGS[1],
        LANE_FLAGS[2],
        LANE_FLAGS[3],
        LANE_FLAGS[4],
        ("part-of", Some("h")),
    ];
    let from_running = planned(
        &f,
        job_of(Job::RecordLaneDelegate, &["u", "w2"], &running_flags),
    );
    assert!(from_running.hooks.is_empty());

    let reported = planned(
        &f,
        Job::RecordLaneReport(rj(
            &["u", "w"],
            &[],
            "CHANGED :: wrote the export\nLEFT_ON_DISK :: none\n",
        )),
    );
    assert!(reported.hooks.is_empty());
}

// ---------------------------------------------------------------- non-firing acts

#[test]
fn rhythm_stamp_and_plain_note_and_wait_emit_no_hook() {
    let mut f = base();
    f.rhythm("r", &[("OPEN", "start")]);
    let noted = planned(
        &f,
        job_of(
            Job::RecordNoteAdd,
            &["u"],
            &[("what", Some("a plain note")), ("rhythm", Some("r 1 OPEN"))],
        ),
    );
    assert!(noted.hooks.is_empty());
    let waited = planned(
        &f,
        job_of(
            Job::RecordWaitOn,
            &["u"],
            &[
                ("on", Some("human")),
                ("for", Some("an answer")),
                ("about", Some("none")),
                ("rhythm", Some("r 1 OPEN")),
            ],
        ),
    );
    assert!(waited.hooks.is_empty());
}
