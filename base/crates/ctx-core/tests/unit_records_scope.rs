//! Direct tests of family one's unit commands: begin, close, reopen, and update, pinning stored
//! bytes, answers, refusals, traces, and the stamp seam.

#![cfg(test)]

use std::collections::{HashMap, HashSet};

use ctx_core::contract::{
    AddressOutcome, Answer, Ask, Code, Data, Decision, GroupAnswer, Lacked, Landing, ListAnswer,
    Plan, RefusalKind, RhythmInForce, RhythmStep, TurnSet, Unit, Write,
};
use ctx_core::job::{Caller, Job, JoinedAct, JoinedKind, JoinedRecordJob, RecordFlag, RecordJob};
use ctx_core::unit_records::declarations::unit_declarations;
use ctx_core::unit_records::ALIAS_NOT_SAID_FLAG;

const NOW: &str = "2026-12-25T10:00:00.000001Z";
const TODAY: &str = "2026-12-25";
const OLD_ALPHA: &str = "objective: \"Ship the door\"\nstatus: \"in_hand\"\npart_of: \"unit#alpha\"\n_born: \"2026-12-25T09:00:00.000001Z\"\n_changed: \"2026-12-25T09:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n";
const TRACE_ALPHA: &str = "record: \"unit#alpha/scope/begin-the-work\"\nversion: \"1\"\nat: \"2026-12-25T09:40:03.120544Z\"\nchange: \"changed\"\nwhy: \"the aim named the wrong door\"\npart: \"objective\"\nunit: \"alpha\"\nscope: \"alpha/scope/begin-the-work\"\nfingerprint: \"b4a75e5d9b48b559ceb3852521ee71eebe09ed170b4b5d5b770b652c67d550a1\"\nwhole ::\n  objective: \"Ship the door\"\n  status: \"in_hand\"\n  part_of: \"unit#alpha\"\n  _born: \"2026-12-25T09:00:00.000001Z\"\n  _changed: \"2026-12-25T09:00:00.000001Z\"\n  _change: \"not_said\"\n  _version: \"1\"\n";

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

