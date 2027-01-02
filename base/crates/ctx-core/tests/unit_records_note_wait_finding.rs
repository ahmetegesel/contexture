//! Direct tests of family three: notes, waits, findings, their updates, old/new finding flags,
//! joined wait arrived with a finding settle, digests and withdraw, puts-right, stamps, and the
//! pinned refusal lines.

#![cfg(test)]

use std::collections::{HashMap, HashSet};

use ctx_core::contract::{
    AddressOutcome, Answer, Ask, Code, Data, Decision, Function, GroupAnswer, Lacked, Landing,
    ListAnswer, Plan, RefusalKind, RhythmInForce, RhythmStep, Write,
};
use ctx_core::job::{Caller, Job, JoinedAct, JoinedKind, JoinedRecordJob, RecordFlag, RecordJob};
use ctx_core::unit_records::declarations::unit_declarations;
use ctx_core::wire::unit_text::{
    ACT_FINDING_REPLACE, ACT_FINDING_SETTLE, ACT_FINDING_UPDATE, ACT_LANE_DELEGATE,
    ACT_LANE_RECORD, ACT_NOTE_ADD, ACT_SCOPE_BEGIN, ACT_SCOPE_UPDATE, ACT_WAIT_ARRIVED,
    ACT_WAIT_UPDATE,
};

type Flags = &'static [(&'static str, Option<&'static str>)];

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

fn job_of(variant: fn(RecordJob) -> Job, operands: &[&str], flags: &[(&str, Option<&str>)]) -> Job {
    variant(rj(operands, flags))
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

fn finding_bad_name_line(act: &str) -> String {
    format!(
        "refused: {act}: !!! is not a finding name; give a name with at least one letter or digit"
    )
}

fn refused_ref(function: Function, act: &[u8], addr: &str) -> (String, Code) {
    let f = Fake::new();
    let mut data = Data::new();
    loop {
        match ctx_core::unit_records::check_address_ref(
            &data,
            addr.as_bytes(),
            function,
            act,
            b"--ref",
            b"next",
        ) {
            Err(Decision::Lacked(lack)) => data.add(f.answer(&lack)),
            Err(Decision::Refused(r)) => return (refusal_line(&r), r.code),
            Err(other) => panic!("expected refusal, got {}", describe(&other)),
            Ok(out) => panic!("expected refusal, got {}", String::from_utf8_lossy(&out)),
        }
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

fn unit_record(unit: &str, status: &str, extra: &str) -> String {
    let mut s = format!("title: \"{unit}\"\nobjective: \"Objective\"\nstatus: \"{status}\"\n");
    if !extra.is_empty() {
        s.push_str(extra);
        if !extra.ends_with('\n') {
            s.push('\n');
        }
    }
    s.push_str("_born: \"2026-12-25T09:00:00.000001Z\"\n_changed: \"2026-12-25T09:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n");
    s
}

fn scope_record(objective: &str, status: &str, part_of: &str) -> String {
    format!(
        "objective: \"{objective}\"\nstatus: \"{status}\"\npart_of: \"{part_of}\"\ntitle: \"Scope\"\n_born: \"2026-12-25T09:01:00.000002Z\"\n_changed: \"2026-12-25T09:01:00.000002Z\"\n_change: \"not_said\"\n_version: \"1\"\n"
    )
}

fn note_record(text: &str, about: &[&str], standing: &str, extra: &str) -> String {
    let mut s = format!("text: \"{text}\"\n");
    for a in about {
        s.push_str(&format!("about: \"{a}\"\n"));
    }
    s.push_str(&format!("status: \"{standing}\"\n"));
    if !extra.is_empty() {
        s.push_str(extra);
        if !extra.ends_with('\n') {
            s.push('\n');
        }
    }
    s.push_str("_born: \"2026-12-25T09:02:00.000003Z\"\n_changed: \"2026-12-25T09:02:00.000003Z\"\n_change: \"not_said\"\n_version: \"1\"\n");
    s
}

fn wait_record(on: &str, for_what: &str, about: &[&str], state: &str, extra: &str) -> String {
    let mut s = format!("on: \"{on}\"\nfor: \"{for_what}\"\n");
    for a in about {
        s.push_str(&format!("about: \"{a}\"\n"));
    }
    s.push_str(&format!("status: \"{state}\"\n"));
    if !extra.is_empty() {
        s.push_str(extra);
        if !extra.ends_with('\n') {
            s.push('\n');
        }
    }
    s.push_str("_born: \"2026-12-25T09:04:00.000004Z\"\n_changed: \"2026-12-25T09:04:00.000004Z\"\n_change: \"not_said\"\n_version: \"1\"\n");
    s
}

fn finding_record(statement: &str, status: &str, extra: &str) -> String {
    let mut s = format!("statement: \"{statement}\"\nstatus: \"{status}\"\n");
    if !extra.is_empty() {
        s.push_str(extra);
        if !extra.ends_with('\n') {
            s.push('\n');
        }
    }
    s.push_str("_born: \"2026-12-25T09:08:00.000006Z\"\n_changed: \"2026-12-25T09:08:00.000006Z\"\n_change: \"not_said\"\n_version: \"1\"\n");
    s
}

fn base_fake() -> Fake {
    let mut f = Fake::new();
    f.put("u", &unit_record("u", "active", ""));
    f.put(
        "u/scope/find-the-drop",
        &scope_record("Find the drop", "in_hand", "unit#u"),
    );
    f
}

// ---------------------------------------------------------------- note add

#[test]
fn note_add_pins_stored_bytes_answer_and_about_no_scope() {
    let f = base_fake();
    let job = job_of(
        Job::RecordNoteAdd,
        &["u"],
        &[
            ("what", Some("The form posts city")),
            ("about", Some("find-the-drop")),
        ],
    );
    let (plan, data, job) = planned(&f, job);
    let stored = put_value(&plan, "u/note/n1").expect("note stored");
    assert_eq!(
        stored,
        "text: \"The form posts city\"\nabout: \"unit#u/scope/find-the-drop\"\nstatus: \"in_front\"\n_born: \"2026-12-25T10:00:00.000001Z\"\n_changed: \"2026-12-25T10:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n"
    );
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        out,
        "noted n1, about find-the-drop\n  it leaves the front when find-the-drop concludes\nnext: if it settles something, settle a finding; if it awaits someone, open a wait; if it is a step left, add it to the plan\n"
    );

    let job = job_of(Job::RecordNoteAdd, &["u"], &[("what", Some("A bad day"))]);
    let (plan, _, _) = planned(&f, job);
    let stored = put_value(&plan, "u/note/n1").unwrap();
    assert!(stored.contains("status: \"in_front\"\n"));
    assert!(!stored.contains("about:"));

    let mut f2 = base_fake();
    f2.put("u/scope/s2", &scope_record("Second", "waiting", "unit#u"));
    let job = job_of(
        Job::RecordNoteAdd,
        &["u"],
        &[
            ("what", Some("Two scopes")),
            ("about", Some("find-the-drop,s2")),
        ],
    );
    let (plan, data, job) = planned(&f2, job);
    assert!(put_value(&plan, "u/note/n1")
        .unwrap()
        .contains("about: \"unit#u/scope/s2\"\n"));
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert_eq!(out, "noted n1, about find-the-drop, s2\n  it leaves the front when the last of find-the-drop, s2 concludes\n  counted on the line of s2, waiting; it shows in full once the scope is in hand\nnext: if it settles something, settle a finding; if it awaits someone, open a wait; if it is a step left, add it to the plan\n");
}

#[test]
fn note_add_about_waiting_scopes_says_counted_on_each_scope_line() {
    let mut f = base_fake();
    f.put("u/scope/s2", &scope_record("Second", "waiting", "unit#u"));
    f.put("u/scope/s3", &scope_record("Third", "waiting", "unit#u"));
    let job = job_of(
        Job::RecordNoteAdd,
        &["u"],
        &[
            ("what", Some("About waiting scopes")),
            ("about", Some("s2,s3,find-the-drop")),
        ],
    );
    let (plan, data, job) = planned(&f, job);
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        out,
        "noted n1, about s2, s3, find-the-drop\n  it leaves the front when the last of s2, s3, find-the-drop concludes\n  counted on the line of s2, waiting; it shows in full once the scope is in hand\n  counted on the line of s3, waiting; it shows in full once the scope is in hand\nnext: if it settles something, settle a finding; if it awaits someone, open a wait; if it is a step left, add it to the plan\n"
    );

    // puts-right inherits a waiting scope's about and says the count on its line
    let mut g = base_fake();
    g.put("u/scope/s2", &scope_record("Second", "waiting", "unit#u"));
    g.put(
        "u/note/n1",
        &note_record("old text", &["unit#u/scope/s2"], "in_front", ""),
    );
    let job = job_of(
        Job::RecordNoteAdd,
        &["u"],
        &[
            ("what", Some("new text")),
            ("puts-right", Some("unit#u/note/n1")),
        ],
    );
    let (plan, data, job) = planned(&g, job);
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        out,
        "noted n2, about s2\n  it leaves the front when s2 concludes\n  counted on the line of s2, waiting; it shows in full once the scope is in hand\n  it puts right n1, which leaves the front marked put right\nnext: if it settles something, settle a finding; if it awaits someone, open a wait; if it is a step left, add it to the plan\n"
    );
}

#[test]
fn note_add_puts_right_marks_old_note_and_takes_its_about_same_write() {
    let mut f = base_fake();
    f.put(
        "u/note/n1",
        &note_record("old text", &["unit#u/scope/find-the-drop"], "in_front", ""),
    );
    let job = job_of(
        Job::RecordNoteAdd,
        &["u"],
        &[
            ("what", Some("new text")),
            ("puts-right", Some("unit#u/note/n1")),
        ],
    );
    let (plan, data, job) = planned(&f, job);
    let new_stored = put_value(&plan, "u/note/n2").unwrap();
    assert!(
        new_stored.contains("about: \"unit#u/scope/find-the-drop\"\n"),
        "{new_stored}"
    );
    assert!(
        new_stored.contains("puts_right: \"unit#u/note/n1\"\n"),
        "{new_stored}"
    );
    let old_stored = put_value(&plan, "u/note/n1").unwrap();
    assert!(
        old_stored.contains("status: \"put_right\"\n"),
        "{old_stored}"
    );
    assert!(
        old_stored.contains("left_why: \"put right by n2\"\n"),
        "{old_stored}"
    );
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert_eq!(out, "noted n2, about find-the-drop\n  it leaves the front when find-the-drop concludes\n  it puts right n1, which leaves the front marked put right\nnext: if it settles something, settle a finding; if it awaits someone, open a wait; if it is a step left, add it to the plan\n");

    let job = job_of(
        Job::RecordNoteAdd,
        &["u"],
        &[
            ("what", Some("new text")),
            ("puts-right", Some("unit#u/note/n1")),
            ("about", Some("none")),
        ],
    );
    let (plan, _, _) = planned(&f, job);
    let new_stored = put_value(&plan, "u/note/n2").unwrap();
    assert!(!new_stored.contains("about:"), "{new_stored}");
}

#[test]
fn note_add_refusals_pin_the_lines() {
    let mut f = base_fake();
    let job = job_of(Job::RecordNoteAdd, &["u"], &[]);
    let (line, code) = refused(&f, job);
    assert_eq!(
        line,
        "refused: note add: what was said or seen is required (--what=\"...\")"
    );
    assert_eq!(code, ctx_core::contract::ERR_INVALID_ARGUMENT);

    let job = job_of(
        Job::RecordNoteAdd,
        &["u"],
        &[("what", Some("x")), ("about", Some("gone"))],
    );
    let (line, code) = refused(&f, job);
    assert_eq!(
        line,
        "refused: note add: gone names nothing in unit u; a scope address is unit#u/scope/<slug>, or none (--about=none), with ctx unit load u listing the scopes that exist"
    );
    assert_eq!(code, ctx_core::contract::ERR_ENTITY_NOT_FOUND);

    let job = job_of(
        Job::RecordNoteAdd,
        &["u"],
        &[
            ("what", Some("x")),
            ("puts-right", Some("unit#u/note/gone")),
        ],
    );
    let (line, _) = refused(&f, job);
    assert_eq!(
        line,
        "refused: note add: unit#u/note/gone names nothing; a note address is unit#u/note/<id>, with ctx unit load u listing the notes in front with their ids"
    );

    let job = job_of(
        Job::RecordNoteAdd,
        &["u"],
        &[("what", Some("x")), ("ref", Some("file#gone.ts"))],
    );
    let (line, _) = refused(&f, job);
    assert_eq!(
        line,
        "refused: note add: file#gone.ts names nothing; check the address or drop the flag (--ref)"
    );

    f.put("c", &unit_record("c", "closed", "outcome: \"done\""));
    let job = job_of(Job::RecordNoteAdd, &["c"], &[("what", Some("x"))]);
    let (line, _) = refused(&f, job);
    assert_eq!(
        line,
        "refused: unit c is closed; a write needs it reopened (ctx unit reopen c)"
    );
}

