//! Direct tests of family one's unit commands: begin, close, reopen, and update, pinning stored
//! bytes, answers, refusals, traces, and the stamp seam.

#![cfg(test)]

use std::collections::{HashMap, HashSet};

use ctx_core::contract::{
    AddressOutcome, Answer, Ask, Code, Data, Decision, GroupAnswer, Key, Lacked, Landing,
    ListAnswer, Plan, RefusalKind, RhythmInForce, RhythmStep, Write,
};
use ctx_core::job::{Caller, Job, RecordFlag, RecordJob};
use ctx_core::unit_records::declarations::unit_declarations;
use ctx_core::wire::unit_text;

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
    fn see(&mut self, address: &str) {
        self.seen.insert(address.as_bytes().to_vec());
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

fn out_of(fake: &Fake, job: Job) -> String {
    let (plan, data, job) = planned(fake, job);
    let land = Landing::all();
    match job.answer(&data, &plan, &land) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).expect("utf8"),
        other => panic!("expected record answer, got {other:?}"),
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

// ---------------------------------------------------------------- begin

#[test]
fn unit_begin_pinned_answer_and_stored_bytes() {
    let fake = Fake::new();
    let job = unit_job(
        Job::RecordUnitBegin,
        &["signup-city"],
        &[(
            "objective",
            Some("The welcome mail greets a reader with the city typed on the signup form"),
        )],
    );
    let (plan, data, job) = planned(&fake, job);
    let expected = "begun unit signup-city: The welcome mail greets a reader with the city typed on the signup form\nnext: begin a scope (ctx unit scope begin signup-city <name> --objective=...)\n";
    match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => {
            assert_eq!(String::from_utf8(out).unwrap(), expected)
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(
        put_value(&plan, "signup-city").expect("unit put"),
        "title: \"signup-city\"\nobjective: \"The welcome mail greets a reader with the city typed on the signup form\"\nstatus: \"active\"\n_born: \"2026-12-25T10:00:00.000001Z\"\n_changed: \"2026-12-25T10:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n"
    );
    assert!(trace_values(&plan).is_empty(), "birth leaves no trace");
}

#[test]
fn unit_begin_refuses_missing_objective_and_existing_unit() {
    let fake = Fake::new();
    let (line, code) = refused(&fake, unit_job(Job::RecordUnitBegin, &["signup-city"], &[]));
    assert_eq!(
        line,
        "refused: begin: objective is required; say what the unit is for (--objective=\"...\")"
    );
    assert_eq!(code, ctx_core::contract::ERR_INVALID_ARGUMENT);

    let mut fake = Fake::new();
    fake.put(
        "signup-city",
        &unit_record("signup-city", "Old", "active", ""),
    );
    let (line, code) = refused(
        &fake,
        unit_job(
            Job::RecordUnitBegin,
            &["signup-city"],
            &[("objective", Some("New"))],
        ),
    );
    assert_eq!(
        line,
        "refused: begin: unit signup-city already exists; pick another name"
    );
    assert_eq!(code, ctx_core::contract::ERR_ENTITY_EXISTS);

    let (line, _) = refused(
        &fake,
        unit_job(
            Job::RecordUnitBegin,
            &["orders-csv"],
            &[
                ("objective", Some("A CSV")),
                ("part-of", Some("unit#corner-shop/scope/gone")),
            ],
        ),
    );
    assert_eq!(
        line,
        "refused: begin: unit#corner-shop/scope/gone names nothing; a scope address is unit#corner-shop/scope/<slug>, with ctx unit load corner-shop listing the scopes that exist, or drop the flag (--part-of)"
    );
}

#[test]
fn unit_begin_part_of_writes_the_master_wait_and_pinned_answer() {
    let mut fake = Fake::new();
    fake.put(
        "corner-shop",
        &unit_record("corner-shop", "Corner shop", "active", ""),
    );
    fake.put(
        "corner-shop/scope/orders-export",
        "objective: \"Export orders\"\nplan ::\n  [ ] write the CSV\nstatus: \"in_hand\"\npart_of: \"unit#corner-shop\"\n_born: \"2026-12-25T09:01:00.000002Z\"\n_changed: \"2026-12-25T09:01:00.000002Z\"\n_change: \"not_said\"\n_version: \"1\"\n",
    );
    let job = unit_job(
        Job::RecordUnitBegin,
        &["orders-csv"],
        &[
            (
                "objective",
                Some("A command that writes the month s orders as a CSV for the bookkeeper"),
            ),
            ("part-of", Some("unit#corner-shop/scope/orders-export")),
        ],
    );
    let (plan, data, job) = planned(&fake, job);
    let expected = "begun unit orders-csv: A command that writes the month s orders as a CSV for the bookkeeper\n  part of unit#corner-shop/scope/orders-export; a wait now stands in corner-shop: w1 on unit orders-csv, about orders-export\nnext: begin a scope (ctx unit scope begin orders-csv <name> --objective=...)\n";
    match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => {
            assert_eq!(String::from_utf8(out).unwrap(), expected)
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(
        put_value(&plan, "corner-shop/wait/w1").expect("wait put"),
        "on: \"unit\"\nfor: \"A command that writes the month s orders as a CSV for the bookkeeper\"\nabout: \"unit#corner-shop/scope/orders-export\"\nstatus: \"open\"\nchild: \"unit#orders-csv\"\n_born: \"2026-12-25T10:00:00.000001Z\"\n_changed: \"2026-12-25T10:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n"
    );
    assert_eq!(
        put_value(&plan, "orders-csv").expect("unit put"),
        "title: \"orders-csv\"\nobjective: \"A command that writes the month s orders as a CSV for the bookkeeper\"\nstatus: \"active\"\npart_of: \"unit#corner-shop/scope/orders-export\"\n_born: \"2026-12-25T10:00:00.000001Z\"\n_changed: \"2026-12-25T10:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n"
    );
}

#[test]
fn unit_begin_note_rides_about_no_scope() {
    let fake = Fake::new();
    let job = unit_job(
        Job::RecordUnitBegin,
        &["signup-form"],
        &[
            ("objective", Some("Ship the signup form's field checks")),
            ("note", Some("the human: start here")),
        ],
    );
    let (plan, data, job) = planned(&fake, job);
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert!(out.contains("  noted n1, about no scope\n"), "{out}");
    assert_eq!(
        put_value(&plan, "signup-form/note/n1").expect("note put"),
        "text: \"the human: start here\"\nsaid_by: \"human\"\nstatus: \"in_front\"\n_born: \"2026-12-25T10:00:00.000001Z\"\n_changed: \"2026-12-25T10:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n"
    );
}

// ---------------------------------------------------------------- close

#[test]
fn unit_close_pinned_simple_answer_and_stored_status() {
    let mut fake = Fake::new();
    fake.put(
        "signup-city",
        &unit_record(
            "signup-city",
            "The welcome mail greets readers with their city; city stays optional",
            "active",
            "",
        ),
    );
    fake.put(
        "signup-city/finding/CITY_OPTIONAL",
        "statement: \"City stays optional\"\nstatus: \"stands\"\n_version: \"1\"\n",
    );
    let job = unit_job(
        Job::RecordUnitClose,
        &["signup-city"],
        &[(
            "outcome",
            Some("The welcome mail greets readers with their city; city stays optional"),
        )],
    );
    let (plan, data, job) = planned(&fake, job);
    let expected = "closed unit signup-city: The welcome mail greets readers with their city; city stays optional\n  findings that stand: CITY_OPTIONAL\n  close gates: none\nnext: nothing; a later turn on this unit starts with ctx unit reopen signup-city\n";
    match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => {
            assert_eq!(String::from_utf8(out).unwrap(), expected)
        }
        other => panic!("{other:?}"),
    }
    let stored = put_value(&plan, "signup-city").expect("unit put");
    assert!(stored.contains("status: \"closed\"\n"), "{stored}");
    assert!(stored.contains(
        "outcome: \"The welcome mail greets readers with their city; city stays optional\"\n"
    ));
    assert!(stored.contains("_change: \"not_said\"\n_version: \"2\"\n"));
}

#[test]
fn unit_close_names_installed_close_gates_in_one_line() {
    let mut fake = Fake::new();
    fake.put(
        "signup-city",
        &unit_record(
            "signup-city",
            "The welcome mail greets readers with their city; city stays optional",
            "active",
            "",
        ),
    );
    let job = unit_job(
        Job::RecordUnitClose,
        &["signup-city"],
        &[
            ("outcome", Some("Greets readers by city")),
            ("close-gate", Some("ctx docs gate")),
            ("close-gate", Some("ctx lint gate")),
        ],
    );
    let (plan, data, job) = planned(&fake, job);
    let expected = "closed unit signup-city: Greets readers by city\n  findings that stand: none\n  close gates: ctx docs gate, ctx lint gate\nnext: nothing; a later turn on this unit starts with ctx unit reopen signup-city\n";
    match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => {
            assert_eq!(String::from_utf8(out).unwrap(), expected)
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn unit_close_refuses_missing_outcome_open_scopes_open_waits_and_double_close() {
    let mut fake = Fake::new();
    fake.put("u", &unit_record("u", "Objective", "active", ""));
    let (line, code) = refused(&fake, unit_job(Job::RecordUnitClose, &["u"], &[]));
    assert_eq!(
        line,
        "refused: close: unit u has no outcome; say what the unit ended with (--outcome=\"...\")"
    );
    assert_eq!(code, ctx_core::contract::ERR_INVALID_ARGUMENT);

    let mut fake = Fake::new();
    fake.put(
        "signup-city",
        &unit_record("signup-city", "Objective", "active", ""),
    );
    fake.put(
        "signup-city/scope/unsubscribe-name",
        "objective: \"Unsubscribe\"\nstatus: \"waiting\"\npart_of: \"none\"\n_born: \"2026-12-25T09:01:00.000002Z\"\n_changed: \"2026-12-25T09:01:00.000002Z\"\n_change: \"not_said\"\n_version: \"1\"\n",
    );
    let (line, code) = refused(
        &fake,
        unit_job(
            Job::RecordUnitClose,
            &["signup-city"],
            &[("outcome", Some("Done"))],
        ),
    );
    assert_eq!(
        line,
        "refused: unit signup-city has open scopes unsubscribe-name; conclude or drop each (ctx unit scope conclude, ctx unit scope drop) first"
    );
    assert_eq!(code, ctx_core::contract::ERR_INVALID_TRANSITION);

    let mut fake = Fake::new();
    fake.put("u", &unit_record("u", "Objective", "active", ""));
    fake.put(
        "u/wait/w2",
        "on: \"Okan\"\nfor: \"a date\"\ndate: \"2026-12-19\"\nstatus: \"open\"\n_born: \"2026-12-25T09:04:00.000004Z\"\n_changed: \"2026-12-25T09:04:00.000004Z\"\n_change: \"not_said\"\n_version: \"1\"\n",
    );
    let (line, code) = refused(
        &fake,
        unit_job(Job::RecordUnitClose, &["u"], &[("outcome", Some("Done"))]),
    );
    assert_eq!(
        line,
        "refused: unit u has open waits w2 about no scope; let each arrive or let it go first (ctx unit wait arrived, ctx unit wait let-go)"
    );
    assert_eq!(code, ctx_core::contract::ERR_INVALID_TRANSITION);

    let mut fake = Fake::new();
    fake.put(
        "u",
        &unit_record("u", "Objective", "closed", "outcome: \"Done\""),
    );
    let (line, code) = refused(
        &fake,
        unit_job(Job::RecordUnitClose, &["u"], &[("outcome", Some("Done"))]),
    );
    assert_eq!(
        line,
        "refused: close: unit u is already closed; a later turn on it starts with ctx unit reopen u"
    );
    assert_eq!(code, ctx_core::contract::ERR_INVALID_TRANSITION);

    let (line, _) = refused(
        &fake,
        unit_job(
            Job::RecordUnitClose,
            &["gone"],
            &[("outcome", Some("Done"))],
        ),
    );
    assert_eq!(
        line,
        "refused: close: unit gone names nothing; check the name (ctx unit list)"
    );
}

#[test]
fn unit_close_handback_writes_the_master_wait_and_pinned_answer() {
    let mut fake = Fake::new();
    fake.put(
        "orders-csv",
        &unit_record(
            "orders-csv",
            "A command that writes the month s orders as a CSV for the bookkeeper",
            "active",
            "part_of: \"unit#corner-shop/scope/orders-export\"",
        ),
    );
    fake.put(
        "corner-shop",
        &unit_record("corner-shop", "Corner shop", "active", ""),
    );
    fake.put(
        "corner-shop/scope/orders-export",
        "objective: \"Export orders\"\nplan ::\n  [ ] write the CSV\nstatus: \"in_hand\"\npart_of: \"unit#corner-shop\"\n_born: \"2026-12-25T09:01:00.000002Z\"\n_changed: \"2026-12-25T09:01:00.000002Z\"\n_change: \"not_said\"\n_version: \"1\"\n",
    );
    fake.put(
        "corner-shop/wait/w1",
        "on: \"unit\"\nfor: \"Export\"\nabout: \"unit#corner-shop/scope/orders-export\"\nstatus: \"open\"\nchild: \"unit#orders-csv\"\n_born: \"2026-12-25T09:02:00.000003Z\"\n_changed: \"2026-12-25T09:02:00.000003Z\"\n_change: \"not_said\"\n_version: \"1\"\n",
    );
    fake.put(
        "orders-csv/finding/AMOUNTS_IN_EUROS",
        "statement: \"Amounts are euros\"\nstatus: \"stands\"\n_version: \"1\"\n",
    );
    let job = unit_job(
        Job::RecordUnitClose,
        &["orders-csv"],
        &[(
            "outcome",
            Some("export-orders --month=YYYY-MM writes the CSV; totals in euros; commit 7d01e3a"),
        )],
    );
    let (plan, data, job) = planned(&fake, job);
    let expected = "closed unit orders-csv: export-orders --month=YYYY-MM writes the CSV; totals in euros; commit 7d01e3a\n  findings that stand: AMOUNTS_IN_EUROS\n  handed back: the outcome arrived on w1 in unit corner-shop, about orders-export, and closed it\n  corner-shop shows it as new at its next load\n  close gates: none\nnext: nothing; a later turn on this unit starts with ctx unit reopen orders-csv\n";
    match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => {
            assert_eq!(String::from_utf8(out).unwrap(), expected)
        }
        other => panic!("{other:?}"),
    }
    let wait = put_value(&plan, "corner-shop/wait/w1").expect("wait put");
    assert!(wait.contains("status: \"arrived\"\n"), "{wait}");
    assert!(wait.contains(
        "what: \"export-orders --month=YYYY-MM writes the CSV; totals in euros; commit 7d01e3a\"\n"
    ));
    assert!(wait.contains("read_at: \"unit#orders-csv\"\n"), "{wait}");
    assert!(
        wait.contains("_change: \"not_said\"\n_version: \"2\"\n"),
        "{wait}"
    );
}

// ---------------------------------------------------------------- reopen

#[test]
fn unit_reopen_pinned_answer_retains_outcome_and_traces_why() {
    let mut fake = Fake::new();
    fake.put(
        "garden-sensors",
        &unit_record(
            "garden-sensors",
            "Sensors",
            "closed",
            "outcome: \"Shipped the sensors\"",
        ),
    );
    let job = unit_job(
        Job::RecordUnitReopen,
        &["garden-sensors"],
        &[("changed", Some("the human: spring, the solar panel now"))],
    );
    let (plan, data, job) = planned(&fake, job);
    let expected = "reopened unit garden-sensors, changed: the human: spring, the solar panel now\n  its close stays in its history\nnext: turn to a waiting scope or begin one; a dropped scope comes back with ctx unit scope reopen\n";
    match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => {
            assert_eq!(String::from_utf8(out).unwrap(), expected)
        }
        other => panic!("{other:?}"),
    }
    let stored = put_value(&plan, "garden-sensors").expect("unit put");
    assert!(stored.contains("status: \"active\"\n"), "{stored}");
    assert!(
        stored.contains("outcome: \"Shipped the sensors\"\n"),
        "{stored}"
    );
    assert!(
        stored.contains("_change: \"changed\"\n_version: \"2\"\n"),
        "{stored}"
    );
    let traces = trace_values(&plan);
    assert_eq!(traces.len(), 1);
    assert!(traces[0].contains("why: \"the human: spring, the solar panel now\"\n"));
    assert!(traces[0].contains("change: \"changed\"\n"));
}

#[test]
fn unit_reopen_records_not_said_without_reason_refuses_both_and_unit_not_closed() {
    let mut fake = Fake::new();
    fake.put(
        "u",
        &unit_record("u", "Objective", "closed", "outcome: \"Done\""),
    );
    let out = out_of(&fake, unit_job(Job::RecordUnitReopen, &["u"], &[]));
    assert_eq!(
        out,
        "reopened unit u: not said\n  its close stays in its history\nnext: turn to a waiting scope or begin one; a dropped scope comes back with ctx unit scope reopen\n"
    );
    let job = unit_job(Job::RecordUnitReopen, &["u"], &[]);
    let (plan, _, _) = planned(&fake, job);
    let stored = put_value(&plan, "u").expect("unit put");
    assert!(stored.contains("status: \"active\"\n"), "{stored}");
    assert!(
        stored.contains("_change: \"not_said\"\n_version: \"2\"\n"),
        "{stored}"
    );

    let (line, code) = refused(
        &fake,
        unit_job(
            Job::RecordUnitReopen,
            &["u"],
            &[("changed", Some("a")), ("wrong", Some("b"))],
        ),
    );
    assert_eq!(
        line,
        "refused: reopen: say whether it changed or was wrong, with why (--changed=\"...\" or --wrong=\"...\")"
    );
    assert_eq!(code, ctx_core::contract::ERR_INVALID_ARGUMENT);

    let mut fake = Fake::new();
    fake.put("u", &unit_record("u", "Objective", "active", ""));
    let (line, code) = refused(
        &fake,
        unit_job(
            Job::RecordUnitReopen,
            &["u"],
            &[("wrong", Some("the close was premature"))],
        ),
    );
    assert_eq!(
        line,
        "refused: reopen: unit u is not closed; nothing to take back"
    );
    assert_eq!(code, ctx_core::contract::ERR_INVALID_TRANSITION);
}

// ---------------------------------------------------------------- update

#[test]
fn unit_update_pinned_objective_add_and_trace() {
    let mut fake = Fake::new();
    fake.put(
        "team-handbook",
        &unit_record(
            "team-handbook",
            "A team handbook the studio can hand every new person",
            "active",
            "",
        ),
    );
    let job = unit_job(
        Job::RecordUnitUpdate,
        &["unit#team-handbook"],
        &[
            ("part", Some("objective")),
            ("add", Some(", freelancers included")),
            (
                "changed",
                Some("the human: freelancers get the handbook too"),
            ),
        ],
    );
    let (plan, data, job) = planned(&fake, job);
    let expected = "updated unit#team-handbook, part objective: changed: the human: freelancers get the handbook too\n  before: A team handbook the studio can hand every new person\n  now: A team handbook the studio can hand every new person, freelancers included\n  the trace keeps the whole piece as it stood\nnext: carry on\n";
    match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => {
            assert_eq!(String::from_utf8(out).unwrap(), expected)
        }
        other => panic!("{other:?}"),
    }
    let stored = put_value(&plan, "team-handbook").expect("unit put");
    assert!(stored.contains(
        "objective: \"A team handbook the studio can hand every new person, freelancers included\"\n"
    ));
    assert!(stored.contains("_change: \"changed\"\n_version: \"2\"\n"));
    let traces = trace_values(&plan);
    assert_eq!(traces.len(), 1);
    assert!(traces[0].contains("part: \"objective (text added at the end)\"\n"));
    assert!(traces[0].contains("why: \"the human: freelancers get the handbook too\"\n"));
}

#[test]
fn unit_update_refuses_a_stretch_standing_more_than_once_and_keeps_once_and_missing() {
    // a part holding the stretch twice refuses, naming the part, and plans nothing
    let mut fake = Fake::new();
    let before = unit_record("u", "Ship a door and another door", "active", "");
    fake.put("u", &before);
    let job = unit_job(
        Job::RecordUnitUpdate,
        &["u"],
        &[
            ("part", Some("objective")),
            ("replace", Some("door")),
            ("with", Some("gate")),
            ("changed", Some("the door moved")),
        ],
    );
    let (d, _) = run(&fake, job);
    match d {
        Decision::Refused(r) => {
            assert_eq!(
                refusal_line(&r),
                "refused: update: the text to replace stands more than once in objective of unit u; read it whole (ctx unit get unit#u)"
            );
            assert_eq!(r.code, ctx_core::contract::ERR_INVALID_ARGUMENT);
        }
        other => panic!(
            "a stretch standing twice must refuse at the decision; got {}",
            describe(&other)
        ),
    }
    // nothing written, no trace, no version rise: the stored bytes stand untouched
    assert_eq!(
        fake.keys
            .get(b"u".as_slice())
            .map(|v| String::from_utf8_lossy(v).to_string())
            .unwrap_or_default(),
        before
    );

    // two overlapping matches count as two
    let mut overlap = Fake::new();
    overlap.put("u", &unit_record("u", "aaa", "active", ""));
    let (line, code) = refused(
        &overlap,
        unit_job(
            Job::RecordUnitUpdate,
            &["u"],
            &[
                ("part", Some("objective")),
                ("replace", Some("aa")),
                ("with", Some("b")),
                ("changed", Some("the letters moved")),
            ],
        ),
    );
    assert_eq!(
        line,
        "refused: update: the text to replace stands more than once in objective of unit u; read it whole (ctx unit get unit#u)"
    );
    assert_eq!(code, ctx_core::contract::ERR_INVALID_ARGUMENT);

    // a stretch standing once lands byte for byte as today
    let mut once = Fake::new();
    once.put("u", &unit_record("u", "Ship the door", "active", ""));
    let job = unit_job(
        Job::RecordUnitUpdate,
        &["u"],
        &[
            ("part", Some("objective")),
            ("replace", Some("door")),
            ("with", Some("gate")),
            ("changed", Some("the door moved")),
        ],
    );
    let (plan, data, job) = planned(&once, job);
    assert_eq!(
        put_value(&plan, "u").expect("unit put"),
        "title: \"u\"\nobjective: \"Ship the gate\"\nstatus: \"active\"\n_born: \"2026-12-25T09:00:00.000001Z\"\n_changed: \"2026-12-25T10:00:00.000001Z\"\n_change: \"changed\"\n_version: \"2\"\n"
    );
    let traces = trace_values(&plan);
    assert_eq!(traces.len(), 1);
    assert!(traces[0].contains("part: \"objective (exact stretch)\"\n"));
    assert!(traces[0].contains("why: \"the door moved\"\n"));
    match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => assert!(
            String::from_utf8(out).unwrap().starts_with(
                "updated unit#u, part objective: changed: the door moved\n  before: Ship the door\n  now: Ship the gate\n"
            )
        ),
        other => panic!("{other:?}"),
    }

    // a missing stretch refuses as today
    let mut missing = Fake::new();
    missing.put("u", &unit_record("u", "Ship the door", "active", ""));
    let (line, code) = refused(
        &missing,
        unit_job(
            Job::RecordUnitUpdate,
            &["u"],
            &[
                ("part", Some("objective")),
                ("replace", Some("not there")),
                ("with", Some("x")),
                ("changed", Some("why")),
            ],
        ),
    );
    assert_eq!(
        line,
        "refused: update: the text to replace is not in objective of unit u; read it whole (ctx unit get unit#u)"
    );
    assert_eq!(code, ctx_core::contract::ERR_INVALID_ARGUMENT);
}