fn rj_with(caller: Caller, operands: &[&str], flags: &[(&str, Option<&str>)]) -> RecordJob {
    RecordJob {
        caller,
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

fn rj(operands: &[&str], flags: &[(&str, Option<&str>)]) -> RecordJob {
    rj_with(Caller::module(b"test".to_vec()), operands, flags)
}

fn unit_job(f: fn(RecordJob) -> Job, operands: &[&str], flags: &[(&str, Option<&str>)]) -> Job {
    f(rj(operands, flags))
}

fn value_flag(name: &str, value: &str) -> RecordFlag {
    RecordFlag {
        name: name.as_bytes().to_vec(),
        value: Some(value.as_bytes().to_vec()),
    }
}

fn word_flag(name: &str) -> RecordFlag {
    RecordFlag {
        name: name.as_bytes().to_vec(),
        value: None,
    }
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

fn apply_plan(fake: &mut Fake, plan: &Plan) {
    for w in &plan.writes {
        if let Write::PutIf { key, value, .. } = w {
            fake.keys.insert(key.as_bytes().to_vec(), value.clone());
        }
    }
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

// ---------------------------------------------------------------- scope begin

#[test]
fn scope_begin_in_hand_pinned_answer_and_stored_bytes() {
    let mut fake = Fake::new();
    fake.put(
        "signup-city",
        &unit_record("signup-city", "Ship the form", "active", ""),
    );
    let job = unit_job(
        Job::RecordScopeBegin,
        &["signup-city", "find-the-drop"],
        &[
            (
                "objective",
                Some("Find where the city is lost between the form and the welcome mail"),
            ),
            ("plan", Some("find where the city is dropped")),
            ("plan", Some("copy city into the contact")),
            (
                "plan",
                Some("test the welcome mail with a city and with none"),
            ),
        ],
    );
    let (plan, data, job) = planned(&fake, job);
    let expected = "begun scope find-the-drop, in hand: Find where the city is lost between the form and the welcome mail\n  part of: the unit (filled in: no scope is in hand)\n  plan: 3 lines\n  chain: the unit > find-the-drop\nnext: work in it; add plan lines as steps become known (ctx unit plan add), tick them when done (ctx unit plan tick)\n";
    match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => {
            assert_eq!(String::from_utf8(out).unwrap(), expected)
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(
        put_value(&plan, "signup-city/scope/find-the-drop").expect("scope put"),
        "objective: \"Find where the city is lost between the form and the welcome mail\"\nplan ::\n  [ ] find where the city is dropped\n  [ ] copy city into the contact\n  [ ] test the welcome mail with a city and with none\nstatus: \"in_hand\"\npart_of: \"unit#signup-city\"\ntitle: \"find-the-drop\"\n_born: \"2026-12-25T10:00:00.000001Z\"\n_changed: \"2026-12-25T10:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n"
    );
}

#[test]
fn scope_begin_waiting_pinned_answer_and_later_rules() {
    let mut fake = Fake::new();
    fake.put(
        "signup-city",
        &unit_record("signup-city", "Ship the form", "active", ""),
    );
    let job = unit_job(
        Job::RecordScopeBegin,
        &["signup-city", "unsubscribe-name"],
        &[
            (
                "objective",
                Some("The unsubscribe page greets the reader by name"),
            ),
            ("later", None),
            ("part-of", Some("none")),
        ],
    );
    let (plan, data, job) = planned(&fake, job);
    let expected = "begun scope unsubscribe-name, waiting (for later): The unsubscribe page greets the reader by name\n  part of: nothing\nnext: carry on where you are; it comes in hand when an act names it, or by ctx unit scope turn-to signup-city unsubscribe-name\n";
    match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => {
            assert_eq!(String::from_utf8(out).unwrap(), expected)
        }
        other => panic!("{other:?}"),
    }
    let stored = put_value(&plan, "signup-city/scope/unsubscribe-name").expect("scope put");
    assert!(
        stored.contains("status: \"waiting\"\npart_of: \"none\"\n"),
        "{stored}"
    );

    let (line, code) = refused(
        &fake,
        unit_job(
            Job::RecordScopeBegin,
            &["signup-city", "x"],
            &[("objective", Some("Obj")), ("later", None)],
        ),
    );
    assert_eq!(
        line,
        "refused: scope begin: a scope for later says what it is part of; name it (--part-of=this|none|<scope address>)"
    );
    assert_eq!(code, ctx_core::contract::ERR_INVALID_ARGUMENT);

    let (line, _) = refused(
        &fake,
        unit_job(
            Job::RecordScopeBegin,
            &["signup-city", "x"],
            &[("objective", Some("Obj")), ("part-of", Some("this"))],
        ),
    );
    assert_eq!(
        line,
        "refused: scope begin: no scope is in hand; name a parent or say none (--part-of=none|<scope address>)"
    );

    let (line, _) = refused(
        &fake,
        unit_job(
            Job::RecordScopeBegin,
            &["signup-city", "find-the-drop"],
            &[
                ("objective", Some("Obj")),
                ("part-of", Some("unit#signup-city/scope/gone")),
            ],
        ),
    );
    assert_eq!(
        line,
        "refused: scope begin: unit#signup-city/scope/gone names nothing; a scope address is unit#signup-city/scope/<slug>, with ctx unit load signup-city listing the scopes that exist, or drop the flag (--part-of)"
    );

    let (line, code) = refused(
        &fake,
        unit_job(
            Job::RecordScopeBegin,
            &["signup-city", "find-the-drop"],
            &[],
        ),
    );
    assert_eq!(
        line,
        "refused: scope begin: objective is required; say what the scope is for (--objective=\"...\")"
    );
    assert_eq!(code, ctx_core::contract::ERR_INVALID_ARGUMENT);

    fake.put(
        "signup-city/scope/find-the-drop",
        &scope_record("Taken", "in_hand", "unit#signup-city", ""),
    );
    let (line, code) = refused(
        &fake,
        unit_job(
            Job::RecordScopeBegin,
            &["signup-city", "find-the-drop"],
            &[("objective", Some("Obj"))],
        ),
    );
    assert_eq!(
        line,
        "refused: scope begin: scope find-the-drop already exists in unit signup-city; pick another name"
    );
    assert_eq!(code, ctx_core::contract::ERR_ENTITY_EXISTS);
}

#[test]
fn scope_begin_in_a_waiting_parent_turns_it_in_hand() {
    let mut fake = Fake::new();
    fake.put("u", &unit_record("u", "Objective", "active", ""));
    fake.put(
        "u/scope/old-invoices",
        &scope_record("Bring invoices forward", "waiting", "unit#u", ""),
    );
    let job = unit_job(
        Job::RecordScopeBegin,
        &["u", "numbering-scheme"],
        &[
            ("objective", Some("Give each invoice its number")),
            ("part-of", Some("unit#u/scope/old-invoices")),
        ],
    );
    let (plan, data, job) = planned(&fake, job);
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        out,
        "begun scope numbering-scheme, in hand: Give each invoice its number\n  part of: old-invoices\n  old-invoices is in hand now (ctx turned to it: work landed in it)\n  chain: the unit > old-invoices > numbering-scheme\nnext: work in it; add plan lines as steps become known (ctx unit plan add), tick them when done (ctx unit plan tick)\n"
    );
    let parent = put_value(&plan, "u/scope/old-invoices").expect("parent put");
    assert!(parent.contains("status: \"in_hand\"\n"), "{parent}");
    let traces = trace_values(&plan);
    assert!(traces
        .iter()
        .any(|t| t.contains("record: \"unit#u/scope/old-invoices\"\n")));
}

#[test]
fn scope_begin_refs_are_checked_in_the_core() {
    let mut fake = Fake::new();
    fake.put("u", &unit_record("u", "Objective", "active", ""));
    let (line, code) = refused(
        &fake,
        unit_job(
            Job::RecordScopeBegin,
            &["u", "s"],
            &[("objective", Some("Obj")), ("ref", Some("file#missing.ts"))],
        ),
    );
    assert_eq!(
        line,
        "refused: scope begin: file#missing.ts names nothing; check the address or drop the flag (--ref)"
    );
    assert_eq!(code, ctx_core::contract::ERR_ENTITY_NOT_FOUND);
    fake.see("file#web/src/signup.ts");
    let (plan, _d, _j) = planned(
        &fake,
        unit_job(
            Job::RecordScopeBegin,
            &["u", "s"],
            &[
                ("objective", Some("Obj")),
                ("ref", Some("file#web/src/signup.ts")),
            ],
        ),
    );
    let stored = put_value(&plan, "u/scope/s").expect("scope put");
    assert!(
        stored.contains("title: \"s\"\nref: \"file#web/src/signup.ts\"\n"),
        "{stored}"
    );
}

#[test]
fn scope_begin_takes_description_and_details_and_empty_counts_missing() {
    let mut fake = Fake::new();
    fake.put("u", &unit_record("u", "Objective", "active", ""));
    let (plan, data, job) = planned(
        &fake,
        unit_job(
            Job::RecordScopeBegin,
            &["u", "s"],
            &[
                ("objective", Some("Obj")),
                ("description", Some("Extend signup validation")),
                ("details", Some("Server rules mirror client ones")),
            ],
        ),
    );
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        out,
        "begun scope s, in hand: Obj\n  part of: the unit (filled in: no scope is in hand)\n  chain: the unit > s\nnext: work in it; add plan lines as steps become known (ctx unit plan add), tick them when done (ctx unit plan tick)\n"
    );
    assert_eq!(
        put_value(&plan, "u/scope/s").expect("scope put"),
        "objective: \"Obj\"\nstatus: \"in_hand\"\npart_of: \"unit#u\"\ntitle: \"s\"\ndescription: \"Extend signup validation\"\ndetails: \"Server rules mirror client ones\"\n_born: \"2026-12-25T10:00:00.000001Z\"\n_changed: \"2026-12-25T10:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n"
    );
    assert_eq!(plan.writes.len(), 1, "one write lands the scope alone");
    assert!(trace_values(&plan).is_empty(), "a birth leaves no trace");

    let (empty_plan, _d, _j) = planned(
        &fake,
        unit_job(
            Job::RecordScopeBegin,
            &["u", "empty"],
            &[
                ("objective", Some("Obj")),
                ("description", Some("")),
                ("details", Some("")),
            ],
        ),
    );
    assert_eq!(
        put_value(&empty_plan, "u/scope/empty").expect("scope put"),
        "objective: \"Obj\"\nstatus: \"in_hand\"\npart_of: \"unit#u\"\ntitle: \"empty\"\n_born: \"2026-12-25T10:00:00.000001Z\"\n_changed: \"2026-12-25T10:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n"
    );

    let (one_plan, _d, _j) = planned(
        &fake,
        unit_job(
            Job::RecordScopeBegin,
            &["u", "only-details"],
            &[
                ("objective", Some("Obj")),
                ("details", Some("Only the specification")),
            ],
        ),
    );
    let stored = put_value(&one_plan, "u/scope/only-details").expect("scope put");
    assert!(
        stored.contains("details: \"Only the specification\"\n"),
        "{stored}"
    );
    assert!(!stored.contains("description:"), "{stored}");
}

#[test]
fn task_add_joined_description_and_details_land_in_one_write() {
    let mut fake = Fake::new();
    fake.put("u", &unit_record("u", "Objective", "active", ""));
    let base = rj(&["u", "s"], &[]);
    let acts = vec![
        JoinedAct {
            kind: JoinedKind::ScopeBegin,
            flags: vec![value_flag("objective", "Obj")],
        },
        JoinedAct {
            kind: JoinedKind::ScopeUpdate,
            flags: vec![
                value_flag("part", "description"),
                value_flag("set", "the context and the reach of the scope"),
                word_flag(std::str::from_utf8(ALIAS_NOT_SAID_FLAG).expect("utf8")),
            ],
        },
        JoinedAct {
            kind: JoinedKind::ScopeUpdate,
            flags: vec![
                value_flag("part", "details"),
                value_flag("set", "the specification and how it lands"),
                word_flag(std::str::from_utf8(ALIAS_NOT_SAID_FLAG).expect("utf8")),
            ],
        },
    ];
    let job = Job::RecordScopeJoin(JoinedRecordJob { job: base, acts });
    let (plan, _data, _job) = planned(&fake, job);
    let stored = put_value(&plan, "u/scope/s").expect("scope put");
    assert_eq!(
        stored,
        "objective: \"Obj\"\nstatus: \"in_hand\"\npart_of: \"unit#u\"\ntitle: \"s\"\ndescription: \"the context and the reach of the scope\"\ndetails: \"the specification and how it lands\"\n_born: \"2026-12-25T10:00:00.000001Z\"\n_changed: \"2026-12-25T10:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n"
    );
    assert_eq!(plan.writes.len(), 1, "the joined alias lands one write");
    assert!(trace_values(&plan).is_empty(), "a birth leaves no trace");
}

#[test]
fn scope_update_keeps_description_and_details_parts() {
    let mut fake = Fake::new();
    fake.put("u", &unit_record("u", "Objective", "active", ""));
    fake.put(
        "u/scope/s",
        &scope_record(
            "Obj",
            "in_hand",
            "unit#u",
            "description: \"the context\"\ndetails: \"the spec\"",
        ),
    );
    let job = unit_job(
        Job::RecordScopeUpdate,
        &["u", "s"],
        &[
            ("part", Some("description")),
            ("set", Some("the context and the reach")),
            ("changed", Some("the scope grew")),
        ],
    );
    let (plan, data, job) = planned(&fake, job);
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        out,
        "updated unit#u/scope/s, part description: changed: the scope grew\n  before: the context\n  now: the context and the reach\n  the trace keeps the whole piece as it stood\nnext: carry on\n"
    );
    let stored = put_value(&plan, "u/scope/s").expect("scope put");
    assert!(
        stored.contains("description: \"the context and the reach\"\n"),
        "{stored}"
    );
    assert!(stored.contains("details: \"the spec\"\n"), "{stored}");
    let traces = trace_values(&plan);
    assert_eq!(traces.len(), 1);
    assert!(
        traces[0].contains("part: \"description\"\n"),
        "{}",
        traces[0]
    );

    let (detail_plan, _d, _j) = planned(
        &fake,
        unit_job(
            Job::RecordScopeUpdate,
            &["u", "s"],
            &[
                ("part", Some("details")),
                ("add", Some(" and how it lands")),
                ("changed", Some("the landing is known")),
            ],
        ),
    );
    let stored = put_value(&detail_plan, "u/scope/s").expect("scope put");
    assert!(
        stored.contains("details: \"the spec and how it lands\"\n"),
        "{stored}"
    );
}

// ---------------------------------------------------------------- turn-to, park

#[test]
fn scope_turn_to_pinned_answers_and_refusals() {
    let mut fake = Fake::new();
    fake.put(
        "garden-sensors",
        &unit_record("garden-sensors", "Sensors", "active", ""),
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
        &[],
    );
    let (plan, data, job) = planned(&fake, job);
    let expected = "solar-power is in hand: Run the board on a small solar panel\n  chain: the unit > solar-power\nnext: work in it\n";
    match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => {
            assert_eq!(String::from_utf8(out).unwrap(), expected)
        }
        other => panic!("{other:?}"),
    }
    assert!(put_value(&plan, "garden-sensors/scope/solar-power")
        .unwrap()
        .contains("status: \"in_hand\"\n"));

    let mut with_other = Fake::new();
    with_other.put("u", &unit_record("u", "Objective", "active", ""));
    with_other.put(
        "u/scope/left-hand",
        &scope_record("Left", "in_hand", "unit#u", ""),
    );
    with_other.put(
        "u/scope/right-hand",
        &scope_record("Right", "waiting", "unit#u", ""),
    );
    let out = out_of(
        &with_other,
        unit_job(Job::RecordScopeTurnTo, &["u", "right-hand"], &[]),
    );
    assert!(out.contains("  also in hand: left-hand; park one when you leave it for a while (ctx unit scope park)\n"), "{out}");

    let mut turned = Fake::new();
    turned.put(
        "garden-sensors",
        &unit_record("garden-sensors", "Sensors", "active", ""),
    );
    turned.put(
        "garden-sensors/scope/solar-power",
        &scope_record(
            "Run the board on a small solar panel",
            "in_hand",
            "unit#garden-sensors",
            "",
        ),
    );
    let (line, code) = refused(
        &turned,
        unit_job(
            Job::RecordScopeTurnTo,
            &["garden-sensors", "solar-power"],
            &[],
        ),
    );
    assert_eq!(code, ctx_core::contract::ERR_INVALID_TRANSITION);
    assert_eq!(
        line,
        "refused: scope turn-to: solar-power is in hand; it is already in hand, carry on in it (ctx unit load garden-sensors shows it), and to turn another waiting scope park this one first with ctx unit scope park garden-sensors solar-power"
    );

    let (line, code) = refused(
        &fake,
        unit_job(Job::RecordScopeTurnTo, &["garden-sensors", "gone"], &[]),
    );
    assert_eq!(
        line,
        "refused: scope turn-to: gone names nothing; a scope address is unit#garden-sensors/scope/<slug>, with ctx unit load garden-sensors listing the scopes that exist"
    );
    assert_eq!(code, ctx_core::contract::ERR_ENTITY_NOT_FOUND);

    let mut closed = Fake::new();
    closed.put(
        "u",
        &unit_record("u", "Objective", "closed", "outcome: \"Done\""),
    );
    closed.put("u/scope/x", &scope_record("Obj", "waiting", "unit#u", ""));
    let (line, _) = refused(&closed, unit_job(Job::RecordScopeTurnTo, &["u", "x"], &[]));
    assert_eq!(
        line,
        "refused: unit u is closed; a write needs it reopened (ctx unit reopen u)"
    );
}

