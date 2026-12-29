//! Direct tests of family one's unit commands: begin, close, reopen, and update, pinning stored
//! bytes, answers, refusals, traces, and the stamp seam.

#![cfg(test)]

use std::collections::{HashMap, HashSet};

use ctx_core::contract::{
    AddressOutcome, Answer, Ask, Code, Data, Decision, GroupAnswer, Lacked, Landing, ListAnswer,
    Plan, RefusalKind, RhythmInForce, RhythmStep, Write,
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

fn rj(operands: &[&str], flags: &[(&str, Option<&str>)]) -> RecordJob {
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
        stdin: Vec::new(),
        now: NOW.as_bytes().to_vec(),
        today: TODAY.as_bytes().to_vec(),
        lane: None,
        json: false,
    }
}

fn unit_job(f: fn(RecordJob) -> Job, operands: &[&str], flags: &[(&str, Option<&str>)]) -> Job {
    f(rj(operands, flags))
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

fn planned(fake: &Fake, job: Job) -> (Plan, Data, Job) {
    let (d, data) = run(fake, job.clone());
    match d {
        Decision::Planned(p) => (p, data, job),
        other => panic!("expected planned, got {}", describe(&other)),
    }
}

fn describe(d: &Decision) -> String {
    match d {
        Decision::Refused(r) => refusal_line(r),
        other => format!("{other:?}"),
    }
}

fn refusal_line(r: &ctx_core::contract::Refusal) -> String {
    match &r.kind {
        RefusalKind::RecordCommand { act, why, next } => {
            let mut s = String::from("refused: ");
            if !act.is_empty() {
                s.push_str(&String::from_utf8_lossy(act));
                s.push_str(": ");
            }
            s.push_str(&String::from_utf8_lossy(why));
            if !next.is_empty() {
                s.push_str("; ");
                s.push_str(&String::from_utf8_lossy(next));
            }
            s
        }
        other => format!("{other:?}"),
    }
}

fn refused(fake: &Fake, job: Job) -> (String, Code) {
    let (d, _) = run(fake, job);
    match d {
        Decision::Refused(r) => {
            let code = r.code;
            (refusal_line(&r), code)
        }
        other => panic!("expected refusal, got {}", describe(&other)),
    }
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

fn trace_values(plan: &Plan) -> Vec<String> {
    let mut out = Vec::new();
    for w in &plan.writes {
        if let Write::PutIf { key: k, value, .. } = w {
            if k.as_bytes().starts_with(b"_trace/") {
                out.push(String::from_utf8(value.clone()).expect("utf8"));
            }
        }
    }
    out
}

fn unit_record(unit: &str, objective: &str, status: &str, extra: &str) -> String {
    let mut s = format!("title: \"{unit}\"\nobjective: \"{objective}\"\nstatus: \"{status}\"\n");
    if !extra.is_empty() {
        s.push_str(extra);
        s.push('\n');
    }
    s.push_str("_born: \"2026-12-25T09:00:00.000001Z\"\n_changed: \"2026-12-25T09:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n");
    s
}

fn scope_record(objective: &str, status: &str, part_of: &str, extra: &str) -> String {
    let mut s = format!("objective: \"{objective}\"\n");
    if !extra.is_empty() {
        s.push_str(extra);
        s.push('\n');
    }
    s.push_str(&format!("status: \"{status}\"\npart_of: \"{part_of}\"\n"));
    s.push_str("_born: \"2026-12-25T09:01:00.000002Z\"\n_changed: \"2026-12-25T09:01:00.000002Z\"\n_change: \"not_said\"\n_version: \"1\"\n");
    s
}

use ctx_core::unit_records::stamp::{check_stamp_against, parse_stamp_flag, resolve_stamp};
use ctx_core::unit_records::RhythmStamp;

fn work_rhythm(fake: &mut Fake) {
    fake.rhythm(
        "work",
        &[
            ("GATHER", "the facts"),
            ("DISCUSS", "the conversation"),
            ("DECIDE", "the human settles"),
            ("BACKLOG", "the queue"),
            ("EXECUTE", "the work"),
            ("EXECUTE2", "more work"),
            ("GUARDS", "the checks"),
            ("REVIEW", "the look"),
            ("LAND", "the landing"),
        ],
    );
}

#[test]
fn stamp_flag_parses_and_checks_against_the_steps() {
    let stamp = parse_stamp_flag(b"work 7 GUARDS").expect("stamp");
    assert_eq!(
        stamp,
        RhythmStamp {
            name: b"work".to_vec(),
            step: 7,
            gate: b"GUARDS".to_vec(),
        }
    );
    assert!(parse_stamp_flag(b"work").is_none());
    assert!(parse_stamp_flag(b"work 0 GUARDS").is_none());
    assert!(parse_stamp_flag(b"work x GUARDS").is_none());
    let steps = vec![
        RhythmStep {
            step: 1,
            gate: b"GATHER".to_vec(),
            outcome: b"facts".to_vec(),
        },
        RhythmStep {
            step: 2,
            gate: b"LAND".to_vec(),
            outcome: b"landing".to_vec(),
        },
    ];
    let line = check_stamp_against(&stamp, &steps[..1], b"scope park").unwrap_err();
    assert_eq!(line.act, b"scope park");
    assert_eq!(
        String::from_utf8(line.why).unwrap(),
        "the stamp work 7 GUARDS names no step of rhythm work"
    );
    assert_eq!(
        String::from_utf8(line.next).unwrap(),
        "see its gates (ctx rhythm show work)"
    );
    let good = RhythmStamp {
        name: b"work".to_vec(),
        step: 1,
        gate: b"GATHER".to_vec(),
    };
    assert_eq!(
        check_stamp_against(&good, &steps, b"scope park").unwrap(),
        b"next gate: 2 LAND: landing\n"
    );
    let last = RhythmStamp {
        name: b"work".to_vec(),
        step: 2,
        gate: b"LAND".to_vec(),
    };
    assert_eq!(
        check_stamp_against(&last, &steps, b"scope park").unwrap(),
        b"next gate: none; work ends at 2 LAND\n"
    );
}

#[test]
fn stamp_on_unit_begin_stores_the_block_and_prints_the_next_gate() {
    let mut fake = Fake::new();
    work_rhythm(&mut fake);
    let job = unit_job(
        Job::RecordUnitBegin,
        &["u"],
        &[
            ("objective", Some("Objective")),
            ("rhythm", Some("work 6 EXECUTE2")),
        ],
    );
    let (plan, data, job) = planned(&fake, job);
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        out,
        "begun unit u: Objective\nnext: begin a scope (ctx unit scope begin u <name> --objective=...)\nnext gate: 7 GUARDS: the checks\n"
    );
    let stored = put_value(&plan, "u").unwrap();
    assert!(
        stored.contains("rhythm_stamp ::\n  name: \"work\"\n  step: \"6\"\n  gate: \"EXECUTE2\"\n"),
        "{stored}"
    );
}

#[test]
fn stamp_on_scope_act_writes_the_unit_stamp_and_keeps_the_earlier_one_in_trace() {
    let mut fake = Fake::new();
    work_rhythm(&mut fake);
    fake.put(
        "garden-sensors",
        &unit_record(
            "garden-sensors",
            "Sensors",
            "active",
            "rhythm_stamp ::\n  name: \"work\"\n  step: \"6\"\n  gate: \"EXECUTE2\"",
        ),
    );
    fake.put(
        "garden-sensors/scope/solar-power",
        &scope_record(
            "Run the board on a small solar panel",
            "waiting",
            "unit#garden-sensors",
            "",
        ),
    );
    let job = unit_job(
        Job::RecordScopeTurnTo,
        &["garden-sensors", "solar-power"],
        &[("rhythm", Some("work 7 GUARDS"))],
    );
    let (plan, data, job) = planned(&fake, job);
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        out,
        "solar-power is in hand: Run the board on a small solar panel\n  chain: the unit > solar-power\nnext: work in it\nnext gate: 8 REVIEW: the look\n"
    );
    let unit_put = put_value(&plan, "garden-sensors").expect("unit stamp put");
    assert!(
        unit_put.contains("rhythm_stamp ::\n  name: \"work\"\n  step: \"7\"\n  gate: \"GUARDS\"\n"),
        "{unit_put}"
    );
    assert!(
        unit_put.contains("_change: \"not_said\"\n_version: \"2\"\n"),
        "{unit_put}"
    );
    let traces = trace_values(&plan);
    let unit_trace = traces
        .iter()
        .find(|t| t.contains("record: \"unit#garden-sensors\"\n"))
        .expect("unit trace");
    assert!(
        unit_trace.contains("step: \"6\""),
        "earlier stamp kept: {unit_trace}"
    );
    assert!(unit_trace.contains("gate: \"EXECUTE2\""), "{unit_trace}");
    let scope_put = put_value(&plan, "garden-sensors/scope/solar-power").unwrap();
    assert!(scope_put.contains("status: \"in_hand\"\n"), "{scope_put}");
}

