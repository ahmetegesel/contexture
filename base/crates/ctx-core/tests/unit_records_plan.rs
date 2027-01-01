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

fn find_the_drop_scope(status: &str) -> String {
    format!(
        "objective: \"Find where the city is lost between the form and the welcome mail\"\nplan ::\n  [ ] find where the city is dropped\n  [ ] copy city into the contact\n  [ ] test the welcome mail with a city and with none\nstatus: \"{status}\"\npart_of: \"unit#signup-city\"\n_born: \"2026-12-25T09:01:00.000002Z\"\n_changed: \"2026-12-25T09:01:00.000002Z\"\n_change: \"not_said\"\n_version: \"1\"\n"
    )
}

fn remembered_plan_scope(status: &str) -> String {
    format!(
        "objective: \"Find where the city is lost\"\nplan ::\n  [x] find where the city is dropped\n  [x] copy city into the contact\n  [ ] test the welcome mail with a city and with none\nstatus: \"{status}\"\npart_of: \"unit#signup-city\"\n_born: \"2026-12-25T09:01:00.000002Z\"\n_changed: \"2026-12-25T09:01:00.000002Z\"\n_change: \"not_said\"\n_version: \"1\"\n"
    )
}

// ---------------------------------------------------------------- plan add

#[test]
fn plan_add_pinned_answer_on_an_empty_plan() {
    let mut fake = Fake::new();
    fake.put(
        "invoice-numbers",
        &unit_record("invoice-numbers", "Objective", "active", ""),
    );
    fake.put(
        "invoice-numbers/scope/numbering-scheme",
        &scope_record(
            "Give each invoice its number",
            "in_hand",
            "unit#invoice-numbers",
            "",
        ),
    );
    let job = unit_job(
        Job::RecordPlanAdd,
        &["invoice-numbers", "numbering-scheme"],
        &[("line", Some("write the counter and its test"))],
    );
    let (plan, data, job) = planned(&fake, job);
    let expected = "plan of numbering-scheme: 1 line added\n  1. [ ] write the counter and its test\nnext: tick a line when its step is done (ctx unit plan tick invoice-numbers --line=N)\n";
    match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => {
            assert_eq!(String::from_utf8(out).unwrap(), expected)
        }
        other => panic!("{other:?}"),
    }
    let stored = put_value(&plan, "invoice-numbers/scope/numbering-scheme").unwrap();
    assert!(
        stored.contains("plan ::\n  [ ] write the counter and its test\n"),
        "{stored}"
    );
    assert!(
        stored.contains("_change: \"not_said\"\n_version: \"2\"\n"),
        "{stored}"
    );
}

#[test]
fn plan_add_appends_and_turns_a_waiting_scope_in_hand() {
    let mut fake = Fake::new();
    fake.put("u", &unit_record("u", "Objective", "active", ""));
    fake.put(
        "u/scope/s",
        &scope_record("Obj", "waiting", "unit#u", "plan ::\n  [x] first"),
    );
    let job = unit_job(Job::RecordPlanAdd, &["u", "s"], &[("line", Some("second"))]);
    let (plan, data, job) = planned(&fake, job);
    let expected = "plan of s: 1 line added\n  s is in hand now (ctx turned to it: work landed in it)\n  1. [x] first\n  2. [ ] second\nnext: tick a line when its step is done (ctx unit plan tick u --line=N)\n";
    match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => {
            assert_eq!(String::from_utf8(out).unwrap(), expected)
        }
        other => panic!("{other:?}"),
    }
    let stored = put_value(&plan, "u/scope/s").unwrap();
    assert!(stored.contains("status: \"in_hand\"\n"), "{stored}");
}

#[test]
fn plan_add_refuses_missing_line_closed_unit_and_concluded_scope() {
    let mut fake = Fake::new();
    fake.put("u", &unit_record("u", "Objective", "active", ""));
    let (line, code) = refused(&fake, unit_job(Job::RecordPlanAdd, &["u"], &[]));
    assert_eq!(
        line,
        "refused: plan add: a line is required; say what is left (--line=\"...\")"
    );
    assert_eq!(code, ctx_core::contract::ERR_INVALID_ARGUMENT);

    let (line, _) = refused(
        &fake,
        unit_job(Job::RecordPlanAdd, &["u"], &[("line", Some("x"))]),
    );
    assert_eq!(
        line,
        "refused: plan add: no scope is in hand; name the scope (ctx unit plan add u <scope> --line=\"...\")"
    );

    let mut closed = Fake::new();
    closed.put(
        "u",
        &unit_record("u", "Objective", "closed", "outcome: \"Done\""),
    );
    closed.put("u/scope/s", &scope_record("Obj", "waiting", "unit#u", ""));
    let (line, _) = refused(
        &closed,
        unit_job(Job::RecordPlanAdd, &["u", "s"], &[("line", Some("x"))]),
    );
    assert_eq!(
        line,
        "refused: unit u is closed; a write needs it reopened (ctx unit reopen u)"
    );

    let mut concluded = Fake::new();
    concluded.put("u", &unit_record("u", "Objective", "active", ""));
    concluded.put(
        "u/scope/s",
        &scope_record("Obj", "concluded", "unit#u", "outcome: \"Done\""),
    );
    let (line, _) = refused(
        &concluded,
        unit_job(Job::RecordPlanAdd, &["u", "s"], &[("line", Some("x"))]),
    );
    assert_eq!(
        line,
        "refused: plan add: s is concluded; reopen it first (ctx unit scope reopen)"
    );

    let (line, _) = refused(
        &fake,
        unit_job(Job::RecordPlanAdd, &["u", "gone"], &[("line", Some("x"))]),
    );
    assert_eq!(
        line,
        "refused: plan add: gone names nothing in unit u; a scope address is unit#u/scope/<slug>, with ctx unit load u listing the scopes that exist"
    );
}