#[test]
fn scope_park_pinned_answers_and_refusals() {
    let mut fake = Fake::new();
    fake.put(
        "invoice-numbers",
        &unit_record("invoice-numbers", "Objective", "active", ""),
    );
    fake.put(
        "invoice-numbers/scope/credit-notes",
        &scope_record(
            "Decide whether credit notes share the invoice counter",
            "in_hand",
            "unit#invoice-numbers",
            "",
        ),
    );
    let job = unit_job(
        Job::RecordScopePark,
        &["invoice-numbers", "credit-notes"],
        &[],
    );
    let (plan, data, job) = planned(&fake, job);
    let expected = "parked credit-notes: it is waiting again, not finished\n  its line will read: Decide whether credit notes share the invoice counter\nnext: carry on in what is in hand\n";
    match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => {
            assert_eq!(String::from_utf8(out).unwrap(), expected)
        }
        other => panic!("{other:?}"),
    }
    assert!(put_value(&plan, "invoice-numbers/scope/credit-notes")
        .unwrap()
        .contains("status: \"waiting\"\n"));

    let mut planned_scope = Fake::new();
    planned_scope.put("u", &unit_record("u", "Objective", "active", ""));
    planned_scope.put(
        "u/scope/left-hand",
        &scope_record(
            "Left hand drills",
            "in_hand",
            "unit#u",
            "plan ::\n  [x] bars 1 to 16 at 72 bpm day one\n  [ ] bars 1 to 16 at 72 bpm three days running",
        ),
    );
    let out = out_of(
        &planned_scope,
        unit_job(Job::RecordScopePark, &["u", "left-hand"], &[]),
    );
    assert_eq!(
        out,
        "parked left-hand: it is waiting again, not finished\n  its line will read: Left hand drills; next: bars 1 to 16 at 72 bpm three days running\nnext: carry on in what is in hand\n"
    );

    let mut empty = Fake::new();
    empty.put("u", &unit_record("u", "Objective", "active", ""));
    let (line, code) = refused(&empty, unit_job(Job::RecordScopePark, &["u"], &[]));
    assert_eq!(code, ctx_core::contract::ERR_INVALID_TRANSITION);
    assert_eq!(
        line,
        "refused: scope park: no scope is in hand; nothing to park, wake a waiting scope with ctx unit scope turn-to u <scope> or begin one with ctx unit scope begin u <name> --objective=\"...\" (ctx unit load u lists the scopes)"
    );

    empty.put("u/scope/a", &scope_record("A", "in_hand", "unit#u", ""));
    empty.put("u/scope/b", &scope_record("B", "in_hand", "unit#u", ""));
    let (line, _) = refused(&empty, unit_job(Job::RecordScopePark, &["u"], &[]));
    assert_eq!(
        line,
        "refused: scope park: 2 scopes are in hand side by side (a, b); name the scope to park"
    );

    let mut waiting = Fake::new();
    waiting.put(
        "invoice-numbers",
        &unit_record("invoice-numbers", "Objective", "active", ""),
    );
    waiting.put(
        "invoice-numbers/scope/credit-notes",
        &scope_record("Obj", "waiting", "unit#invoice-numbers", ""),
    );
    let (line, _) = refused(
        &waiting,
        unit_job(
            Job::RecordScopePark,
            &["invoice-numbers", "credit-notes"],
            &[],
        ),
    );
    assert_eq!(
        line,
        "refused: scope park: credit-notes is waiting; only a scope in hand parks"
    );

    let (line, code) = refused(
        &fake,
        unit_job(Job::RecordScopePark, &["invoice-numbers", "gone"], &[]),
    );
    assert_eq!(
        line,
        "refused: scope park: gone names nothing; a scope address is unit#invoice-numbers/scope/<slug>, with ctx unit load invoice-numbers listing the scopes that exist"
    );
    assert_eq!(code, ctx_core::contract::ERR_ENTITY_NOT_FOUND);
}

#[test]
fn scope_park_answer_prints_the_waiting_text_with_next_step_and_note_count() {
    let mut fake = Fake::new();
    fake.put("u", &unit_record("u", "Objective", "active", ""));
    fake.put(
        "u/scope/s",
        &scope_record(
            "Find where the city is lost",
            "in_hand",
            "unit#u",
            "plan ::\n  [x] find where the city is dropped\n  [ ] copy city into the contact",
        ),
    );
    fake.put(
        "u/note/n1",
        "text: \"first\"\nabout: \"unit#u/scope/s\"\nstatus: \"in_front\"\n_born: \"2026-12-25T09:02:00.000000Z\"\n_changed: \"2026-12-25T09:02:00.000000Z\"\n_change: \"not_said\"\n_version: \"1\"\n",
    );
    fake.put(
        "u/note/n2",
        "text: \"second\"\nabout: \"unit#u/scope/s\"\nabout: \"unit#u/scope/other\"\nstatus: \"in_front\"\n_born: \"2026-12-25T09:03:00.000000Z\"\n_changed: \"2026-12-25T09:03:00.000000Z\"\n_change: \"not_said\"\n_version: \"1\"\n",
    );
    fake.put(
        "u/note/n3",
        "text: \"left\"\nabout: \"unit#u/scope/s\"\nstatus: \"let_go\"\n_born: \"2026-12-25T09:04:00.000000Z\"\n_changed: \"2026-12-25T09:04:00.000000Z\"\n_change: \"not_said\"\n_version: \"1\"\n",
    );
    fake.put(
        "u/entry/2026-12-25-old",
        "what: \"old entry\"\nabout: \"unit#u/scope/s\"\nstatus: \"in_front\"\n_born: \"2026-12-25T08:00:00.000000Z\"\n_changed: \"2026-12-25T08:00:00.000000Z\"\n_change: \"not_said\"\n_version: \"1\"\n",
    );
    assert_eq!(
        out_of(&fake, unit_job(Job::RecordScopePark, &["u", "s"], &[])),
        "parked s: it is waiting again, not finished\n  its line will read: Find where the city is lost; next: copy city into the contact; 2 notes\nnext: carry on in what is in hand\n"
    );

    let mut one = Fake::new();
    one.put("u2", &unit_record("u2", "Objective", "active", ""));
    one.put(
        "u2/scope/t",
        &scope_record("Calm objective", "in_hand", "unit#u2", ""),
    );
    one.put(
        "u2/note/n1",
        "text: \"only\"\nabout: \"unit#u2/scope/t\"\nstatus: \"in_front\"\n_born: \"2026-12-25T09:02:00.000000Z\"\n_changed: \"2026-12-25T09:02:00.000000Z\"\n_change: \"not_said\"\n_version: \"1\"\n",
    );
    assert_eq!(
        out_of(&one, unit_job(Job::RecordScopePark, &["u2", "t"], &[])),
        "parked t: it is waiting again, not finished\n  its line will read: Calm objective; 1 note\nnext: carry on in what is in hand\n"
    );

    let mut ticked = Fake::new();
    ticked.put("u3", &unit_record("u3", "Objective", "active", ""));
    ticked.put(
        "u3/scope/all",
        &scope_record(
            "All ticked objective",
            "in_hand",
            "unit#u3",
            "plan ::\n  [x] only line",
        ),
    );
    assert_eq!(
        out_of(&ticked, unit_job(Job::RecordScopePark, &["u3", "all"], &[])),
        "parked all: it is waiting again, not finished\n  its line will read: All ticked objective\nnext: carry on in what is in hand\n"
    );
}

// ---------------------------------------------------------------- conclude

#[test]
fn scope_conclude_pinned_answer_findings_and_parent() {
    let mut fake = Fake::new();
    fake.put(
        "invoice-numbers",
        &unit_record("invoice-numbers", "Objective", "active", ""),
    );
    fake.put(
        "invoice-numbers/scope/numbering-scheme",
        &scope_record("Scheme", "in_hand", "unit#invoice-numbers", ""),
    );
    fake.put(
        "invoice-numbers/scope/when-a-number-is-given",
        &scope_record(
            "Numbers are given at sending",
            "in_hand",
            "unit#invoice-numbers/scope/numbering-scheme",
            "",
        ),
    );
    fake.put(
        "invoice-numbers/finding/NUMBER_AT_SENDING",
        "statement: \"A number is given at sending\"\nsettled_in: \"unit#invoice-numbers/scope/when-a-number-is-given\"\nstatus: \"stands\"\n_version: \"1\"\n",
    );
    let job = unit_job(
        Job::RecordScopeConclude,
        &["invoice-numbers"],
        &[(
            "outcome",
            Some("Numbers are given at sending; drafts carry none"),
        )],
    );
    let (plan, data, job) = planned(&fake, job);
    let expected = "concluded when-a-number-is-given (filled in: the scope in hand): Numbers are given at sending; drafts carry none\n  findings settled in it: NUMBER_AT_SENDING\n  the work goes on in numbering-scheme\nnext: if the outcome holds a rule that binds later work, settle it (ctx unit finding settle)\n";
    match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => {
            assert_eq!(String::from_utf8(out).unwrap(), expected)
        }
        other => panic!("{other:?}"),
    }
    assert!(
        put_value(&plan, "invoice-numbers/scope/when-a-number-is-given")
            .unwrap()
            .contains("status: \"concluded\"\n")
    );
}

#[test]
fn scope_conclude_criteria_met_notes_not_ticked_and_digests_without_a_turn_line() {
    let mut fake = Fake::new();
    fake.put("u", &unit_record("u", "Objective", "active", ""));
    fake.put(
        "u/scope/s",
        &scope_record(
            "Write the section",
            "waiting",
            "unit#u",
            "criteria: \"each case is tested\"\nplan ::\n  [x] first line\n  [ ] second line",
        ),
    );
    fake.put(
        "u/note/n1",
        "text: \"a live note\"\nsaid_by: \"human\"\nabout: \"unit#u/scope/s\"\nstatus: \"in_front\"\n_born: \"2026-12-25T09:02:00.000003Z\"\n_changed: \"2026-12-25T09:02:00.000003Z\"\n_change: \"not_said\"\n_version: \"1\"\n",
    );
    fake.put(
        "u/entry/2026-12-19-event-1",
        "what: \"old\"\ndate: \"2026-12-19\"\nstatus: \"in_front\"\n_born: \"2026-12-25T09:00:00.000001Z\"\n_changed: \"2026-12-25T09:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n",
    );
    let job = unit_job(
        Job::RecordScopeConclude,
        &["u", "s"],
        &[
            ("outcome", Some("Done")),
            ("met", Some("each case is tested by a test")),
            ("digests", Some("unit#u/entry/2026-12-19-event-1")),
        ],
    );
    let (plan, data, job) = planned(&fake, job);
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    let expected = "concluded s: Done\n  criteria shown met: each case is tested by a test\n  notes that leave the front with it, lost to later agents unless carried in the outcome or a finding:\n    n1: a live note\n  plan lines not ticked: 2. second line\n  digested by the outcome: unit#u/entry/2026-12-19-event-1\nnext: if the outcome holds a rule that binds later work, settle it (ctx unit finding settle)\n";
    assert_eq!(out, expected);
    let stored = put_value(&plan, "u/scope/s").unwrap();
    assert!(stored.contains("status: \"concluded\"\n"), "{stored}");
    assert!(stored.contains("outcome: \"Done\"\n"), "{stored}");
    let entry = put_value(&plan, "u/entry/2026-12-19-event-1").unwrap();
    assert!(entry.contains("status: \"digested\"\n"), "{entry}");
    assert!(
        entry.contains("left_why: \"digested by the outcome of s\"\n"),
        "{entry}"
    );
    assert!(
        put_value(&plan, "u/note/n1").is_none(),
        "notes leave derived, not stored"
    );

    let (line, code) = refused(
        &fake,
        unit_job(
            Job::RecordScopeConclude,
            &["u", "s"],
            &[("outcome", Some("Done"))],
        ),
    );
    assert_eq!(
        line,
        "refused: scope conclude: the scope has criteria; show them met (--met=\"...\")"
    );
    assert_eq!(code, ctx_core::contract::ERR_INVALID_ARGUMENT);
}