// ---------------------------------------------------------------- note let-go

#[test]
fn note_let_go_takes_note_about_open_scope_and_old_entry() {
    let mut f = base_fake();
    f.put(
        "u/note/n1",
        &note_record("bad day", &["unit#u/scope/find-the-drop"], "in_front", ""),
    );
    let job = job_of(
        Job::RecordNoteLetGo,
        &["u", "n1"],
        &[("why", Some("asked and answered"))],
    );
    let (plan, data, job) = planned(&f, job);
    let stored = put_value(&plan, "u/note/n1").unwrap();
    assert!(stored.contains("status: \"let_go\"\n"), "{stored}");
    assert!(
        stored.contains("left_why: \"let go: asked and answered\"\n"),
        "{stored}"
    );
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        out,
        "let go n1: asked and answered\n  it leaves the front; its address still answers\nnext: carry on\n"
    );

    f.put(
        "u/entry/2026-10-09-handoff-a2",
        "what: \"old\"\ndate: \"2026-10-09\"\nstatus: \"in_front\"\n_born: \"2026-10-09T10:00:00.000000Z\"\n_changed: \"2026-10-09T10:00:00.000000Z\"\n_change: \"not_said\"\n_version: \"1\"\n",
    );
    let job = job_of(
        Job::RecordNoteLetGo,
        &["u", "unit#u/entry/2026-10-09-handoff-a2"],
        &[("why", Some("a handoff of the old kind"))],
    );
    let (plan, data, job) = planned(&f, job);
    let stored = put_value(&plan, "u/entry/2026-10-09-handoff-a2").unwrap();
    assert!(stored.contains("status: \"left\"\n"), "{stored}");
    assert!(
        stored.contains("left_why: \"let go: a handoff of the old kind\"\n"),
        "{stored}"
    );
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert_eq!(out, "let go old entry 2026-10-09-handoff-a2: a handoff of the old kind\n  it leaves the front; its address still answers\nnext: carry on\n");

    let job = job_of(Job::RecordNoteLetGo, &["u", "n1"], &[]);
    let (line, _) = refused(&f, job);
    assert_eq!(
        line,
        "refused: note let-go: reason is required; say why (--why=\"...\")"
    );
    let job = job_of(Job::RecordNoteLetGo, &["u", "n9"], &[("why", Some("x"))]);
    let (line, _) = refused(&f, job);
    assert_eq!(
        line,
        "refused: note let-go: n9 names nothing; check the address"
    );
}

// ---------------------------------------------------------------- note update

#[test]
fn note_update_about_trace_referrers_and_text_refusal() {
    let mut f = Fake::new();
    f.put("team-handbook", &unit_record("team-handbook", "active", ""));
    f.put(
        "team-handbook/scope/remote-days",
        &scope_record("Remote days", "in_hand", "unit#team-handbook"),
    );
    f.put(
        "team-handbook/note/n4",
        &note_record("remote work", &[], "in_front", ""),
    );
    let job = job_of(
        Job::RecordNoteUpdate,
        &["team-handbook", "unit#team-handbook/note/n4"],
        &[
            ("part", Some("about")),
            ("set", Some("remote-days")),
            (
                "changed",
                Some("the remote work section now has a scope of its own"),
            ),
        ],
    );
    let (plan, data, job) = planned(&f, job);
    let stored = put_value(&plan, "team-handbook/note/n4").unwrap();
    assert!(
        stored.contains("about: \"unit#team-handbook/scope/remote-days\"\n"),
        "{stored}"
    );
    assert!(stored.contains("_change: \"changed\"\n"), "{stored}");
    assert!(stored.contains("_version: \"2\"\n"), "{stored}");
    let traces = trace_values(&plan);
    assert_eq!(traces.len(), 1);
    assert!(traces[0].contains("why: \"the remote work section now has a scope of its own\"\n"));
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        out,
        "updated unit#team-handbook/note/n4, part about: changed: the remote work section now has a scope of its own\n  before: no scope\n  now: remote-days\n  the trace keeps the whole piece as it stood\n  note n4 is now about remote-days; it leaves the front when remote-days concludes\nnext: carry on\n"
    );
    apply_plan(&mut f, &plan);

    f.put(
        "team-handbook/scope/s",
        "objective: \"S\"\nstatus: \"in_hand\"\npart_of: \"unit#team-handbook\"\nref: \"unit#team-handbook/note/n4\"\n_born: \"2026-12-25T09:01:00.000002Z\"\n_changed: \"2026-12-25T09:01:00.000002Z\"\n_change: \"not_said\"\n_version: \"1\"\n",
    );
    let job = job_of(
        Job::RecordNoteUpdate,
        &["team-handbook", "n4"],
        &[
            ("part", Some("about")),
            ("set", Some("none")),
            ("wrong", Some("wrong scope")),
        ],
    );
    let (plan, data, job) = planned(&f, job);
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert!(
        out.contains("  what refers to it: unit#team-handbook/scope/s\n"),
        "{out}"
    );
    assert!(put_value(&plan, "team-handbook/note/n4")
        .unwrap()
        .contains("_change: \"wrong\"\n"));

    let job = job_of(
        Job::RecordNoteUpdate,
        &["team-handbook", "n4"],
        &[
            ("part", Some("text")),
            ("set", Some("new")),
            ("changed", Some("x")),
        ],
    );
    let (line, code) = refused(&f, job);
    assert_eq!(
        line,
        "refused: note update: a note's text never changes; put a new note right in its place (ctx unit note add --puts-right=n4)"
    );
    assert_eq!(code, ctx_core::contract::ERR_INVALID_TRANSITION);

    let job = job_of(
        Job::RecordNoteUpdate,
        &["team-handbook", "n4"],
        &[
            ("part", Some("about")),
            ("set", Some("gone")),
            ("changed", Some("x")),
        ],
    );
    let (line, _) = refused(&f, job);
    assert_eq!(line, "refused: note update: gone names nothing in unit team-handbook; a scope address is unit#team-handbook/scope/<slug>, with ctx unit load team-handbook listing the scopes that exist, or set none (--set)");
}

// ---------------------------------------------------------------- wait on

#[test]
fn wait_on_pins_bytes_answer_and_does_not_turn_scope() {
    let mut f = Fake::new();
    f.put("u", &unit_record("u", "active", ""));
    f.put(
        "u/scope/s",
        &scope_record("Waiting scope", "waiting", "unit#u"),
    );
    f.put(
        "u/lane/l1",
        "brief ::\n  goal: x\nhanded_from: \"unit#u\"\n_born: \"2026-12-25T09:00:00.000001Z\"\n_changed: \"2026-12-25T09:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n",
    );
    let job = job_of(
        Job::RecordWaitOn,
        &["u"],
        &[
            ("on", Some("human")),
            ("for", Some("whether city becomes required")),
            ("about", Some("s")),
            ("child", Some("l1")),
        ],
    );
    let (plan, data, job) = planned(&f, job);
    let stored = put_value(&plan, "u/wait/w1").expect("wait");
    assert_eq!(
        stored,
        "on: \"human\"\nfor: \"whether city becomes required\"\nabout: \"unit#u/scope/s\"\nstatus: \"open\"\nchild: \"unit#u/lane/l1\"\n_born: \"2026-12-25T10:00:00.000001Z\"\n_changed: \"2026-12-25T10:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n"
    );
    assert!(
        put_value(&plan, "u/scope/s").is_none(),
        "wait on must not turn the scope"
    );
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert_eq!(out, "waiting w1 on human, for whether city becomes required\n  about s\n  it blocks concluding s until it arrives or is let go\nnext: when it comes, ctx unit wait arrived u w1 --what=... (or with the finding it rules, in the same command)\n");

    let job = job_of(
        Job::RecordWaitOn,
        &["u"],
        &[
            ("on", Some("Okan")),
            ("for", Some("a date")),
            ("about", Some("none")),
        ],
    );
    let (_, data, job) = planned(&f, job);
    let out = match job.answer(&data, &Plan::read(), &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert_eq!(out, "waiting w1 on Okan, for a date\n  about no scope\n  it blocks only the unit's close\nnext: when it comes, ctx unit wait arrived u w1 --what=... (or with the finding it rules, in the same command)\n");
}

#[test]
fn wait_on_required_flags_and_references_refuse_pinned_lines() {
    let mut f = Fake::new();
    f.put("u", &unit_record("u", "active", ""));
    f.put("u/scope/s", &scope_record("S", "waiting", "unit#u"));
    let cases: [(Flags, &str); 3] = [
        (
            &[("for", Some("x")), ("about", Some("s"))],
            "refused: wait on: whom it waits on is required; name the person or human (--on=human|<name>)",
        ),
        (
            &[("on", Some("human")), ("about", Some("s"))],
            "refused: wait on: what is awaited is required; say what for (--for=\"...\")",
        ),
        (
            &[("on", Some("human")), ("for", Some("x"))],
            "refused: wait on: what it is about is required; name one scope, several, or none (--about=<scope>|none)",
        ),
    ];
    for (flags, expected) in cases {
        let job = job_of(Job::RecordWaitOn, &["u"], flags);
        let (line, code) = refused(&f, job);
        assert_eq!(line, expected);
        assert_eq!(code, ctx_core::contract::ERR_INVALID_ARGUMENT);
    }
    let job = job_of(
        Job::RecordWaitOn,
        &["u"],
        &[
            ("on", Some("human")),
            ("for", Some("x")),
            ("about", Some("gone")),
        ],
    );
    let (line, _) = refused(&f, job);
    assert_eq!(line, "refused: wait on: gone names nothing in unit u; a scope address is unit#u/scope/<slug>, or none (--about=none), with ctx unit load u listing the scopes that exist");
    let job = job_of(
        Job::RecordWaitOn,
        &["u"],
        &[
            ("on", Some("x")),
            ("for", Some("y")),
            ("about", Some("none")),
            ("child", Some("gone")),
        ],
    );
    let (line, _) = refused(&f, job);
    assert_eq!(
        line,
        "refused: wait on: lane gone names nothing in unit u; check the lane (ctx unit load u)"
    );
}

// ---------------------------------------------------------------- wait arrived

#[test]
fn wait_arrived_plain_read_at_and_closed_line() {
    let mut f = base_fake();
    f.put(
        "u/wait/w1",
        &wait_record(
            "Selin",
            "numbers",
            &["unit#u/scope/find-the-drop"],
            "open",
            "",
        ),
    );
    let job = job_of(
        Job::RecordWaitArrived,
        &["u", "w1"],
        &[("what", Some("Selin: issued numbers never change"))],
    );
    let (plan, data, job) = planned(&f, job);
    let stored = put_value(&plan, "u/wait/w1").unwrap();
    assert!(stored.contains("status: \"arrived\"\n"), "{stored}");
    assert!(stored.contains("what: \"Selin: issued numbers never change\"\n"));
    assert!(stored.contains("read_at: \"unit#u/wait/w1\"\n"), "{stored}");
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert_eq!(out, "arrived on w1 (on Selin): Selin: issued numbers never change\n  closed for every scope it was about: find-the-drop\n  read at unit#u/wait/w1\nnext: if what came rules something, settle it; if it changes what is left, edit the plan\n");
    assert!(
        put_value(&plan, "u/scope/find-the-drop").is_none(),
        "a wait does not turn a scope"
    );

    f.put("u/note/n3", &note_record("read here", &[], "in_front", ""));
    let job = job_of(
        Job::RecordWaitArrived,
        &["u", "w1"],
        &[
            ("what", Some("Selin: issued numbers never change")),
            ("read-at", Some("unit#u/note/n3")),
        ],
    );
    let (plan, data, job) = planned(&f, job);
    assert!(put_value(&plan, "u/wait/w1")
        .unwrap()
        .contains("read_at: \"unit#u/note/n3\"\n"));
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert!(out.contains("  read at unit#u/note/n3\n"), "{out}");
}

#[test]
fn wait_arrived_joined_finding_settle_is_one_write_and_turns_nothing_but_settles() {
    let mut f = base_fake();
    f.put(
        "u/wait/w1",
        &wait_record(
            "human",
            "the ruling",
            &["unit#u/scope/find-the-drop"],
            "open",
            "",
        ),
    );
    f.put(
        "u/note/n1",
        &note_record(
            "The form posts city",
            &["unit#u/scope/find-the-drop"],
            "in_front",
            "",
        ),
    );
    let job = job_of(
        Job::RecordWaitArrived,
        &["u", "w1", "CITY_OPTIONAL"],
        &[
            ("statement", Some("City stays optional on the signup form")),
            ("reason", Some("the human: many readers skip it")),
            ("said-by", Some("human")),
        ],
    );
    let (plan, data, job) = planned(&f, job);
    let wait_stored = put_value(&plan, "u/wait/w1").unwrap();
    assert!(wait_stored.contains("status: \"arrived\"\n"));
    assert!(wait_stored.contains("finding: \"unit#u/finding/CITY_OPTIONAL\"\n"));
    assert!(wait_stored.contains("read_at: \"unit#u/finding/CITY_OPTIONAL\"\n"));
    let finding_stored = put_value(&plan, "u/finding/CITY_OPTIONAL").unwrap();
    assert!(finding_stored.contains("statement: \"City stays optional on the signup form\"\n"));
    assert!(finding_stored.contains("said_by: \"human\"\n"));
    assert!(finding_stored.contains("settled_in: \"unit#u/scope/find-the-drop\"\n"));
    assert!(finding_stored.contains("status: \"stands\"\n"));
    assert!(
        put_value(&plan, "u/scope/find-the-drop").is_none(),
        "wait arrived must not turn the scope"
    );
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        out,
        "arrived on w1 (on human): the ruling, read at the finding CITY_OPTIONAL\n  closed for every scope it was about: find-the-drop\nnext: carry on\nsettled CITY_OPTIONAL: City stays optional on the signup form\n  settled in find-the-drop (filled in: the scope in hand)\n  why: the human: many readers skip it\n  there are also these, live notes about find-the-drop; they stay unless you judge they are carried:\n    n1: The form posts city\nnext: carry on; a later finding that changes this one replaces it (ctx unit finding replace)\n2 acts landed as one write\n"
    );

    let job = job_of(
        Job::RecordWaitArrived,
        &["u", "w1", "NAMELESS"],
        &[("reason", Some("x"))],
    );
    let (line, _) = refused(&f, job);
    assert_eq!(
        line,
        "refused: finding settle: statement is required; say what is true (--statement=\"...\")"
    );
}