#[test]
fn unit_update_closed_only_wrong_and_part_refusals() {
    let mut fake = Fake::new();
    fake.put(
        "u",
        &unit_record("u", "Objective", "closed", "outcome: \"Done\""),
    );
    let (line, code) = refused(
        &fake,
        unit_job(
            Job::RecordUnitUpdate,
            &["u"],
            &[
                ("part", Some("objective")),
                ("set", Some("New")),
                ("changed", Some("now different")),
            ],
        ),
    );
    assert_eq!(
        line,
        "refused: update: unit u is closed; only it was wrong may be said (--wrong=\"...\")"
    );
    assert_eq!(code, ctx_core::contract::ERR_INVALID_TRANSITION);

    let ok = out_of(
        &fake,
        unit_job(
            Job::RecordUnitUpdate,
            &["u"],
            &[
                ("part", Some("objective")),
                ("set", Some("Corrected")),
                ("wrong", Some("the objective was misread")),
            ],
        ),
    );
    assert!(
        ok.starts_with("updated unit#u, part objective: it was wrong: the objective was misread\n")
    );

    let (line, _) = refused(
        &fake,
        unit_job(
            Job::RecordUnitUpdate,
            &["u"],
            &[
                ("part", Some("rhythm_stamp")),
                ("set", Some("x")),
                ("wrong", Some("why")),
            ],
        ),
    );
    assert_eq!(
        line,
        "refused: update: unknown part rhythm_stamp; give one part and one form (--replace/--with, --add, or --set) with --changed or --wrong"
    );

    let (line, _) = refused(
        &fake,
        unit_job(
            Job::RecordUnitUpdate,
            &["u"],
            &[
                ("part", Some("objective")),
                ("replace", Some("missing stretch")),
                ("with", Some("x")),
                ("wrong", Some("why")),
            ],
        ),
    );
    assert_eq!(
        line,
        "refused: update: the text to replace is not in objective of unit u; read it whole (ctx unit get unit#u)"
    );

    let (line, _) = refused(
        &fake,
        unit_job(
            Job::RecordUnitUpdate,
            &["u"],
            &[
                ("part", Some("part_of")),
                ("set", Some("gone")),
                ("wrong", Some("why")),
            ],
        ),
    );
    assert_eq!(
        line,
        "refused: update: gone names nothing in unit u; a scope address is unit#u/scope/<slug>, with ctx unit load u listing the scopes that exist, or set none (--set)"
    );

    let (line, _) = refused(
        &fake,
        unit_job(
            Job::RecordUnitUpdate,
            &["u"],
            &[
                ("part", Some("refs")),
                ("set", Some("file#gone.ts")),
                ("wrong", Some("why")),
            ],
        ),
    );
    assert_eq!(
        line,
        "refused: update: unknown part refs; give one part and one form (--replace/--with, --add, or --set) with --changed or --wrong"
    );

    let (line, _) = refused(
        &fake,
        unit_job(
            Job::RecordUnitUpdate,
            &["u"],
            &[
                ("part", Some("ref_units")),
                ("set", Some("unit#gone")),
                ("wrong", Some("why")),
            ],
        ),
    );
    assert_eq!(
        line,
        "refused: update: unit#gone names nothing; check the unit or drop it (--set)"
    );

    let (line, _) = refused(
        &fake,
        unit_job(Job::RecordUnitUpdate, &["u"], &[("changed", Some("why"))]),
    );
    assert_eq!(
        line,
        "refused: update: a part is required; give one part and one form (--replace/--with, --add, or --set) with --changed or --wrong"
    );
}