#[test]
fn scope_conclude_refuses_open_wait_open_part_missing_digest_and_closed() {
    let mut fake = Fake::new();
    fake.put("u", &unit_record("u", "Objective", "active", ""));
    fake.put("u/scope/s", &scope_record("Obj", "in_hand", "unit#u", ""));
    fake.put(
        "u/wait/w1",
        "on: \"human\"\nfor: \"copy\"\nabout: \"unit#u/scope/s\"\nstatus: \"open\"\n_born: \"2026-12-25T09:04:00.000004Z\"\n_changed: \"2026-12-25T09:04:00.000004Z\"\n_change: \"not_said\"\n_version: \"1\"\n",
    );
    let (line, code) = refused(
        &fake,
        unit_job(
            Job::RecordScopeConclude,
            &["u", "s"],
            &[("outcome", Some("Done"))],
        ),
    );
    assert_eq!(
        line,
        "refused: scope s has an open wait w1; let it arrive or let it go first (ctx unit wait arrived, ctx unit wait let-go)"
    );
    assert_eq!(code, ctx_core::contract::ERR_INVALID_TRANSITION);

    let mut fake = Fake::new();
    fake.put("u", &unit_record("u", "Objective", "active", ""));
    fake.put("u/scope/s", &scope_record("Obj", "in_hand", "unit#u", ""));
    fake.put(
        "u/scope/child",
        &scope_record("Child", "waiting", "unit#u/scope/s", ""),
    );
    let (line, code) = refused(
        &fake,
        unit_job(
            Job::RecordScopeConclude,
            &["u", "s"],
            &[("outcome", Some("Done"))],
        ),
    );
    assert_eq!(code, ctx_core::contract::ERR_INVALID_TRANSITION);
    assert_eq!(
        line,
        "refused: scope conclude: scope s has open parts child; conclude or drop each part first (ctx unit scope conclude unit#u/scope/child --outcome=\"...\", or ctx unit scope drop unit#u/scope/child --why=\"...\"), or change the part's own part_of with ctx unit scope update unit#u/scope/child --part=part_of --set=none --changed=\"<why>\""
    );

    let mut fake = Fake::new();
    fake.put("u", &unit_record("u", "Objective", "active", ""));
    fake.put("u/scope/s", &scope_record("Obj", "in_hand", "unit#u", ""));
    let (line, code) = refused(
        &fake,
        unit_job(
            Job::RecordScopeConclude,
            &["u", "s"],
            &[
                ("outcome", Some("Done")),
                ("digests", Some("unit#u/entry/gone")),
            ],
        ),
    );
    assert_eq!(
        line,
        "refused: scope conclude: unit#u/entry/gone names nothing; --digests takes an old entry address of this unit, unit#u/entry/<slug>, and ctx unit load u lists the old entries (a note is not digested here; notes about the scope leave the front when it concludes, so drop --digests)"
    );
    assert_eq!(code, ctx_core::contract::ERR_ENTITY_NOT_FOUND);

    fake.put(
        "u/scope/s",
        &scope_record("Obj", "concluded", "unit#u", "outcome: \"Earlier\""),
    );
    let (line, _) = refused(
        &fake,
        unit_job(
            Job::RecordScopeConclude,
            &["u", "s"],
            &[("outcome", Some("Done"))],
        ),
    );
    assert_eq!(
        line,
        "refused: scope conclude: s is concluded; reopen it first (ctx unit scope reopen)"
    );
}

// ---------------------------------------------------------------- drop, reopen

#[test]
fn scope_drop_pinned_answer_and_refusals() {
    let mut fake = Fake::new();
    fake.put(
        "signup-city",
        &unit_record("signup-city", "Objective", "active", ""),
    );
    fake.put(
        "signup-city/scope/unsubscribe-name",
        &scope_record("Unsubscribe", "waiting", "none", ""),
    );
    let job = unit_job(
        Job::RecordScopeDrop,
        &["signup-city", "unsubscribe-name"],
        &[("why", Some("the human files it later"))],
    );
    let (plan, data, job) = planned(&fake, job);
    let expected = "dropped scope unsubscribe-name: the human files it later\n  its address still answers, dropped and why\nnext: carry on in what is in hand\n";
    match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => {
            assert_eq!(String::from_utf8(out).unwrap(), expected)
        }
        other => panic!("{other:?}"),
    }
    let stored = put_value(&plan, "signup-city/scope/unsubscribe-name").unwrap();
    assert!(stored.contains("status: \"dropped\"\n"), "{stored}");
    assert!(
        stored.contains("dropped_why: \"the human files it later\"\n"),
        "{stored}"
    );

    let (line, code) = refused(
        &fake,
        unit_job(
            Job::RecordScopeDrop,
            &["signup-city", "unsubscribe-name"],
            &[],
        ),
    );
    assert_eq!(
        line,
        "refused: scope drop: reason is required; say why (--why=\"...\")"
    );
    assert_eq!(code, ctx_core::contract::ERR_INVALID_ARGUMENT);

    let mut with_wait = Fake::new();
    with_wait.put("u", &unit_record("u", "Objective", "active", ""));
    with_wait.put("u/scope/s", &scope_record("Obj", "in_hand", "unit#u", ""));
    with_wait.put(
        "u/wait/w1",
        "on: \"human\"\nfor: \"copy\"\nabout: \"unit#u/scope/s\"\nstatus: \"open\"\n_born: \"2026-12-25T09:04:00.000004Z\"\n_changed: \"2026-12-25T09:04:00.000004Z\"\n_change: \"not_said\"\n_version: \"1\"\n",
    );
    let (line, _) = refused(
        &with_wait,
        unit_job(Job::RecordScopeDrop, &["u", "s"], &[("why", Some("done"))]),
    );
    assert_eq!(
        line,
        "refused: scope drop: s has an open wait w1; let it arrive or let it go first (ctx unit wait arrived, ctx unit wait let-go)"
    );

    let mut with_part = Fake::new();
    with_part.put("u", &unit_record("u", "Objective", "active", ""));
    with_part.put("u/scope/s", &scope_record("Obj", "in_hand", "unit#u", ""));
    with_part.put(
        "u/scope/c",
        &scope_record("Child", "waiting", "unit#u/scope/s", ""),
    );
    let (line, _) = refused(
        &with_part,
        unit_job(Job::RecordScopeDrop, &["u", "s"], &[("why", Some("done"))]),
    );
    assert_eq!(
        line,
        "refused: scope drop: s has open parts c; conclude or drop each first (ctx unit scope conclude, ctx unit scope drop)"
    );

    let mut done = Fake::new();
    done.put("u", &unit_record("u", "Objective", "active", ""));
    done.put(
        "u/scope/s",
        &scope_record("Obj", "concluded", "unit#u", "outcome: \"Done\""),
    );
    let (line, _) = refused(
        &done,
        unit_job(Job::RecordScopeDrop, &["u", "s"], &[("why", Some("done"))]),
    );
    assert_eq!(line, "refused: scope drop: s is concluded; nothing to drop");
}

#[test]
fn scope_reopen_pinned_answers_notes_back_and_refusals() {
    let mut fake = Fake::new();
    fake.put(
        "garden-sensors",
        &unit_record("garden-sensors", "Sensors", "active", ""),
    );
    fake.put(
        "garden-sensors/scope/solar-power",
        &scope_record(
            "Run the board",
            "dropped",
            "unit#garden-sensors",
            "dropped_why: \"the human: waits for spring\"",
        ),
    );
    let job = unit_job(
        Job::RecordScopeReopen,
        &["garden-sensors", "solar-power"],
        &[(
            "changed",
            Some("dropped in December to pause for the winter; the human picks it up now"),
        )],
    );
    let (plan, data, job) = planned(&fake, job);
    let expected = "reopened solar-power, changed: dropped in December to pause for the winter; the human picks it up now\n  it is waiting; its drop stays in its history\nnext: it comes in hand when work lands in it, or by ctx unit scope turn-to\n";
    match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => {
            assert_eq!(String::from_utf8(out).unwrap(), expected)
        }
        other => panic!("{other:?}"),
    }
    let stored = put_value(&plan, "garden-sensors/scope/solar-power").unwrap();
    assert!(stored.contains("status: \"waiting\"\n"), "{stored}");
    assert!(
        stored.contains("dropped_why: \"the human: waits for spring\"\n"),
        "{stored}"
    );
    assert!(
        stored.contains("_change: \"changed\"\n_version: \"2\"\n"),
        "{stored}"
    );

    let mut with_notes = Fake::new();
    with_notes.put(
        "team-handbook",
        &unit_record("team-handbook", "Objective", "active", ""),
    );
    with_notes.put(
        "team-handbook/scope/leave-policy",
        &scope_record(
            "Leave policy",
            "concluded",
            "unit#team-handbook",
            "outcome: \"concluded too early: parental leave is missing\"",
        ),
    );
    for id in ["n6", "n8"] {
        with_notes.put(
            &format!("team-handbook/note/{id}"),
            &format!("text: \"note {id}\"\nsaid_by: \"human\"\nabout: \"unit#team-handbook/scope/leave-policy\"\nstatus: \"in_front\"\n_born: \"2026-12-25T09:02:00.000003Z\"\n_changed: \"2026-12-25T09:02:00.000003Z\"\n_change: \"not_said\"\n_version: \"1\"\n"),
        );
    }
    let out = out_of(
        &with_notes,
        unit_job(
            Job::RecordScopeReopen,
            &["team-handbook", "leave-policy"],
            &[(
                "wrong",
                Some("concluded too early: parental leave is missing"),
            )],
        ),
    );
    assert_eq!(
        out,
        "reopened leave-policy, it was wrong: concluded too early: parental leave is missing\n  it is waiting; its outcome stays in its history\n  notes back in front with it: n6, n8\nnext: it comes in hand when work lands in it, or by ctx unit scope turn-to\n"
    );

    let (line, code) = refused(
        &fake,
        unit_job(
            Job::RecordScopeReopen,
            &["garden-sensors", "solar-power"],
            &[],
        ),
    );
    assert_eq!(
        line,
        "refused: scope reopen: say whether it changed or was wrong, with why (--changed=\"...\" or --wrong=\"...\")"
    );
    assert_eq!(code, ctx_core::contract::ERR_INVALID_ARGUMENT);

    let mut in_hand = Fake::new();
    in_hand.put(
        "team-handbook",
        &unit_record("team-handbook", "Objective", "active", ""),
    );
    in_hand.put(
        "team-handbook/scope/leave-policy",
        &scope_record("Obj", "in_hand", "unit#team-handbook", ""),
    );
    let (line, _) = refused(
        &in_hand,
        unit_job(
            Job::RecordScopeReopen,
            &["team-handbook", "leave-policy"],
            &[("changed", Some("why"))],
        ),
    );
    assert_eq!(
        line,
        "refused: scope reopen: leave-policy is in hand; only a concluded or dropped scope reopens"
    );

    let (line, _) = refused(
        &fake,
        unit_job(
            Job::RecordScopeReopen,
            &["garden-sensors", "gone"],
            &[("changed", Some("why"))],
        ),
    );
    assert_eq!(
        line,
        "refused: scope reopen: gone names nothing in unit garden-sensors; a scope address is unit#garden-sensors/scope/<slug>, with ctx unit load garden-sensors listing the scopes that exist"
    );
}

// ---------------------------------------------------------------- update