#[test]
fn stamp_at_the_last_step_prints_the_last_step_line() {
    let mut fake = Fake::new();
    work_rhythm(&mut fake);
    let job = unit_job(
        Job::RecordUnitBegin,
        &["u"],
        &[
            ("objective", Some("Objective")),
            ("rhythm", Some("work 9 LAND")),
        ],
    );
    let (plan, data, job) = planned(&fake, job);
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert!(
        out.ends_with("next gate: none; work ends at 9 LAND\n"),
        "{out}"
    );
}

#[test]
fn stamp_refusals_name_the_act_and_the_malformed_flag() {
    let mut fake = Fake::new();
    work_rhythm(&mut fake);
    fake.put(
        "garden-sensors",
        &unit_record("garden-sensors", "Sensors", "active", ""),
    );
    fake.put(
        "garden-sensors/scope/solar-power",
        &scope_record("Run the board", "waiting", "unit#garden-sensors", ""),
    );
    let (line, code) = refused(
        &fake,
        unit_job(
            Job::RecordScopeTurnTo,
            &["garden-sensors", "solar-power"],
            &[("rhythm", Some("gone 1 GATHER"))],
        ),
    );
    assert_eq!(
        line,
        "refused: scope turn-to: gone names no rhythm; see the rhythms (ctx rhythm list)"
    );
    assert_eq!(code, ctx_core::contract::ERR_ENTITY_NOT_FOUND);

    let (line, code) = refused(
        &fake,
        unit_job(
            Job::RecordScopeTurnTo,
            &["garden-sensors", "solar-power"],
            &[("rhythm", Some("work 1 WRONG"))],
        ),
    );
    assert_eq!(
        line,
        "refused: scope turn-to: the stamp work 1 WRONG names no step of rhythm work; see its gates (ctx rhythm show work)"
    );
    assert_eq!(code, ctx_core::contract::ERR_INVALID_ARGUMENT);

    let (line, code) = refused(
        &fake,
        unit_job(
            Job::RecordScopeTurnTo,
            &["garden-sensors", "solar-power"],
            &[("rhythm", Some("work"))],
        ),
    );
    assert_eq!(
        line,
        "refused: scope turn-to: the stamp work is malformed; give the rhythm name, step, and gate (--rhythm=\"<name> <N> <GATE>\")"
    );
    assert_eq!(code, ctx_core::contract::ERR_INVALID_ARGUMENT);
}