#[test]
fn wait_arrived_riding_finding_explicit_read_at_and_what_print_the_read_at_line() {
    let mut f = base_fake();
    f.put(
        "u/wait/w1",
        &wait_record(
            "human",
            "the ruling",
            &["unit#u/scope/find-the-drop"],
            "open",
            "",
        ),
    );
    f.put("u/note/n3", &note_record("read here", &[], "in_front", ""));
    let job = job_of(
        Job::RecordWaitArrived,
        &["u", "w1", "CITY_OPTIONAL"],
        &[
            ("statement", Some("City stays optional on the signup form")),
            ("reason", Some("the human: many readers skip it")),
            ("read-at", Some("unit#u/note/n3")),
        ],
    );
    let (plan, data, job) = planned(&f, job);
    let wait_stored = put_value(&plan, "u/wait/w1").unwrap();
    assert!(wait_stored.contains("read_at: \"unit#u/note/n3\"\n"));
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert!(
        out.starts_with(
            "arrived on w1 (on human): the ruling\n  closed for every scope it was about: find-the-drop\n  read at unit#u/note/n3\n"
        ),
        "{out}"
    );
    assert!(!out.contains("the ruling, read at the finding"), "{out}");

    let job = job_of(
        Job::RecordWaitArrived,
        &["u", "w1", "CITY_OPTIONAL"],
        &[
            ("statement", Some("City stays optional on the signup form")),
            ("reason", Some("the human: many readers skip it")),
            ("what", Some("the human ruled on it")),
        ],
    );
    let (plan, data, job) = planned(&f, job);
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert!(
        out.starts_with(
            "arrived on w1 (on human): the human ruled on it\n  closed for every scope it was about: find-the-drop\n  read at unit#u/finding/CITY_OPTIONAL\n"
        ),
        "{out}"
    );
}

#[test]
fn wait_arrived_refusals_pin_the_lines() {
    let mut f = base_fake();
    f.put("u/wait/w1", &wait_record("Selin", "x", &[], "open", ""));
    f.put("u/wait/w2", &wait_record("Selin", "x", &[], "arrived", ""));
    let job = job_of(Job::RecordWaitArrived, &["u", "w1"], &[]);
    let (line, _) = refused(&f, job);
    assert_eq!(line, "refused: wait arrived: say what came (--what=\"...\") or settle the finding it rules in the same command (ctx unit finding settle)");
    let job = job_of(Job::RecordWaitArrived, &["u", "w1"], &[("what", Some(""))]);
    let (line, _) = refused(&f, job);
    assert_eq!(
        line,
        "refused: wait arrived: what came is empty; say what came (--what=\"...\")"
    );
    let job = job_of(Job::RecordWaitArrived, &["u", "w9"], &[("what", Some("x"))]);
    let (line, _) = refused(&f, job);
    assert_eq!(
        line,
        "refused: wait arrived: w9 names nothing in unit u; check the wait (ctx unit load u)"
    );
    let job = job_of(Job::RecordWaitArrived, &["u", "w2"], &[("what", Some("x"))]);
    let (line, code) = refused(&f, job);
    assert_eq!(code, ctx_core::contract::ERR_INVALID_TRANSITION);
    assert_eq!(
        line,
        "refused: wait arrived: w2 is not an open wait of unit u; nothing to arrive on, read it at unit#u/wait/w2 (ctx unit load u lists the open waits), and to await something new open one with ctx unit wait on u --on=human|<name> --for=\"<what>\" --about=<scope>|none (a closed wait never reopens)"
    );
}

// ---------------------------------------------------------------- wait let-go and update

#[test]
fn wait_let_go_and_wait_update_parts_and_closed_wait() {
    let mut f = base_fake();
    f.put(
        "u/wait/w2",
        &wait_record("Okan", "a lesson date", &[], "open", ""),
    );
    let job = job_of(
        Job::RecordWaitLetGo,
        &["u", "w2"],
        &[("why", Some("away all January"))],
    );
    let (plan, data, job) = planned(&f, job);
    apply_plan(&mut f, &plan);
    let stored = put_value(&plan, "u/wait/w2").unwrap();
    assert!(stored.contains("status: \"let_go\"\n"));
    assert!(stored.contains("why: \"away all January\"\n"));
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert_eq!(out, "let go w2 (on Okan): away all January\n  closed for every scope it was about: no scope\nnext: carry on\n");

    f.put(
        "u/wait/w1",
        &wait_record(
            "human",
            "whether city becomes a required field on the form",
            &["unit#u/scope/find-the-drop"],
            "open",
            "",
        ),
    );
    let job = job_of(
        Job::RecordWaitUpdate,
        &["u", "w1"],
        &[
            ("part", Some("for")),
            (
                "replace",
                Some("whether city becomes a required field on the form"),
            ),
            (
                "with",
                Some("whether city becomes a required field on the signup and checkout forms"),
            ),
            ("changed", Some("the checkout form now carries city too")),
        ],
    );
    let (plan, data, job) = planned(&f, job);
    let stored = put_value(&plan, "u/wait/w1").unwrap();
    assert!(
        stored.contains(
            "for: \"whether city becomes a required field on the signup and checkout forms\"\n"
        ),
        "{stored}"
    );
    assert!(stored.contains("_change: \"changed\"\n"));
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert_eq!(out, "updated unit#u/wait/w1, part for: changed: the checkout form now carries city too\n  before: whether city becomes a required field on the form\n  now: whether city becomes a required field on the signup and checkout forms\n  the trace keeps the whole piece as it stood\nnext: carry on\n");

    f.put(
        "u/wait/w3",
        &wait_record(
            "human",
            "x",
            &[],
            "arrived",
            "what: \"old\"\nread_at: \"unit#u/wait/w3\"\n",
        ),
    );
    let (line, code) = refused(
        &f,
        job_of(
            Job::RecordWaitUpdate,
            &["u", "w1"],
            &[
                ("part", Some("for")),
                ("replace", Some("the")),
                ("with", Some("a")),
                ("changed", Some("wording")),
            ],
        ),
    );
    assert_eq!(
        line,
        "refused: wait update: the text to replace stands more than once in for of unit#u/wait/w1; read it whole (ctx unit get unit#u/wait/w1)"
    );
    assert_eq!(code, ctx_core::contract::ERR_INVALID_ARGUMENT);

    let job = job_of(
        Job::RecordWaitUpdate,
        &["u", "w3"],
        &[
            ("part", Some("what")),
            ("set", Some("new")),
            ("changed", Some("fixed wording")),
        ],
    );
    let (plan, _, _) = planned(&f, job);
    let stored = put_value(&plan, "u/wait/w3").unwrap();
    assert!(stored.contains("status: \"arrived\"\n"), "{stored}");
    assert!(stored.contains("what: \"new\"\n"));

    let job = job_of(
        Job::RecordWaitUpdate,
        &["u", "w3"],
        &[
            ("part", Some("state")),
            ("set", Some("open")),
            ("changed", Some("x")),
        ],
    );
    let (line, code) = refused(&f, job);
    assert_eq!(code, ctx_core::contract::ERR_INVALID_ARGUMENT);
    assert_eq!(line, "refused: wait update: unknown part state; valid wait parts are on, for, about, what, read_at, finding, and why; every update takes --changed=\"<why>\" or --wrong=\"<why>\", with on, about, read_at, and finding taking --set alone and for, what, and why taking one form (--replace/--with, --add, or --set); ctx unit help wait update shows them");
    let job = job_of(
        Job::RecordWaitUpdate,
        &["u", "w3"],
        &[
            ("part", Some("child")),
            ("set", Some("l1")),
            ("changed", Some("x")),
        ],
    );
    let (line, code) = refused(&f, job);
    assert_eq!(code, ctx_core::contract::ERR_INVALID_ARGUMENT);
    assert_eq!(line, "refused: wait update: unknown part child; valid wait parts are on, for, about, what, read_at, finding, and why; every update takes --changed=\"<why>\" or --wrong=\"<why>\", with on, about, read_at, and finding taking --set alone and for, what, and why taking one form (--replace/--with, --add, or --set); ctx unit help wait update shows them");

    let job = job_of(Job::RecordWaitLetGo, &["u", "w2"], &[("why", Some("x"))]);
    let (line, _) = refused(&f, job);
    assert_eq!(
        line,
        "refused: wait let-go: w2 is not an open wait of unit u; nothing to let go"
    );
    let job = job_of(Job::RecordWaitLetGo, &["u", "w2"], &[]);
    let (line, _) = refused(&f, job);
    assert_eq!(
        line,
        "refused: wait let-go: reason is required; say why (--why=\"...\")"
    );
}

// ---------------------------------------------------------------- finding settle

#[test]
fn finding_settle_fills_scope_pins_answer_and_digests_notes() {
    let mut f = Fake::new();
    f.put("u", &unit_record("u", "active", ""));
    f.put(
        "u/scope/numbering-scheme",
        &scope_record("Numbering", "in_hand", "unit#u"),
    );
    f.put(
        "u/note/n1",
        &note_record(
            "Today a draft takes the next number",
            &["unit#u/scope/numbering-scheme"],
            "in_front",
            "",
        ),
    );
    f.put(
        "u/note/n2",
        &note_record(
            "The counter restarts",
            &["unit#u/scope/numbering-scheme"],
            "in_front",
            "",
        ),
    );
    let job = job_of(
        Job::RecordFindingSettle,
        &["u", "YEAR_PREFIX"],
        &[
            (
                "statement",
                Some("The number is YEAR-NNNN and the counter restarts at 1 each January"),
            ),
            ("digests", Some("n1")),
        ],
    );
    let (plan, data, job) = planned(&f, job);
    let stored = put_value(&plan, "u/finding/YEAR_PREFIX").expect("finding");
    assert_eq!(
        stored,
        "statement: \"The number is YEAR-NNNN and the counter restarts at 1 each January\"\nsettled_in: \"unit#u/scope/numbering-scheme\"\ndigests: \"unit#u/note/n1\"\nstatus: \"stands\"\n_born: \"2026-12-25T10:00:00.000001Z\"\n_changed: \"2026-12-25T10:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n"
    );
    let n1 = put_value(&plan, "u/note/n1").unwrap();
    assert!(n1.contains("status: \"digested\"\n"), "{n1}");
    assert!(
        n1.contains("left_why: \"digested by finding YEAR_PREFIX\"\n"),
        "{n1}"
    );
    assert!(put_value(&plan, "u/note/n2").is_none(), "n2 stays live");
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        out,
        "settled YEAR_PREFIX: The number is YEAR-NNNN and the counter restarts at 1 each January\n  settled in numbering-scheme (filled in: the scope in hand)\n  digests, which leave the front: n1\n  there are also these, live notes about numbering-scheme; they stay unless you judge they are carried:\n    n2: The counter restarts\nnext: carry on; a later finding that changes this one replaces it (ctx unit finding replace)\n"
    );

    let mut f2 = Fake::new();
    f2.put("u", &unit_record("u", "active", ""));
    let job = job_of(
        Job::RecordFindingSettle,
        &["u", "MOISTURE_SCALE"],
        &[
            ("statement", Some("The app maps 3.1 V to 0 percent")),
            ("reason", Some("the datasheet")),
            ("said-by", Some("human")),
            ("title", Some("Sensor voltage scale")),
        ],
    );
    let (plan, data, job) = planned(&f2, job);
    let stored = put_value(&plan, "u/finding/MOISTURE_SCALE").unwrap();
    assert!(stored.contains("said_by: \"human\"\n"), "{stored}");
    assert!(!stored.contains("settled_in:"), "{stored}");
    assert!(!stored.contains("title:"), "{stored}");
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        out,
        "settled MOISTURE_SCALE: The app maps 3.1 V to 0 percent\n  settled in no scope, at the unit\n  why: the datasheet\nnext: carry on; a later finding that changes this one replaces it (ctx unit finding replace)\n"
    );
    assert!(!out.contains("said by"), "{out}");
}