#[test]
fn scope_update_pinned_objective_set_and_refusals() {
    let mut fake = Fake::new();
    fake.put(
        "team-handbook",
        &unit_record("team-handbook", "Objective", "active", ""),
    );
    fake.put(
        "team-handbook/scope/leave-policy",
        &scope_record(
            "Write the leave section",
            "in_hand",
            "unit#team-handbook",
            "",
        ),
    );
    let job = unit_job(
        Job::RecordScopeUpdate,
        &["team-handbook", "leave-policy"],
        &[
            ("part", Some("objective")),
            ("set", Some("Write the leave section for freelancers too")),
            ("changed", Some("the human: freelancers get leave too")),
        ],
    );
    let (plan, data, job) = planned(&fake, job);
    let expected = "updated unit#team-handbook/scope/leave-policy, part objective: changed: the human: freelancers get leave too\n  before: Write the leave section\n  now: Write the leave section for freelancers too\n  the trace keeps the whole piece as it stood\nnext: carry on\n";
    match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => {
            assert_eq!(String::from_utf8(out).unwrap(), expected)
        }
        other => panic!("{other:?}"),
    }
    let stored = put_value(&plan, "team-handbook/scope/leave-policy").unwrap();
    assert!(
        stored.contains("objective: \"Write the leave section for freelancers too\"\n"),
        "{stored}"
    );
    assert!(
        stored.contains("_change: \"changed\"\n_version: \"2\"\n"),
        "{stored}"
    );

    let (line, _) = refused(
        &fake,
        unit_job(
            Job::RecordScopeUpdate,
            &["team-handbook", "leave-policy"],
            &[
                ("part", Some("objective")),
                ("replace", Some("missing")),
                ("with", Some("x")),
                ("changed", Some("why")),
            ],
        ),
    );
    assert_eq!(
        line,
        "refused: scope update: the text to replace is not in objective of unit#team-handbook/scope/leave-policy; read it whole (ctx unit get unit#team-handbook/scope/leave-policy)"
    );

    let (line, code) = refused(
        &fake,
        unit_job(
            Job::RecordScopeUpdate,
            &["team-handbook", "leave-policy"],
            &[
                ("part", Some("objective")),
                ("replace", Some("e")),
                ("with", Some("a")),
                ("changed", Some("why")),
            ],
        ),
    );
    assert_eq!(
        line,
        "refused: scope update: the text to replace stands more than once in objective of unit#team-handbook/scope/leave-policy; read it whole (ctx unit get unit#team-handbook/scope/leave-policy)"
    );
    assert_eq!(code, ctx_core::contract::ERR_INVALID_ARGUMENT);

    let (line, _) = refused(
        &fake,
        unit_job(
            Job::RecordScopeUpdate,
            &["team-handbook", "leave-policy"],
            &[
                ("part", Some("part_of")),
                ("set", Some("gone")),
                ("changed", Some("why")),
            ],
        ),
    );
    assert_eq!(
        line,
        "refused: scope update: gone names nothing in unit team-handbook; a scope address is unit#team-handbook/scope/<slug>, with ctx unit load team-handbook listing the scopes that exist, or set none (--set)"
    );

    let (line, _) = refused(
        &fake,
        unit_job(
            Job::RecordScopeUpdate,
            &["team-handbook", "leave-policy"],
            &[
                ("part", Some("refs")),
                ("set", Some("file#gone.ts")),
                ("changed", Some("why")),
            ],
        ),
    );
    assert_eq!(
        line,
        "refused: scope update: file#gone.ts names nothing; check the address or drop it (--set)"
    );

    let (line, code) = refused(
        &fake,
        unit_job(
            Job::RecordScopeUpdate,
            &["team-handbook", "leave-policy"],
            &[("changed", Some("why"))],
        ),
    );
    assert_eq!(
        line,
        "refused: scope update: a part is required; give one part and one form (--replace/--with, --add, or --set) with --changed or --wrong"
    );
    assert_eq!(code, ctx_core::contract::ERR_INVALID_ARGUMENT);
}

#[test]
fn scope_update_refs_take_add_and_replace_and_check_each_address() {
    let mut fake = Fake::new();
    fake.put(
        "team-handbook",
        &unit_record("team-handbook", "Objective", "active", ""),
    );
    fake.put(
        "team-handbook/scope/leave-policy",
        &scope_record(
            "Write the leave section",
            "in_hand",
            "unit#team-handbook",
            "ref: \"file#web/a.ts\"\nref: \"file#web/b.ts\"",
        ),
    );
    for seen in [
        "file#web/a.ts",
        "file#web/b.ts",
        "file#web/c.ts",
        "file#web/d.ts",
    ] {
        fake.see(seen);
    }
    let job = unit_job(
        Job::RecordScopeUpdate,
        &["team-handbook", "leave-policy"],
        &[
            ("part", Some("refs")),
            ("add", Some("file#web/c.ts")),
            ("changed", Some("grounding")),
        ],
    );
    let (plan, data, job) = planned(&fake, job);
    let stored = put_value(&plan, "team-handbook/scope/leave-policy").unwrap();
    assert!(
        stored.contains("ref: \"file#web/a.ts\"\nref: \"file#web/b.ts\"\nref: \"file#web/c.ts\"\n"),
        "{stored}"
    );
    match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => {
            let out = String::from_utf8(out).unwrap();
            assert!(
                out.contains(
                    "  before: file#web/a.ts, file#web/b.ts\n  now: file#web/a.ts, file#web/b.ts, file#web/c.ts\n"
                ),
                "{out}"
            );
        }
        other => panic!("{other:?}"),
    }

    let job = unit_job(
        Job::RecordScopeUpdate,
        &["team-handbook", "leave-policy"],
        &[
            ("part", Some("refs")),
            ("replace", Some("file#web/b.ts")),
            ("with", Some("file#web/d.ts")),
            ("wrong", Some("the wrong address")),
        ],
    );
    let (plan, data, job) = planned(&fake, job);
    let stored = put_value(&plan, "team-handbook/scope/leave-policy").unwrap();
    assert!(
        stored.contains("ref: \"file#web/a.ts\"\nref: \"file#web/d.ts\"\n"),
        "{stored}"
    );
    match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => {
            let out = String::from_utf8(out).unwrap();
            assert!(
                out.contains(
                    "  before: file#web/a.ts, file#web/b.ts\n  now: file#web/a.ts, file#web/d.ts\n"
                ),
                "{out}"
            );
        }
        other => panic!("{other:?}"),
    }

    let (line, code) = refused(
        &fake,
        unit_job(
            Job::RecordScopeUpdate,
            &["team-handbook", "leave-policy"],
            &[
                ("part", Some("refs")),
                ("add", Some("unit#team-handbook/finding/NOPE")),
                ("changed", Some("grounding")),
            ],
        ),
    );
    assert_eq!(
        line,
        "refused: scope update: unit#team-handbook/finding/NOPE names nothing; check the address or drop the flag (--add)"
    );
    assert_eq!(code, ctx_core::contract::ERR_ENTITY_NOT_FOUND);

    let (line, code) = refused(
        &fake,
        unit_job(
            Job::RecordScopeUpdate,
            &["team-handbook", "leave-policy"],
            &[
                ("part", Some("refs")),
                ("replace", Some("unit#team-handbook/finding/NOPE")),
                ("with", Some("file#web/d.ts")),
                ("changed", Some("grounding")),
            ],
        ),
    );
    assert_eq!(
        line,
        "refused: scope update: unit#team-handbook/finding/NOPE names nothing; check the old address or drop the flag (--replace)"
    );
    assert_eq!(code, ctx_core::contract::ERR_ENTITY_NOT_FOUND);

    let (line, code) = refused(
        &fake,
        unit_job(
            Job::RecordScopeUpdate,
            &["team-handbook", "leave-policy"],
            &[
                ("part", Some("refs")),
                ("replace", Some("file#web/b.ts")),
                ("with", Some("unit#team-handbook/finding/NOPE")),
                ("changed", Some("grounding")),
            ],
        ),
    );
    assert_eq!(
        line,
        "refused: scope update: unit#team-handbook/finding/NOPE names nothing; check the new address or drop the flag (--with)"
    );
    assert_eq!(code, ctx_core::contract::ERR_ENTITY_NOT_FOUND);

    let (line, code) = refused(
        &fake,
        unit_job(
            Job::RecordScopeUpdate,
            &["team-handbook", "leave-policy"],
            &[
                ("part", Some("refs")),
                ("add", Some("not-an-address")),
                ("changed", Some("grounding")),
            ],
        ),
    );
    assert_eq!(
        line,
        "refused: scope update: not-an-address is not a full address; give <owner>#<path> (--add)"
    );
    assert_eq!(code, ctx_core::contract::ERR_INVALID_ARGUMENT);

    let (line, code) = refused(
        &fake,
        unit_job(
            Job::RecordScopeUpdate,
            &["team-handbook", "leave-policy"],
            &[
                ("part", Some("refs")),
                ("replace", Some("file#web/c.ts")),
                ("with", Some("file#web/d.ts")),
                ("changed", Some("grounding")),
            ],
        ),
    );
    assert_eq!(
        line,
        "refused: scope update: the text to replace is not in refs of unit#team-handbook/scope/leave-policy; read it whole (ctx unit get unit#team-handbook/scope/leave-policy)"
    );
    assert_eq!(code, ctx_core::contract::ERR_INVALID_ARGUMENT);
}