#[test]
fn unit_update_sets_connection_lists_and_lists_referrers() {
    let mut fake = Fake::new();
    fake.put(
        "team-handbook",
        &unit_record("team-handbook", "Objective", "active", ""),
    );
    fake.put(
        "team-handbook/scope/leave-policy",
        "objective: \"Write the leave section\"\nstatus: \"in_hand\"\npart_of: \"unit#team-handbook\"\n_born: \"2026-12-25T09:01:00.000002Z\"\n_changed: \"2026-12-25T09:01:00.000002Z\"\n_change: \"not_said\"\n_version: \"1\"\n",
    );
    fake.put("other", &unit_record("other", "Other", "active", ""));
    fake.put(
        "other/scope/leave-policy",
        "objective: \"Leave policy of the other unit\"\nstatus: \"in_hand\"\npart_of: \"unit#other\"\n_born: \"2026-12-25T09:01:00.000002Z\"\n_changed: \"2026-12-25T09:01:00.000002Z\"\n_change: \"not_said\"\n_version: \"1\"\n",
    );
    fake.put(
        "other/finding/REFERS",
        "statement: \"Refers\"\nstatus: \"stands\"\nref: \"unit#team-handbook\"\n_version: \"1\"\n",
    );
    fake.see("file#web/src/a.ts");
    let out = out_of(
        &fake,
        unit_job(
            Job::RecordUnitUpdate,
            &["team-handbook"],
            &[
                ("part", Some("repos")),
                ("set", Some("web,api")),
                ("changed", Some("two repos now")),
            ],
        ),
    );
    assert!(out.contains("  before: none\n  now: web, api\n"), "{out}");
    assert!(
        out.contains("  what refers to it: unit#other/finding/REFERS, unit#team-handbook/scope/leave-policy\n"),
        "{out}"
    );

    let out = out_of(
        &fake,
        unit_job(
            Job::RecordUnitUpdate,
            &["team-handbook"],
            &[
                ("part", Some("part_of")),
                ("set", Some("unit#other/scope/leave-policy")),
                ("changed", Some("now part of the other unit's leave policy")),
            ],
        ),
    );
    assert!(
        out.contains("  now: unit#other/scope/leave-policy\n"),
        "{out}"
    );
    assert!(out.contains("  what refers to it: "), "{out}");

    let mut lonely = Fake::new();
    lonely.put(
        "lonely",
        &unit_record("lonely", "Nobody refers to it", "active", ""),
    );
    let out = out_of(
        &lonely,
        unit_job(
            Job::RecordUnitUpdate,
            &["lonely"],
            &[
                ("part", Some("objective")),
                ("set", Some("Still nobody")),
                ("changed", Some("reworded")),
            ],
        ),
    );
    assert!(!out.contains("what refers to it"), "{out}");
}