#[test]
fn rhythm_stamp_is_never_an_update_part() {
    let mut fake = Fake::new();
    work_rhythm(&mut fake);
    fake.put("u", &unit_record("u", "Objective", "active", ""));
    let (line, _) = refused(
        &fake,
        unit_job(
            Job::RecordUnitUpdate,
            &["u"],
            &[
                ("part", Some("rhythm_stamp")),
                ("set", Some("x")),
                ("changed", Some("why")),
            ],
        ),
    );
    assert_eq!(
        line,
        "refused: update: unknown part rhythm_stamp; give one part and one form (--replace/--with, --add, or --set) with --changed or --wrong"
    );
    fake.put("u/scope/s", &scope_record("Obj", "in_hand", "unit#u", ""));
    let (line, _) = refused(
        &fake,
        unit_job(
            Job::RecordScopeUpdate,
            &["u", "s"],
            &[
                ("part", Some("rhythm_stamp")),
                ("set", Some("x")),
                ("changed", Some("why")),
            ],
        ),
    );
    assert_eq!(
        line,
        "refused: scope update: unknown part rhythm_stamp; give one part and one form (--replace/--with, --add, or --set) with --changed or --wrong"
    );
}

#[test]
fn resolve_stamp_asks_rhythm_in_force_once_and_returns_the_line() {
    let mut fake = Fake::new();
    work_rhythm(&mut fake);
    let job = rj(&["u"], &[("rhythm", Some("work 7 GUARDS"))]);
    let mut data = Data::new();
    let resolved = loop {
        match resolve_stamp(
            &job,
            &data,
            ctx_core::contract::Function::RecordScopeTurnTo,
            b"scope turn-to",
        ) {
            Ok(v) => break v.expect("stamp"),
            Err(Decision::Lacked(lack)) => data.add(fake.answer(&lack)),
            Err(other) => panic!("unexpected {}", describe(&other)),
        }
    };
    assert_eq!(resolved.gate_line, b"next gate: 8 REVIEW: the look\n");
    assert_eq!(resolved.stamp.step, 7);
}