#[test]
fn finding_settle_side_by_side_names_and_waiting_scope_turn() {
    let mut f = Fake::new();
    f.put("u", &unit_record("u", "active", ""));
    f.put(
        "u/scope/slides",
        &scope_record("Slides", "in_hand", "unit#u"),
    );
    f.put("u/scope/demo", &scope_record("Demo", "in_hand", "unit#u"));
    let job = job_of(
        Job::RecordFindingSettle,
        &["u", "F"],
        &[("statement", Some("S")), ("reason", Some("R"))],
    );
    let (line, code) = refused(&f, job);
    assert_eq!(
        line,
        "refused: settle: 2 scopes are in hand side by side (demo, slides); say where it was settled (--in=<scope>)"
    );
    assert_eq!(code, ctx_core::contract::ERR_INVALID_TRANSITION);

    let mut f2 = Fake::new();
    f2.put("u", &unit_record("u", "active", ""));
    f2.put(
        "u/scope/waiting-one",
        &scope_record("Waiting", "waiting", "unit#u"),
    );
    let job = job_of(
        Job::RecordFindingSettle,
        &["u", "IN_WAITING"],
        &[
            ("statement", Some("S")),
            ("reason", Some("R")),
            ("in", Some("waiting-one")),
        ],
    );
    let (plan, data, job) = planned(&f2, job);
    let scope_stored = put_value(&plan, "u/scope/waiting-one").unwrap();
    assert!(
        scope_stored.contains("status: \"in_hand\"\n"),
        "{scope_stored}"
    );
    assert!(put_value(&plan, "u/finding/IN_WAITING").is_some());
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert!(
        out.contains("  settled in waiting-one\n  waiting-one is in hand now (ctx turned to it: work landed in it)\n"),
        "{out}"
    );

    let cases: [(Flags, &str); 4] = [
        (
            &[("reason", Some("R")), ("in", Some("waiting-one"))],
            "refused: finding settle: statement is required; say what is true (--statement=\"...\")",
        ),
        (
            &[("statement", Some("S")), ("in", Some("waiting-one"))],
            "refused: finding settle: a finding needs its reason or the notes that carry it; give one (--reason=\"...\" or --digests=...)",
        ),
        (
            &[("statement", Some("S")), ("reason", Some("R")), ("in", Some("gone"))],
            "refused: finding settle: gone names nothing in unit u; a scope address is unit#u/scope/<slug>, with ctx unit load u listing the scopes that exist (or drop --in)",
        ),
        (
            &[("statement", Some("S")), ("reason", Some("R")), ("digests", Some("n9"))],
            "refused: finding settle: n9 names nothing in unit u; check it or drop it (--digests)",
        ),
    ];
    for (flags, expected) in cases {
        let job = job_of(Job::RecordFindingSettle, &["u", "F"], flags);
        let (line, _) = refused(&f2, job);
        assert_eq!(line, expected);
    }
    let job = job_of(
        Job::RecordFindingSettle,
        &["u", "bad name"],
        &[("statement", Some("S")), ("reason", Some("R"))],
    );
    let (plan, data, job) = planned(&f2, job);
    assert!(
        put_value(&plan, "u/finding/BAD_NAME").is_some(),
        "a spelling is taken as given and stored in the stored form"
    );
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert!(
        out.starts_with("settled BAD_NAME: S\n  given as bad name\n"),
        "{out}"
    );

    let job = job_of(
        Job::RecordFindingSettle,
        &["u", "!!!"],
        &[("statement", Some("S")), ("reason", Some("R"))],
    );
    let (line, code) = refused(&f2, job);
    assert_eq!(
        line,
        "refused: finding settle: !!! is not a finding name; give a name with at least one letter or digit"
    );
    assert_eq!(code, ctx_core::contract::ERR_INVALID_ARGUMENT);
    f2.put(
        "u/finding/F",
        &finding_record("S", "stands", "reason: \"R\""),
    );
    let job = job_of(
        Job::RecordFindingSettle,
        &["u", "F"],
        &[("statement", Some("S")), ("reason", Some("R"))],
    );
    let (line, code) = refused(&f2, job);
    assert_eq!(
        line,
        "refused: finding settle: F already exists in unit u; replace it (ctx unit finding replace) or pick another name"
    );
    assert_eq!(code, ctx_core::contract::ERR_ENTITY_EXISTS);
}

// ---------------------------------------------------------------- finding details

#[test]
fn finding_settle_takes_details_block_and_empty_counts_missing() {
    let mut f = Fake::new();
    f.put("u", &unit_record("u", "active", ""));
    let job = job_of(
        Job::RecordFindingSettle,
        &["u", "HOLIDAY_DAYS"],
        &[
            (
                "statement",
                Some("Each person has 26 days of paid leave a year"),
            ),
            ("reason", Some("the signed contract")),
            (
                "details",
                Some("the contract's clause 4 says 26 days\n25 was a misread of the 2025 draft"),
            ),
        ],
    );
    let (plan, _data, _job) = planned(&f, job);
    let stored = put_value(&plan, "u/finding/HOLIDAY_DAYS").expect("finding");
    assert_eq!(
        stored,
        "statement: \"Each person has 26 days of paid leave a year\"\nreason: \"the signed contract\"\nstatus: \"stands\"\ndetails ::\n  the contract's clause 4 says 26 days\n  25 was a misread of the 2025 draft\n_born: \"2026-12-25T10:00:00.000001Z\"\n_changed: \"2026-12-25T10:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n"
    );
    let mut f2 = Fake::new();
    f2.put("u", &unit_record("u", "active", ""));
    let job2 = job_of(
        Job::RecordFindingSettle,
        &["u", "HOLIDAY_DAYS"],
        &[
            (
                "statement",
                Some("Each person has 26 days of paid leave a year"),
            ),
            ("reason", Some("the signed contract")),
            ("details", Some("")),
        ],
    );
    let (plan2, _data, _job) = planned(&f2, job2);
    let stored2 = put_value(&plan2, "u/finding/HOLIDAY_DAYS").expect("finding");
    assert!(
        !stored2.contains("details"),
        "an empty --details counts as missing: {stored2}"
    );
}

#[test]
fn finding_replace_keeps_replaced_details_and_successor_inherits_none_unless_passed() {
    let mut f = Fake::new();
    f.put("u", &unit_record("u", "active", ""));
    f.put(
        "u/finding/OLD",
        &finding_record(
            "Old truth",
            "stands",
            "details ::\n  old depth\n  second line",
        ),
    );
    let job = job_of(
        Job::RecordFindingReplace,
        &["u", "NEW"],
        &[
            ("replaces", Some("OLD")),
            ("statement", Some("New truth")),
            ("reason", Some("the ruling was refined")),
        ],
    );
    let (plan, _data, _job) = planned(&f, job);
    let old = put_value(&plan, "u/finding/OLD").expect("old finding");
    assert!(
        old.contains("details ::\n  old depth\n  second line\n"),
        "the replaced finding keeps its details: {old}"
    );
    assert!(old.contains("status: \"replaced\"\n"), "{old}");
    assert!(old.contains("successor: \"unit#u/finding/NEW\"\n"), "{old}");
    let new = put_value(&plan, "u/finding/NEW").expect("new finding");
    assert!(
        !new.contains("details"),
        "the successor inherits no details: {new}"
    );

    let mut f2 = Fake::new();
    f2.put("u", &unit_record("u", "active", ""));
    f2.put(
        "u/finding/OLD",
        &finding_record("Old truth", "stands", "details ::\n  old depth"),
    );
    let job2 = job_of(
        Job::RecordFindingReplace,
        &["u", "NEW"],
        &[
            ("replaces", Some("OLD")),
            ("statement", Some("New truth")),
            ("reason", Some("the ruling was refined")),
            ("details", Some("new depth\nand its case")),
        ],
    );
    let (plan2, _data, _job) = planned(&f2, job2);
    let old2 = put_value(&plan2, "u/finding/OLD").expect("old finding");
    assert!(
        old2.contains("details ::\n  old depth\n"),
        "the replaced finding still keeps its own details: {old2}"
    );
    let new2 = put_value(&plan2, "u/finding/NEW").expect("new finding");
    assert!(
        new2.contains("details ::\n  new depth\n  and its case\n"),
        "passed details land on the successor: {new2}"
    );
}

#[test]
fn finding_update_details_three_forms_trace_and_answers() {
    let mut f = Fake::new();
    f.put("u", &unit_record("u", "active", ""));
    f.put(
        "u/finding/F",
        &finding_record("A fact", "stands", "reason: \"because\""),
    );
    let job = job_of(
        Job::RecordFindingUpdate,
        &["u", "F"],
        &[
            ("part", Some("details")),
            ("set", Some("first line")),
            ("changed", Some("the depth is known")),
        ],
    );
    let (plan, data, job) = planned(&f, job);
    let stored = put_value(&plan, "u/finding/F").expect("finding");
    assert!(stored.contains("details ::\n  first line\n"), "{stored}");
    assert!(stored.contains("_change: \"changed\"\n"), "{stored}");
    assert!(stored.contains("_version: \"2\"\n"), "{stored}");
    let traces = trace_values(&plan);
    assert_eq!(traces.len(), 1);
    assert!(traces[0].contains("part: \"details\"\n"), "{}", traces[0]);
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        out,
        "updated unit#u/finding/F, part details: changed: the depth is known\n  before: none\n  now: first line\n  the trace keeps the whole piece as it stood\nnext: carry on\n"
    );
    apply_plan(&mut f, &plan);

    let job = job_of(
        Job::RecordFindingUpdate,
        &["u", "F"],
        &[
            ("part", Some("details")),
            ("add", Some(" and its case")),
            ("changed", Some("a case was added")),
        ],
    );
    let (plan, data, job) = planned(&f, job);
    let stored = put_value(&plan, "u/finding/F").expect("finding");
    assert!(
        stored.contains("details ::\n  first line and its case\n"),
        "{stored}"
    );
    assert!(stored.contains("_version: \"3\"\n"), "{stored}");
    let traces = trace_values(&plan);
    assert_eq!(traces.len(), 1);
    assert!(
        traces[0].contains("part: \"details (text added at the end)\"\n"),
        "{}",
        traces[0]
    );
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        out,
        "updated unit#u/finding/F, part details: changed: a case was added\n  before: first line\n  now: first line and its case\n  the trace keeps the whole piece as it stood\nnext: carry on\n"
    );
    apply_plan(&mut f, &plan);

    let job = job_of(
        Job::RecordFindingUpdate,
        &["u", "F"],
        &[
            ("part", Some("details")),
            ("replace", Some("first")),
            ("with", Some("the first")),
            ("wrong", Some("it was misworded")),
        ],
    );
    let (plan, data, job) = planned(&f, job);
    let stored = put_value(&plan, "u/finding/F").expect("finding");
    assert!(
        stored.contains("details ::\n  the first line and its case\n"),
        "{stored}"
    );
    assert!(stored.contains("_change: \"wrong\"\n"), "{stored}");
    assert!(stored.contains("_version: \"4\"\n"), "{stored}");
    let traces = trace_values(&plan);
    assert_eq!(traces.len(), 1);
    assert!(
        traces[0].contains("part: \"details (exact stretch)\"\n"),
        "{}",
        traces[0]
    );
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        out,
        "updated unit#u/finding/F, part details: it was wrong: it was misworded\n  before: first line and its case\n  now: the first line and its case\n  the trace keeps the whole piece as it stood\nnext: carry on\n"
    );
}