#[test]
fn scope_update_pinned_untick_turns_waiting_and_set_ticked_leaves_it_waiting() {
    let mut fake = Fake::new();
    fake.put(
        "signup-city",
        &unit_record("signup-city", "Objective", "active", ""),
    );
    fake.put(
        "signup-city/scope/find-the-drop",
        &scope_record(
            "Find where the city is lost",
            "in_hand",
            "unit#signup-city",
            "plan ::\n  [ ] find where the city is dropped\n  [x] copy city into the contact",
        ),
    );
    let job = unit_job(
        Job::RecordScopeUpdate,
        &["unit#signup-city/scope/find-the-drop"],
        &[
            ("part", Some("plan")),
            ("line", Some("2")),
            ("set", Some("unticked")),
            ("wrong", Some("the line was ticked by mistake")),
        ],
    );
    let (plan, data, job) = planned(&fake, job);
    let expected = "updated unit#signup-city/scope/find-the-drop, part plan: it was wrong: the line was ticked by mistake\n  before: [x] copy city into the contact\n  now: [ ] copy city into the contact\n  the trace keeps the whole piece as it stood\nnext: carry on\n";
    match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => {
            assert_eq!(String::from_utf8(out).unwrap(), expected)
        }
        other => panic!("{other:?}"),
    }
    let stored = put_value(&plan, "signup-city/scope/find-the-drop").unwrap();
    assert!(
        stored.contains(
            "plan ::\n  [ ] find where the city is dropped\n  [ ] copy city into the contact\n"
        ),
        "{stored}"
    );
    assert!(
        stored.contains("_change: \"wrong\"\n_version: \"2\"\n"),
        "{stored}"
    );
    let traces = trace_values(&plan);
    assert!(
        traces[0].contains("part: \"plan line 2\"\n"),
        "{}",
        traces[0]
    );

    // A tick taken back on a waiting scope turns it in hand.
    let mut waiting = Fake::new();
    waiting.put("u", &unit_record("u", "Objective", "active", ""));
    waiting.put(
        "u/scope/s",
        &scope_record("Obj", "waiting", "unit#u", "plan ::\n  [x] done line"),
    );
    let out = out_of(
        &waiting,
        unit_job(
            Job::RecordScopeUpdate,
            &["u", "s"],
            &[
                ("part", Some("plan")),
                ("line", Some("1")),
                ("set", Some("unticked")),
                ("wrong", Some("ticked by mistake")),
            ],
        ),
    );
    assert!(
        out.contains("  s is in hand now (ctx turned to it: work landed in it)\n"),
        "{out}"
    );
    let (plan, _d, _j) = planned(
        &waiting,
        unit_job(
            Job::RecordScopeUpdate,
            &["u", "s"],
            &[
                ("part", Some("plan")),
                ("line", Some("1")),
                ("set", Some("unticked")),
                ("wrong", Some("ticked by mistake")),
            ],
        ),
    );
    assert!(put_value(&plan, "u/scope/s")
        .unwrap()
        .contains("status: \"in_hand\"\n"));

    // A tick set on a waiting scope's unticked line leaves it waiting (provisional rule).
    let mut waiting2 = Fake::new();
    waiting2.put("u", &unit_record("u", "Objective", "active", ""));
    waiting2.put(
        "u/scope/s",
        &scope_record("Obj", "waiting", "unit#u", "plan ::\n  [ ] line one"),
    );
    let (plan, _d, _j) = planned(
        &waiting2,
        unit_job(
            Job::RecordScopeUpdate,
            &["u", "s"],
            &[
                ("part", Some("plan")),
                ("line", Some("1")),
                ("set", Some("ticked")),
                ("changed", Some("done")),
            ],
        ),
    );
    let stored = put_value(&plan, "u/scope/s").unwrap();
    assert!(stored.contains("plan ::\n  [x] line one\n"), "{stored}");
    assert!(
        stored.contains("status: \"waiting\"\n"),
        "status stays waiting: {stored}"
    );

    let (line, code) = refused(
        &fake,
        unit_job(
            Job::RecordScopeUpdate,
            &["signup-city", "find-the-drop"],
            &[
                ("part", Some("plan")),
                ("line", Some("9")),
                ("set", Some("ticked")),
                ("changed", Some("why")),
            ],
        ),
    );
    assert_eq!(
        line,
        "refused: scope update: line 9 is not in the plan of find-the-drop; see it in ctx unit load signup-city"
    );
    assert_eq!(code, ctx_core::contract::ERR_INVALID_ARGUMENT);
}

#[test]
fn scope_update_takes_parts_on_concluded_scope_and_closed_unit_keeps_only_wrong() {
    let mut fake = Fake::new();
    fake.put("u", &unit_record("u", "Objective", "active", ""));
    fake.put(
        "u/scope/s",
        &scope_record("Obj", "concluded", "unit#u", "outcome: \"Done\""),
    );
    let out = out_of(
        &fake,
        unit_job(
            Job::RecordScopeUpdate,
            &["u", "s"],
            &[
                ("part", Some("outcome")),
                ("set", Some("Corrected outcome")),
                ("wrong", Some("the outcome was misread")),
            ],
        ),
    );
    assert!(
        out.starts_with(
            "updated unit#u/scope/s, part outcome: it was wrong: the outcome was misread\n"
        ),
        "{out}"
    );
    let job = unit_job(
        Job::RecordScopeUpdate,
        &["u", "s"],
        &[
            ("part", Some("objective")),
            ("set", Some("New")),
            ("changed", Some("why")),
        ],
    );
    let (plan, _, _) = planned(&fake, job);
    let stored = put_value(&plan, "u/scope/s").expect("scope put");
    assert!(stored.contains("status: \"concluded\"\n"), "{stored}");
    assert!(stored.contains("objective: \"New\"\n"), "{stored}");

    let mut dropped = Fake::new();
    dropped.put("u", &unit_record("u", "Objective", "active", ""));
    dropped.put(
        "u/scope/d",
        &scope_record("Obj", "dropped", "unit#u", "dropped_why: \"old why\""),
    );
    let out = out_of(
        &dropped,
        unit_job(
            Job::RecordScopeUpdate,
            &["u", "d"],
            &[
                ("part", Some("dropped_why")),
                ("set", Some("the why was wrong")),
                ("wrong", Some("the reason was misread")),
            ],
        ),
    );
    assert!(
        out.starts_with(
            "updated unit#u/scope/d, part dropped_why: it was wrong: the reason was misread\n"
        ),
        "{out}"
    );
    let job = unit_job(
        Job::RecordScopeUpdate,
        &["u", "d"],
        &[
            ("part", Some("dropped_why")),
            ("set", Some("the why was wrong")),
            ("wrong", Some("the reason was misread")),
        ],
    );
    let (plan, _, _) = planned(&dropped, job);
    let stored = put_value(&plan, "u/scope/d").expect("scope put");
    assert!(stored.contains("status: \"dropped\"\n"), "{stored}");
    assert!(
        stored.contains("dropped_why: \"the why was wrong\"\n"),
        "{stored}"
    );

    let mut closed = Fake::new();
    closed.put(
        "u",
        &unit_record("u", "Objective", "closed", "outcome: \"Done\""),
    );
    closed.put("u/scope/s", &scope_record("Obj", "in_hand", "unit#u", ""));
    let (line, code) = refused(
        &closed,
        unit_job(
            Job::RecordScopeUpdate,
            &["u", "s"],
            &[
                ("part", Some("objective")),
                ("set", Some("New")),
                ("changed", Some("why")),
            ],
        ),
    );
    assert_eq!(
        line,
        "refused: scope update: unit u is closed; only it was wrong may be said (--wrong=\"...\")"
    );
    assert_eq!(code, ctx_core::contract::ERR_INVALID_TRANSITION);

    let out = out_of(
        &closed,
        unit_job(
            Job::RecordScopeUpdate,
            &["u", "s"],
            &[
                ("part", Some("objective")),
                ("set", Some("New")),
                ("wrong", Some("misread")),
            ],
        ),
    );
    assert!(out.starts_with("updated unit#u/scope/s, part objective: it was wrong: misread\n"));
}

#[test]
fn scope_update_gates_outcome_and_dropped_why_by_stored_status() {
    let mut waiting = Fake::new();
    waiting.put("u", &unit_record("u", "Objective", "active", ""));
    waiting.put("u/scope/s", &scope_record("Obj", "waiting", "unit#u", ""));
    let (line, code) = refused(
        &waiting,
        unit_job(
            Job::RecordScopeUpdate,
            &["u", "s"],
            &[
                ("part", Some("outcome")),
                ("set", Some("Done")),
                ("changed", Some("why")),
            ],
        ),
    );
    assert_eq!(
        line,
        "refused: scope update: an outcome is set only when a scope is concluded; conclude the scope (ctx unit scope conclude u s --outcome=\"...\")"
    );
    assert_eq!(code, ctx_core::contract::ERR_INVALID_TRANSITION);
    let (line, code) = refused(
        &waiting,
        unit_job(
            Job::RecordScopeUpdate,
            &["u", "s"],
            &[
                ("part", Some("dropped_why")),
                ("set", Some("Not needed")),
                ("changed", Some("why")),
            ],
        ),
    );
    assert_eq!(
        line,
        "refused: scope update: a drop reason is set only when a scope is dropped; drop the scope (ctx unit scope drop u s --why=\"...\")"
    );
    assert_eq!(code, ctx_core::contract::ERR_INVALID_TRANSITION);

    let mut in_hand = Fake::new();
    in_hand.put("u", &unit_record("u", "Objective", "active", ""));
    in_hand.put("u/scope/s", &scope_record("Obj", "in_hand", "unit#u", ""));
    let (line, _) = refused(
        &in_hand,
        unit_job(
            Job::RecordScopeUpdate,
            &["u", "s"],
            &[
                ("part", Some("outcome")),
                ("set", Some("Done")),
                ("changed", Some("why")),
            ],
        ),
    );
    assert!(line
        .starts_with("refused: scope update: an outcome is set only when a scope is concluded;"));

    // A concluded scope still takes its outcome, and a dropped scope still takes its drop reason.
    let mut concluded = Fake::new();
    concluded.put("u", &unit_record("u", "Objective", "active", ""));
    concluded.put(
        "u/scope/s",
        &scope_record("Obj", "concluded", "unit#u", "outcome: \"old\""),
    );
    let out = out_of(
        &concluded,
        unit_job(
            Job::RecordScopeUpdate,
            &["u", "s"],
            &[
                ("part", Some("outcome")),
                ("set", Some("new outcome")),
                ("wrong", Some("the outcome was misread")),
            ],
        ),
    );
    assert!(
        out.starts_with(
            "updated unit#u/scope/s, part outcome: it was wrong: the outcome was misread\n"
        ),
        "{out}"
    );
    let (line, _) = refused(
        &concluded,
        unit_job(
            Job::RecordScopeUpdate,
            &["u", "s"],
            &[
                ("part", Some("dropped_why")),
                ("set", Some("why")),
                ("changed", Some("why")),
            ],
        ),
    );
    assert!(line
        .starts_with("refused: scope update: a drop reason is set only when a scope is dropped;"));

    let mut dropped = Fake::new();
    dropped.put("u", &unit_record("u", "Objective", "active", ""));
    dropped.put(
        "u/scope/s",
        &scope_record("Obj", "dropped", "unit#u", "dropped_why: \"old why\""),
    );
    let out = out_of(
        &dropped,
        unit_job(
            Job::RecordScopeUpdate,
            &["u", "s"],
            &[
                ("part", Some("dropped_why")),
                ("set", Some("new why")),
                ("changed", Some("the reason changed")),
            ],
        ),
    );
    assert!(
        out.starts_with("updated unit#u/scope/s, part dropped_why: changed: the reason changed\n"),
        "{out}"
    );
    let (line, _) = refused(
        &dropped,
        unit_job(
            Job::RecordScopeUpdate,
            &["u", "s"],
            &[
                ("part", Some("outcome")),
                ("set", Some("Done")),
                ("changed", Some("why")),
            ],
        ),
    );
    assert!(line
        .starts_with("refused: scope update: an outcome is set only when a scope is concluded;"));
}

#[test]
fn scope_update_lists_referrers_through_settled_in() {
    let mut fake = Fake::new();
    fake.put("u", &unit_record("u", "Objective", "active", ""));
    fake.put("u/scope/s", &scope_record("Obj", "in_hand", "unit#u", ""));
    fake.put(
        "u/finding/F",
        "statement: \"Settled here\"\nsettled_in: \"unit#u/scope/s\"\nstatus: \"stands\"\n_version: \"1\"\n",
    );
    let out = out_of(
        &fake,
        unit_job(
            Job::RecordScopeUpdate,
            &["u", "s"],
            &[
                ("part", Some("objective")),
                ("set", Some("New")),
                ("changed", Some("why")),
            ],
        ),
    );
    assert!(
        out.contains("  what refers to it: unit#u/finding/F\n"),
        "{out}"
    );
}