// ---------------------------------------------------------------- stamp

#[test]
fn stamp_flow_resolves_unknown_name_and_bad_step_with_act_prefix() {
    let mut fake = Fake::new();
    fake.rhythm(
        "work",
        &[
            ("GATHER", "the facts"),
            ("EXECUTE", "the build"),
            ("GUARDS", "the checks"),
        ],
    );
    let (line, code) = refused(
        &fake,
        unit_job(
            Job::RecordUnitBegin,
            &["u"],
            &[
                ("objective", Some("Objective")),
                ("rhythm", Some("gone 1 GATHER")),
            ],
        ),
    );
    assert_eq!(
        line,
        "refused: begin: gone names no rhythm; see the rhythms (ctx rhythm list)"
    );
    assert_eq!(code, ctx_core::contract::ERR_ENTITY_NOT_FOUND);

    let (line, code) = refused(
        &fake,
        unit_job(
            Job::RecordUnitBegin,
            &["u"],
            &[
                ("objective", Some("Objective")),
                ("rhythm", Some("work 2 WRONG")),
            ],
        ),
    );
    assert_eq!(
        line,
        "refused: begin: the stamp work 2 WRONG names no step of rhythm work; see its gates (ctx rhythm show work)"
    );
    assert_eq!(code, ctx_core::contract::ERR_INVALID_ARGUMENT);

    let out = out_of(
        &fake,
        unit_job(
            Job::RecordUnitBegin,
            &["u"],
            &[
                ("objective", Some("Objective")),
                ("rhythm", Some("work 2 EXECUTE")),
            ],
        ),
    );
    assert!(out.ends_with("next gate: 3 GUARDS: the checks\n"), "{out}");
    assert_eq!(unit_text::ACT_BEGIN, b"begin");
    let _ = Key::new(b"k".to_vec());
}