#[test]
fn earlier_declaration_without_details_refuses_setting_details_as_undeclared() {
    let mut f = Fake::new();
    f.put("u", &unit_record("u", "active", ""));
    let old_decl = String::from_utf8(
        ctx_core::unit_records::declarations::finding_declaration(NOW.as_bytes()).emit(),
    )
    .expect("utf8")
    .replace("fields: \"details: optional block\"\n", "");
    assert!(!old_decl.contains("details"), "{old_decl}");
    f.put("_decl/unit/finding", &old_decl);
    f.put(
        "u/finding/OLD_FINDING",
        &finding_record("An old finding", "stands", "reason: \"old reason\""),
    );
    let job = job_of(
        Job::RecordFindingSettle,
        &["u", "NEW_FINDING"],
        &[
            ("statement", Some("New truth")),
            ("reason", Some("the ruling was refined")),
            ("details", Some("new depth")),
        ],
    );
    let undeclared = |line: &str, code: &Code, kind: &RefusalKind| {
        assert_eq!(code.as_bytes(), b"ERR_SCHEMA_VIOLATION", "{line}");
        assert!(
            matches!(
                kind,
                RefusalKind::StoreGrammar {
                    kind: ctx_core::store_text::StoreTextKind::FieldNotDeclaredInContainer {
                        field,
                        container,
                    },
                    ..
                } if field == b"details" && container == b"unit/finding"
            ),
            "expected details undeclared in unit/finding, got {kind:?}"
        );
    };
    let (d, _) = run(&f, job);
    match d {
        Decision::Refused(r) => undeclared(&refusal_line(&r), &r.code, &r.kind),
        other => panic!("expected refusal, got {other:?}"),
    }
    let job = job_of(
        Job::RecordFindingUpdate,
        &["u", "OLD_FINDING"],
        &[
            ("part", Some("details")),
            ("set", Some("new depth")),
            ("changed", Some("the depth is known")),
        ],
    );
    let (d, _) = run(&f, job);
    match d {
        Decision::Refused(r) => undeclared(&refusal_line(&r), &r.code, &r.kind),
        other => panic!("expected refusal, got {other:?}"),
    }
}

// ---------------------------------------------------------------- finding replace

#[test]
fn finding_replace_marks_replaced_successors_and_pins_answer() {
    let mut f = Fake::new();
    f.put("u", &unit_record("u", "active", ""));
    f.put(
        "u/scope/numbering-scheme",
        &scope_record("Numbering", "in_hand", "unit#u"),
    );
    f.put(
        "u/finding/YEAR_PREFIX",
        &finding_record("Old one", "stands", "reason: \"R\""),
    );
    f.put(
        "u/finding/NUMBER_AT_SENDING",
        &finding_record("Old two", "stands", "reason: \"R\""),
    );
    let job = job_of(
        Job::RecordFindingReplace,
        &["u", "INVOICE_NUMBER"],
        &[
            ("replaces", Some("YEAR_PREFIX,NUMBER_AT_SENDING")),
            (
                "statement",
                Some("An invoice takes its number when it is sent"),
            ),
            ("reason", Some("the human: the bank import reads a slash")),
        ],
    );
    let (plan, data, job) = planned(&f, job);
    let new_stored = put_value(&plan, "u/finding/INVOICE_NUMBER").unwrap();
    assert!(new_stored.contains("statement: \"An invoice takes its number when it is sent\"\n"));
    for old in ["YEAR_PREFIX", "NUMBER_AT_SENDING"] {
        let stored = put_value(&plan, &format!("u/finding/{old}")).unwrap();
        assert!(stored.contains("status: \"replaced\"\n"), "{stored}");
        assert!(
            stored.contains("successor: \"unit#u/finding/INVOICE_NUMBER\"\n"),
            "{stored}"
        );
    }
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        out,
        "settled INVOICE_NUMBER, replacing YEAR_PREFIX, NUMBER_AT_SENDING: An invoice takes its number when it is sent\n  settled in numbering-scheme (filled in: the scope in hand)\n  the replaced ones are reachable at their addresses and no longer loaded\nnext: carry on\n"
    );

    let job = job_of(
        Job::RecordFindingReplace,
        &["u", "NEW"],
        &[("statement", Some("S")), ("reason", Some("R"))],
    );
    let (line, _) = refused(&f, job);
    assert_eq!(
        line,
        "refused: finding replace: replaces is required; name the finding or findings it replaces (--replaces=<NAME>[,<NAME>...])"
    );
    let job = job_of(
        Job::RecordFindingReplace,
        &["u", "NEW"],
        &[
            ("replaces", Some("GONE")),
            ("statement", Some("S")),
            ("reason", Some("R")),
        ],
    );
    let (line, _) = refused(&f, job);
    assert_eq!(
        line,
        "refused: finding replace: GONE names nothing in unit u; check the name or drop it (--replaces)"
    );
    let job = job_of(
        Job::RecordFindingReplace,
        &["u", "YEAR_PREFIX"],
        &[
            ("replaces", Some("NUMBER_AT_SENDING")),
            ("statement", Some("S")),
            ("reason", Some("R")),
        ],
    );
    let (line, code) = refused(&f, job);
    assert_eq!(
        line,
        "refused: finding replace: YEAR_PREFIX already exists in unit u; pick another name"
    );
    assert_eq!(code, ctx_core::contract::ERR_ENTITY_EXISTS);
}

#[test]
fn finding_replace_into_a_waiting_scope_answers_it_is_in_hand_now() {
    let mut f = Fake::new();
    f.put("u", &unit_record("u", "active", ""));
    f.put(
        "u/scope/waiting-one",
        &scope_record("Waiting", "waiting", "unit#u"),
    );
    f.put(
        "u/finding/OLD",
        &finding_record("Old", "stands", "reason: \"R\""),
    );
    let job = job_of(
        Job::RecordFindingReplace,
        &["u", "NEW"],
        &[
            ("replaces", Some("OLD")),
            ("statement", Some("A new ruling")),
            ("reason", Some("R")),
            ("in", Some("waiting-one")),
        ],
    );
    let (plan, data, job) = planned(&f, job);
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert!(
        out.contains("  settled in waiting-one\n  waiting-one is in hand now (ctx turned to it: work landed in it)\n"),
        "{out}"
    );
}

// ---------------------------------------------------------------- finding withdraw

#[test]
fn finding_withdraw_sets_why_and_returns_digests_in_front() {
    let mut f = Fake::new();
    f.put("u", &unit_record("u", "active", ""));
    f.put(
        "u/finding/REMOTE_FRIDAYS",
        &finding_record(
            "Fridays are often remote",
            "stands",
            "digests: \"unit#u/note/n4\"",
        ),
    );
    f.put(
        "u/note/n4",
        &note_record(
            "Friday note",
            &[],
            "digested",
            "left_why: \"digested by finding REMOTE_FRIDAYS\"",
        ),
    );
    let job = job_of(
        Job::RecordFindingWithdraw,
        &["u", "REMOTE_FRIDAYS"],
        &[("why", Some("settled too early"))],
    );
    let (plan, data, job) = planned(&f, job);
    let stored = put_value(&plan, "u/finding/REMOTE_FRIDAYS").unwrap();
    assert!(stored.contains("status: \"withdrawn\"\n"), "{stored}");
    assert!(
        stored.contains("withdrawn_why: \"settled too early\"\n"),
        "{stored}"
    );
    assert!(stored.contains("digests: \"unit#u/note/n4\"\n"), "{stored}");
    let note = put_value(&plan, "u/note/n4").unwrap();
    assert!(note.contains("status: \"in_front\"\n"), "{note}");
    assert!(!note.contains("left:"), "{note}");
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        out,
        "withdrew REMOTE_FRIDAYS: settled too early\n  its address still answers, withdrawn and why\n  what it digested comes back in front: n4, about no scope\nnext: carry on\n"
    );

    f.put(
        "u/finding/COUNTER_LOCK",
        &finding_record("Lock", "stands", ""),
    );
    let job = job_of(
        Job::RecordFindingWithdraw,
        &["u", "COUNTER_LOCK"],
        &[("why", Some("settled too early"))],
    );
    let (_, data, job) = planned(&f, job);
    let out = match job.answer(&data, &Plan::read(), &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        out,
        "withdrew COUNTER_LOCK: settled too early\n  its address still answers, withdrawn and why\nnext: carry on\n"
    );

    let job = job_of(Job::RecordFindingWithdraw, &["u", "COUNTER_LOCK"], &[]);
    let (line, _) = refused(&f, job);
    assert_eq!(
        line,
        "refused: finding withdraw: reason is required; say why (--why=\"...\")"
    );
    let job = job_of(
        Job::RecordFindingWithdraw,
        &["u", "GONE"],
        &[("why", Some("x"))],
    );
    let (line, _) = refused(&f, job);
    assert_eq!(
        line,
        "refused: finding withdraw: GONE names nothing in unit u; check the name (ctx unit load u)"
    );
    f.put(
        "u/finding/W",
        &finding_record("W", "withdrawn", "withdrawn_why: \"x\""),
    );
    let job = job_of(
        Job::RecordFindingWithdraw,
        &["u", "W"],
        &[("why", Some("x"))],
    );
    let (line, _) = refused(&f, job);
    assert_eq!(
        line,
        "refused: finding withdraw: W is already withdrawn; nothing to withdraw"
    );
}

// ---------------------------------------------------------------- finding update

#[test]
fn finding_update_new_part_pins_answer_and_trace() {
    let mut f = Fake::new();
    f.put("team-handbook", &unit_record("team-handbook", "active", ""));
    f.put(
        "team-handbook/finding/HOLIDAY_DAYS",
        &finding_record(
            "Each person has 25 days of paid leave a year",
            "stands",
            "reason: \"contract\"",
        ),
    );
    f.put(
        "onboarding-week/finding/WELCOME_PACK",
        &finding_record(
            "Pack",
            "stands",
            "ref: \"unit#team-handbook/finding/HOLIDAY_DAYS\"",
        ),
    );
    let job = job_of(
        Job::RecordFindingUpdate,
        &["team-handbook", "HOLIDAY_DAYS"],
        &[
            ("part", Some("statement")),
            ("replace", Some("25")),
            ("with", Some("26")),
            ("wrong", Some("the contract says 26 days; 25 was misread")),
        ],
    );
    let (plan, data, job) = planned(&f, job);
    let stored = put_value(&plan, "team-handbook/finding/HOLIDAY_DAYS").unwrap();
    assert!(
        stored.contains("statement: \"Each person has 26 days of paid leave a year\"\n"),
        "{stored}"
    );
    assert!(stored.contains("_change: \"wrong\"\n"));
    let traces = trace_values(&plan);
    assert_eq!(traces.len(), 1);
    assert!(traces[0].contains("why: \"the contract says 26 days; 25 was misread\"\n"));
    assert!(traces[0].contains("statement"), "{}", traces[0]);
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        out,
        "updated unit#team-handbook/finding/HOLIDAY_DAYS, part statement: it was wrong: the contract says 26 days; 25 was misread\n  before: Each person has 25 days of paid leave a year\n  now: Each person has 26 days of paid leave a year\n  the trace keeps the whole piece as it stood\n  what refers to it: unit#onboarding-week/finding/WELCOME_PACK\nnext: carry on\n"
    );
}

#[test]
fn finding_update_changed_lands_part_with_changed_trace_and_answer() {
    let mut f = Fake::new();
    f.put("team-handbook", &unit_record("team-handbook", "active", ""));
    f.put(
        "team-handbook/finding/HOLIDAY_DAYS",
        &finding_record(
            "Each person has 25 days of paid leave a year",
            "stands",
            "reason: \"contract\"",
        ),
    );
    let job = job_of(
        Job::RecordFindingUpdate,
        &["team-handbook", "HOLIDAY_DAYS"],
        &[
            ("part", Some("statement")),
            ("replace", Some("25")),
            ("with", Some("26")),
            ("changed", Some("the contract now allows 26 days")),
        ],
    );
    let (plan, data, job) = planned(&f, job);
    let stored = put_value(&plan, "team-handbook/finding/HOLIDAY_DAYS").unwrap();
    assert!(
        stored.contains("statement: \"Each person has 26 days of paid leave a year\"\n"),
        "{stored}"
    );
    assert!(stored.contains("_change: \"changed\"\n"), "{stored}");
    let traces = trace_values(&plan);
    assert_eq!(traces.len(), 1);
    assert!(
        traces[0].contains(
            "change: \"changed\"\nwhy: \"the contract now allows 26 days\"\npart: \"statement (exact stretch)\"\n"
        ),
        "{}",
        traces[0]
    );
    assert!(
        traces[0].contains("statement: \"Each person has 25 days of paid leave a year\"\n"),
        "{}",
        traces[0]
    );
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        out,
        "updated unit#team-handbook/finding/HOLIDAY_DAYS, part statement: changed: the contract now allows 26 days\n  before: Each person has 25 days of paid leave a year\n  now: Each person has 26 days of paid leave a year\n  the trace keeps the whole piece as it stood\nnext: carry on\n"
    );
}