#[test]
fn scope_park_and_drop_fill_the_one_scope_in_hand_in_their_answers() {
    let mut fake = Fake::new();
    fake.put("u", &unit_record("u", "Objective", "active", ""));
    fake.put(
        "u/scope/s",
        &scope_record("Obj", "in_hand", "unit#u", "plan ::\n  [ ] next step"),
    );
    let job = unit_job(Job::RecordScopePark, &["u"], &[]);
    let (plan, data, job) = planned(&fake, job);
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        out,
        "parked s: it is waiting again, not finished\n  its line will read: Obj; next: next step\nnext: carry on in what is in hand\n"
    );
    let stored = put_value(&plan, "u/scope/s").unwrap();
    assert!(stored.contains("status: \"waiting\"\n"), "{stored}");

    let out = out_of(
        &fake,
        unit_job(Job::RecordScopeDrop, &["u"], &[("why", Some("not needed"))]),
    );
    assert_eq!(
        out,
        "dropped scope s (filled in: the scope in hand): not needed\n  its address still answers, dropped and why\nnext: carry on in what is in hand\n"
    );
}

#[test]
fn scope_conclude_digests_accept_only_this_units_existing_entry_addresses() {
    let mut fake = Fake::new();
    fake.put("u", &unit_record("u", "Objective", "active", ""));
    fake.put("u/scope/s", &scope_record("Obj", "in_hand", "unit#u", ""));
    fake.put(
        "u/note/n1",
        "text: \"a note\"\nstatus: \"in_front\"\n_version: \"1\"\n",
    );
    fake.put(
        "u/wait/w1",
        "on: \"human\"\nfor: \"x\"\nstatus: \"open\"\n_version: \"1\"\n",
    );
    fake.put(
        "u/finding/F",
        "statement: \"stands\"\nstatus: \"stands\"\n_version: \"1\"\n",
    );
    fake.put("other", &unit_record("other", "Other", "active", ""));
    fake.put(
        "other/entry/2026-12-19-event-1",
        "what: \"old\"\ndate: \"2026-12-19\"\nstatus: \"in_front\"\n_version: \"1\"\n",
    );
    for (addr, why) in [
        ("n1", "is not an entry address of this unit"),
        ("unit#u/note/n1", "is not an entry address of this unit"),
        ("unit#u/scope/s", "is not an entry address of this unit"),
        ("unit#u/wait/w1", "is not an entry address of this unit"),
        ("unit#u/finding/F", "is not an entry address of this unit"),
        (
            "unit#other/entry/2026-12-19-event-1",
            "is not an entry address of this unit",
        ),
        ("unit#u/entry/gone", "names nothing"),
    ] {
        let (line, code) = refused(
            &fake,
            unit_job(
                Job::RecordScopeConclude,
                &["u", "s"],
                &[("outcome", Some("Done")), ("digests", Some(addr))],
            ),
        );
        assert_eq!(
            line,
            format!(
                "refused: scope conclude: {addr} {why}; --digests takes an old entry address of this unit, unit#u/entry/<slug>, and ctx unit load u lists the old entries (a note is not digested here; notes about the scope leave the front when it concludes, so drop --digests)"
            )
        );
        assert_eq!(code, ctx_core::contract::ERR_ENTITY_NOT_FOUND);
    }
}

#[test]
fn scope_begin_later_in_a_waiting_parent_answers_the_parent_in_hand() {
    let mut fake = Fake::new();
    fake.put("u", &unit_record("u", "Objective", "active", ""));
    fake.put(
        "u/scope/parent",
        &scope_record("Parent", "waiting", "unit#u", ""),
    );
    let job = unit_job(
        Job::RecordScopeBegin,
        &["u", "child"],
        &[
            ("objective", Some("Child work")),
            ("later", None),
            ("part-of", Some("unit#u/scope/parent")),
        ],
    );
    let (plan, data, job) = planned(&fake, job);
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert!(
        out.contains("  parent is in hand now (ctx turned to it: work landed in it)\n"),
        "{out}"
    );
    let parent = put_value(&plan, "u/scope/parent").unwrap();
    assert!(parent.contains("status: \"in_hand\"\n"), "{parent}");
}

#[test]
fn reopen_flags_refuse_both_or_an_empty_chosen_why_and_answer_the_chosen_one() {
    let mut fake = Fake::new();
    fake.put(
        "u",
        &unit_record("u", "Objective", "closed", "outcome: \"Done\""),
    );
    fake.put(
        "u/scope/s",
        &scope_record("Obj", "concluded", "unit#u", "outcome: \"Done\""),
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
    let refuse_scope = "refused: scope reopen: say whether it changed or was wrong, with why (--changed=\"...\" or --wrong=\"...\")";
    let (line, _) = refused(
        &fake,
        unit_job(
            Job::RecordScopeReopen,
            &["u", "s"],
            &[("changed", Some("why")), ("wrong", Some(""))],
        ),
    );
    assert_eq!(line, refuse_scope);
    let (line, _) = refused(
        &fake,
        unit_job(
            Job::RecordScopeReopen,
            &["u", "s"],
            &[("changed", Some(""))],
        ),
    );
    assert_eq!(line, refuse_scope);

    let mut active = Fake::new();
    active.put("u", &unit_record("u", "Objective", "active", ""));
    active.put(
        "u/scope/s",
        &scope_record("Obj", "concluded", "unit#u", "outcome: \"Done\""),
    );
    let out = out_of(
        &active,
        unit_job(
            Job::RecordScopeReopen,
            &["u", "s"],
            &[("wrong", Some("misread"))],
        ),
    );
    assert!(
        out.starts_with("reopened s, it was wrong: misread\n"),
        "{out}"
    );
}

#[test]
fn scope_update_takes_a_short_part_of_and_prints_the_filled_marker() {
    let mut fake = Fake::new();
    fake.put("u", &unit_record("u", "Objective", "active", ""));
    fake.put(
        "u/scope/parent",
        &scope_record("Parent", "waiting", "unit#u", ""),
    );
    fake.put("u/scope/s", &scope_record("Obj", "in_hand", "unit#u", ""));
    let out = out_of(
        &fake,
        unit_job(
            Job::RecordScopeUpdate,
            &["u", "s"],
            &[
                ("part", Some("part_of")),
                ("set", Some("parent")),
                ("changed", Some("moved under parent")),
            ],
        ),
    );
    assert!(out.contains("  now: unit#u/scope/parent\n"), "{out}");

    let job = unit_job(
        Job::RecordScopeUpdate,
        &["u"],
        &[
            ("part", Some("objective")),
            ("set", Some("New")),
            ("changed", Some("why")),
        ],
    );
    let (plan, data, job) = planned(&fake, job);
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert!(
        out.starts_with(
            "updated unit#u/scope/s (filled in: the scope in hand), part objective: changed: why\n"
        ),
        "{out}"
    );
}

#[test]
fn equal_scope_update_and_plan_tick_update_answer_unchanged_with_no_trace() {
    let old_scope = "objective: \"Same\"\nplan ::\n  [x] done line\nstatus: \"in_hand\"\npart_of: \"unit#u\"\n_born: \"2026-12-25T09:01:00.000002Z\"\n_changed: \"2026-12-25T09:01:00.000002Z\"\n_change: \"not_said\"\n_version: \"2\"\n";
    let mut fake = Fake::new();
    fake.put("u", &unit_record("u", "Objective", "active", ""));
    fake.put("u/scope/s", old_scope);
    let job = unit_job(
        Job::RecordScopeUpdate,
        &["u", "s"],
        &[
            ("part", Some("objective")),
            ("set", Some("Same")),
            ("changed", Some("the line was ticked by mistake")),
        ],
    );
    let (plan, data, job) = planned(&fake, job.clone());
    assert!(plan
        .put(&ctx_core::contract::Key::new(b"u/scope/s".to_vec()))
        .is_none());
    assert!(trace_values(&plan).is_empty());
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        out,
        "unchanged unit#u/scope/s, part objective: nothing changes\n  before: Same\n  now: Same\nnext: carry on\n"
    );

    // the replace form of the same text is equal too, with no trace and no moved mark
    let job = unit_job(
        Job::RecordScopeUpdate,
        &["u", "s"],
        &[
            ("part", Some("objective")),
            ("replace", Some("Same")),
            ("with", Some("Same")),
            ("changed", Some("same again")),
        ],
    );
    let (plan, data, job) = planned(&fake, job);
    assert!(plan
        .put(&ctx_core::contract::Key::new(b"u/scope/s".to_vec()))
        .is_none());
    assert!(trace_values(&plan).is_empty());
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        out,
        "unchanged unit#u/scope/s, part objective: nothing changes\n  before: Same\n  now: Same\nnext: carry on\n"
    );

    let job = unit_job(
        Job::RecordScopeUpdate,
        &["u", "s"],
        &[
            ("part", Some("plan")),
            ("line", Some("1")),
            ("set", Some("ticked")),
            ("changed", Some("the line was ticked by mistake")),
        ],
    );
    let (plan, data, job) = planned(&fake, job);
    assert!(plan
        .put(&ctx_core::contract::Key::new(b"u/scope/s".to_vec()))
        .is_none());
    assert!(trace_values(&plan).is_empty());
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert!(
        out.starts_with("unchanged unit#u/scope/s, part plan: nothing changes\n"),
        "{out}"
    );
    assert!(!out.contains("trace"), "{out}");
}

#[test]
fn scope_conclude_lists_only_notes_whose_every_scope_leaves() {
    let mut fake = Fake::new();
    fake.put("u", &unit_record("u", "Objective", "active", ""));
    fake.put("u/scope/s", &scope_record("Obj", "in_hand", "unit#u", ""));
    fake.put(
        "u/scope/open",
        &scope_record("Open", "waiting", "unit#u", ""),
    );
    fake.put(
        "u/scope/closed",
        &scope_record("Closed", "concluded", "unit#u", "outcome: \"Done\""),
    );
    fake.put(
        "u/note/n1",
        "text: \"stays with open\"\nabout: \"unit#u/scope/s\"\nabout: \"unit#u/scope/open\"\nstatus: \"in_front\"\n_version: \"1\"\n",
    );
    fake.put(
        "u/note/n2",
        "text: \"leaves with s\"\nabout: \"unit#u/scope/s\"\nabout: \"unit#u/scope/closed\"\nstatus: \"in_front\"\n_version: \"1\"\n",
    );
    let out = out_of(
        &fake,
        unit_job(
            Job::RecordScopeConclude,
            &["u", "s"],
            &[("outcome", Some("Done"))],
        ),
    );
    assert!(out.contains("    n2: leaves with s\n"), "{out}");
    assert!(!out.contains("n1:"), "{out}");
}