#[test]
fn unit_update_lists_a_unit_referring_through_ref_units() {
    let mut fake = Fake::new();
    fake.put(
        "team-handbook",
        &unit_record("team-handbook", "Objective", "active", ""),
    );
    fake.put(
        "other",
        &unit_record(
            "other",
            "Other",
            "active",
            "ref_units: \"unit#team-handbook\"",
        ),
    );
    let out = out_of(
        &fake,
        unit_job(
            Job::RecordUnitUpdate,
            &["team-handbook"],
            &[
                ("part", Some("objective")),
                ("set", Some("New objective")),
                ("changed", Some("reworded")),
            ],
        ),
    );
    assert!(out.contains("  what refers to it: unit#other\n"), "{out}");
}

#[test]
fn unit_update_refuses_a_non_unit_ref_units_item_and_takes_a_short_part_of() {
    let mut fake = Fake::new();
    fake.put("u", &unit_record("u", "Objective", "active", ""));
    fake.put(
        "u/scope/s",
        "objective: \"Obj\"\nstatus: \"in_hand\"\npart_of: \"unit#u\"\n_born: \"2026-12-25T09:01:00.000002Z\"\n_changed: \"2026-12-25T09:01:00.000002Z\"\n_change: \"not_said\"\n_version: \"1\"\n",
    );
    let (line, code) = refused(
        &fake,
        unit_job(
            Job::RecordUnitUpdate,
            &["u"],
            &[
                ("part", Some("ref_units")),
                ("set", Some("unit#u/scope/s")),
                ("changed", Some("why")),
            ],
        ),
    );
    assert_eq!(
        line,
        "refused: update: unit#u/scope/s names nothing; check the unit or drop it (--set)"
    );
    assert_eq!(code, ctx_core::contract::ERR_ENTITY_NOT_FOUND);

    let (line, code) = refused(
        &fake,
        unit_job(
            Job::RecordUnitUpdate,
            &["u"],
            &[
                ("part", Some("part_of")),
                ("set", Some("s")),
                ("changed", Some("now part of s")),
            ],
        ),
    );
    assert_eq!(
        line,
        "refused: update: part_of would form a ring: the unit > s; give another unit's scope or none (--set=<unit#<unit>/scope/<scope>>|none)"
    );
    assert_eq!(code, ctx_core::contract::ERR_INVALID_ARGUMENT);
}