#[test]
fn finding_update_old_flags_alias_and_rhythm_pass_through_and_said_by_never() {
    let mut f = Fake::new();
    f.put("team-handbook", &unit_record("team-handbook", "active", ""));
    f.put(
        "team-handbook/finding/HOLIDAY_DAYS",
        &finding_record(
            "Each person has 25 days of paid leave a year",
            "stands",
            "reason: \"contract\"",
        ),
    );
    f.rhythm(
        "work",
        &[
            ("GATHER", "facts"),
            ("DISCUSS", "talk"),
            ("EXECUTE", "work"),
            ("GUARDS", "checks"),
        ],
    );
    let job = job_of(
        Job::RecordFindingUpdate,
        &["team-handbook", "HOLIDAY_DAYS"],
        &[(
            "summary",
            Some("Each person has 26 days of paid leave a year"),
        )],
    );
    let (plan, data, job) = planned(&f, job);
    let stored = put_value(&plan, "team-handbook/finding/HOLIDAY_DAYS").unwrap();
    assert!(
        stored.contains("statement: \"Each person has 26 days of paid leave a year\"\n"),
        "{stored}"
    );
    assert!(stored.contains("_change: \"not_said\"\n"), "{stored}");
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        out,
        "updated unit#team-handbook/finding/HOLIDAY_DAYS, part statement: not said\n  before: Each person has 25 days of paid leave a year\n  now: Each person has 26 days of paid leave a year\n  the trace keeps the whole piece as it stood\nnext: carry on\n"
    );

    let job = job_of(
        Job::RecordFindingUpdate,
        &["team-handbook", "HOLIDAY_DAYS"],
        &[
            (
                "summary",
                Some("Each person has 27 days of paid leave a year"),
            ),
            ("rhythm", Some("work 3 EXECUTE")),
        ],
    );
    let (plan, data, job) = planned(&f, job);
    assert!(put_value(&plan, "team-handbook/finding/HOLIDAY_DAYS")
        .unwrap()
        .contains("27 days"));
    let unit_stored = put_value(&plan, "team-handbook").expect("stamp on unit");
    assert!(
        unit_stored
            .contains("rhythm_stamp ::\n  name: \"work\"\n  step: \"3\"\n  gate: \"EXECUTE\"\n"),
        "{unit_stored}"
    );
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert!(out.ends_with("next gate: 4 GUARDS: checks\n"), "{out}");

    let job = job_of(
        Job::RecordFindingUpdate,
        &["team-handbook", "HOLIDAY_DAYS"],
        &[
            ("part", Some("title")),
            ("set", Some("Holiday days")),
            ("changed", Some("a title now")),
        ],
    );
    let (line, _) = refused(&f, job);
    assert_eq!(line, "refused: finding update: unknown part title; give one part and one form (--replace/--with, --add, or --set) with --changed or --wrong");

    for (part, by_act) in [
        ("said_by", "ctx unit finding settle"),
        ("status", "ctx unit finding settle, replace, or withdraw"),
        ("successor", "ctx unit finding replace"),
    ] {
        let job = job_of(
            Job::RecordFindingUpdate,
            &["team-handbook", "HOLIDAY_DAYS"],
            &[
                ("part", Some(part)),
                ("set", Some("x")),
                ("changed", Some("y")),
            ],
        );
        let (line, code) = refused(&f, job);
        assert_eq!(
            line,
            format!("refused: finding update: {part} of unit#team-handbook/finding/HOLIDAY_DAYS changes only by its own acts ({by_act}); use that act")
        );
        assert_eq!(code, ctx_core::contract::ERR_INVALID_TRANSITION);
    }

    f.put(
        "team-handbook/note/n1",
        &note_record("old", &[], "in_front", ""),
    );
    let job = job_of(
        Job::RecordFindingUpdate,
        &["team-handbook", "HOLIDAY_DAYS"],
        &[
            ("part", Some("digests")),
            ("set", Some("n1")),
            ("changed", Some("digests the note")),
        ],
    );
    let (plan, _, _) = planned(&f, job);
    let stored = put_value(&plan, "team-handbook/finding/HOLIDAY_DAYS").unwrap();
    assert!(
        stored.contains("digests: \"unit#team-handbook/note/n1\"\n"),
        "{stored}"
    );
    let note = put_value(&plan, "team-handbook/note/n1").unwrap();
    assert!(note.contains("status: \"digested\"\n"), "{note}");

    let job = job_of(
        Job::RecordFindingUpdate,
        &["team-handbook", "HOLIDAY_DAYS"],
        &[
            ("part", Some("refs")),
            ("set", Some("file#web/src/leave.ts")),
            ("changed", Some("grounding")),
        ],
    );
    let (line, _) = refused(&f, job);
    assert_eq!(
        line,
        "refused: finding update: file#web/src/leave.ts names nothing; check the address or drop it (--set)"
    );
}

#[test]
fn finding_update_refs_take_add_and_replace_and_check_each_address() {
    let mut f = Fake::new();
    f.put("team-handbook", &unit_record("team-handbook", "active", ""));
    f.put(
        "team-handbook/finding/HOLIDAY_DAYS",
        &finding_record(
            "Each person has 25 days of paid leave a year",
            "stands",
            "reason: \"contract\"\nref: \"file#web/a.ts\"\nref: \"file#web/b.ts\"",
        ),
    );
    for seen in [
        "file#web/a.ts",
        "file#web/b.ts",
        "file#web/c.ts",
        "file#web/d.ts",
    ] {
        f.seen.insert(seen.as_bytes().to_vec());
    }
    let job = job_of(
        Job::RecordFindingUpdate,
        &["team-handbook", "HOLIDAY_DAYS"],
        &[
            ("part", Some("refs")),
            ("add", Some("file#web/c.ts")),
            ("changed", Some("grounding")),
        ],
    );
    let (plan, data, job) = planned(&f, job);
    let stored = put_value(&plan, "team-handbook/finding/HOLIDAY_DAYS").unwrap();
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

    let job = job_of(
        Job::RecordFindingUpdate,
        &["team-handbook", "HOLIDAY_DAYS"],
        &[
            ("part", Some("refs")),
            ("replace", Some("file#web/b.ts")),
            ("with", Some("file#web/d.ts")),
            ("wrong", Some("the wrong address")),
        ],
    );
    let (plan, data, job) = planned(&f, job);
    let stored = put_value(&plan, "team-handbook/finding/HOLIDAY_DAYS").unwrap();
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
        &f,
        job_of(
            Job::RecordFindingUpdate,
            &["team-handbook", "HOLIDAY_DAYS"],
            &[
                ("part", Some("refs")),
                ("add", Some("unit#team-handbook/finding/NOPE")),
                ("changed", Some("grounding")),
            ],
        ),
    );
    assert_eq!(
        line,
        "refused: finding update: unit#team-handbook/finding/NOPE names nothing; check the address or drop the flag (--add)"
    );
    assert_eq!(code, ctx_core::contract::ERR_ENTITY_NOT_FOUND);

    let (line, code) = refused(
        &f,
        job_of(
            Job::RecordFindingUpdate,
            &["team-handbook", "HOLIDAY_DAYS"],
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
        "refused: finding update: unit#team-handbook/finding/NOPE names nothing; check the old address or drop the flag (--replace)"
    );
    assert_eq!(code, ctx_core::contract::ERR_ENTITY_NOT_FOUND);

    let (line, code) = refused(
        &f,
        job_of(
            Job::RecordFindingUpdate,
            &["team-handbook", "HOLIDAY_DAYS"],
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
        "refused: finding update: unit#team-handbook/finding/NOPE names nothing; check the new address or drop the flag (--with)"
    );
    assert_eq!(code, ctx_core::contract::ERR_ENTITY_NOT_FOUND);

    let (line, code) = refused(
        &f,
        job_of(
            Job::RecordFindingUpdate,
            &["team-handbook", "HOLIDAY_DAYS"],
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
        "refused: finding update: the text to replace is not in refs of unit#team-handbook/finding/HOLIDAY_DAYS; read it whole (ctx unit get unit#team-handbook/finding/HOLIDAY_DAYS)"
    );
    assert_eq!(code, ctx_core::contract::ERR_INVALID_ARGUMENT);

    let (line, code) = refused(
        &f,
        job_of(
            Job::RecordFindingUpdate,
            &["team-handbook", "HOLIDAY_DAYS"],
            &[
                ("part", Some("statement")),
                ("replace", Some("a")),
                ("with", Some("o")),
                ("changed", Some("wording")),
            ],
        ),
    );
    assert_eq!(
        line,
        "refused: finding update: the text to replace stands more than once in statement of unit#team-handbook/finding/HOLIDAY_DAYS; read it whole (ctx unit get unit#team-handbook/finding/HOLIDAY_DAYS)"
    );
    assert_eq!(code, ctx_core::contract::ERR_INVALID_ARGUMENT);
}

// ---------------------------------------------------------------- finding name as given

#[test]
fn finding_settle_takes_spelling_as_given_and_second_settle_refuses_naming_stored() {
    let mut f = Fake::new();
    f.put("u", &unit_record("u", "active", ""));
    let job = job_of(
        Job::RecordFindingSettle,
        &["u", "my-finding"],
        &[
            ("statement", Some("Folder names follow the rule")),
            ("reason", Some("the contract says so")),
        ],
    );
    let (plan, data, job) = planned(&f, job);
    let stored = put_value(&plan, "u/finding/MY_FINDING").expect("stored under the stored form");
    assert!(
        stored.contains("statement: \"Folder names follow the rule\"\n"),
        "{stored}"
    );
    assert!(
        put_value(&plan, "u/finding/my-finding").is_none(),
        "no key is written under the given spelling"
    );
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        out,
        "settled MY_FINDING: Folder names follow the rule\n  given as my-finding\n  settled in no scope, at the unit\n  why: the contract says so\nnext: carry on; a later finding that changes this one replaces it (ctx unit finding replace)\n"
    );
    apply_plan(&mut f, &plan);

    let job = job_of(
        Job::RecordFindingSettle,
        &["u", "My_Finding"],
        &[
            ("statement", Some("Another spelling of the same finding")),
            ("reason", Some("duplicate")),
        ],
    );
    let (line, code) = refused(&f, job);
    assert_eq!(
        line,
        "refused: finding settle: MY_FINDING already exists in unit u; replace it (ctx unit finding replace) or pick another name"
    );
    assert_eq!(code, ctx_core::contract::ERR_ENTITY_EXISTS);
}

#[test]
fn finding_update_replace_withdraw_take_another_spelling_and_answer_stored() {
    let mut f = base_fake();
    f.put(
        "u/finding/MY_FINDING",
        &finding_record("Old statement", "stands", "reason: \"R\""),
    );
    let job = job_of(
        Job::RecordFindingUpdate,
        &["u", "my-finding"],
        &[
            ("part", Some("statement")),
            ("set", Some("New statement")),
            ("changed", Some("clearer wording")),
        ],
    );
    let (plan, data, job) = planned(&f, job);
    let stored = put_value(&plan, "u/finding/MY_FINDING").expect("the stored finding updated");
    assert!(
        stored.contains("statement: \"New statement\"\n"),
        "{stored}"
    );
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        out,
        "updated unit#u/finding/MY_FINDING, part statement: changed: clearer wording\n  given as my-finding\n  before: Old statement\n  now: New statement\n  the trace keeps the whole piece as it stood\nnext: carry on\n"
    );
    apply_plan(&mut f, &plan);

    let job = job_of(
        Job::RecordFindingReplace,
        &["u", "the-new-rule"],
        &[
            ("replaces", Some("my_finding")),
            ("statement", Some("Replacement statement")),
            ("reason", Some("the ruling refined")),
        ],
    );
    let (plan, data, job) = planned(&f, job);
    let stored = put_value(&plan, "u/finding/THE_NEW_RULE").expect("new finding in stored form");
    assert!(
        stored.contains("statement: \"Replacement statement\"\n"),
        "{stored}"
    );
    let old = put_value(&plan, "u/finding/MY_FINDING").expect("old finding replaced");
    assert!(old.contains("status: \"replaced\"\n"), "{old}");
    assert!(
        old.contains("successor: \"unit#u/finding/THE_NEW_RULE\"\n"),
        "{old}"
    );
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        out,
        "settled THE_NEW_RULE, replacing MY_FINDING: Replacement statement\n  given as the-new-rule\n  settled in find-the-drop (filled in: the scope in hand)\n  the replaced ones are reachable at their addresses and no longer loaded\nnext: carry on\n"
    );
    apply_plan(&mut f, &plan);

    let job = job_of(
        Job::RecordFindingWithdraw,
        &["u", "the_new_rule"],
        &[("why", Some("settled too early"))],
    );
    let (plan, data, job) = planned(&f, job);
    let stored = put_value(&plan, "u/finding/THE_NEW_RULE").expect("withdrawn in stored form");
    assert!(stored.contains("status: \"withdrawn\"\n"), "{stored}");
    assert!(
        stored.contains("withdrawn_why: \"settled too early\"\n"),
        "{stored}"
    );
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert_eq!(
        out,
        "withdrew THE_NEW_RULE: settled too early\n  given as the_new_rule\n  its address still answers, withdrawn and why\nnext: carry on\n"
    );
}

