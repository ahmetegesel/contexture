//! Direct tests of family four: the lane's delegate, record, and report, with exact stored
//! bytes, answer bytes, the dispatch prompt, the parent wait and its arrival, refusals, and the
//! delegate rhythm stamp.

#![cfg(test)]

use std::collections::{HashMap, HashSet};

use ctx_core::contract::{
    AddressOutcome, Answer, Ask, Code, Data, Decision, GroupAnswer, Lacked, Landing, ListAnswer,
    Plan, RefusalKind, RhythmInForce, RhythmStep, Write, ERR_ENTITY_EXISTS, ERR_ENTITY_NOT_FOUND,
    ERR_INVALID_ARGUMENT, ERR_INVALID_TRANSITION,
};
use ctx_core::job::{Caller, Job, RecordFlag, RecordJob};
use ctx_core::unit_records::declarations::unit_declarations;
use ctx_core::unit_records::load::{arrivals, Arrival};
use ctx_core::unit_records::{KeyedRecord, ScopeRec};

const NOW: &str = "2026-12-25T10:00:00.000001Z";
const TODAY: &str = "2026-12-25";
const NOW2: &str = "2026-12-25T10:01:00.000002Z";
const EPOCH_NOW: &str = "1798192800";
const BOUNDARY: &str = "never use /tmp or any path outside the workspace; scratch only under .contexture/tmp/u/w/; a harness permission prompt for a path outside the workspace is the signal to stop and report, never an ask to reach; every raw shell command runs through ctx run <cmd>, or piped through it, and ctx verbs run directly; never leave a background process running when you finish; a command that hangs is stopped, never abandoned; the record only through ctx: your record writes are your lane journal (ctx unit lane record u w) and your report (ctx unit lane report u w), plus only what the write scope adds; a decision within this brief is yours: decide it and journal it; a wall or a decision beyond it is drift: stop and report, never improvise past it";
const BOOT: &str = "read only, before any work: the loader's law layer and both overlays (AGENTS.md, AGENTS.workspace.md, AGENTS.local.md); your lane's load (ctx unit load u --lane=w); your brief (unit#u/lane/w/brief); every REF the brief names, and each scope step whole (ctx unit get <path>, the path everything after unit# in the address); your first lane journal entry is the load receipt: the refs loaded ride as --ref lines on that entry, never one per line inside --what; an unresolved REF is a brief defect: stop and report it";
const JOURNAL: &str = "ctx unit lane record u w --what=\"...\" [--slug=<slug>] [--thread=\"<what it awaits>\"] [--ref=<address>]... at action granularity as things happen: every command whose result is not obvious, every claim, decision point, and drift notice; each --what carries the action, its result, and why the next step follows; an entry awaiting an act outside the lane carries --thread";
const REPORT: &str = "ctx unit lane report u w on standard input, the whole report; a self-sufficient report opens each section at column 0 as <NAME> :: with its text on that line or its body indented two spaces below, and gives every section the brief names; one fixed section is LEFT_ON_DISK :: what the lane left on disk and how big, and what it removed; a section answers at unit#u/lane/w/report/<NAME> (ctx unit get unit#u/lane/w/report/<NAME>); the report and the journal land whatever the outcome; return a short summary only";