// ---------------------------------------------------------------- plan tick

#[test]
fn plan_tick_pinned_answer_and_trace() {
    let mut fake = Fake::new();
    fake.put(
        "signup-city",
        &unit_record("signup-city", "Objective", "active", ""),
    );
    fake.put(
        "signup-city/scope/find-the-drop",
        &find_the_drop_scope("in_hand"),
    );
    let job = unit_job(
        Job::RecordPlanTick,
        &["signup-city"],
        &[("line", Some("1,2"))],
    );
    let (plan, data, job) = planned(&fake, job);
    let expected = "plan of find-the-drop (filled in: the scope in hand): ticked 1, 2\n  1. [x] find where the city is dropped\n  2. [x] copy city into the contact\n  3. [ ] test the welcome mail with a city and with none\nnext: the next line: test the welcome mail with a city and with none\n";
    match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => {
            assert_eq!(String::from_utf8(out).unwrap(), expected)
        }
        other => panic!("{other:?}"),
    }
    let stored = put_value(&plan, "signup-city/scope/find-the-drop").unwrap();
    assert!(stored.contains("plan ::\n  [x] find where the city is dropped\n  [x] copy city into the contact\n  [ ] test the welcome mail with a city and with none\n"), "{stored}");
    let traces = trace_values(&plan);
    assert!(
        traces[0].contains("part: \"plan line 1, 2\"\n"),
        "{}",
        traces[0]
    );
    assert!(traces[0].contains("change: \"not_said\"\n"));
}

#[test]
fn plan_tick_at_the_last_line_says_every_line_is_ticked() {
    let mut fake = Fake::new();
    fake.put(
        "signup-city",
        &unit_record("signup-city", "Objective", "active", ""),
    );
    fake.put(
        "signup-city/scope/find-the-drop",
        &remembered_plan_scope("in_hand"),
    );
    let out = out_of(
        &fake,
        unit_job(
            Job::RecordPlanTick,
            &["signup-city", "find-the-drop"],
            &[("line", Some("3"))],
        ),
    );
    let expected = "plan of find-the-drop: ticked 3\n  1. [x] find where the city is dropped\n  2. [x] copy city into the contact\n  3. [x] test the welcome mail with a city and with none\nnext: every line is ticked; conclude when the criteria are met (ctx unit scope conclude)\n";
    assert_eq!(out, expected);
}

#[test]
fn plan_tick_on_a_ticked_line_answers_rc0_with_no_write() {
    let mut fake = Fake::new();
    fake.put(
        "signup-city",
        &unit_record("signup-city", "Objective", "active", ""),
    );
    fake.put(
        "signup-city/scope/find-the-drop",
        &find_the_drop_scope("in_hand"),
    );
    fake.put(
        "signup-city/scope/find-the-drop",
        "objective: \"Find where the city is lost between the form and the welcome mail\"\nplan ::\n  [x] find where the city is dropped\n  [ ] copy city into the contact\n  [ ] test the welcome mail with a city and with none\nstatus: \"in_hand\"\npart_of: \"unit#signup-city\"\n_born: \"2026-12-25T09:01:00.000002Z\"\n_changed: \"2026-12-25T09:01:00.000002Z\"\n_change: \"not_said\"\n_version: \"1\"\n",
    );
    let job = unit_job(
        Job::RecordPlanTick,
        &["signup-city", "find-the-drop"],
        &[("line", Some("1"))],
    );
    let (plan, data, job) = planned(&fake, job);
    assert!(plan.writes.is_empty(), "no write on an already-ticked line");
    match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => assert_eq!(
            String::from_utf8(out).unwrap(),
            "line 1 of find-the-drop is ticked already; nothing changes\n"
        ),
        other => panic!("{other:?}"),
    }
}