#[test]
fn finding_ref_written_in_another_spelling_resolves_and_is_stored_in_the_stored_form() {
    let mut f = base_fake();
    f.put(
        "u/finding/THE_PROOF",
        &finding_record("A proof", "stands", "reason: \"R\""),
    );
    f.put(
        "u/finding/OTHER_RULE",
        &finding_record("Other rule", "stands", "reason: \"R\""),
    );
    let job = job_of(
        Job::RecordFindingUpdate,
        &["u", "THE_PROOF"],
        &[
            ("part", Some("refs")),
            ("add", Some("unit#u/finding/other-rule")),
            ("changed", Some("grounded in the other rule")),
        ],
    );
    let (plan, data, job) = planned(&f, job);
    let stored = put_value(&plan, "u/finding/THE_PROOF").expect("finding updated");
    assert!(
        stored.contains("ref: \"unit#u/finding/OTHER_RULE\"\n"),
        "{stored}"
    );
    assert!(!stored.contains("unit#u/finding/other-rule"), "{stored}");
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert!(out.contains("  now: unit#u/finding/OTHER_RULE\n"), "{out}");
}

#[test]
fn reference_writes_resolve_existing_non_rule_stored_finding_names_and_keep_pointers() {
    let mut f = base_fake();
    f.put(
        "u/finding/old-name",
        &finding_record("Legacy statement", "stands", "reason: \"R\""),
    );
    f.put(
        "u/finding/A__B",
        &finding_record("Repeated underscore", "stands", "reason: \"R\""),
    );
    f.put(
        "u/finding/THE_RULE",
        &finding_record(
            "The rule",
            "stands",
            "reason: \"R\"\nref: \"unit#u/finding/old-name\"",
        ),
    );
    let job = job_of(
        Job::RecordNoteAdd,
        &["u"],
        &[
            ("what", Some("References both stored finding names")),
            ("ref", Some("unit#u/finding/old-name")),
            ("ref", Some("unit#u/finding/A__B")),
        ],
    );
    let (plan, _data, _job) = planned(&f, job);
    let stored = put_value(&plan, "u/note/n1").expect("note stored");
    assert!(
        stored.contains("ref: \"unit#u/finding/old-name\"\n"),
        "{stored}"
    );
    assert!(
        stored.contains("ref: \"unit#u/finding/A__B\"\n"),
        "{stored}"
    );
    assert!(!stored.contains("OLD_NAME"), "{stored}");
    assert!(!stored.contains("unit#u/finding/A_B\""), "{stored}");
    apply_plan(&mut f, &plan);

    let job = job_of(
        Job::RecordFindingUpdate,
        &["u", "THE_RULE"],
        &[
            ("part", Some("refs")),
            ("add", Some("unit#u/finding/A__B")),
            (
                "changed",
                Some("grounded in the repeated underscore finding"),
            ),
        ],
    );
    let (plan, _data, _job) = planned(&f, job);
    let stored = put_value(&plan, "u/finding/THE_RULE").expect("finding updated");
    assert!(
        stored.contains("ref: \"unit#u/finding/old-name\"\n"),
        "an existing stored pointer stays as written: {stored}"
    );
    assert!(
        stored.contains("ref: \"unit#u/finding/A__B\"\n"),
        "{stored}"
    );
    assert!(!stored.contains("unit#u/finding/A_B\""), "{stored}");

    f.put(
        "u/wait/w1",
        &wait_record("human", "the ruling", &[], "open", ""),
    );
    let job = job_of(
        Job::RecordWaitArrived,
        &["u", "w1"],
        &[
            ("what", Some("the ruling")),
            ("read-at", Some("unit#u/finding/old-name")),
        ],
    );
    let (plan, data, job) = planned(&f, job);
    let wait_stored = put_value(&plan, "u/wait/w1").expect("wait arrived");
    assert!(
        wait_stored.contains("read_at: \"unit#u/finding/old-name\"\n"),
        "{wait_stored}"
    );
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert!(out.contains("  read at unit#u/finding/old-name\n"), "{out}");
    assert!(!out.contains("unit#u/finding/OLD_NAME"), "{out}");
}

#[test]
fn finding_replaced_display_names_a_resolved_non_rule_stored_key() {
    let mut f = base_fake();
    f.put(
        "u/finding/old-name",
        &finding_record("Legacy statement", "stands", "reason: \"R\""),
    );
    let job = job_of(
        Job::RecordFindingReplace,
        &["u", "the-new-rule"],
        &[
            ("replaces", Some("old:name")),
            ("statement", Some("Replacement statement")),
            ("reason", Some("the ruling refined")),
        ],
    );
    let (plan, data, job) = planned(&f, job);
    let stored = put_value(&plan, "u/finding/THE_NEW_RULE").expect("new finding in stored form");
    assert!(
        stored.contains("statement: \"Replacement statement\"\n"),
        "{stored}"
    );
    let old = put_value(&plan, "u/finding/old-name").expect("old finding replaced");
    assert!(old.contains("status: \"replaced\"\n"), "{old}");
    assert!(
        old.contains("successor: \"unit#u/finding/THE_NEW_RULE\"\n"),
        "{old}"
    );
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert!(
        out.starts_with("settled THE_NEW_RULE, replacing old-name: Replacement statement\n"),
        "{out}"
    );
}

// ---------------------------------------------------------------- finding bad-name text

#[test]
fn finding_bad_name_refusal_on_finding_verbs_pins_the_new_text() {
    let f = base_fake();
    let mut got: Vec<(String, String, Code)> = Vec::new();
    let want = |act: &str| {
        (
            act.to_string(),
            finding_bad_name_line(act),
            ctx_core::contract::ERR_INVALID_ARGUMENT,
        )
    };

    let job = job_of(
        Job::RecordFindingSettle,
        &["u", "!!!"],
        &[("statement", Some("S")), ("reason", Some("R"))],
    );
    let (line, code) = refused(&f, job);
    got.push(("finding settle".to_string(), line, code));

    let job = job_of(
        Job::RecordFindingReplace,
        &["u", "!!!"],
        &[
            ("replaces", Some("OLD_RULE")),
            ("statement", Some("S")),
            ("reason", Some("R")),
        ],
    );
    let (line, code) = refused(&f, job);
    got.push(("finding replace".to_string(), line, code));

    let job = job_of(
        Job::RecordFindingReplace,
        &["u", "NEW_RULE"],
        &[
            ("replaces", Some("!!!")),
            ("statement", Some("S")),
            ("reason", Some("R")),
        ],
    );
    let (line, code) = refused(&f, job);
    got.push(("finding replace".to_string(), line, code));

    let job = job_of(
        Job::RecordFindingUpdate,
        &["u", "!!!"],
        &[
            ("part", Some("statement")),
            ("set", Some("New statement")),
            ("changed", Some("clearer wording")),
        ],
    );
    let (line, code) = refused(&f, job);
    got.push(("finding update".to_string(), line, code));

    let job = job_of(
        Job::RecordFindingUpdate,
        &["u", "!!!"],
        &[("summary", Some("New statement"))],
    );
    let (line, code) = refused(&f, job);
    got.push(("finding update".to_string(), line, code));

    let base = rj(&["u", "!!!"], &[]);
    let acts = vec![
        JoinedAct {
            kind: JoinedKind::FindingUpdate,
            flags: vec![
                RecordFlag {
                    name: b"part".to_vec(),
                    value: Some(b"statement".to_vec()),
                },
                RecordFlag {
                    name: b"set".to_vec(),
                    value: Some(b"New statement".to_vec()),
                },
                RecordFlag {
                    name: b"changed".to_vec(),
                    value: Some(b"clearer wording".to_vec()),
                },
            ],
        },
        JoinedAct {
            kind: JoinedKind::FindingUpdate,
            flags: vec![
                RecordFlag {
                    name: b"part".to_vec(),
                    value: Some(b"reason".to_vec()),
                },
                RecordFlag {
                    name: b"set".to_vec(),
                    value: Some(b"the contract says so".to_vec()),
                },
                RecordFlag {
                    name: b"changed".to_vec(),
                    value: Some(b"clearer reason".to_vec()),
                },
            ],
        },
    ];
    let job = Job::RecordFindingUpdateJoin(JoinedRecordJob { job: base, acts });
    let (line, code) = refused(&f, job);
    got.push(("finding update".to_string(), line, code));

    let job = job_of(
        Job::RecordFindingWithdraw,
        &["u", "!!!"],
        &[("why", Some("settled too early"))],
    );
    let (line, code) = refused(&f, job);
    got.push(("finding withdraw".to_string(), line, code));

    assert_eq!(
        got,
        vec![
            want("finding settle"),
            want("finding replace"),
            want("finding replace"),
            want("finding update"),
            want("finding update"),
            want("finding update"),
            want("finding withdraw"),
        ]
    );
}

#[test]
fn wait_arrived_joined_with_bad_finding_name_pins_the_new_text() {
    let mut f = base_fake();
    f.put(
        "u/wait/w1",
        &wait_record("human", "the ruling", &[], "open", ""),
    );
    let job = job_of(
        Job::RecordWaitArrived,
        &["u", "w1", "!!!"],
        &[("statement", Some("S")), ("reason", Some("R"))],
    );
    let (line, code) = refused(&f, job);
    assert_eq!(line, finding_bad_name_line("finding settle"));
    assert_eq!(code, ctx_core::contract::ERR_INVALID_ARGUMENT);
}

#[test]
fn check_address_ref_bad_finding_segment_pins_each_callers_act_label() {
    let cases: [(&[u8], Function, &str); 10] = [
        (
            ACT_FINDING_SETTLE,
            Function::RecordFindingSettle,
            "finding settle",
        ),
        (
            ACT_FINDING_REPLACE,
            Function::RecordFindingReplace,
            "finding replace",
        ),
        (
            ACT_FINDING_UPDATE,
            Function::RecordFindingUpdate,
            "finding update",
        ),
        (
            ACT_WAIT_ARRIVED,
            Function::RecordWaitArrived,
            "wait arrived",
        ),
        (ACT_WAIT_UPDATE, Function::RecordWaitUpdate, "wait update"),
        (ACT_NOTE_ADD, Function::RecordNoteAdd, "note add"),
        (ACT_SCOPE_BEGIN, Function::RecordScopeBegin, "scope begin"),
        (
            ACT_SCOPE_UPDATE,
            Function::RecordScopeUpdate,
            "scope update",
        ),
        (
            ACT_LANE_DELEGATE,
            Function::RecordLaneDelegate,
            "lane delegate",
        ),
        (ACT_LANE_RECORD, Function::RecordLaneRecord, "lane record"),
    ];
    let mut got: Vec<(String, String, Code)> = Vec::new();
    let want = |label: &str| {
        (
            label.to_string(),
            finding_bad_name_line(label),
            ctx_core::contract::ERR_INVALID_ARGUMENT,
        )
    };
    for (act, function, label) in cases {
        let (line, code) = refused_ref(function, act, "unit#u/finding/!!!");
        got.push((label.to_string(), line, code));
    }
    let (bare_line, bare_code) =
        refused_ref(Function::RecordNoteAdd, ACT_NOTE_ADD, "u/finding/!!!");
    assert_eq!(
        got,
        vec![
            want("finding settle"),
            want("finding replace"),
            want("finding update"),
            want("wait arrived"),
            want("wait update"),
            want("note add"),
            want("scope begin"),
            want("scope update"),
            want("lane delegate"),
            want("lane record"),
        ]
    );
    assert_eq!(bare_line, finding_bad_name_line("note add"));
    assert_eq!(bare_code, ctx_core::contract::ERR_INVALID_ARGUMENT);
}