const PROMPT: &str = "You are a dispatched subagent working lane w of unit u. Your full brief is the lane's brief: read it first and follow it exactly: ctx unit load u --lane=w (brief: unit#u/lane/w/brief)\nHard rules: never use /tmp or any path outside the workspace; scratch only under .contexture/tmp/u/w/; a harness permission prompt for a path outside the workspace is the signal to stop and report, never an ask to reach. Every raw shell command runs through ctx run <cmd>, or piped through it, and ctx verbs run directly; never leave a background process running when you finish; a command that hangs is stopped, never abandoned. The record only through ctx: your record writes are your lane journal and your report, plus only what the brief's write scope adds.\nReturn a short summary only; the report carries the substance.\n";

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
    fn get(&self, key: &str) -> Option<String> {
        self.keys
            .get(key.as_bytes())
            .map(|b| String::from_utf8(b.clone()).expect("utf8"))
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
                    || match normalized_address(a).strip_prefix(b"unit#") {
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

fn rj_at(now: &str, operands: &[&str], flags: &[(&str, Option<&str>)], stdin: &str) -> RecordJob {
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
        now: now.as_bytes().to_vec(),
        today: TODAY.as_bytes().to_vec(),
        lane: None,
        json: false,
    }
}

fn rj(operands: &[&str], flags: &[(&str, Option<&str>)]) -> RecordJob {
    rj_at(NOW, operands, flags, "")
}

/// The address as the loop's owner get resolves it: an old `unit#<unit>/task/<slug>` path answers
/// the scope record, as `ctx unit get` translates the old task form.
fn normalized_address(a: &[u8]) -> Vec<u8> {
    if let Some(rest) = a.strip_prefix(b"unit#") {
        let mut parts: Vec<&[u8]> = rest.split(|&c| c == b'/').collect();
        if parts.len() == 3 && parts[1] == b"task" {
            parts[1] = b"scope";
        }
        let mut out = b"unit#".to_vec();
        for (i, p) in parts.iter().enumerate() {
            if i > 0 {
                out.push(b'/');
            }
            out.extend_from_slice(p);
        }
        out
    } else {
        a.to_vec()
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

fn write_keys(plan: &Plan) -> Vec<String> {
    let mut out = Vec::new();
    for w in &plan.writes {
        if let Write::PutIf { key, .. } = w {
            out.push(String::from_utf8(key.as_bytes().to_vec()).expect("utf8"));
        }
    }
    out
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

fn answer_out(job: &Job, data: &Data, plan: &Plan) -> String {
    match job.answer(data, plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8(out).expect("utf8"),
        other => panic!("{other:?}"),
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

fn lane_record(brief_body: &str, handed: &str) -> String {
    format!(
        "brief ::\n{brief_body}\nhanded_from: \"{handed}\"\n_born: \"2026-12-25T09:05:00.000005Z\"\n_changed: \"2026-12-25T09:05:00.000005Z\"\n_change: \"not_said\"\n_version: \"1\"\n"
    )
}

fn base_fake() -> Fake {
    let mut f = Fake::new();
    f.put("u", &unit_record("u", "active", ""));
    f.put("u/scope/s", &scope_record("The scope", "in_hand", "unit#u"));
    f
}

fn delegate_flags() -> Vec<(&'static str, Option<&'static str>)> {
    vec![
        ("goal", Some("Check invoice numbering against the ledger")),
        (
            "branch",
            Some(".worktrees/signup-form on branch unit/signup-form at 8dc45b2c"),
        ),
        ("writes", Some("file#web/src/invoice.ts")),
        ("scope", Some("file#web/src/invoice.ts")),
        ("report", Some("CHANGED :: what it carries")),
        ("report", Some("TESTS :: what it carries")),
    ]
}

fn create_lane(fake: &mut Fake, flags: &[(&str, Option<&str>)]) -> (Plan, Data, Job) {
    let job = job_of(Job::RecordLaneDelegate, &["u", "w"], flags);
    let (plan, data, job) = planned(fake, job);
    apply_plan(fake, &plan);
    (plan, data, job)
}

fn lane_w_brief_body(goal: &str) -> String {
    format!(
        "  goal: {goal}\n  branch: .worktrees/signup-form on branch unit/signup-form at 8dc45b2c\n  writes: file#web/src/invoice.ts\n  scope: file#web/src/invoice.ts\n  boundary: {BOUNDARY}\n  boot: {BOOT}\n  journal: {JOURNAL}\n  report: {REPORT}\n  report: CHANGED :: what it carries\n  report: TESTS :: what it carries\n  report: LEFT_ON_DISK :: what the lane left on disk and how big, and what it removed"
    )
}

#[test]
fn delegate_pins_lane_record_wait_answer_and_prompt() {
    let f = base_fake();
    let flags = delegate_flags();
    let job = job_of(Job::RecordLaneDelegate, &["u", "w"], &flags);
    let (plan, data, job) = planned(&f, job);

    let expected_brief = format!(
        "brief ::\n  goal: Check invoice numbering against the ledger\n  branch: .worktrees/signup-form on branch unit/signup-form at 8dc45b2c\n  writes: file#web/src/invoice.ts\n  scope: file#web/src/invoice.ts\n  boundary: {BOUNDARY}\n  boot: {BOOT}\n  journal: {JOURNAL}\n  report: {REPORT}\n  report: CHANGED :: what it carries\n  report: TESTS :: what it carries\n  report: LEFT_ON_DISK :: what the lane left on disk and how big, and what it removed"
    );
    let expected_lane = format!(
        "{expected_brief}\nhanded_from: \"unit#u/scope/s\"\n_born: \"{NOW}\"\n_changed: \"{NOW}\"\n_change: \"not_said\"\n_version: \"1\"\n"
    );
    assert_eq!(
        put_value(&plan, "u/lane/w").expect("lane stored"),
        expected_lane
    );

    let expected_wait = format!(
        "on: \"lane\"\nfor: \"Check invoice numbering against the ledger\"\nabout: \"unit#u/scope/s\"\nstatus: \"open\"\nchild: \"unit#u/lane/w\"\n_born: \"{NOW}\"\n_changed: \"{NOW}\"\n_change: \"not_said\"\n_version: \"1\"\n"
    );
    assert_eq!(
        put_value(&plan, "u/wait/w1").expect("wait stored"),
        expected_wait
    );

    let out = answer_out(&job, &data, &plan);
    let expected_answer = format!(
        "delegated lane w, part of s (filled in: the scope in hand)\n  brief: Check invoice numbering against the ledger\n  its report has the sections: CHANGED, TESTS, LEFT_ON_DISK\n  a wait now stands: w1 on lane w, about s\nnext: the child loads its lane (ctx unit load u --lane=w)\n\n{PROMPT}"
    );
    assert_eq!(out, expected_answer);
    assert!(out.ends_with(PROMPT));
}

#[test]
fn delegate_fills_handed_from_the_unit_when_no_scope_is_in_hand() {
    let mut f = Fake::new();
    f.put("u", &unit_record("u", "active", ""));
    let flags = delegate_flags();
    let job = job_of(Job::RecordLaneDelegate, &["u", "w"], &flags);
    let (plan, data, job) = planned(&f, job);
    let lane = put_value(&plan, "u/lane/w").expect("lane");
    assert!(lane.contains("handed_from: \"unit#u\"\n"));
    let wait = put_value(&plan, "u/wait/w1").expect("wait");
    assert_eq!(
        wait,
        format!("on: \"lane\"\nfor: \"Check invoice numbering against the ledger\"\nstatus: \"open\"\nchild: \"unit#u/lane/w\"\n_born: \"{NOW}\"\n_changed: \"{NOW}\"\n_change: \"not_said\"\n_version: \"1\"\n")
    );
    assert!(!wait.contains("about:"));
    let out = answer_out(&job, &data, &plan);
    assert!(out.starts_with(
        "delegated lane w, part of the unit (filled in: no scope is in hand)\n  brief: Check invoice numbering against the ledger\n  its report has the sections: CHANGED, TESTS, LEFT_ON_DISK\n  a wait now stands: w1 on lane w, about the unit\nnext: the child loads its lane (ctx unit load u --lane=w)\n\n"
    ));
}

#[test]
fn delegate_named_part_of_and_its_refusals() {
    let f = base_fake();
    let mut flags = delegate_flags();
    flags.push(("part-of", Some("unit#u/scope/s")));
    let job = job_of(Job::RecordLaneDelegate, &["u", "w"], &flags);
    let (plan, data, job) = planned(&f, job);
    let lane = put_value(&plan, "u/lane/w").unwrap();
    assert!(lane.contains("handed_from: \"unit#u/scope/s\"\n"));
    let out = answer_out(&job, &data, &plan);
    assert!(out.starts_with(
        "delegated lane w, part of s\n  brief: Check invoice numbering against the ledger\n"
    ));

    let bad = vec![("part-of", Some("unit#u/scope/gone"))]
        .into_iter()
        .chain(delegate_flags())
        .collect::<Vec<_>>();
    let job = job_of(Job::RecordLaneDelegate, &["u", "w"], &bad);
    let (line, code) = refused(&f, job);
    assert_eq!(
        line,
        "refused: lane delegate: unit#u/scope/gone names nothing; a scope address is unit#u/scope/<slug>, with ctx unit load u listing the scopes that exist, or drop the flag (--part-of)"
    );
    assert_eq!(code, ERR_ENTITY_NOT_FOUND);
}

#[test]
fn delegate_refuses_two_scopes_side_by_side() {
    let mut f = base_fake();
    f.put("u/scope/s2", &scope_record("Second", "in_hand", "unit#u"));
    let flags = delegate_flags();
    let job = job_of(Job::RecordLaneDelegate, &["u", "w"], &flags);
    let (line, code) = refused(&f, job);
    assert_eq!(
        line,
        "refused: lane delegate: 2 scopes are in hand side by side (s, s2); name the scope it is part of (--part-of=<scope>)"
    );
    assert_eq!(code, ERR_INVALID_TRANSITION);
}

#[test]
fn delegate_takes_scope_and_old_task_addresses() {
    let mut f = base_fake();
    f.put(
        "u/scope/t",
        &scope_record("Task scope", "waiting", "unit#u"),
    );
    let mut flags = delegate_flags();
    flags.push(("task", Some("unit#u/scope/t")));
    flags.push(("task", Some("unit#u/task/t")));
    let job = job_of(Job::RecordLaneDelegate, &["u", "w"], &flags);
    let (plan, _, _) = planned(&f, job);
    let lane = put_value(&plan, "u/lane/w").unwrap();
    assert!(
        lane.contains("  task: unit#u/scope/t\n  task: unit#u/task/t\n"),
        "{lane}"
    );

    let mut bad = delegate_flags();
    bad.push(("task", Some("unit#u/task/gone")));
    let job = job_of(Job::RecordLaneDelegate, &["u", "w"], &bad);
    let (line, code) = refused(&f, job);
    assert_eq!(
        line,
        "refused: lane delegate: unit#u/task/gone names nothing; a scope address is unit#u/scope/<slug>, with ctx unit load u listing the scopes that exist, or drop the flag (--task)"
    );
    assert_eq!(code, ERR_ENTITY_NOT_FOUND);
}

#[test]
fn alias_fill_flag_turns_side_by_side_into_the_unit_and_says_so() {
    let mut f = base_fake();
    f.put("u/scope/s2", &scope_record("Second", "in_hand", "unit#u"));
    let mut flags = delegate_flags();
    flags.push((
        std::str::from_utf8(ctx_core::unit_records::ALIAS_FILL_UNIT_FLAG).unwrap(),
        None,
    ));
    let job = job_of(Job::RecordLaneDelegate, &["u", "w"], &flags);
    let (plan, data, job) = planned(&f, job);
    let lane = put_value(&plan, "u/lane/w").unwrap();
    assert!(lane.contains("handed_from: \"unit#u\"\n"), "{lane}");
    let out = answer_out(&job, &data, &plan);
    assert!(
        out.starts_with(
            "delegated lane w, part of the unit (filled in: the unit, since two scopes were in hand side by side)\n  brief: Check invoice numbering against the ledger\n"
        ),
        "{out}"
    );
    let wait = put_value(&plan, "u/wait/w1").unwrap();
    assert!(!wait.contains("about:"), "{wait}");
}

#[test]
fn delegate_refuses_missing_flags_bad_report_sections_refs_and_closed_unit() {
    let f = base_fake();
    let job = job_of(
        Job::RecordLaneDelegate,
        &["u", "w"],
        &[
            ("branch", Some("main")),
            ("writes", Some("read only")),
            ("scope", Some("s")),
            ("report", Some("R :: x")),
        ],
    );
    let (line, code) = refused(&f, job);
    assert_eq!(
        line,
        "refused: lane delegate: --goal is required; give the deliverable or decision the lane feeds, and where it stops"
    );
    assert_eq!(code, ERR_INVALID_ARGUMENT);

    let mut flags = delegate_flags();
    flags.push(("report", Some("CHANGED")));
    let job = job_of(Job::RecordLaneDelegate, &["u", "w"], &flags);
    let (line, code) = refused(&f, job);
    assert_eq!(
        line,
        "refused: lane delegate: report section 'CHANGED' is a name alone: a --report value is the section's name, ' :: ', and what it carries; write 'CHANGED :: what it carries' (--report)"
    );
    assert_eq!(code, ERR_INVALID_ARGUMENT);

    let mut flags = delegate_flags();
    flags.push(("report", Some("BAD NAME :: carries")));
    let job = job_of(Job::RecordLaneDelegate, &["u", "w"], &flags);
    let (line, code) = refused(&f, job);
    assert_eq!(
        line,
        "refused: lane delegate: report section 'BAD NAME' is not an addressable name: a letter or digit, then letters, digits, underscore, dash; write 'BAD-NAME :: what it carries' (--report)"
    );
    assert_eq!(code, ERR_INVALID_ARGUMENT);

    let mut flags = delegate_flags();
    flags.push(("ref", Some("unit#u/scope/gone")));
    let job = job_of(Job::RecordLaneDelegate, &["u", "w"], &flags);
    let (line, code) = refused(&f, job);
    assert_eq!(
        line,
        "refused: lane delegate: unit#u/scope/gone names nothing; a scope address is unit#u/scope/<slug>, with ctx unit load u listing the scopes that exist, or drop the flag (--ref)"
    );
    assert_eq!(code, ERR_ENTITY_NOT_FOUND);

    let mut f2 = base_fake();
    f2.put("u", &unit_record("u", "closed", "outcome: \"done\"\n"));
    let flags = delegate_flags();
    let job = job_of(Job::RecordLaneDelegate, &["u", "w"], &flags);
    let (line, code) = refused(&f2, job);
    assert_eq!(
        line,
        "refused: unit u is closed; a write needs it reopened (ctx unit reopen u)"
    );
    assert_eq!(code, ERR_INVALID_TRANSITION);
}

#[test]
fn delegate_replace_unstarted_rewrites_brief_with_trace_and_started_refuses() {
    let mut f = base_fake();
    let flags = delegate_flags();
    create_lane(&mut f, &flags);

    let mut changed = delegate_flags();
    changed[0] = (
        "goal",
        Some("Check invoice numbering against the ledger twice"),
    );
    let mut with_replace = changed.clone();
    with_replace.push(("replace", None));
    let job = job_of(Job::RecordLaneDelegate, &["u", "w"], &with_replace);
    let (plan, data, job) = planned(&f, job);

    let keys = write_keys(&plan);
    assert!(keys.contains(&"u/lane/w".to_string()));
    assert!(keys.iter().any(|k| k.starts_with("_trace/u/lane/w/")));
    assert!(!keys.contains(&"u/wait/w1".to_string()));
    let lane = put_value(&plan, "u/lane/w").unwrap();
    assert!(lane.contains("goal: Check invoice numbering against the ledger twice\n"));
    assert!(lane.contains("_version: \"2\"\n"));
    assert!(lane.contains("handed_from: \"unit#u/scope/s\"\n"));
    let traces = trace_values(&plan);
    assert_eq!(traces.len(), 1);
    assert!(traces[0].contains("goal: Check invoice numbering against the ledger\n"));
    let out = answer_out(&job, &data, &plan);
    assert!(out.starts_with(
        "delegated lane w, part of s\n  brief: Check invoice numbering against the ledger twice\n  its report has the sections: CHANGED, TESTS, LEFT_ON_DISK\n  a wait now stands: w1 on lane w, about s\nnext: the child loads its lane (ctx unit load u --lane=w)\n\n"
    ));
    apply_plan(&mut f, &plan);
    assert_eq!(
        f.get("u/lane/w").unwrap(),
        put_value(&plan, "u/lane/w").unwrap()
    );

    // A started lane refuses --replace.
    let record_job = job_of(
        Job::RecordLaneRecord,
        &["u", "w"],
        &[
            ("what", Some("Read the ledger schema")),
            ("slug", Some("first")),
        ],
    );
    let (jplan, _, _) = planned(&f, record_job);
    apply_plan(&mut f, &jplan);
    let job = job_of(Job::RecordLaneDelegate, &["u", "w"], &with_replace);
    let (line, code) = refused(&f, job);
    assert_eq!(
        line,
        "refused: lane delegate: lane w is started; --replace moves only an unstarted lane, a started lane takes a new lane"
    );
    assert_eq!(code, ERR_INVALID_TRANSITION);

    // Existing without --replace refuses.
    let job = job_of(Job::RecordLaneDelegate, &["u", "w"], &flags);
    let (line, code) = refused(&f, job);
    assert_eq!(
        line,
        "refused: lane delegate: lane w already exists in unit u; pick another name or replace an unstarted lane (--replace)"
    );
    assert_eq!(code, ERR_ENTITY_EXISTS);

    // --replace on a missing lane refuses.
    let mut missing = with_replace.clone();
    missing[0] = ("goal", Some("Another goal"));
    let job = job_of(Job::RecordLaneDelegate, &["u", "gone"], &missing);
    let (line, code) = refused(&f, job);
    assert_eq!(
        line,
        "refused: lane delegate: lane gone names nothing in unit u; check the lane (ctx unit load u)"
    );
    assert_eq!(code, ERR_ENTITY_NOT_FOUND);
}

#[test]
fn lane_record_pins_stored_bytes_slug_minting_and_answer() {
    let mut f = base_fake();
    f.put("u/lane/w", &lane_record("  goal: x", "unit#u/scope/s"));
    let job = job_of(
        Job::RecordLaneRecord,
        &["u", "w"],
        &[
            ("what", Some("Order totals are stored in cents as integers")),
            ("ref", Some("unit#u/scope/s")),
        ],
    );
    let (plan, data, job) = planned(&f, job);
    let key = format!("u/lane/w/journal/{TODAY}-event-{EPOCH_NOW}");
    let expected = format!(
        "what: \"Order totals are stored in cents as integers\"\ndate: \"{TODAY}\"\nref: \"unit#u/scope/s\"\n_born: \"{NOW}\"\n_changed: \"{NOW}\"\n_change: \"not_said\"\n_version: \"1\"\n"
    );
    assert_eq!(put_value(&plan, &key).expect("journal stored"), expected);
    assert!(
        !expected.contains("group:"),
        "a new journal entry carries no group"
    );
    let out = answer_out(&job, &data, &plan);
    assert_eq!(
        out,
        format!(
            "recorded lane w journal entry {TODAY}-event-{EPOCH_NOW}\n  journal address: unit#u/lane/w/journal/{TODAY}-event-{EPOCH_NOW}\nnext: carry on\n"
        )
    );

    // The same epoch again appends the today rule's suffix.
    apply_plan(&mut f, &plan);
    let job = job_of(
        Job::RecordLaneRecord,
        &["u", "w"],
        &[("what", Some("Second event"))],
    );
    let (plan, _, _) = planned(&f, job);
    let key2 = format!("u/lane/w/journal/{TODAY}-event-{EPOCH_NOW}-1");
    assert!(put_value(&plan, &key2).is_some());

    // A given slug with a thread.
    let job = job_of(
        Job::RecordLaneRecord,
        &["u", "w"],
        &[
            ("what", Some("Read the ledger schema")),
            ("slug", Some("read-ledger")),
            ("thread", Some("awaits the parent")),
        ],
    );
    let (plan, data, job) = planned(&f, job);
    let expected = format!(
        "what: \"Read the ledger schema\"\ndate: \"{TODAY}\"\nthread: \"awaits the parent\"\n_born: \"{NOW}\"\n_changed: \"{NOW}\"\n_change: \"not_said\"\n_version: \"1\"\n"
    );
    assert_eq!(
        put_value(&plan, "u/lane/w/journal/read-ledger").unwrap(),
        expected
    );
    assert_eq!(
        answer_out(&job, &data, &plan),
        "recorded lane w journal entry read-ledger\n  journal address: unit#u/lane/w/journal/read-ledger\nnext: carry on\n"
    );
}

#[test]
fn lane_record_refusals() {
    let mut f = base_fake();
    f.put("u/lane/w", &lane_record("  goal: x", "unit#u/scope/s"));

    let job = job_of(Job::RecordLaneRecord, &["u", "w"], &[]);
    let (line, code) = refused(&f, job);
    assert_eq!(
        line,
        "refused: lane record: what was done or seen is required (--what=\"...\")"
    );
    assert_eq!(code, ERR_INVALID_ARGUMENT);

    let job = job_of(
        Job::RecordLaneRecord,
        &["u", "w"],
        &[("what", Some("x")), ("ref", Some("unit#u/scope/gone"))],
    );
    let (line, code) = refused(&f, job);
    assert_eq!(
        line,
        "refused: lane record: unit#u/scope/gone names nothing; a scope address is unit#u/scope/<slug>, with ctx unit load u listing the scopes that exist, or drop the flag (--ref)"
    );
    assert_eq!(code, ERR_ENTITY_NOT_FOUND);

    let job = job_of(
        Job::RecordLaneRecord,
        &["u", "gone"],
        &[("what", Some("x"))],
    );
    let (line, code) = refused(&f, job);
    assert_eq!(
        line,
        "refused: lane record: lane gone names nothing in unit u; check the lane (ctx unit load u)"
    );
    assert_eq!(code, ERR_ENTITY_NOT_FOUND);

    f.put(
        "u/lane/w/journal/taken",
        "what: \"x\"\ndate: \"2026-12-25\"\n_born: \"2026-12-25T09:00:00.000001Z\"\n_changed: \"2026-12-25T09:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n",
    );
    let job = job_of(
        Job::RecordLaneRecord,
        &["u", "w"],
        &[("what", Some("x")), ("slug", Some("taken"))],
    );
    let (line, code) = refused(&f, job);
    assert_eq!(
        line,
        "refused: lane record: journal entry taken already exists in lane w; pick another slug"
    );
    assert_eq!(code, ERR_ENTITY_EXISTS);

    let mut closed = base_fake();
    closed.put("u", &unit_record("u", "closed", "outcome: \"done\"\n"));
    closed.put("u/lane/w", &lane_record("  goal: x", "unit#u/scope/s"));
    let job = job_of(Job::RecordLaneRecord, &["u", "w"], &[("what", Some("x"))]);
    let (line, code) = refused(&closed, job);
    assert_eq!(
        line,
        "refused: unit u is closed; a write needs it reopened (ctx unit reopen u)"
    );
    assert_eq!(code, ERR_INVALID_TRANSITION);
}

fn report_body() -> String {
    "CHANGED ::\n  cmd/export_orders.go, store/orders.go, export_orders_test.go\nTESTS ::\n  make test: 208 passed\nLEFT_ON_DISK ::\n  none; removed none\n".to_string()
}

fn report_job_at(now: &str, body: &str) -> Job {
    Job::RecordLaneReport(rj_at(now, &["u", "w"], &[], body))
}

#[test]
fn lane_scratch_path_is_the_units_folder_with_the_lanes_inside() {
    let boundary = String::from_utf8(ctx_core::wire::unit_text::lane_boundary(b"u", b"w")).unwrap();
    let prompt = String::from_utf8(ctx_core::wire::unit_text::lane_prompt(b"u", b"w")).unwrap();
    assert!(boundary.contains("scratch only under .contexture/tmp/u/w/;"));
    assert!(prompt.contains("scratch only under .contexture/tmp/u/w/;"));
    assert!(!boundary.contains("scratch only under .contexture/tmp/w/;"));
    assert!(!prompt.contains("scratch only under .contexture/tmp/w/;"));
}

#[test]
fn old_lane_brief_keeps_its_old_scratch_path_when_a_report_lands() {
    let mut f = base_fake();
    let old_brief = "  goal: x\n  branch: main\n  writes: read only\n  scope: s\n  boundary: never use /tmp or any path outside the workspace; scratch only under .contexture/tmp/w/; rest\n  boot: b\n  journal: j\n  report: r\n  report: CHANGED :: what it carries\n  report: TESTS :: what it carries";
    f.put("u/lane/w", &lane_record(old_brief, "unit#u/scope/s"));
    let body = "CHANGED :: x\nTESTS :: y\n";
    let job = report_job_at(NOW, body);
    let (plan, data, job) = planned(&f, job);
    let lane = put_value(&plan, "u/lane/w").expect("lane report stored");
    assert!(
        lane.starts_with(&format!(
            "brief ::\n{old_brief}\nreport ::\n  CHANGED ::\n    x\n  TESTS ::\n    y\n"
        )),
        "{lane}"
    );
    assert!(lane.contains("scratch only under .contexture/tmp/w/;"));
    assert!(!lane.contains(".contexture/tmp/u/w/"));
    assert!(lane.contains("handed_from: \"unit#u/scope/s\"\n"));
    assert!(lane.contains("_version: \"2\"\n"));
    let out = answer_out(&job, &data, &plan);
    assert!(out.starts_with("wrote the report of lane w: CHANGED, TESTS ("));
}

#[test]
fn lane_report_requires_fixed_left_on_disk_section_for_new_briefs_only() {
    let mut f = base_fake();
    let flags = delegate_flags();
    let (plan, data, job) = create_lane(&mut f, &flags);
    let lane = put_value(&plan, "u/lane/w").expect("lane");
    assert!(
        lane.contains(
            "  report: LEFT_ON_DISK :: what the lane left on disk and how big, and what it removed\n"
        ),
        "{lane}"
    );
    let out = answer_out(&job, &data, &plan);
    assert!(
        out.contains("  its report has the sections: CHANGED, TESTS, LEFT_ON_DISK\n"),
        "{out}"
    );
    let job = report_job_at(NOW, "CHANGED :: x\nTESTS :: y\n");
    let (line, code) = refused(&f, job);
    assert_eq!(
        line,
        "refused: lane report: the report lacks sections LEFT_ON_DISK; a lane's report carries the sections its brief names (CHANGED, TESTS, LEFT_ON_DISK); write it (ctx unit lane report u w)"
    );
    assert_eq!(code, ERR_INVALID_ARGUMENT);

    let mut old = base_fake();
    let old_brief = "  goal: x\n  branch: main\n  writes: read only\n  scope: s\n  boundary: b\n  boot: b\n  journal: j\n  report: r\n  report: CHANGED :: what it carries\n  report: TESTS :: what it carries";
    old.put("u/lane/w", &lane_record(old_brief, "unit#u/scope/s"));
    let job = report_job_at(NOW, "CHANGED :: x\nTESTS :: y\n");
    let (plan, _, _) = planned(&old, job);
    let lane = put_value(&plan, "u/lane/w").expect("old lane report stored");
    assert!(
        lane.contains("report ::\n  CHANGED ::\n    x\n  TESTS ::\n    y\n"),
        "{lane}"
    );

    let dedup = base_fake();
    let mut flags = delegate_flags();
    flags.push(("report", Some("LEFT_ON_DISK :: my own wording")));
    let job = job_of(Job::RecordLaneDelegate, &["u", "w"], &flags);
    let (plan, data, job) = planned(&dedup, job);
    let lane = put_value(&plan, "u/lane/w").expect("lane");
    assert_eq!(
        lane.matches("  report: LEFT_ON_DISK :: ").count(),
        1,
        "{lane}"
    );
    assert!(
        lane.contains("  report: LEFT_ON_DISK :: my own wording\n"),
        "{lane}"
    );
    let out = answer_out(&job, &data, &plan);
    assert!(
        out.contains("  its report has the sections: CHANGED, TESTS, LEFT_ON_DISK\n"),
        "{out}"
    );
}

#[test]
fn lane_report_stores_parts_lands_parent_wait_and_answers() {
    let mut f = base_fake();
    let flags = delegate_flags();
    create_lane(&mut f, &flags);
    let body = report_body();
    let job = report_job_at(NOW, &body);
    let (plan, data, job) = planned(&f, job);

    let lane = put_value(&plan, "u/lane/w").expect("lane");
    let expected_lane = format!(
        "brief ::\n{}\nreport ::\n  CHANGED ::\n    cmd/export_orders.go, store/orders.go, export_orders_test.go\n  TESTS ::\n    make test: 208 passed\n  LEFT_ON_DISK ::\n    none; removed none\nhanded_from: \"unit#u/scope/s\"\n_born: \"{NOW}\"\n_changed: \"{NOW}\"\n_change: \"not_said\"\n_version: \"2\"\n",
        lane_w_brief_body("Check invoice numbering against the ledger")
    );
    assert_eq!(lane, expected_lane);
    let traces = trace_values(&plan);
    assert_eq!(traces.len(), 2);
    assert!(traces.iter().any(|t| t.contains("brief ::\n")));
    assert!(traces.iter().any(|t| t.contains("status: \"open\"")));

    let wait = put_value(&plan, "u/wait/w1").expect("wait arrived");
    let expected_wait = format!(
        "on: \"lane\"\nfor: \"Check invoice numbering against the ledger\"\nabout: \"unit#u/scope/s\"\nstatus: \"arrived\"\nwhat: \"the report of lane w (CHANGED, TESTS, LEFT_ON_DISK)\"\nread_at: \"unit#u/lane/w/report\"\nchild: \"unit#u/lane/w\"\n_born: \"{NOW}\"\n_changed: \"{NOW}\"\n_change: \"not_said\"\n_version: \"2\"\n"
    );
    assert_eq!(wait, expected_wait);

    let out = answer_out(&job, &data, &plan);
    let expected_out = format!(
        "wrote the report of lane w: CHANGED, TESTS, LEFT_ON_DISK ({} bytes)\n  arrived on the parent's wait w1 on lane w: read at unit#u/lane/w/report\n  shown as new at the parent's load until the parent acts there\nnext: the parent reads the report (ctx unit get unit#u/lane/w/report); to send the lane out again, open a new wait (ctx unit wait on u --on=lane --for=\"...\" --about=s --child=w)\n",
        body.len()
    );
    assert_eq!(out, expected_out);
    apply_plan(&mut f, &plan);

    // Arrival shows at the parent's load until the parent acts in the scope.
    let unit_rec = ctx_core::store_text::parse(&f.keys["u".as_bytes()].clone()).unwrap();
    let scope_bytes = f.keys["u/scope/s".as_bytes()].clone();
    let scope_rec = ctx_core::store_text::parse(&scope_bytes).unwrap();
    let scopes = vec![ScopeRec {
        name: b"s".to_vec(),
        key: b"u/scope/s".to_vec(),
        bytes: scope_bytes.clone(),
        rec: scope_rec,
    }];
    let wait_bytes = f.keys["u/wait/w1".as_bytes()].clone();
    let wait_rec = ctx_core::store_text::parse(&wait_bytes).unwrap();
    let waits: Vec<KeyedRecord> = vec![(b"u/wait/w1".to_vec(), wait_bytes, wait_rec)];
    let shown: Vec<Arrival> = arrivals(b"u", &unit_rec, &scopes, &waits);
    assert_eq!(shown.len(), 1);
    assert_eq!(shown[0].wait_id, b"w1");
    assert_eq!(shown[0].kind.as_slice(), b"lane return");
    assert_eq!(shown[0].on_phrase.as_slice(), b"on lane w");
    assert_eq!(shown[0].read_at.as_slice(), b"unit#u/lane/w/report");

    let mut scope_acted = f.keys["u/scope/s".as_bytes()].clone();
    let acted = String::from_utf8(scope_acted.clone()).unwrap().replace(
        "_changed: \"2026-12-25T09:01:00.000002Z\"",
        "_changed: \"2026-12-25T10:05:00.000000Z\"",
    );
    scope_acted = acted.into_bytes();
    let scope_rec2 = ctx_core::store_text::parse(&scope_acted).unwrap();
    let scopes2 = vec![ScopeRec {
        name: b"s".to_vec(),
        key: b"u/scope/s".to_vec(),
        bytes: scope_acted,
        rec: scope_rec2,
    }];
    assert!(arrivals(b"u", &unit_rec, &scopes2, &waits).is_empty());
}

#[test]
fn lane_report_second_replaces_with_trace_without_reopening_wait() {
    let mut f = base_fake();
    let flags = delegate_flags();
    create_lane(&mut f, &flags);
    let first = report_job_at(NOW, &report_body());
    let (plan, _, _) = planned(&f, first);
    apply_plan(&mut f, &plan);

    let body2 =
        "CHANGED ::\n  cmd/export_orders.go\nTESTS ::\n  make test: 209 passed\nLEFT_ON_DISK ::\n  none; removed none\n".to_string();
    let job2 = report_job_at(NOW2, &body2);
    let (plan2, data2, job2) = planned(&f, job2);
    let keys = write_keys(&plan2);
    assert!(keys.contains(&"u/lane/w".to_string()));
    assert!(!keys.contains(&"u/wait/w1".to_string()));
    let lane2 = put_value(&plan2, "u/lane/w").unwrap();
    assert!(lane2.contains("_version: \"3\"\n"));
    assert!(lane2.contains("make test: 209 passed"));
    let traces = trace_values(&plan2);
    assert_eq!(traces.len(), 1);
    assert!(traces[0].contains("make test: 208 passed"));
    let out = answer_out(&job2, &data2, &plan2);
    assert_eq!(
        out,
        format!(
            "wrote the report of lane w: CHANGED, TESTS, LEFT_ON_DISK ({} bytes)\n  replaced the earlier report, with a trace; the wait is not reopened\nnext: the parent reads the report (ctx unit get unit#u/lane/w/report); to send the lane out again, open a new wait (ctx unit wait on u --on=lane --for=\"...\" --about=s --child=w)\n",
            body2.len()
        )
    );
    // The parent wait stays arrived, untouched by the replacement.
    assert!(f
        .get("u/wait/w1")
        .unwrap()
        .contains("status: \"arrived\"\n"));
}

#[test]
fn lane_report_identical_second_report_answers_unchanged_without_a_trace() {
    let mut f = base_fake();
    let flags = delegate_flags();
    create_lane(&mut f, &flags);
    let body = report_body();
    let first = report_job_at(NOW, &body);
    let (plan, _, _) = planned(&f, first);
    apply_plan(&mut f, &plan);
    let before = f.get("u/lane/w").unwrap();

    let second = report_job_at(NOW2, &body);
    let (plan2, data2, job2) = planned(&f, second);
    assert!(
        write_keys(&plan2).is_empty(),
        "an identical report writes nothing and leaves no trace"
    );
    assert_eq!(
        answer_out(&job2, &data2, &plan2),
        format!(
            "wrote the report of lane w: CHANGED, TESTS, LEFT_ON_DISK ({} bytes)\n  the report is unchanged; no trace is written\nnext: the parent reads the report (ctx unit get unit#u/lane/w/report); to send the lane out again, open a new wait (ctx unit wait on u --on=lane --for=\"...\" --about=s --child=w)\n",
            body.len()
        )
    );
    assert_eq!(f.get("u/lane/w").unwrap(), before);
}

#[test]
fn lane_report_judges_a_repeated_section_by_its_last_head() {
    let mut f = base_fake();
    let flags = delegate_flags();
    create_lane(&mut f, &flags);
    let body = "CHANGED :: first\nCHANGED ::\n  second\nTESTS :: done\nLEFT_ON_DISK :: none\n";
    let job = report_job_at(NOW, body);
    let (plan, data, job) = planned(&f, job);
    let lane = put_value(&plan, "u/lane/w").expect("lane report stored");
    assert_eq!(
        lane,
        format!(
            "brief ::\n{}\nreport ::\n  CHANGED ::\n    second\n  TESTS ::\n    done\n  LEFT_ON_DISK ::\n    none\nhanded_from: \"unit#u/scope/s\"\n_born: \"{NOW}\"\n_changed: \"{NOW}\"\n_change: \"not_said\"\n_version: \"2\"\n",
            lane_w_brief_body("Check invoice numbering against the ledger")
        )
    );
    assert!(!lane.contains("CHANGED ::\n    first"), "{lane}");
    let out = answer_out(&job, &data, &plan);
    assert!(out.starts_with("wrote the report of lane w: CHANGED, TESTS, LEFT_ON_DISK ("));

    // A repeated name whose last head is empty leaves the section unmet.
    let mut f2 = base_fake();
    create_lane(&mut f2, &flags);
    let job = report_job_at(
        NOW,
        "CHANGED :: first\nTESTS :: done\nCHANGED ::\nLEFT_ON_DISK :: none\n",
    );
    let (line, code) = refused(&f2, job);
    assert_eq!(
        line,
        "refused: lane report: the report lacks sections CHANGED; a lane's report carries the sections its brief names (CHANGED, TESTS, LEFT_ON_DISK); write it (ctx unit lane report u w)"
    );
    assert_eq!(code, ERR_INVALID_ARGUMENT);
}

#[test]
fn lane_report_refusals() {
    let mut f = base_fake();
    let flags = delegate_flags();
    create_lane(&mut f, &flags);

    let job = report_job_at(NOW, "");
    let (line, code) = refused(&f, job);
    assert_eq!(code, ERR_INVALID_ARGUMENT);
    assert_eq!(
        line,
        "refused: lane report: the report is empty; write it whole on stdin with ctx unit lane report u w < report.txt, one nonempty NAME :: section for each section the brief names (ctx unit get unit#u/lane/w/brief lists them)"
    );
    let job = report_job_at(NOW, "  \n\t\n");
    let (line, code) = refused(&f, job);
    assert_eq!(code, ERR_INVALID_ARGUMENT);
    assert_eq!(
        line,
        "refused: lane report: the report is empty; write it whole on stdin with ctx unit lane report u w < report.txt, one nonempty NAME :: section for each section the brief names (ctx unit get unit#u/lane/w/brief lists them)"
    );

    let job = report_job_at(NOW, "CHANGED :: x\nLEFT_ON_DISK :: none\n");
    let (line, code) = refused(&f, job);
    assert_eq!(
        line,
        "refused: lane report: the report lacks sections TESTS; a lane's report carries the sections its brief names (CHANGED, TESTS, LEFT_ON_DISK); write it (ctx unit lane report u w)"
    );
    assert_eq!(code, ERR_INVALID_ARGUMENT);

    let job = report_job_at(NOW, "CHANGED :: x\nTESTS ::   \nLEFT_ON_DISK :: none\n");
    let (line, code) = refused(&f, job);
    assert_eq!(
        line,
        "refused: lane report: the report lacks sections TESTS; a lane's report carries the sections its brief names (CHANGED, TESTS, LEFT_ON_DISK); write it (ctx unit lane report u w)"
    );
    assert_eq!(code, ERR_INVALID_ARGUMENT);

    let job = Job::RecordLaneReport(rj_at(NOW, &["u", "gone"], &[], "X :: y\n"));
    let (line, code) = refused(&f, job);
    assert_eq!(
        line,
        "refused: lane report: lane gone names nothing in unit u; check the lane (ctx unit load u)"
    );
    assert_eq!(code, ERR_ENTITY_NOT_FOUND);

    let mut closed = Fake::new();
    closed.put("u", &unit_record("u", "closed", "outcome: \"done\"\n"));
    let flags = delegate_flags();
    // Seed a started lane record directly so the closed refusal is what answers.
    closed.put("u/lane/w", &lane_record("  goal: x", "unit#u/scope/s"));
    let job = report_job_at(NOW, "X :: y\n");
    let (line, code) = refused(&closed, job);
    assert_eq!(
        line,
        "refused: unit u is closed; a write needs it reopened (ctx unit reopen u)"
    );
    assert_eq!(code, ERR_INVALID_TRANSITION);
    let _ = flags;
}

#[test]
fn delegate_rhythm_stamps_the_unit_and_adds_the_gate_line() {
    let mut f = base_fake();
    f.rhythm("work", &[("EXECUTE", "do the work"), ("GUARDS", "check")]);
    let mut flags = delegate_flags();
    flags.push(("rhythm", Some("work 1 EXECUTE")));
    let job = job_of(Job::RecordLaneDelegate, &["u", "w"], &flags);
    let (plan, data, job) = planned(&f, job);
    let lane = put_value(&plan, "u/lane/w").unwrap();
    assert!(lane.contains("  writes: file#web/src/invoice.ts\n  rhythm: work 1 EXECUTE\n  scope:"));
    let unit = put_value(&plan, "u").expect("unit stamped");
    assert!(
        unit.contains("rhythm_stamp ::\n  name: \"work\"\n  step: \"1\"\n  gate: \"EXECUTE\"\n")
    );
    assert!(unit.contains("_version: \"2\"\n"));
    let utraces = trace_values(&plan);
    assert_eq!(utraces.len(), 1);
    assert!(utraces[0].contains("record: \"unit#u\""));
    let out = answer_out(&job, &data, &plan);
    assert!(out.contains(
        "next: the child loads its lane (ctx unit load u --lane=w)\nnext gate: 2 GUARDS: check\n\nYou are a dispatched subagent"
    ));

    let mut bad = delegate_flags();
    bad.push(("rhythm", Some("ghost 1 EXECUTE")));
    let job = job_of(Job::RecordLaneDelegate, &["u", "w"], &bad);
    let (line, code) = refused(&f, job);
    assert_eq!(
        line,
        "refused: lane delegate: ghost names no rhythm; see the rhythms (ctx rhythm list)"
    );
    assert_eq!(code, ERR_ENTITY_NOT_FOUND);

    let mut bad = delegate_flags();
    bad.push(("rhythm", Some("work 3 EXECUTE")));
    let job = job_of(Job::RecordLaneDelegate, &["u", "w"], &bad);
    let (line, code) = refused(&f, job);
    assert_eq!(
        line,
        "refused: lane delegate: the stamp work 3 EXECUTE names no step of rhythm work; see its gates (ctx rhythm show work)"
    );
    assert_eq!(code, ERR_INVALID_ARGUMENT);
}

#[test]
fn lane_report_accepts_inline_text_and_family_sections() {
    let mut f = base_fake();
    let mut flags = delegate_flags();
    flags.pop();
    flags.push(("report", Some("SCENARIO_N :: each scenario")));
    create_lane(&mut f, &flags);
    let body = "CHANGED :: cmd/export_orders.go\nSCENARIO_1 :: first scenario\nSCENARIO_2 ::\n  second scenario\nLEFT_ON_DISK :: none\n";
    let job = report_job_at(NOW, body);
    let (plan, data, job) = planned(&f, job);
    let lane = put_value(&plan, "u/lane/w").unwrap();
    assert!(lane.contains(
        "  CHANGED ::\n    cmd/export_orders.go\n  SCENARIO_1 ::\n    first scenario\n  SCENARIO_2 ::\n    second scenario\n  LEFT_ON_DISK ::\n    none\n"
    ));
    let out = answer_out(&job, &data, &plan);
    assert!(out.starts_with(
        "wrote the report of lane w: CHANGED, SCENARIO_1, SCENARIO_2, LEFT_ON_DISK ("
    ));
    // A family is met when one member section carries text; an empty family names the brief's name.
    let job = report_job_at(NOW, "CHANGED :: x\nSCENARIO_1 ::\n");
    let (line, code) = refused(&f, job);
    assert_eq!(
        line,
        "refused: lane report: the report lacks sections SCENARIO_N, LEFT_ON_DISK; a lane's report carries the sections its brief names (CHANGED, SCENARIO_N, LEFT_ON_DISK); write it (ctx unit lane report u w)"
    );
    assert_eq!(code, ERR_INVALID_ARGUMENT);
}

#[test]
fn lane_report_accepts_sections_beyond_brief_and_keeps_preamble_under_report() {
    // A section the brief does not name is stored as written, after the brief's sections.
    let mut f = base_fake();
    let flags = delegate_flags();
    create_lane(&mut f, &flags);
    let body = "CHANGED :: x\nTESTS :: y\nSEVERITY :: high\nLEFT_ON_DISK :: none\n";
    let job = report_job_at(NOW, body);
    let (plan, data, job) = planned(&f, job);
    let lane = put_value(&plan, "u/lane/w").unwrap();
    assert!(lane
        .contains("report ::\n  CHANGED ::\n    x\n  TESTS ::\n    y\n  SEVERITY ::\n    high\n  LEFT_ON_DISK ::\n    none\n"));
    let out = answer_out(&job, &data, &plan);
    assert!(out.starts_with("wrote the report of lane w: CHANGED, TESTS, SEVERITY, LEFT_ON_DISK ("));

    // A first line that is no section head is kept in a leading REPORT part and the report lands.
    let mut f = base_fake();
    create_lane(&mut f, &flags);
    let job = report_job_at(
        NOW,
        "## not a head\nCHANGED :: x\nTESTS :: y\nLEFT_ON_DISK :: none\n",
    );
    let (plan, data, job) = planned(&f, job);
    let lane = put_value(&plan, "u/lane/w").unwrap();
    assert!(lane.contains(
        "report ::\n  REPORT ::\n    ## not a head\n  CHANGED ::\n    x\n  TESTS ::\n    y\n  LEFT_ON_DISK ::\n    none\n"
    ));
    let out = answer_out(&job, &data, &plan);
    assert!(out.starts_with("wrote the report of lane w: REPORT, CHANGED, TESTS, LEFT_ON_DISK ("));

    // A preamble before a section named REPORT is kept under BODY so both parts stand.
    let mut f = base_fake();
    create_lane(&mut f, &flags);
    let job = report_job_at(
        NOW,
        "note before\nREPORT :: body\nCHANGED :: x\nTESTS :: y\nLEFT_ON_DISK :: none\n",
    );
    let (plan, _, _) = planned(&f, job);
    let lane = put_value(&plan, "u/lane/w").unwrap();
    assert!(lane.contains(
        "report ::\n  BODY ::\n    note before\n  REPORT ::\n    body\n  CHANGED ::\n    x\n  TESTS ::\n    y\n  LEFT_ON_DISK ::\n    none\n"
    ));

    // A body with no section head at all is kept whole under REPORT when the brief names no section.
    let mut f = base_fake();
    f.put(
        "u/lane/w",
        &lane_record("  goal: x\n  branch: b\n  writes: w", "unit#u/scope/s"),
    );
    let job = report_job_at(NOW, "a plain report\nsecond line\n");
    let (plan, data, job) = planned(&f, job);
    let lane = put_value(&plan, "u/lane/w").unwrap();
    assert!(lane.contains("report ::\n  REPORT ::\n    a plain report\n    second line\n"));
    let out = answer_out(&job, &data, &plan);
    assert!(out.starts_with("wrote the report of lane w: REPORT ("));
}