#[test]
fn plan_tick_on_a_ticked_line_leaves_a_waiting_scope_waiting() {
    let mut fake = Fake::new();
    fake.put("u", &unit_record("u", "Objective", "active", ""));
    fake.put(
        "u/scope/s",
        &scope_record(
            "Obj",
            "waiting",
            "unit#u",
            "plan ::\n  [x] already done\n  [ ] later",
        ),
    );
    let (plan, data, job) = planned(
        &fake,
        unit_job(Job::RecordPlanTick, &["u", "s"], &[("line", Some("1"))]),
    );
    assert!(plan.writes.is_empty(), "a ticked line changes nothing");
    match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => assert_eq!(
            String::from_utf8(out).unwrap(),
            "line 1 of s is ticked already; nothing changes\n"
        ),
        other => panic!("{other:?}"),
    }
}

#[test]
fn plan_tick_turns_a_waiting_scope_in_hand() {
    let mut fake = Fake::new();
    fake.put("u", &unit_record("u", "Objective", "active", ""));
    fake.put(
        "u/scope/s",
        &scope_record("Obj", "waiting", "unit#u", "plan ::\n  [ ] one line"),
    );
    let job = unit_job(Job::RecordPlanTick, &["u", "s"], &[("line", Some("1"))]);
    let (plan, data, job) = planned(&fake, job);
    let expected = "plan of s: ticked 1\n  s is in hand now (ctx turned to it: work landed in it)\n  1. [x] one line\nnext: every line is ticked; conclude when the criteria are met (ctx unit scope conclude)\n";
    match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => {
            assert_eq!(String::from_utf8(out).unwrap(), expected)
        }
        other => panic!("{other:?}"),
    }
    let stored = put_value(&plan, "u/scope/s").unwrap();
    assert!(stored.contains("status: \"in_hand\"\n"), "{stored}");
    assert!(stored.contains("plan ::\n  [x] one line\n"), "{stored}");
}

#[test]
fn plan_tick_refuses_missing_line_number_not_in_plan_and_closed_states() {
    let mut fake = Fake::new();
    fake.put(
        "signup-city",
        &unit_record("signup-city", "Objective", "active", ""),
    );
    fake.put(
        "signup-city/scope/find-the-drop",
        &find_the_drop_scope("in_hand"),
    );
    let (line, code) = refused(
        &fake,
        unit_job(Job::RecordPlanTick, &["signup-city", "find-the-drop"], &[]),
    );
    assert_eq!(
        line,
        "refused: plan tick: a line number is required; say which line (--line=<N>)"
    );
    assert_eq!(code, ctx_core::contract::ERR_INVALID_ARGUMENT);

    let (line, code) = refused(
        &fake,
        unit_job(
            Job::RecordPlanTick,
            &["signup-city", "find-the-drop"],
            &[("line", Some("9"))],
        ),
    );
    assert_eq!(
        line,
        "refused: plan tick: line 9 is not in the plan of find-the-drop; see it in ctx unit load signup-city"
    );
    assert_eq!(code, ctx_core::contract::ERR_INVALID_ARGUMENT);

    let (line, _) = refused(
        &fake,
        unit_job(
            Job::RecordPlanTick,
            &["signup-city", "gone"],
            &[("line", Some("1"))],
        ),
    );
    assert_eq!(
        line,
        "refused: plan tick: gone names nothing in unit signup-city; a scope address is unit#signup-city/scope/<slug>, with ctx unit load signup-city listing the scopes that exist"
    );

    let mut concluded = Fake::new();
    concluded.put("u", &unit_record("u", "Objective", "active", ""));
    concluded.put(
        "u/scope/s",
        &scope_record("Obj", "concluded", "unit#u", "outcome: \"Done\""),
    );
    let (line, _) = refused(
        &concluded,
        unit_job(Job::RecordPlanTick, &["u", "s"], &[("line", Some("1"))]),
    );
    assert_eq!(
        line,
        "refused: plan tick: s is concluded; reopen it first (ctx unit scope reopen)"
    );
}

#[test]
fn plan_add_refuses_an_empty_line_in_the_plan_add_words() {
    let mut fake = Fake::new();
    fake.put("u", &unit_record("u", "Objective", "active", ""));
    fake.put("u/scope/s", &scope_record("Obj", "in_hand", "unit#u", ""));
    let (line, code) = refused(
        &fake,
        unit_job(Job::RecordPlanAdd, &["u", "s"], &[("line", Some(""))]),
    );
    assert_eq!(
        line,
        "refused: plan add: a line is empty; say what is left (--line=\"...\")"
    );
    assert_eq!(code, ctx_core::contract::ERR_INVALID_ARGUMENT);
}