#[test]
fn unit_reopen_refuses_an_empty_chosen_flag_and_equal_unit_update_is_unchanged() {
    let mut fake = Fake::new();
    fake.put(
        "u",
        &unit_record("u", "Objective", "closed", "outcome: \"Done\""),
    );
    let refuse = "refused: reopen: say whether it changed or was wrong, with why (--changed=\"...\" or --wrong=\"...\")";
    let (line, _) = refused(
        &fake,
        unit_job(
            Job::RecordUnitReopen,
            &["u"],
            &[("changed", Some("why")), ("wrong", Some(""))],
        ),
    );
    assert_eq!(line, refuse);
    let (line, _) = refused(
        &fake,
        unit_job(Job::RecordUnitReopen, &["u"], &[("wrong", Some(""))]),
    );
    assert_eq!(line, refuse);

    let old_unit = "title: \"u\"\nobjective: \"Same\"\nstatus: \"active\"\n_born: \"2026-12-25T09:00:00.000001Z\"\n_changed: \"2026-12-25T09:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"2\"\n";
    let mut equal = Fake::new();
    equal.put("u", old_unit);
    let job = unit_job(
        Job::RecordUnitUpdate,
        &["u"],
        &[
            ("part", Some("objective")),
            ("set", Some("Same")),
            ("changed", Some("same reason")),
        ],
    );
    let (plan, data, job) = planned(&equal, job);
    assert!(plan.put(&Key::new(b"u".to_vec())).is_none());
    assert!(trace_values(&plan).is_empty());
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        out,
        "unchanged unit#u, part objective: nothing changes\n  before: Same\n  now: Same\nnext: carry on\n"
    );

    // the replace form of the same text is equal too, with no trace and no moved mark
    let job = unit_job(
        Job::RecordUnitUpdate,
        &["u"],
        &[
            ("part", Some("objective")),
            ("replace", Some("Same")),
            ("with", Some("Same")),
            ("changed", Some("same reason")),
        ],
    );
    let (plan, data, job) = planned(&equal, job);
    assert!(plan.put(&Key::new(b"u".to_vec())).is_none());
    assert!(trace_values(&plan).is_empty());
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        out,
        "unchanged unit#u, part objective: nothing changes\n  before: Same\n  now: Same\nnext: carry on\n"
    );
}

#[test]
fn unit_set_only_parts_refuse_add_and_replace_naming_set_alone() {
    let mut fake = Fake::new();
    fake.put("u", &unit_record("u", "Objective", "active", ""));
    for part in ["repos", "part_of", "ref_units"] {
        let expected = format!(
            "refused: update: {part} takes --set alone; give one part and one form (--set) with --changed or --wrong"
        );
        let add = unit_job(
            Job::RecordUnitUpdate,
            &["u"],
            &[
                ("part", Some(part)),
                ("add", Some("x")),
                ("changed", Some("why")),
            ],
        );
        let (line, code) = refused(&fake, add);
        assert_eq!(line, expected, "add {part}");
        assert_eq!(code, ctx_core::contract::ERR_INVALID_ARGUMENT);
        let replace = unit_job(
            Job::RecordUnitUpdate,
            &["u"],
            &[
                ("part", Some(part)),
                ("replace", Some("a")),
                ("with", Some("b")),
                ("changed", Some("why")),
            ],
        );
        let (line, code) = refused(&fake, replace);
        assert_eq!(line, expected, "replace {part}");
        assert_eq!(code, ctx_core::contract::ERR_INVALID_ARGUMENT);
    }
}