#[test]
fn scope_update_refuses_a_newline_in_a_plan_lines_text() {
    let mut fake = Fake::new();
    fake.put("u", &unit_record("u", "Objective", "active", ""));
    fake.put(
        "u/scope/s",
        &scope_record("Obj", "in_hand", "unit#u", "plan ::\n  [ ] line"),
    );
    let (line, code) = refused(
        &fake,
        unit_job(
            Job::RecordScopeUpdate,
            &["u", "s"],
            &[
                ("part", Some("plan")),
                ("line", Some("1")),
                ("add", Some("bad\nline")),
                ("changed", Some("why")),
            ],
        ),
    );
    assert_eq!(
        line,
        "refused: scope update: --add holds more than one line; give one line of valid UTF-8"
    );
    assert_eq!(code, ctx_core::contract::ERR_INVALID_ARGUMENT);
}

#[test]
fn a_full_scope_address_operand_carries_its_units_turn() {
    for job in [
        Job::RecordScopePark(rj(&["unit#u/scope/s"], &[])),
        Job::RecordScopeUpdate(rj(&["unit#u/scope/s"], &[])),
    ] {
        assert_eq!(
            job.turn_set(),
            TurnSet::Units(vec![Unit::new(b"u").unwrap()])
        );
    }
}

// ---------------------------------------------------------------- equal writes, refs, set-only, rings

#[test]
fn scope_update_refs_dedupe_set_add_and_replace_preserving_order() {
    let mut fake = Fake::new();
    fake.put("u", &unit_record("u", "Objective", "active", ""));
    fake.put(
        "u/note/n1",
        "text: \"one\"\nabout: \"unit#u/scope/s\"\nstatus: \"in_front\"\n",
    );
    fake.put(
        "u/note/n2",
        "text: \"two\"\nabout: \"unit#u/scope/s\"\nstatus: \"in_front\"\n",
    );
    fake.put(
        "u/scope/s",
        &scope_record(
            "Obj",
            "in_hand",
            "unit#u",
            "title: \"s\"\nref: \"unit#u/note/n1\"\nref: \"unit#u/note/n2\"",
        ),
    );

    // replace gone with an address already in the list leaves one address, no duplicate
    let job = unit_job(
        Job::RecordScopeUpdate,
        &["u", "s"],
        &[
            ("part", Some("refs")),
            ("replace", Some("unit#u/note/n2")),
            ("with", Some("unit#u/note/n1")),
            ("changed", Some("one address")),
        ],
    );
    let (plan, data, job) = planned(&fake, job);
    let stored = put_value(&plan, "u/scope/s").expect("updated scope");
    assert_eq!(
        stored.matches("ref: \"unit#u/note/n1\"").count(),
        1,
        "{stored}"
    );
    assert!(!stored.contains("ref: \"unit#u/note/n2\""), "{stored}");
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert!(out.contains("  now: unit#u/note/n1\n"), "{out}");
    assert!(!out.contains("unit#u/note/n1, unit#u/note/n1"), "{out}");
    apply_plan(&mut fake, &plan);

    // replacing the only address with itself is equal and answers unchanged
    let job = unit_job(
        Job::RecordScopeUpdate,
        &["u", "s"],
        &[
            ("part", Some("refs")),
            ("replace", Some("unit#u/note/n1")),
            ("with", Some("unit#u/note/n1")),
            ("changed", Some("same address")),
        ],
    );
    let (plan, data, job) = planned(&fake, job);
    assert!(plan
        .put(&ctx_core::contract::Key::new(b"u/scope/s".to_vec()))
        .is_none());
    assert!(trace_values(&plan).is_empty());
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        out,
        "unchanged unit#u/scope/s, part refs: nothing changes\n  before: unit#u/note/n1\n  now: unit#u/note/n1\n  what refers to it: unit#u/note/n1, unit#u/note/n2\nnext: carry on\n"
    );

    // adding an address already there is equal and answers unchanged
    let job = unit_job(
        Job::RecordScopeUpdate,
        &["u", "s"],
        &[
            ("part", Some("refs")),
            ("add", Some("unit#u/note/n1")),
            ("changed", Some("already there")),
        ],
    );
    let (plan, data, job) = planned(&fake, job);
    assert!(plan
        .put(&ctx_core::contract::Key::new(b"u/scope/s".to_vec()))
        .is_none());
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert!(
        out.starts_with("unchanged unit#u/scope/s, part refs: nothing changes\n"),
        "{out}"
    );

    // a set comma list holding one address twice keeps it once, in first-seen order
    let job = unit_job(
        Job::RecordScopeUpdate,
        &["u", "s"],
        &[
            ("part", Some("refs")),
            (
                "set",
                Some("unit#u/note/n2, unit#u/note/n2, unit#u/note/n1"),
            ),
            ("changed", Some("whole list")),
        ],
    );
    let (plan, _, _) = planned(&fake, job);
    let stored = put_value(&plan, "u/scope/s").expect("updated scope");
    let first_n2 = stored.find("ref: \"unit#u/note/n2\"").expect("n2");
    let first_n1 = stored.find("ref: \"unit#u/note/n1\"").expect("n1");
    assert!(first_n2 < first_n1, "first-seen order kept: {stored}");
    assert_eq!(
        stored.matches("ref: \"unit#u/note/n2\"").count(),
        1,
        "{stored}"
    );
    assert_eq!(
        stored.matches("ref: \"unit#u/note/n1\"").count(),
        1,
        "{stored}"
    );
}

#[test]
fn scope_update_part_of_takes_set_alone() {
    let mut fake = Fake::new();
    fake.put("u", &unit_record("u", "Objective", "active", ""));
    fake.put("u/scope/s", &scope_record("Obj", "in_hand", "unit#u", ""));
    for (name, value) in [
        (
            "add",
            vec![
                ("part", Some("part_of")),
                ("add", Some("s")),
                ("changed", Some("x")),
            ],
        ),
        (
            "replace",
            vec![
                ("part", Some("part_of")),
                ("replace", Some("unit#u")),
                ("with", Some("s")),
                ("changed", Some("x")),
            ],
        ),
    ] {
        let (line, code) = refused(&fake, unit_job(Job::RecordScopeUpdate, &["u", "s"], &value));
        assert_eq!(
            line,
            "refused: scope update: part_of takes --set alone; give one part and one form (--set) with --changed or --wrong",
            "{name}"
        );
        assert_eq!(code, ctx_core::contract::ERR_INVALID_ARGUMENT, "{name}");
    }
}

fn garden_ring_fixture() -> Fake {
    let mut fake = Fake::new();
    fake.put(
        "garden",
        &unit_record("garden", "Water the garden", "active", ""),
    );
    fake.put(
        "garden/scope/wire",
        &scope_record("Wire the sensor", "in_hand", "unit#garden", ""),
    );
    fake.put(
        "garden/scope/calibrate",
        &scope_record(
            "Calibrate both sensors",
            "in_hand",
            "unit#garden/scope/wire",
            "",
        ),
    );
    fake.put(
        "garden/scope/winter",
        &scope_record("Winter work", "waiting", "unit#garden", ""),
    );
    fake
}

#[test]
fn ring_writes_refuse_and_name_ring_for_four_shapes() {
    let fake = garden_ring_fixture();

    // a scope part of itself
    let (line, code) = refused(
        &fake,
        unit_job(
            Job::RecordScopeUpdate,
            &["garden", "wire"],
            &[
                ("part", Some("part_of")),
                ("set", Some("wire")),
                ("changed", Some("ring")),
            ],
        ),
    );
    assert_eq!(
        line,
        "refused: scope update: part_of would form a ring: wire > wire; give another parent or none (--set=<scope>|none)"
    );
    assert_eq!(code, ctx_core::contract::ERR_INVALID_ARGUMENT);

    // a scope part of one of its own parts
    let (line, code) = refused(
        &fake,
        unit_job(
            Job::RecordScopeUpdate,
            &["garden", "wire"],
            &[
                ("part", Some("part_of")),
                ("set", Some("calibrate")),
                ("changed", Some("ring")),
            ],
        ),
    );
    assert_eq!(
        line,
        "refused: scope update: part_of would form a ring: wire > calibrate > wire; give another parent or none (--set=<scope>|none)"
    );
    assert_eq!(code, ctx_core::contract::ERR_INVALID_ARGUMENT);

    // a unit as its own reference unit
    let (line, code) = refused(
        &fake,
        unit_job(
            Job::RecordUnitUpdate,
            &["garden"],
            &[
                ("part", Some("ref_units")),
                ("set", Some("unit#garden")),
                ("changed", Some("ring")),
            ],
        ),
    );
    assert_eq!(
        line,
        "refused: update: ref_units would form a ring: garden names itself; drop the unit from the list (--set=<units>)"
    );
    assert_eq!(code, ctx_core::contract::ERR_INVALID_ARGUMENT);

    // a unit part of one of its own scopes
    let (line, code) = refused(
        &fake,
        unit_job(
            Job::RecordUnitUpdate,
            &["garden"],
            &[
                ("part", Some("part_of")),
                ("set", Some("unit#garden/scope/wire")),
                ("changed", Some("ring")),
            ],
        ),
    );
    assert_eq!(
        line,
        "refused: update: part_of would form a ring: the unit > wire; give another unit's scope or none (--set=<unit#<unit>/scope/<scope>>|none)"
    );
    assert_eq!(code, ctx_core::contract::ERR_INVALID_ARGUMENT);
}

#[test]
fn a_unit_verb_trace_says_no_caller_and_a_handed_caller_lands_after_part_before_unit() {
    let mut fake = Fake::new();
    fake.put("alpha", &unit_record("alpha", "Objective", "active", ""));
    fake.put("alpha/scope/begin-the-work", OLD_ALPHA);
    let job = |caller: Caller| {
        let mut j = rj_with(
            caller,
            &["alpha", "begin-the-work"],
            &[
                ("part", Some("objective")),
                ("set", Some("Ship the record wire and its stored form")),
                ("changed", Some("the aim named the wrong door")),
            ],
        );
        j.now = b"2026-12-25T09:40:03.120544Z".to_vec();
        Job::RecordScopeUpdate(j)
    };
    let (plan, _, _) = planned(&fake, job(Caller::none()));
    let traces = trace_values(&plan);
    assert_eq!(traces.len(), 1);
    assert_eq!(traces[0], TRACE_ALPHA);

    let (plan, _, _) = planned(&fake, job(Caller::harness(b"ses_01".to_vec())));
    let traces = trace_values(&plan);
    assert_eq!(traces.len(), 1);
    let with_caller = TRACE_ALPHA.replace(
        "part: \"objective\"\n",
        "part: \"objective\"\ncaller: \"harness:ses_01\"\n",
    );
    assert_eq!(traces[0], with_caller);
}