#[test]
fn reference_write_commands_pin_the_new_finding_bad_name_text() {
    let f = base_fake();
    let mut got: Vec<(String, String, Code)> = Vec::new();
    let want = |act: &str| {
        (
            act.to_string(),
            finding_bad_name_line(act),
            ctx_core::contract::ERR_INVALID_ARGUMENT,
        )
    };

    let job = job_of(
        Job::RecordNoteAdd,
        &["u"],
        &[("what", Some("x")), ("ref", Some("unit#u/finding/!!!"))],
    );
    let (line, code) = refused(&f, job);
    got.push(("note add".to_string(), line, code));

    let job = job_of(
        Job::RecordScopeBegin,
        &["u", "s"],
        &[
            ("objective", Some("Obj")),
            ("ref", Some("unit#u/finding/!!!")),
        ],
    );
    let (line, code) = refused(&f, job);
    got.push(("scope begin".to_string(), line, code));

    let job = job_of(
        Job::RecordScopeUpdate,
        &["u", "find-the-drop"],
        &[
            ("part", Some("refs")),
            ("add", Some("unit#u/finding/!!!")),
            ("changed", Some("grounded in the ruling")),
        ],
    );
    let (line, code) = refused(&f, job);
    got.push(("scope update".to_string(), line, code));

    let mut g = base_fake();
    g.put(
        "u/wait/w1",
        &wait_record("human", "the ruling", &[], "open", ""),
    );
    let job = job_of(
        Job::RecordWaitArrived,
        &["u", "w1"],
        &[
            ("what", Some("the ruling")),
            ("read-at", Some("unit#u/finding/!!!")),
        ],
    );
    let (line, code) = refused(&g, job);
    got.push(("wait arrived".to_string(), line, code));

    let job = job_of(
        Job::RecordWaitUpdate,
        &["u", "w1"],
        &[
            ("part", Some("read_at")),
            ("set", Some("unit#u/finding/!!!")),
            ("changed", Some("points at the ruling")),
        ],
    );
    let (line, code) = refused(&g, job);
    got.push(("wait update".to_string(), line, code));

    let job = job_of(
        Job::RecordFindingSettle,
        &["u", "F"],
        &[
            ("statement", Some("S")),
            ("reason", Some("R")),
            ("ref", Some("unit#u/finding/!!!")),
        ],
    );
    let (line, code) = refused(&f, job);
    got.push(("finding settle".to_string(), line, code));

    let mut h = base_fake();
    h.put(
        "u/finding/THE_RULE",
        &finding_record("The rule", "stands", "reason: \"R\""),
    );
    let job = job_of(
        Job::RecordFindingUpdate,
        &["u", "THE_RULE"],
        &[
            ("part", Some("refs")),
            ("add", Some("unit#u/finding/!!!")),
            ("changed", Some("grounded in the ruling")),
        ],
    );
    let (line, code) = refused(&h, job);
    got.push(("finding update".to_string(), line, code));

    assert_eq!(
        got,
        vec![
            want("note add"),
            want("scope begin"),
            want("scope update"),
            want("wait arrived"),
            want("wait update"),
            want("finding settle"),
            want("finding update"),
        ]
    );
}

// ---------------------------------------------------------------- stamps on family three

#[test]
fn note_add_wait_on_and_finding_settle_stamp_the_unit_and_print_the_gate() {
    let mut f = base_fake();
    f.rhythm(
        "work",
        &[
            ("GATHER", "facts"),
            ("DISCUSS", "talk"),
            ("EXECUTE", "work"),
            ("GUARDS", "checks"),
        ],
    );
    let job = job_of(
        Job::RecordNoteAdd,
        &["u"],
        &[("what", Some("x")), ("rhythm", Some("work 3 EXECUTE"))],
    );
    let (plan, data, job) = planned(&f, job);
    let unit_stored = put_value(&plan, "u").unwrap();
    assert!(
        unit_stored
            .contains("rhythm_stamp ::\n  name: \"work\"\n  step: \"3\"\n  gate: \"EXECUTE\"\n"),
        "{unit_stored}"
    );
    let out = match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
        other => panic!("{other:?}"),
    };
    assert!(out.ends_with("next gate: 4 GUARDS: checks\n"), "{out}");

    let job = job_of(
        Job::RecordNoteAdd,
        &["u"],
        &[("what", Some("x")), ("rhythm", Some("work 9 WRONG"))],
    );
    let (line, code) = refused(&f, job);
    assert_eq!(
        line,
        "refused: note add: the stamp work 9 WRONG names no step of rhythm work; see its gates (ctx rhythm show work)"
    );
    assert_eq!(code, ctx_core::contract::ERR_INVALID_ARGUMENT);

    let job = job_of(
        Job::RecordWaitOn,
        &["u"],
        &[
            ("on", Some("human")),
            ("for", Some("x")),
            ("about", Some("find-the-drop")),
            ("rhythm", Some("work 2 DISCUSS")),
        ],
    );
    let (plan, _, _) = planned(&f, job);
    assert!(put_value(&plan, "u").unwrap().contains("step: \"2\"\n"));
}

// ---------------------------------------------------------------- equal updates, set-only parts, refs

fn equal_update_fixture() -> Fake {
    let mut f = base_fake();
    f.put(
        "u/finding/F",
        &finding_record("A fact", "stands", "reason: \"because\""),
    );
    f.put("u/wait/w1", &wait_record("human", "x", &[], "open", ""));
    f.put(
        "u/note/n1",
        "text: \"a note\"\nabout: \"unit#u/scope/find-the-drop\"\nstatus: \"in_front\"\n",
    );
    f
}

type EqualCase = (
    fn(RecordJob) -> Job,
    &'static [&'static str],
    Flags,
    &'static str,
    &'static str,
    &'static str,
);

#[test]
fn finding_wait_note_equal_update_answers_unchanged() {
    let f = equal_update_fixture();
    let cases: Vec<EqualCase> = vec![
        (
            Job::RecordFindingUpdate,
            &["u", "F"],
            &[
                ("part", Some("statement")),
                ("set", Some("A fact")),
                ("changed", Some("same fact")),
            ],
            "u/finding/F",
            "unit#u/finding/F",
            "statement",
        ),
        (
            Job::RecordFindingUpdate,
            &["u", "F"],
            &[
                ("part", Some("statement")),
                ("replace", Some("A fact")),
                ("with", Some("A fact")),
                ("changed", Some("same fact")),
            ],
            "u/finding/F",
            "unit#u/finding/F",
            "statement",
        ),
        (
            Job::RecordWaitUpdate,
            &["u", "w1"],
            &[
                ("part", Some("for")),
                ("set", Some("x")),
                ("changed", Some("same wait")),
            ],
            "u/wait/w1",
            "unit#u/wait/w1",
            "for",
        ),
        (
            Job::RecordWaitUpdate,
            &["u", "w1"],
            &[
                ("part", Some("for")),
                ("replace", Some("x")),
                ("with", Some("x")),
                ("changed", Some("same wait")),
            ],
            "u/wait/w1",
            "unit#u/wait/w1",
            "for",
        ),
        (
            Job::RecordNoteUpdate,
            &["u", "n1"],
            &[
                ("part", Some("about")),
                ("set", Some("find-the-drop")),
                ("changed", Some("same scope")),
            ],
            "u/note/n1",
            "unit#u/note/n1",
            "about",
        ),
    ];
    for (variant, operands, flags, key, address, part) in cases {
        let before = match part {
            "about" => "find-the-drop",
            "for" => "x",
            _ => "A fact",
        };
        let expected = format!(
            "unchanged {address}, part {part}: nothing changes\n  before: {before}\n  now: {before}\nnext: carry on\n"
        );
        for call in ["first", "later"] {
            let job = job_of(variant, operands, flags);
            let (plan, data, job) = planned(&f, job);
            assert!(
                plan.put(&ctx_core::contract::Key::new(key.as_bytes().to_vec()))
                    .is_none(),
                "{part} {call} lands nothing"
            );
            assert!(trace_values(&plan).is_empty(), "{part} {call} no trace");
            let out = match job.answer(&data, &plan, &Landing::all()) {
                Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
                other => panic!("{other:?}"),
            };
            assert_eq!(out, expected, "{part} {call}");
        }
    }
}

#[test]
fn note_wait_finding_set_only_parts_refuse_add_and_replace_naming_set_alone() {
    let f = equal_update_fixture();
    for part in ["settled_in", "digests"] {
        let expected = format!(
            "refused: finding update: {part} takes --set alone; give one part and one form (--set) with --changed or --wrong"
        );
        for flags in [
            vec![
                ("part", Some(part)),
                ("add", Some("x")),
                ("changed", Some("why")),
            ],
            vec![
                ("part", Some(part)),
                ("replace", Some("a")),
                ("with", Some("b")),
                ("changed", Some("why")),
            ],
        ] {
            let (line, code) = refused(&f, job_of(Job::RecordFindingUpdate, &["u", "F"], &flags));
            assert_eq!(line, expected, "{part}");
            assert_eq!(code, ctx_core::contract::ERR_INVALID_ARGUMENT);
        }
    }
    for part in ["on", "about", "read_at", "finding"] {
        let expected = format!(
            "refused: wait update: {part} takes --set alone; give one part and one form (--set) with --changed or --wrong"
        );
        for flags in [
            vec![
                ("part", Some(part)),
                ("add", Some("x")),
                ("changed", Some("why")),
            ],
            vec![
                ("part", Some(part)),
                ("replace", Some("a")),
                ("with", Some("b")),
                ("changed", Some("why")),
            ],
        ] {
            let (line, code) = refused(&f, job_of(Job::RecordWaitUpdate, &["u", "w1"], &flags));
            assert_eq!(line, expected, "{part}");
            assert_eq!(code, ctx_core::contract::ERR_INVALID_ARGUMENT);
        }
    }
    for flags in [
        vec![
            ("part", Some("about")),
            ("add", Some("find-the-drop")),
            ("changed", Some("why")),
        ],
        vec![
            ("part", Some("about")),
            ("replace", Some("find-the-drop")),
            ("with", Some("find-the-drop")),
            ("changed", Some("why")),
        ],
    ] {
        let (line, code) = refused(&f, job_of(Job::RecordNoteUpdate, &["u", "n1"], &flags));
        assert_eq!(
            line,
            "refused: note update: about takes --set alone; give --part=about with --set and --changed or --wrong"
        );
        assert_eq!(code, ctx_core::contract::ERR_INVALID_ARGUMENT);
    }
}

#[test]
fn finding_refs_add_and_replace_never_duplicate() {
    let mut f = base_fake();
    f.put("u/note/n1", "text: \"one\"\nstatus: \"in_front\"\n");
    f.put("u/note/n2", "text: \"two\"\nstatus: \"in_front\"\n");
    f.put(
        "u/finding/F",
        &finding_record(
            "A fact",
            "stands",
            "reason: \"because\"\nref: \"unit#u/note/n1\"\nref: \"unit#u/note/n2\"",
        ),
    );
    let job = job_of(
        Job::RecordFindingUpdate,
        &["u", "F"],
        &[
            ("part", Some("refs")),
            ("replace", Some("unit#u/note/n2")),
            ("with", Some("unit#u/note/n1")),
            ("changed", Some("one address")),
        ],
    );
    let (plan, data, job) = planned(&f, job);
    let stored = put_value(&plan, "u/finding/F").expect("updated finding");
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
    apply_plan(&mut f, &plan);

    // replace the only address with itself and add an existing address both answer unchanged
    for flags in [
        vec![
            ("part", Some("refs")),
            ("replace", Some("unit#u/note/n1")),
            ("with", Some("unit#u/note/n1")),
            ("changed", Some("same")),
        ],
        vec![
            ("part", Some("refs")),
            ("add", Some("unit#u/note/n1")),
            ("changed", Some("same")),
        ],
    ] {
        let job = job_of(Job::RecordFindingUpdate, &["u", "F"], &flags);
        let (plan, data, job) = planned(&f, job);
        assert!(plan
            .put(&ctx_core::contract::Key::new(b"u/finding/F".to_vec()))
            .is_none());
        let out = match job.answer(&data, &plan, &Landing::all()) {
            Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).unwrap(),
            other => panic!("{other:?}"),
        };
        assert!(
            out.starts_with("unchanged unit#u/finding/F, part refs: nothing changes\n"),
            "{out}"
        );
    }

    // a set list with one address twice keeps it once in first-seen order
    let job = job_of(
        Job::RecordFindingUpdate,
        &["u", "F"],
        &[
            ("part", Some("refs")),
            (
                "set",
                Some("unit#u/note/n2, unit#u/note/n2, unit#u/note/n1"),
            ),
            ("changed", Some("whole list")),
        ],
    );
    let (plan, _, _) = planned(&f, job);
    let stored = put_value(&plan, "u/finding/F").expect("updated finding");
    let first_n2 = stored.find("ref: \"unit#u/note/n2\"").expect("n2");
    let first_n1 = stored.find("ref: \"unit#u/note/n1\"").expect("n1");
    assert!(first_n2 < first_n1, "{stored}");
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
