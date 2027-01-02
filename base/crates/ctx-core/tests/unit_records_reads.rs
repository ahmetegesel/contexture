//! Direct tests of family three reads: get, history, refers, events, search, and check over the
//! unit namespace's records, with the pinned answer and refusal lines, the old path alias,
//! multiple addresses in one command, removed answers, history order, refers refusal, events
//! kinds, search labels and removed never found, and check breaks.

#![cfg(test)]

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use ctx_core::contract::{
    AddressOutcome, Answer, Ask, Code, Data, Decision, GroupAnswer, Lacked, Landing, ListAnswer,
    RefusalKind,
};
use ctx_core::job::{Caller, Job, RecordFlag, RecordJob};
use ctx_core::record_write::mechanical::Change;
use ctx_core::record_write::trace::{build_removal_record, build_trace, TraceSpec};
use ctx_core::store_text::{Field, Record};
use ctx_core::unit_records::declarations::unit_declarations;
use ctx_core::unit_records::reads::{finding_list_json, finding_list_text, store_history_lines};

const NOW: &str = "2026-12-25T10:00:00.000001Z";

type Flags = &'static [(&'static str, Option<&'static str>)];

struct Fake {
    keys: HashMap<Vec<u8>, Vec<u8>>,
    seen: HashSet<Vec<u8>>,
    asked_groups: RefCell<Vec<Vec<Vec<u8>>>>,
}

impl Fake {
    fn new() -> Fake {
        let mut f = Fake {
            keys: HashMap::new(),
            seen: HashSet::new(),
            asked_groups: RefCell::new(Vec::new()),
        };
        for d in unit_declarations(NOW.as_bytes()) {
            f.keys.insert(d.key().expect("key"), d.emit());
        }
        f
    }
    fn put(&mut self, key: &str, value: &[u8]) {
        self.keys.insert(key.as_bytes().to_vec(), value.to_vec());
    }
    fn record(&mut self, key: &str, rec: &Record) {
        self.put(key, &rec.emit(&[]));
    }
    fn answer(&self, lack: &Lacked) -> Ask {
        match lack {
            Lacked::Group { keys } => {
                self.asked_groups
                    .borrow_mut()
                    .push(keys.iter().map(|k| k.as_bytes().to_vec()).collect());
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
                    .filter(|k| k.starts_with(prefix.as_bytes()))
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
                    || self.keys.contains_key(a)
                    || self
                        .keys
                        .contains_key(a.strip_prefix(b"unit#").unwrap_or(a));
                Ask::Address {
                    address: address.clone(),
                    answer: Ok(if seen {
                        AddressOutcome::Seen
                    } else {
                        AddressOutcome::Missing
                    }),
                }
            }
            other => panic!("unsupported lack {other:?}"),
        }
    }
}

fn rj(operands: &[&str], flags: Flags) -> RecordJob {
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
        today: b"2026-12-25".to_vec(),
        lane: None,
        json: false,
    }
}

fn job_of(variant: fn(RecordJob) -> Job, operands: &[&str], flags: Flags) -> (Job, RecordJob) {
    let j = rj(operands, flags);
    (variant(j.clone()), j)
}

fn run(fake: &Fake, job: &Job) -> (Decision, Data) {
    let mut data = Data::new();
    loop {
        match job.decide(&data) {
            Decision::Lacked(lack) => data.add(fake.answer(&lack)),
            d => return (d, data),
        }
    }
}

fn fetched_keys(fake: &Fake) -> Vec<String> {
    fake.asked_groups
        .borrow()
        .iter()
        .flatten()
        .map(|k| String::from_utf8_lossy(k).into_owned())
        .collect()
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

fn refused(fake: &Fake, job: &Job) -> (String, Code) {
    let (d, _) = run(fake, job);
    match d {
        Decision::Refused(r) => (refusal_line(&r), r.code),
        other => panic!("expected refusal, got {other:?}"),
    }
}

fn text_answer(fake: &Fake, job: &Job) -> String {
    let (d, data) = run(fake, job);
    let plan = match d {
        Decision::Planned(p) => p,
        other => panic!("expected planned, got {other:?}"),
    };
    match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, err, .. }) => {
            assert!(err.is_empty());
            String::from_utf8_lossy(&out).to_string()
        }
        other => panic!("expected record answer, got {other:?}"),
    }
}

fn answer_err(fake: &Fake, job: &Job) -> String {
    let (d, data) = run(fake, job);
    let plan = match d {
        Decision::Planned(p) => p,
        other => panic!("expected planned, got {other:?}"),
    };
    match job.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, err, .. }) => {
            assert!(out.is_empty(), "break answer writes stderr only");
            String::from_utf8_lossy(&err).to_string()
        }
        other => panic!("expected record answer, got {other:?}"),
    }
}

fn line_field(name: &str, values: &[&str]) -> Field {
    Field::line(
        name.as_bytes(),
        values.iter().map(|v| v.as_bytes().to_vec()).collect(),
    )
}

fn block_field(name: &str, body: &str) -> Field {
    Field::block(name.as_bytes(), body.as_bytes().to_vec())
}

fn mech(fields: &mut Vec<Field>, born: Option<&str>, version: u64) {
    if let Some(b) = born {
        fields.push(line_field("_born", &[b]));
        fields.push(line_field("_changed", &[b]));
    }
    fields.push(line_field("_change", &["not_said"]));
    fields.push(line_field("_version", &[&version.to_string()]));
}

fn record(fields: Vec<Field>, born: Option<&str>, version: u64) -> Record {
    let mut out = fields;
    mech(&mut out, born, version);
    Record { fields: out }
}

#[expect(
    clippy::too_many_arguments,
    reason = "the test builder names each trace field once"
)]
fn trace_bytes(
    module: &str,
    record_name: &str,
    version: u64,
    at: &str,
    change: Change,
    why: Option<&str>,
    part: Option<&str>,
    old_bytes: &[u8],
) -> Vec<u8> {
    build_trace(&TraceSpec {
        module: module.as_bytes(),
        record_name: record_name.as_bytes(),
        version,
        at: at.as_bytes(),
        change,
        why: why.map(str::as_bytes),
        part: part.map(str::as_bytes),
        caller: None,
        unit: None,
        scope: None,
        old_bytes,
    })
}

// ---------------------------------------------------------------- get

#[test]
fn get_pins_the_finding_shape_and_hides_mechanical_fields() {
    let mut f = Fake::new();
    let unit = record(
        vec![
            line_field("title", &["Invoice numbers"]),
            line_field("objective", &["Give invoices numbers"]),
            line_field("status", &["active"]),
        ],
        Some("2026-12-15T09:00:00.000001Z"),
        1,
    );
    f.record("invoice-numbers", &unit);
    let scope = record(
        vec![
            line_field("objective", &["Settle numbering"]),
            line_field("status", &["in_hand"]),
            line_field("part_of", &["unit#invoice-numbers"]),
        ],
        Some("2026-12-15T09:01:00.000002Z"),
        1,
    );
    f.record("invoice-numbers/scope/numbering-scheme", &scope);
    let f1 = record(
        vec![
            line_field(
                "statement",
                &["An invoice takes its number when it is sent, as YEAR/NNNN, the counter restarting at 1 each January"],
            ),
            line_field("reason", &["the human: the bank import reads a slash; the timing is unchanged"]),
            line_field("settled_in", &["unit#invoice-numbers/scope/numbering-scheme"]),
            line_field("status", &["stands"]),
        ],
        Some("2026-12-15T10:16:00.000003Z"),
        1,
    );
    f.record("invoice-numbers/finding/INVOICE_NUMBER", &f1);
    let f2 = record(
        vec![
            line_field("statement", &["The counter is read and raised under a row lock in the database"]),
            line_field("reason", &["two invoices sent at the same moment could take the same number"]),
            line_field("withdrawn_why", &["settled too early: Ledgerly writes through one SQLite connection, so two sends cannot interleave"]),
            line_field("settled_in", &["unit#invoice-numbers/scope/numbering-scheme"]),
            line_field("status", &["withdrawn"]),
        ],
        Some("2026-12-15T10:18:00.000004Z"),
        2,
    );
    f.record("invoice-numbers/finding/COUNTER_LOCK", &f2);
    let (job, _) = job_of(
        Job::RecordGet,
        &[
            "unit#invoice-numbers/finding/INVOICE_NUMBER",
            "unit#invoice-numbers/finding/COUNTER_LOCK",
        ],
        &[],
    );
    let out = text_answer(&f, &job);
    assert_eq!(
        out,
        "unit#invoice-numbers/finding/INVOICE_NUMBER: An invoice takes its number when it is sent, as YEAR/NNNN, the counter restarting at 1 each January\n  status: stands\n  why: the human: the bank import reads a slash; the timing is unchanged\n  settled in: numbering-scheme\nunit#invoice-numbers/finding/COUNTER_LOCK: The counter is read and raised under a row lock in the database\n  status: withdrawn: settled too early: Ledgerly writes through one SQLite connection, so two sends cannot interleave\n  why: two invoices sent at the same moment could take the same number\n  settled in: numbering-scheme\n"
    );
    assert!(!out.contains("_born"));
    assert!(!out.contains("_version"));
}

#[test]
fn get_accepts_the_old_path_form_translates_task_and_answers_json() {
    let mut f = Fake::new();
    f.record(
        "u",
        &record(
            vec![
                line_field("objective", &["A unit"]),
                line_field("status", &["active"]),
            ],
            Some("2026-12-25T09:00:00.000001Z"),
            1,
        ),
    );
    f.record(
        "u/scope/s",
        &record(
            vec![
                line_field("objective", &["Do the thing"]),
                line_field("status", &["in_hand"]),
                line_field("part_of", &["unit#u"]),
                block_field("plan", "[ ] first\n[x] second"),
            ],
            Some("2026-12-25T09:01:00.000002Z"),
            1,
        ),
    );
    f.record(
        "u/note/n1",
        &record(
            vec![
                block_field("text", "A note said"),
                line_field("status", &["in_front"]),
                line_field("about", &["unit#u/scope/s"]),
            ],
            Some("2026-12-25T09:02:00.000003Z"),
            1,
        ),
    );
    let (job, _) = job_of(Job::RecordGet, &["u/task/s", "u/note/n1"], &[]);
    let out = text_answer(&f, &job);
    assert!(out.starts_with("unit#u/scope/s: Do the thing\n"));
    assert!(out.contains("unit#u/note/n1: A note said\n"));
    assert!(out.contains("  plan:\n    [ ] first\n    [x] second\n"));

    let (jjob, _) = job_of(Job::RecordGet, &["u/task/s"], &[]);
    let (d, data) = run(&f, &jjob);
    let plan = match d {
        Decision::Planned(p) => p,
        other => panic!("expected planned, got {other:?}"),
    };
    let mut job2 = jjob.clone();
    if let Job::RecordGet(j) = &mut job2 {
        j.json = true;
    }
    let out = match job2.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8_lossy(&out).to_string(),
        other => panic!("expected record answer, got {other:?}"),
    };
    assert!(
        out.starts_with("{\"address\":\"unit#u/scope/s\",\"container\":\"scope\",\"name\":\"s\"")
    );
    assert!(out.contains(
        "\"plan\":[{\"text\":\"first\",\"ticked\":false},{\"text\":\"second\",\"ticked\":true}]"
    ));
    assert!(out.contains(
        "\"_born\":\"2026-12-25T09:01:00.000002Z\",\"_changed\":\"2026-12-25T09:01:00.000002Z\",\"_change\":\"not_said\",\"_version\":\"1\""
    ));
}

#[test]
fn get_prints_a_findings_details_block_whole_and_json_carries_it() {
    let mut f = Fake::new();
    f.record(
        "u",
        &record(
            vec![
                line_field("objective", &["A unit"]),
                line_field("status", &["active"]),
            ],
            Some("2026-12-25T09:00:00.000001Z"),
            1,
        ),
    );
    f.record(
        "u/finding/F",
        &record(
            vec![
                line_field("statement", &["A fact"]),
                line_field("status", &["stands"]),
                block_field(
                    "details",
                    "the contract's clause 4 says 26 days\n25 was a misread of the 2025 draft",
                ),
            ],
            Some("2026-12-25T09:01:00.000002Z"),
            1,
        ),
    );
    let (job, _) = job_of(Job::RecordGet, &["unit#u/finding/F"], &[]);
    assert_eq!(
        text_answer(&f, &job),
        "unit#u/finding/F: A fact\n  status: stands\n  settled in: no scope\n  details:\n    the contract's clause 4 says 26 days\n    25 was a misread of the 2025 draft\n"
    );
    let (d, data) = run(&f, &job);
    let plan = match d {
        Decision::Planned(p) => p,
        other => panic!("expected planned, got {other:?}"),
    };
    let mut job2 = job.clone();
    if let Job::RecordGet(j) = &mut job2 {
        j.json = true;
    }
    let out = match job2.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8_lossy(&out).to_string(),
        other => panic!("expected record answer, got {other:?}"),
    };
    assert!(
        out.contains(
            "\"details\":\"the contract's clause 4 says 26 days\\n25 was a misread of the 2025 draft\""
        ),
        "{out}"
    );
}

#[test]
fn get_reaches_a_finding_by_another_spelling_and_answers_the_stored_address() {
    let mut f = Fake::new();
    f.record(
        "u",
        &record(
            vec![
                line_field("objective", &["A unit"]),
                line_field("status", &["active"]),
            ],
            Some("2026-12-25T09:00:00.000001Z"),
            1,
        ),
    );
    f.record(
        "u/finding/MY_FINDING",
        &record(
            vec![
                line_field("statement", &["A fact"]),
                line_field("status", &["stands"]),
            ],
            Some("2026-12-25T09:01:00.000002Z"),
            1,
        ),
    );
    let (job, _) = job_of(Job::RecordGet, &["unit#u/finding/my-finding"], &[]);
    assert_eq!(
        text_answer(&f, &job),
        "unit#u/finding/MY_FINDING: A fact\n  status: stands\n  settled in: no scope\n"
    );
}

#[test]
fn search_reads_a_findings_details_and_rows_are_the_finding() {
    let mut f = Fake::new();
    f.record(
        "u",
        &record(
            vec![
                line_field("objective", &["A unit"]),
                line_field("status", &["active"]),
            ],
            Some("2026-12-25T09:00:00.000001Z"),
            1,
        ),
    );
    f.record(
        "u/finding/F",
        &record(
            vec![
                line_field("statement", &["A fact"]),
                line_field("status", &["stands"]),
                block_field("details", "the quorum rule needs two readers"),
            ],
            Some("2026-12-25T09:01:00.000002Z"),
            1,
        ),
    );
    let (job, _) = job_of(Job::RecordSearch, &["quorum"], &[("unit", Some("u"))]);
    assert_eq!(
        text_answer(&f, &job),
        "search u for 'quorum':\n  unit#u/finding/F [stands]: the quorum rule needs two readers\n"
    );
}

#[test]
fn history_shows_a_details_change_with_its_part_and_before_body() {
    let mut f = Fake::new();
    let current = record(
        vec![
            line_field("statement", &["A fact"]),
            line_field("status", &["stands"]),
            block_field("details", "the contract's clause 4 says 26 days"),
        ],
        Some("2026-12-10T09:00:00.000001Z"),
        2,
    );
    f.record("team-handbook/finding/HOLIDAY_DAYS", &current);
    let old = record(
        vec![
            line_field("statement", &["A fact"]),
            line_field("status", &["stands"]),
            block_field("details", "the contract's clause 4 said 25 days"),
        ],
        Some("2026-12-10T09:00:00.000001Z"),
        1,
    )
    .emit(&[]);
    f.put(
        "_trace/team-handbook/finding/HOLIDAY_DAYS/1",
        &trace_bytes(
            "unit",
            "team-handbook/finding/HOLIDAY_DAYS",
            1,
            "2026-12-17T14:40:00.000000Z",
            Change::Changed,
            Some("the contract's clause 4 says 26 days"),
            Some("details"),
            &old,
        ),
    );
    let (job, _) = job_of(
        Job::RecordHistory,
        &["unit#team-handbook/finding/HOLIDAY_DAYS"],
        &[],
    );
    assert_eq!(
        text_answer(&f, &job),
        "history of unit#team-handbook/finding/HOLIDAY_DAYS\n  2026-12-17 14:40 UTC part details, changed: the contract's clause 4 says 26 days; before: the contract's clause 4 said 25 days\n"
    );
}

#[test]
fn history_prints_old_details_body_for_set_add_and_replace() {
    let mut f = Fake::new();
    let current = record(
        vec![
            line_field("statement", &["A fact"]),
            line_field("status", &["stands"]),
            block_field("details", "alpha gamma plus"),
        ],
        Some("2026-12-10T09:00:00.000001Z"),
        4,
    );
    f.record("team-handbook/finding/HOLIDAY_DAYS", &current);
    let old1 = record(
        vec![
            line_field("statement", &["A fact"]),
            line_field("status", &["stands"]),
            block_field("details", "alpha beta"),
        ],
        Some("2026-12-10T09:00:00.000001Z"),
        1,
    )
    .emit(&[]);
    let old2 = record(
        vec![
            line_field("statement", &["A fact"]),
            line_field("status", &["stands"]),
            block_field("details", "alpha gamma"),
        ],
        Some("2026-12-10T09:00:00.000001Z"),
        2,
    )
    .emit(&[]);
    let old3 = record(
        vec![
            line_field("statement", &["A fact"]),
            line_field("status", &["stands"]),
            block_field("details", "alpha gamma before"),
        ],
        Some("2026-12-10T09:00:00.000001Z"),
        3,
    )
    .emit(&[]);
    f.put(
        "_trace/team-handbook/finding/HOLIDAY_DAYS/1",
        &trace_bytes(
            "unit",
            "team-handbook/finding/HOLIDAY_DAYS",
            1,
            "2026-12-17T14:40:00.000000Z",
            Change::Changed,
            Some("set the details"),
            Some("details"),
            &old1,
        ),
    );
    f.put(
        "_trace/team-handbook/finding/HOLIDAY_DAYS/2",
        &trace_bytes(
            "unit",
            "team-handbook/finding/HOLIDAY_DAYS",
            2,
            "2026-12-17T14:41:00.000000Z",
            Change::Changed,
            Some("replaced a stretch"),
            Some("details (exact stretch)"),
            &old2,
        ),
    );
    f.put(
        "_trace/team-handbook/finding/HOLIDAY_DAYS/3",
        &trace_bytes(
            "unit",
            "team-handbook/finding/HOLIDAY_DAYS",
            3,
            "2026-12-17T14:42:00.000000Z",
            Change::Changed,
            Some("added text at the end"),
            Some("details (text added at the end)"),
            &old3,
        ),
    );
    let (job, _) = job_of(
        Job::RecordHistory,
        &["unit#team-handbook/finding/HOLIDAY_DAYS"],
        &[],
    );
    let out = text_answer(&f, &job);
    assert_eq!(
        out,
        "history of unit#team-handbook/finding/HOLIDAY_DAYS\n  2026-12-17 14:40 UTC part details, changed: set the details; before: alpha beta\n  2026-12-17 14:41 UTC part details (exact stretch), changed: replaced a stretch; before: alpha gamma\n  2026-12-17 14:42 UTC part details (text added at the end), changed: added text at the end; before: alpha gamma before\n"
    );
}

#[test]
fn get_prints_a_scopes_description_and_details_whole() {
    let mut f = Fake::new();
    f.record(
        "u",
        &record(
            vec![
                line_field("objective", &["A unit"]),
                line_field("status", &["active"]),
            ],
            Some("2026-12-25T09:00:00.000001Z"),
            1,
        ),
    );
    f.record(
        "u/scope/s",
        &record(
            vec![
                line_field("objective", &["Extend signup validation"]),
                line_field("status", &["in_hand"]),
                line_field("part_of", &["unit#u"]),
                line_field("title", &["s"]),
                line_field("description", &["the context and the reach of the scope"]),
                line_field("details", &["the specification and how it lands"]),
            ],
            Some("2026-12-25T09:01:00.000002Z"),
            1,
        ),
    );
    let (job, _) = job_of(Job::RecordGet, &["unit#u/scope/s"], &[]);
    let out = text_answer(&f, &job);
    assert_eq!(
        out,
        "unit#u/scope/s: Extend signup validation\n  status: in_hand\n  part of: unit#u\n  title: s\n  description: the context and the reach of the scope\n  details: the specification and how it lands\n"
    );
}

#[test]
fn get_reads_a_lane_its_brief_report_section_and_journal_entry() {
    let mut f = Fake::new();
    f.record(
        "u",
        &record(
            vec![
                line_field("objective", &["A unit"]),
                line_field("status", &["active"]),
            ],
            Some("2026-12-25T09:00:00.000001Z"),
            1,
        ),
    );
    f.record(
        "u/lane/l1",
        &record(
            vec![
                block_field(
                    "brief",
                    "goal: Check invoice numbering\nbranch: main\nreport: VERDICT :: what it carries\nreport: FINDINGS :: what it carries\nboundary: stay inside",
                ),
                block_field("report", "VERDICT ::\n  done: matched\nFINDINGS ::\n  none"),
                line_field("handed_from", &["unit#u/scope/s"]),
            ],
            Some("2026-12-25T09:40:00.000020Z"),
            2,
        ),
    );
    f.record(
        "u/lane/l1/journal/e1",
        &record(
            vec![
                line_field("what", &["Read the ledger schema"]),
                line_field("date", &["2026-12-25"]),
            ],
            Some("2026-12-25T09:41:00.000021Z"),
            1,
        ),
    );
    for (path, needle) in [
        (
            "unit#u/lane/l1",
            "unit#u/lane/l1: Check invoice numbering\n  brief:\n    goal: Check invoice numbering\n",
        ),
        ("unit#u/lane/l1/brief", "unit#u/lane/l1/brief: Check invoice numbering\n  goal: Check invoice numbering\n"),
        ("unit#u/lane/l1/report/VERDICT", "unit#u/lane/l1/report/VERDICT: done: matched\n  VERDICT:\n    done: matched\n"),
        ("unit#u/lane/l1/journal/e1", "unit#u/lane/l1/journal/e1: Read the ledger schema\n  date: 2026-12-25\n"),
    ] {
        let (job, _) = job_of(Job::RecordGet, &[path], &[]);
        let out = text_answer(&f, &job);
        assert!(out.contains(needle), "{path}: {out}");
    }
    let (job, _) = job_of(Job::RecordGet, &["unit#u/lane/l1"], &[]);
    let out = text_answer(&f, &job);
    assert!(out.contains("unit#u/lane/l1/journal/e1: Read the ledger schema\n"));
    let (oldjob, _) = job_of(Job::RecordGet, &["u/lane/l1/recipe"], &[]);
    let old = text_answer(&f, &oldjob);
    assert!(old.starts_with("unit#u/lane/l1/brief: Check invoice numbering\n"));
}

#[test]
fn old_report_head_sections_resolve_before_and_after_strict_sections_and_absent_refuses() {
    let mut f = Fake::new();
    f.record(
        "u",
        &record(
            vec![
                line_field("objective", &["A unit"]),
                line_field("status", &["active"]),
            ],
            Some("2026-12-25T09:00:00.000001Z"),
            1,
        ),
    );
    f.record(
        "u/lane/l1",
        &record(
            vec![
                block_field(
                    "report",
                    "REPORT ::\n  @orientation\n    STATUS: COMPLETE\n  \n  @claim coverage extra\n    EVIDENCE: \"mapped\"",
                ),
                line_field("handed_from", &["unit#u"]),
            ],
            Some("2026-12-25T09:40:00.000020Z"),
            2,
        ),
    );
    f.record(
        "u/lane/l2",
        &record(
            vec![
                block_field(
                    "report",
                    "REPORT ::\n  @before\n    before body\nVERDICT ::\n  done\n  verdict body\n  @after\n  after body",
                ),
                line_field("handed_from", &["unit#u"]),
            ],
            Some("2026-12-25T09:41:00.000021Z"),
            2,
        ),
    );
    let body = |path: &str| {
        let (job, _) = job_of(Job::RecordGet, &[path], &[]);
        text_answer(&f, &job)
    };
    let orientation = body("unit#u/lane/l1/report/orientation");
    assert_eq!(
        orientation,
        "unit#u/lane/l1/report/orientation: @orientation\n  orientation:\n    @orientation\n      STATUS: COMPLETE\n    \n"
    );
    let coverage = body("unit#u/lane/l1/report/coverage");
    assert_eq!(
        coverage,
        "unit#u/lane/l1/report/coverage: @claim coverage extra\n  coverage:\n    @claim coverage extra\n      EVIDENCE: \"mapped\"\n"
    );
    let before = body("unit#u/lane/l2/report/before");
    assert_eq!(
        before,
        "unit#u/lane/l2/report/before: @before\n  before:\n    @before\n      before body\n"
    );
    let after = body("unit#u/lane/l2/report/after");
    assert_eq!(
        after,
        "unit#u/lane/l2/report/after: @after\n  after:\n    @after\n    after body\n"
    );
    let strict = body("unit#u/lane/l2/report/VERDICT");
    assert_eq!(
        strict,
        "unit#u/lane/l2/report/VERDICT: done\n  VERDICT:\n    done\n    verdict body\n    @after\n    after body\n"
    );
    for path in [
        "unit#u/lane/l1/report/ABSENT",
        "unit#u/lane/l2/report/ABSENT",
    ] {
        let lane = if path.contains("/l1/") { "l1" } else { "l2" };
        let (job, _) = job_of(Job::RecordGet, &[path], &[]);
        let (line, code) = refused(&f, &job);
        assert_eq!(
            line,
            format!(
                "refused: get: {path} names nothing; a lane report section address is unit#u/lane/{lane}/report/<SECTION>, a head the written report holds, and ctx unit get unit#u/lane/{lane} shows the brief, journal, and the report's sections (ctx unit lane report u {lane} writes the report)"
            )
        );
        assert_eq!(code.as_bytes(), b"ERR_ENTITY_NOT_FOUND");
    }
}

#[test]
fn old_unit_prefixed_task_and_lane_recipe_addresses_answer_canonical() {
    let mut f = Fake::new();
    f.record(
        "u",
        &record(
            vec![
                line_field("objective", &["A unit"]),
                line_field("status", &["active"]),
            ],
            Some("2026-12-25T09:00:00.000001Z"),
            1,
        ),
    );
    f.record(
        "u/scope/t1",
        &record(
            vec![
                line_field("objective", &["A scope"]),
                line_field("status", &["in_hand"]),
                line_field("part_of", &["unit#u"]),
                line_field("title", &["t1"]),
            ],
            Some("2026-12-25T09:01:00.000002Z"),
            1,
        ),
    );
    f.record(
        "u/lane/l1",
        &record(
            vec![
                block_field(
                    "brief",
                    "goal: Check invoice numbering\nbranch: main\nreport: VERDICT :: what it carries",
                ),
                line_field("handed_from", &["unit#u/scope/t1"]),
            ],
            Some("2026-12-25T09:02:00.000003Z"),
            1,
        ),
    );
    f.record(
        "u/note/n1",
        &record(
            vec![
                block_field("text", "Grounded in the scope"),
                line_field("status", &["in_front"]),
                line_field("ref", &["unit#u/scope/t1", "unit#u/lane/l1/brief"]),
            ],
            Some("2026-12-25T09:03:00.000004Z"),
            1,
        ),
    );
    let (job, _) = job_of(Job::RecordGet, &["unit#u/task/t1"], &[]);
    let out = text_answer(&f, &job);
    assert!(out.starts_with("unit#u/scope/t1: A scope\n"), "{out}");
    let (job, _) = job_of(Job::RecordGet, &["unit#u/lane/l1/recipe"], &[]);
    let out = text_answer(&f, &job);
    assert!(
        out.starts_with("unit#u/lane/l1/brief: Check invoice numbering\n"),
        "{out}"
    );
    let (job, _) = job_of(Job::RecordHistory, &["unit#u/task/t1"], &[]);
    assert_eq!(text_answer(&f, &job), "history of unit#u/scope/t1\n");
    let (job, _) = job_of(Job::RecordHistory, &["unit#u/lane/l1/recipe"], &[]);
    assert_eq!(text_answer(&f, &job), "history of unit#u/lane/l1/brief\n");
    let (job, _) = job_of(Job::RecordRefers, &["unit#u/task/t1"], &[]);
    assert_eq!(
        text_answer(&f, &job),
        "what refers to unit#u/scope/t1:\n  unit#u/lane/l1\n  unit#u/note/n1\n"
    );
    let (job, _) = job_of(Job::RecordRefers, &["unit#u/lane/l1/recipe"], &[]);
    assert_eq!(
        text_answer(&f, &job),
        "what refers to unit#u/lane/l1/brief:\n  unit#u/note/n1\n"
    );
}

#[test]
fn old_lane_recipe_section_addresses_render_their_brief_key_or_refuse() {
    let mut f = Fake::new();
    f.record(
        "u",
        &record(
            vec![
                line_field("objective", &["A unit"]),
                line_field("status", &["active"]),
            ],
            Some("2026-12-25T09:00:00.000001Z"),
            1,
        ),
    );
    f.record(
        "u/lane/l1",
        &record(
            vec![
                block_field(
                    "brief",
                    "goal: Check invoice numbering\nbranch: main\nwrites: base/crates/ctx-core/src/unit_records/reads.rs\ntask: fix colon addresses\ndecision: apply one rule on the read side\nref: unit#u/scope/t1\nscope: Step one\nscope: Step two\nfact: A fact\nsubstrate: worktree on branch\nboundary: stay inside the workspace\nreport: VERDICT :: what it carries\nreport: FINDINGS :: what it carries",
                ),
                line_field("handed_from", &["unit#u"]),
            ],
            Some("2026-12-25T09:02:00.000003Z"),
            1,
        ),
    );
    let cases = [
        (
            "unit#u/lane/l1/recipe/GOAL",
            "unit#u/lane/l1/brief: Check invoice numbering\n  goal: Check invoice numbering\n",
        ),
        (
            "unit#u/lane/l1/recipe/BRANCH",
            "unit#u/lane/l1/brief: main\n  branch: main\n",
        ),
        (
            "unit#u/lane/l1/recipe/WRITES",
            "unit#u/lane/l1/brief: base/crates/ctx-core/src/unit_records/reads.rs\n  writes: base/crates/ctx-core/src/unit_records/reads.rs\n",
        ),
        (
            "unit#u/lane/l1/recipe/TASKS",
            "unit#u/lane/l1/brief: fix colon addresses\n  task: fix colon addresses\n",
        ),
        (
            "unit#u/lane/l1/recipe/DECISIONS",
            "unit#u/lane/l1/brief: apply one rule on the read side\n  decision: apply one rule on the read side\n",
        ),
        (
            "unit#u/lane/l1/recipe/REFS",
            "unit#u/lane/l1/brief: unit#u/scope/t1\n  ref: unit#u/scope/t1\n",
        ),
        (
            "unit#u/lane/l1/recipe/SCOPE",
            "unit#u/lane/l1/brief: Step one\n  scope: Step one\n  scope: Step two\n",
        ),
        (
            "unit#u/lane/l1/recipe/FACTS",
            "unit#u/lane/l1/brief: A fact\n  fact: A fact\n",
        ),
        (
            "unit#u/lane/l1/recipe/SUBSTRATE",
            "unit#u/lane/l1/brief: worktree on branch\n  substrate: worktree on branch\n",
        ),
        (
            "unit#u/lane/l1/recipe/BOUNDARY",
            "unit#u/lane/l1/brief: stay inside the workspace\n  boundary: stay inside the workspace\n",
        ),
        (
            "unit#u/lane/l1/recipe/REPORT",
            "unit#u/lane/l1/brief: VERDICT :: what it carries\n  report: VERDICT :: what it carries\n  report: FINDINGS :: what it carries\n",
        ),
        (
            "u/lane/l1/recipe/GOAL",
            "unit#u/lane/l1/brief: Check invoice numbering\n  goal: Check invoice numbering\n",
        ),
    ];
    for (path, want) in cases {
        let (job, _) = job_of(Job::RecordGet, &[path], &[]);
        assert_eq!(text_answer(&f, &job), want, "{path}");
    }
    let (job, _) = job_of(Job::RecordGet, &["unit#u/lane/l1/recipe"], &[]);
    let whole = text_answer(&f, &job);
    assert!(whole.starts_with("unit#u/lane/l1/brief: Check invoice numbering\n"));
    assert!(whole.contains("  scope: Step one\n  scope: Step two\n"));
    assert!(whole.contains("  report: FINDINGS :: what it carries\n"));
    let (job, _) = job_of(Job::RecordHistory, &["unit#u/lane/l1/recipe/GOAL"], &[]);
    assert_eq!(text_answer(&f, &job), "history of unit#u/lane/l1/brief\n");
    for path in [
        "unit#u/lane/l1/recipe/BOOT",
        "unit#u/lane/l1/recipe/JOURNAL",
        "unit#u/lane/l1/recipe/VERDICT",
        "unit#u/lane/l1/recipe/NO_SUCH_SECTION",
    ] {
        let (job, _) = job_of(Job::RecordGet, &[path], &[]);
        let (line, code) = refused(&f, &job);
        assert_eq!(
            line,
            format!("refused: get: {path} names nothing; check the address")
        );
        assert_eq!(code.as_bytes(), b"ERR_ENTITY_NOT_FOUND");
    }
    // A mapped section the brief never carried names nothing too.
    f.record(
        "u/lane/l2",
        &record(
            vec![
                block_field("brief", "goal: Only a goal"),
                line_field("handed_from", &["unit#u"]),
            ],
            Some("2026-12-25T09:03:00.000004Z"),
            1,
        ),
    );
    let (job, _) = job_of(Job::RecordGet, &["unit#u/lane/l2/recipe/BOUNDARY"], &[]);
    let (line, code) = refused(&f, &job);
    assert_eq!(
        line,
        "refused: get: unit#u/lane/l2/recipe/BOUNDARY names nothing; check the address"
    );
    assert_eq!(code.as_bytes(), b"ERR_ENTITY_NOT_FOUND");
}

#[test]
fn colon_timestamp_lane_journal_asks_normalize_to_the_renamed_record() {
    let mut f = Fake::new();
    f.record(
        "u",
        &record(
            vec![
                line_field("objective", &["A unit"]),
                line_field("status", &["active"]),
            ],
            Some("2026-12-25T09:00:00.000001Z"),
            1,
        ),
    );
    f.record(
        "u/lane/l1",
        &record(
            vec![
                block_field("brief", "goal: Check invoice numbering"),
                line_field("handed_from", &["unit#u"]),
            ],
            Some("2026-12-25T09:01:00.000002Z"),
            1,
        ),
    );
    f.record(
        "u/lane/l1/journal/2026-09-10T00-31-30-03-00",
        &record(
            vec![
                line_field("what", &["the boot line"]),
                line_field("date", &["2026-09-10"]),
            ],
            Some("2026-09-10T00:31:30.000000Z"),
            1,
        ),
    );
    f.record(
        "u/finding/NAME-ONE",
        &record(
            vec![
                line_field("statement", &["A fact"]),
                line_field("status", &["stands"]),
            ],
            Some("2026-12-25T09:02:00.000003Z"),
            1,
        ),
    );
    f.record(
        "u/note/n1",
        &record(
            vec![
                block_field("text", "Refers to the old colon address"),
                line_field("status", &["in_front"]),
                line_field("ref", &["unit#u/lane/l1/journal/2026-09-10T00:31:30+03:00"]),
            ],
            Some("2026-12-25T09:03:00.000004Z"),
            1,
        ),
    );
    let old = "unit#u/lane/l1/journal/2026-09-10T00:31:30+03:00";
    let renamed = "unit#u/lane/l1/journal/2026-09-10T00-31-30-03-00";
    let (job, _) = job_of(Job::RecordGet, &[old], &[]);
    let out = text_answer(&f, &job);
    assert!(
        out.starts_with(&format!("{renamed}: the boot line\n")),
        "{out}"
    );
    assert!(out.contains("  date: 2026-09-10\n"), "{out}");
    let (job, _) = job_of(Job::RecordHistory, &[old], &[]);
    assert_eq!(text_answer(&f, &job), format!("history of {renamed}\n"));
    let (job, _) = job_of(Job::RecordRefers, &[old], &[]);
    assert_eq!(
        text_answer(&f, &job),
        format!("what refers to {renamed}:\n  unit#u/note/n1\n")
    );
    // Every asked name goes through the same one renaming rule, not the lane journal slug alone.
    let (job, _) = job_of(Job::RecordGet, &["unit#u/finding/NAME:ONE"], &[]);
    let out = text_answer(&f, &job);
    assert!(
        out.starts_with("unit#u/finding/NAME-ONE: A fact\n"),
        "{out}"
    );
}

#[test]
fn opaque_lane_journal_old_dated_address_answers_as_its_current_name() {
    let mut f = Fake::new();
    f.record(
        "u/lane/l1/journal/opaque-431217b2fe38",
        &record(
            vec![
                line_field("what", &["orphan block line one"]),
                block_field("original", "orphan block line one\norphan block line two"),
            ],
            None,
            1,
        ),
    );
    let old = "unit#u/lane/l1/journal/1970-01-01-opaque-431217b2fe38";
    let current = "unit#u/lane/l1/journal/opaque-431217b2fe38";
    let (job, _) = job_of(Job::RecordGet, &[old], &[]);
    let out = text_answer(&f, &job);
    assert!(
        out.starts_with(&format!("{current}: orphan block line one\n")),
        "{out}"
    );
    assert!(out.contains("orphan block line two"), "{out}");
    let (job, _) = job_of(Job::RecordHistory, &[old], &[]);
    assert_eq!(text_answer(&f, &job), format!("history of {current}\n"));
}

#[test]
fn get_answers_removed_and_why_and_unit_things_standing() {
    let mut f = Fake::new();
    f.record(
        "u",
        &record(
            vec![
                line_field("objective", &["A unit"]),
                line_field("status", &["active"]),
            ],
            Some("2026-12-25T09:00:00.000001Z"),
            1,
        ),
    );
    f.put(
        "_trace/u/note/n9/removed",
        b"removed: \"true\"\nwhy: \"the memo was let go\"\nat: \"2026-12-25T09:40:03.120544Z\"\n",
    );
    let (job, _) = job_of(Job::RecordGet, &["unit#u/note/n9"], &[]);
    let out = text_answer(&f, &job);
    assert_eq!(
        out,
        "unit#u/note/n9: removed\n  why: the memo was let go\n  at: 2026-12-25T09:40:03.120544Z\n"
    );

    f.record(
        "u/note/n1",
        &record(
            vec![
                block_field("text", "A note"),
                line_field("status", &["let_go"]),
                line_field("left_why", &["let go: asked and answered"]),
            ],
            Some("2026-12-25T09:02:00.000002Z"),
            2,
        ),
    );
    f.record(
        "u/scope/s",
        &record(
            vec![
                line_field("objective", &["A scope"]),
                line_field("status", &["dropped"]),
                line_field("dropped_why", &["not needed"]),
                line_field("part_of", &["unit#u"]),
            ],
            Some("2026-12-25T09:03:00.000003Z"),
            2,
        ),
    );
    let (job, _) = job_of(Job::RecordGet, &["unit#u/note/n1", "unit#u/scope/s"], &[]);
    let out = text_answer(&f, &job);
    assert!(out.contains(
        "unit#u/note/n1: A note\n  status: let_go\n  left why: let go: asked and answered\n"
    ));
    assert!(out.contains("unit#u/scope/s: A scope\n  status: dropped\n  dropped why: not needed\n  part of: unit#u\n"));
}

#[test]
fn get_refuses_an_address_that_names_nothing_with_the_pinned_line() {
    let f = Fake::new();
    let (job, _) = job_of(Job::RecordGet, &["unit#u/note/n404"], &[]);
    let (line, code) = refused(&f, &job);
    assert_eq!(
        line,
        "refused: get: unit#u/note/n404 names nothing; a note address is unit#u/note/<id>, with ctx unit load u listing the notes in front with their ids"
    );
    assert_eq!(code.as_bytes(), b"ERR_ENTITY_NOT_FOUND");
}

#[test]
fn get_renders_not_said_as_plain_words_in_text_and_json() {
    let mut f = Fake::new();
    f.record(
        "u",
        &record(
            vec![
                line_field("objective", &["A unit"]),
                line_field("status", &["active"]),
            ],
            Some("2026-12-25T09:00:00.000001Z"),
            1,
        ),
    );
    f.record(
        "u/finding/SILENT",
        &record(
            vec![
                line_field("statement", &["A silent finding"]),
                line_field("reason", &["not_said"]),
                line_field("settled_in", &["unit#u"]),
                line_field("status", &["stands"]),
            ],
            Some("2026-12-25T09:01:00.000002Z"),
            1,
        ),
    );
    f.record(
        "u/finding/GONE",
        &record(
            vec![
                line_field("statement", &["A withdrawn finding"]),
                line_field("reason", &["not_said"]),
                line_field("withdrawn_why", &["not_said"]),
                line_field("settled_in", &["unit#u"]),
                line_field("status", &["withdrawn"]),
            ],
            Some("2026-12-25T09:02:00.000003Z"),
            1,
        ),
    );
    let (job, _) = job_of(
        Job::RecordGet,
        &["unit#u/finding/SILENT", "unit#u/finding/GONE"],
        &[],
    );
    let out = text_answer(&f, &job);
    assert!(out.contains("  why: not said\n"), "{out}");
    assert!(out.contains("  status: withdrawn: not said\n"), "{out}");
    assert!(!out.contains("not_said"), "{out}");

    let (jjob, _) = job_of(
        Job::RecordGet,
        &["unit#u/finding/SILENT", "unit#u/finding/GONE"],
        &[],
    );
    let (d, data) = run(&f, &jjob);
    let plan = match d {
        Decision::Planned(p) => p,
        other => panic!("expected planned, got {other:?}"),
    };
    let mut job2 = jjob.clone();
    if let Job::RecordGet(j) = &mut job2 {
        j.json = true;
    }
    let json = match job2.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8_lossy(&out).to_string(),
        other => panic!("expected record answer, got {other:?}"),
    };
    assert!(json.contains("\"reason\":\"not said\""), "{json}");
    assert!(json.contains("\"withdrawn_why\":\"not said\""), "{json}");
    assert!(!json.contains("\"reason\":\"not_said\""), "{json}");
    assert!(!json.contains("\"withdrawn_why\":\"not_said\""), "{json}");
}

// ---------------------------------------------------------------- history

#[test]
fn history_names_part_status_on_a_status_move_for_every_kind() {
    let mut f = Fake::new();
    f.record(
        "u",
        &record(
            vec![
                line_field("objective", &["A unit"]),
                line_field("status", &["active"]),
            ],
            Some("2026-12-25T09:00:00.000001Z"),
            1,
        ),
    );
    let scope_now = record(
        vec![
            line_field("objective", &["Do the thing"]),
            line_field("status", &["in_hand"]),
            line_field("part_of", &["unit#u"]),
        ],
        Some("2026-12-25T09:01:00.000002Z"),
        2,
    );
    f.record("u/scope/s", &scope_now);
    let scope_old = record(
        vec![
            line_field("objective", &["Do the thing"]),
            line_field("status", &["waiting"]),
            line_field("part_of", &["unit#u"]),
        ],
        Some("2026-12-25T09:01:00.000002Z"),
        1,
    )
    .emit(&[]);
    f.put(
        "_trace/u/scope/s/1",
        &trace_bytes(
            "unit",
            "u/scope/s",
            1,
            "2026-12-25T09:05:00.000000Z",
            Change::NotSaid,
            None,
            None,
            &scope_old,
        ),
    );
    let (job, _) = job_of(Job::RecordHistory, &["unit#u/scope/s"], &[]);
    let out = text_answer(&f, &job);
    assert!(
        out.contains("part status, not said; before: waiting"),
        "{out}"
    );

    let finding_now = record(
        vec![
            line_field("statement", &["A finding"]),
            line_field("status", &["withdrawn"]),
            line_field("withdrawn_why", &["settled too early"]),
        ],
        Some("2026-12-25T09:02:00.000003Z"),
        2,
    );
    f.record("u/finding/F", &finding_now);
    let finding_old = record(
        vec![
            line_field("statement", &["A finding"]),
            line_field("status", &["stands"]),
        ],
        Some("2026-12-25T09:02:00.000003Z"),
        1,
    )
    .emit(&[]);
    f.put(
        "_trace/u/finding/F/1",
        &trace_bytes(
            "unit",
            "u/finding/F",
            1,
            "2026-12-25T09:06:00.000000Z",
            Change::NotSaid,
            Some("settled too early"),
            None,
            &finding_old,
        ),
    );
    let (job, _) = job_of(Job::RecordHistory, &["unit#u/finding/F"], &[]);
    let out = text_answer(&f, &job);
    assert!(
        out.contains("part status, withdrawn: settled too early; before: stands"),
        "{out}"
    );
}

#[test]
fn history_prints_traces_in_time_order_with_part_change_and_before() {
    let mut f = Fake::new();
    let current = record(
        vec![
            line_field(
                "statement",
                &["Each person has 25 days of paid leave a year"],
            ),
            line_field("status", &["stands"]),
        ],
        Some("2026-12-10T09:00:00.000001Z"),
        3,
    );
    f.record("team-handbook/finding/HOLIDAY_DAYS", &current);
    let old1 = record(
        vec![
            line_field(
                "statement",
                &["Each person has 25 days of paid leave a year"],
            ),
            line_field("status", &["stands"]),
        ],
        Some("2026-12-10T09:00:00.000001Z"),
        1,
    )
    .emit(&[]);
    let old2 = record(
        vec![
            line_field(
                "statement",
                &["Each person has 26 days of paid leave a year"],
            ),
            line_field("status", &["stands"]),
        ],
        Some("2026-12-10T09:00:00.000001Z"),
        2,
    )
    .emit(&[]);
    f.put(
        "_trace/team-handbook/finding/HOLIDAY_DAYS/1",
        &trace_bytes(
            "unit",
            "team-handbook/finding/HOLIDAY_DAYS",
            1,
            "2026-12-17T14:40:00.000000Z",
            Change::Wrong,
            Some("the contract says 26 days; 25 was misread"),
            Some("statement"),
            &old1,
        ),
    );
    f.put(
        "_trace/team-handbook/finding/HOLIDAY_DAYS/2",
        &trace_bytes(
            "unit",
            "team-handbook/finding/HOLIDAY_DAYS",
            2,
            "2026-12-17T14:42:00.000000Z",
            Change::Wrong,
            Some("the earlier correction read the draft contract; the signed contract says 25"),
            Some("statement"),
            &old2,
        ),
    );
    let (job, _) = job_of(
        Job::RecordHistory,
        &["unit#team-handbook/finding/HOLIDAY_DAYS"],
        &[],
    );
    let out = text_answer(&f, &job);
    assert_eq!(
        out,
        "history of unit#team-handbook/finding/HOLIDAY_DAYS\n  2026-12-17 14:40 UTC part statement, it was wrong: the contract says 26 days; 25 was misread; before: Each person has 25 days of paid leave a year\n  2026-12-17 14:42 UTC part statement, it was wrong: the earlier correction read the draft contract; the signed contract says 25; before: Each person has 26 days of paid leave a year\n"
    );
}

#[test]
fn history_refuses_names_nothing_with_the_pinned_line() {
    let f = Fake::new();
    let (job, _) = job_of(Job::RecordHistory, &["unit#u/finding/NOPE"], &[]);
    let (line, code) = refused(&f, &job);
    assert_eq!(
        line,
        "refused: history: unit#u/finding/NOPE names nothing; check the address"
    );
    assert_eq!(code.as_bytes(), b"ERR_ENTITY_NOT_FOUND");
}

#[test]
fn history_reaches_a_finding_by_another_spelling_and_answers_the_stored_address() {
    let mut f = Fake::new();
    let current = record(
        vec![
            line_field("statement", &["The new statement"]),
            line_field("status", &["stands"]),
        ],
        Some("2026-12-10T09:00:00.000001Z"),
        2,
    );
    f.record("team-handbook/finding/HOLIDAY_DAYS", &current);
    let old = record(
        vec![
            line_field("statement", &["A fact"]),
            line_field("status", &["stands"]),
        ],
        Some("2026-12-10T09:00:00.000001Z"),
        1,
    )
    .emit(&[]);
    f.put(
        "_trace/team-handbook/finding/HOLIDAY_DAYS/1",
        &trace_bytes(
            "unit",
            "team-handbook/finding/HOLIDAY_DAYS",
            1,
            "2026-12-17T14:40:00.000000Z",
            Change::Changed,
            Some("the new statement"),
            Some("statement"),
            &old,
        ),
    );
    let (job, _) = job_of(
        Job::RecordHistory,
        &["unit#team-handbook/finding/holiday-days"],
        &[],
    );
    assert_eq!(
        text_answer(&f, &job),
        "history of unit#team-handbook/finding/HOLIDAY_DAYS\n  2026-12-17 14:40 UTC part statement, changed: the new statement; before: A fact\n"
    );
}

// ---------------------------------------------------------------- refers

#[test]
fn refers_lists_referring_addresses_refuses_nothing_and_answers_json() {
    let mut f = Fake::new();
    f.record(
        "team-handbook",
        &record(
            vec![
                line_field("objective", &["Handbook"]),
                line_field("status", &["active"]),
            ],
            Some("2026-12-10T09:00:00.000001Z"),
            1,
        ),
    );
    f.record(
        "team-handbook/finding/HOLIDAY_DAYS",
        &record(
            vec![
                line_field("statement", &["Each person has 25 days"]),
                line_field("status", &["stands"]),
            ],
            Some("2026-12-10T09:01:00.000002Z"),
            1,
        ),
    );
    f.record(
        "onboarding-week",
        &record(
            vec![
                line_field("objective", &["Onboarding"]),
                line_field("status", &["active"]),
                line_field("ref_units", &["unit#team-handbook"]),
            ],
            Some("2026-12-11T09:00:00.000001Z"),
            1,
        ),
    );
    f.record(
        "onboarding-week/finding/WELCOME_PACK",
        &record(
            vec![
                line_field("statement", &["The welcome pack"]),
                line_field("status", &["stands"]),
                line_field("ref", &["unit#team-handbook/finding/HOLIDAY_DAYS"]),
            ],
            Some("2026-12-11T09:01:00.000002Z"),
            1,
        ),
    );
    f.record(
        "onboarding-week/scope/s",
        &record(
            vec![
                line_field("objective", &["Ship"]),
                line_field("status", &["in_hand"]),
                line_field("part_of", &["unit#team-handbook"]),
            ],
            Some("2026-12-11T09:02:00.000003Z"),
            1,
        ),
    );
    let (job, _) = job_of(
        Job::RecordRefers,
        &["unit#team-handbook/finding/HOLIDAY_DAYS"],
        &[],
    );
    assert_eq!(
        text_answer(&f, &job),
        "what refers to unit#team-handbook/finding/HOLIDAY_DAYS:\n  unit#onboarding-week/finding/WELCOME_PACK\n"
    );
    let (ujob, _) = job_of(Job::RecordRefers, &["unit#team-handbook"], &[]);
    let out = text_answer(&f, &ujob);
    assert_eq!(
        out,
        "what refers to unit#team-handbook:\n  unit#onboarding-week\n  unit#onboarding-week/finding/WELCOME_PACK\n  unit#onboarding-week/scope/s\n"
    );
    let (jjob, _) = job_of(
        Job::RecordRefers,
        &["unit#team-handbook"],
        &[("json", None)],
    );
    let (d, data) = run(&f, &jjob);
    let plan = match d {
        Decision::Planned(p) => p,
        other => panic!("expected planned, got {other:?}"),
    };
    let mut job2 = jjob.clone();
    if let Job::RecordRefers(j) = &mut job2 {
        j.json = true;
    }
    let json = match job2.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8_lossy(&out).to_string(),
        other => panic!("expected record answer, got {other:?}"),
    };
    assert!(json.starts_with(
        "{\"unit\":\"unit#team-handbook\",\"referrers\":[\"onboarding-week\"],\"rows\":["
    ));
    assert!(json.contains("{\"unit\":\"onboarding-week\",\"kind\":\"unit\",\"id\":\"onboarding-week\",\"ref\":\"unit#team-handbook\"}"));
    assert!(json.contains("{\"unit\":\"onboarding-week\",\"kind\":\"scope\",\"id\":\"s\",\"ref\":\"unit#team-handbook\"}"));
    assert!(json.ends_with("]}\n"));

    let mut empty = Fake::new();
    empty.record(
        "x",
        &record(
            vec![
                line_field("objective", &["X"]),
                line_field("status", &["active"]),
            ],
            Some("2026-12-25T09:00:00.000001Z"),
            1,
        ),
    );
    let (njob, _) = job_of(Job::RecordRefers, &["unit#x"], &[]);
    let (line, code) = refused(&empty, &njob);
    assert_eq!(
        line,
        "refused: refers: nothing refers to unit#x; check the address or read it whole (ctx unit get unit#x)"
    );
    assert_eq!(code.as_bytes(), b"ERR_ENTITY_NOT_FOUND");
    let (mjob, _) = job_of(Job::RecordRefers, &["unit#nope"], &[]);
    let (line, code) = refused(&empty, &mjob);
    assert_eq!(
        line,
        "refused: refers: unit#nope names nothing; check the address"
    );
    assert_eq!(code.as_bytes(), b"ERR_ENTITY_NOT_FOUND");
}

#[test]
fn refers_reaches_a_finding_by_another_spelling_and_matches_stored_pointers_in_another_spelling() {
    let mut f = Fake::new();
    f.record(
        "team-handbook",
        &record(
            vec![
                line_field("objective", &["Handbook"]),
                line_field("status", &["active"]),
            ],
            Some("2026-12-10T09:00:00.000001Z"),
            1,
        ),
    );
    f.record(
        "team-handbook/finding/HOLIDAY_DAYS",
        &record(
            vec![
                line_field("statement", &["Each person has 25 days"]),
                line_field("status", &["stands"]),
            ],
            Some("2026-12-10T09:01:00.000002Z"),
            1,
        ),
    );
    f.record(
        "team-handbook/note/n1",
        &record(
            vec![
                line_field("text", &["The calendar shows leave"]),
                line_field("status", &["in_front"]),
                line_field("ref", &["unit#team-handbook/finding/HOLIDAY_DAYS"]),
            ],
            Some("2026-12-10T09:02:00.000003Z"),
            1,
        ),
    );
    f.record(
        "team-handbook/note/n2",
        &record(
            vec![
                line_field("text", &["A stored pointer in another spelling"]),
                line_field("status", &["in_front"]),
                line_field("ref", &["unit#team-handbook/finding/holiday-days"]),
            ],
            Some("2026-12-10T09:03:00.000004Z"),
            1,
        ),
    );
    let (job, _) = job_of(
        Job::RecordRefers,
        &["unit#team-handbook/finding/holiday-days"],
        &[],
    );
    assert_eq!(
        text_answer(&f, &job),
        "what refers to unit#team-handbook/finding/HOLIDAY_DAYS:\n  unit#team-handbook/note/n1\n  unit#team-handbook/note/n2\n"
    );
}

#[test]
fn refers_canonicalizes_a_finding_name_before_the_address_shape_gate() {
    let mut f = Fake::new();
    f.record(
        "team-handbook",
        &record(
            vec![
                line_field("objective", &["Handbook"]),
                line_field("status", &["active"]),
            ],
            Some("2026-12-10T09:00:00.000001Z"),
            1,
        ),
    );
    f.record(
        "team-handbook/finding/HOLIDAY_DAYS",
        &record(
            vec![
                line_field("statement", &["Each person has 25 days"]),
                line_field("status", &["stands"]),
            ],
            Some("2026-12-10T09:01:00.000002Z"),
            1,
        ),
    );
    f.record(
        "team-handbook/note/n1",
        &record(
            vec![
                line_field("text", &["The calendar shows leave"]),
                line_field("status", &["in_front"]),
                line_field("ref", &["unit#team-handbook/finding/HOLIDAY_DAYS"]),
            ],
            Some("2026-12-10T09:02:00.000003Z"),
            1,
        ),
    );
    for spelling in [
        "unit#team-handbook/finding/holiday days",
        "unit#team-handbook/finding/holiday\u{a0}days",
    ] {
        let (job, _) = job_of(Job::RecordRefers, &[spelling], &[]);
        assert_eq!(
            text_answer(&f, &job),
            "what refers to unit#team-handbook/finding/HOLIDAY_DAYS:\n  unit#team-handbook/note/n1\n",
            "refers by {spelling:?}"
        );
    }
}

fn scope_fake() -> Fake {
    let mut f = Fake::new();
    for (unit, status) in [("a-active", "active"), ("c-closed", "closed")] {
        f.record(
            unit,
            &record(
                vec![
                    line_field("objective", &[unit]),
                    line_field("status", &[status]),
                ],
                Some("2026-12-20T09:00:00.000001Z"),
                1,
            ),
        );
    }
    f.record(
        "a-active/note/n1",
        &record(
            vec![
                line_field("text", &["zzshared active note"]),
                line_field("status", &["in_front"]),
            ],
            Some("2026-12-20T09:01:00.000001Z"),
            1,
        ),
    );
    f.record(
        "c-closed/note/n1",
        &record(
            vec![
                line_field("text", &["zzshared closed note"]),
                line_field("status", &["in_front"]),
            ],
            Some("2026-12-20T09:01:00.000002Z"),
            1,
        ),
    );
    f
}

#[test]
fn refers_fetches_only_active_units_unless_all() {
    let mut f = scope_fake();
    f.record(
        "a-active/note/n1",
        &record(
            vec![
                line_field("text", &["points at the target"]),
                line_field("status", &["in_front"]),
                line_field("ref", &["unit#a-active/finding/T"]),
            ],
            Some("2026-12-20T09:02:00.000001Z"),
            1,
        ),
    );
    f.record(
        "c-closed/note/n1",
        &record(
            vec![
                line_field("text", &["points at the target"]),
                line_field("status", &["in_front"]),
                line_field("ref", &["unit#a-active/finding/T"]),
            ],
            Some("2026-12-20T09:02:00.000002Z"),
            1,
        ),
    );
    f.record(
        "a-active/finding/T",
        &record(
            vec![
                line_field("statement", &["The target"]),
                line_field("status", &["stands"]),
            ],
            Some("2026-12-20T09:03:00.000001Z"),
            1,
        ),
    );
    f.put("c-closed/note/broken", b"not a record at all\n");

    let (job, _) = job_of(Job::RecordRefers, &["unit#a-active/finding/T"], &[]);
    assert_eq!(
        text_answer(&f, &job),
        "what refers to unit#a-active/finding/T:\n  unit#a-active/note/n1\n"
    );
    let keys = fetched_keys(&f);
    assert!(keys.iter().any(|k| k == "a-active/note/n1"));
    assert!(keys.iter().any(|k| k == "c-closed"));
    assert!(
        !keys.iter().any(|k| k.starts_with("c-closed/")),
        "no record under the closed unit is fetched: {keys:?}"
    );

    let mut all = scope_fake();
    all.record(
        "a-active/note/n1",
        &record(
            vec![
                line_field("text", &["points at the target"]),
                line_field("status", &["in_front"]),
                line_field("ref", &["unit#a-active/finding/T"]),
            ],
            Some("2026-12-20T09:02:00.000001Z"),
            1,
        ),
    );
    all.record(
        "c-closed/note/n1",
        &record(
            vec![
                line_field("text", &["points at the target"]),
                line_field("status", &["in_front"]),
                line_field("ref", &["unit#a-active/finding/T"]),
            ],
            Some("2026-12-20T09:02:00.000002Z"),
            1,
        ),
    );
    all.record(
        "a-active/finding/T",
        &record(
            vec![
                line_field("statement", &["The target"]),
                line_field("status", &["stands"]),
            ],
            Some("2026-12-20T09:03:00.000001Z"),
            1,
        ),
    );
    let (ajob, _) = job_of(
        Job::RecordRefers,
        &["unit#a-active/finding/T"],
        &[("all", None)],
    );
    assert_eq!(
        text_answer(&all, &ajob),
        "what refers to unit#a-active/finding/T:\n  unit#a-active/note/n1\n  unit#c-closed/note/n1\n"
    );
    let keys = fetched_keys(&all);
    assert!(keys.iter().any(|k| k == "a-active/note/n1"));
    assert!(keys.iter().any(|k| k == "c-closed/note/n1"));
}

// ---------------------------------------------------------------- events

#[test]
fn events_lists_kinds_in_order_of_time() {
    let mut f = Fake::new();
    f.record(
        "u",
        &record(
            vec![
                line_field("objective", &["New objective"]),
                line_field("status", &["active"]),
            ],
            Some("2026-12-15T10:02:00.000000Z"),
            2,
        ),
    );
    f.record(
        "u/scope/s",
        &record(
            vec![
                line_field("objective", &["A scope"]),
                line_field("status", &["concluded"]),
                line_field("outcome", &["Done it"]),
                line_field("part_of", &["unit#u"]),
            ],
            Some("2026-12-15T10:04:00.000000Z"),
            2,
        ),
    );
    f.record(
        "u/scope/p",
        &record(
            vec![
                line_field("objective", &["Plan scope"]),
                line_field("status", &["in_hand"]),
                line_field("part_of", &["unit#u"]),
                block_field("plan", "[ ] do it"),
            ],
            Some("2026-12-15T10:05:00.000000Z"),
            2,
        ),
    );
    f.record(
        "u/scope/q",
        &record(
            vec![
                line_field("objective", &["Tick scope"]),
                line_field("status", &["in_hand"]),
                line_field("part_of", &["unit#u"]),
                block_field("plan", "[x] step"),
            ],
            Some("2026-12-15T10:06:00.000000Z"),
            2,
        ),
    );
    f.record(
        "u/note/n1",
        &record(
            vec![
                block_field("text", "A note"),
                line_field("status", &["in_front"]),
            ],
            Some("2026-12-15T10:07:00.000000Z"),
            1,
        ),
    );
    f.record(
        "u/wait/w1",
        &record(
            vec![
                line_field("on", &["Selin"]),
                line_field("for", &["whether numbers change"]),
                line_field("status", &["arrived"]),
                line_field("what", &["issued numbers never change"]),
            ],
            Some("2026-12-15T10:08:00.000000Z"),
            2,
        ),
    );
    f.record(
        "u/finding/F",
        &record(
            vec![
                line_field("statement", &["A fact"]),
                line_field("status", &["withdrawn"]),
                line_field("withdrawn_why", &["settled too early"]),
            ],
            Some("2026-12-15T10:09:00.000000Z"),
            2,
        ),
    );
    f.record(
        "u/wait/w2",
        &record(
            vec![
                line_field("on", &["human"]),
                line_field("for", &["the ruling"]),
                line_field("status", &["arrived"]),
                line_field("finding", &["unit#u/finding/F"]),
                line_field("read_at", &["unit#u/finding/F"]),
            ],
            Some("2026-12-15T10:34:00.000000Z"),
            2,
        ),
    );
    let unit_old = record(
        vec![
            line_field("objective", &["Old objective"]),
            line_field("status", &["active"]),
        ],
        Some("2026-12-15T10:02:00.000000Z"),
        1,
    )
    .emit(&[]);
    f.put(
        "_trace/u/1",
        &trace_bytes(
            "unit",
            "u",
            1,
            "2026-12-15T10:44:00.000000Z",
            Change::Changed,
            Some("human"),
            Some("objective"),
            &unit_old,
        ),
    );
    let scope_old = record(
        vec![
            line_field("objective", &["A scope"]),
            line_field("status", &["in_hand"]),
            line_field("part_of", &["unit#u"]),
        ],
        Some("2026-12-15T10:04:00.000000Z"),
        1,
    )
    .emit(&[]);
    f.put(
        "_trace/u/scope/s/1",
        &trace_bytes(
            "unit",
            "u/scope/s",
            1,
            "2026-12-15T10:14:00.000000Z",
            Change::NotSaid,
            None,
            None,
            &scope_old,
        ),
    );
    let p_old = record(
        vec![
            line_field("objective", &["Plan scope"]),
            line_field("status", &["in_hand"]),
            line_field("part_of", &["unit#u"]),
        ],
        Some("2026-12-15T10:05:00.000000Z"),
        1,
    )
    .emit(&[]);
    f.put(
        "_trace/u/scope/p/1",
        &trace_bytes(
            "unit",
            "u/scope/p",
            1,
            "2026-12-15T10:26:00.000000Z",
            Change::NotSaid,
            None,
            None,
            &p_old,
        ),
    );
    let q_old = record(
        vec![
            line_field("objective", &["Tick scope"]),
            line_field("status", &["in_hand"]),
            line_field("part_of", &["unit#u"]),
            block_field("plan", "[ ] step"),
        ],
        Some("2026-12-15T10:06:00.000000Z"),
        1,
    )
    .emit(&[]);
    f.put(
        "_trace/u/scope/q/1",
        &trace_bytes(
            "unit",
            "u/scope/q",
            1,
            "2026-12-15T10:46:00.000000Z",
            Change::NotSaid,
            None,
            None,
            &q_old,
        ),
    );
    let wait_old = record(
        vec![
            line_field("on", &["Selin"]),
            line_field("for", &["whether numbers change"]),
            line_field("status", &["open"]),
        ],
        Some("2026-12-15T10:08:00.000000Z"),
        1,
    )
    .emit(&[]);
    f.put(
        "_trace/u/wait/w1/1",
        &trace_bytes(
            "unit",
            "u/wait/w1",
            1,
            "2026-12-15T10:32:00.000000Z",
            Change::NotSaid,
            None,
            None,
            &wait_old,
        ),
    );
    let wait_two_old = record(
        vec![
            line_field("on", &["human"]),
            line_field("for", &["the ruling"]),
            line_field("status", &["open"]),
        ],
        Some("2026-12-15T10:34:00.000000Z"),
        1,
    )
    .emit(&[]);
    f.put(
        "_trace/u/wait/w2/1",
        &trace_bytes(
            "unit",
            "u/wait/w2",
            1,
            "2026-12-15T10:34:30.000000Z",
            Change::NotSaid,
            None,
            None,
            &wait_two_old,
        ),
    );
    let finding_old = record(
        vec![
            line_field("statement", &["A fact"]),
            line_field("status", &["stands"]),
        ],
        Some("2026-12-15T10:09:00.000000Z"),
        1,
    )
    .emit(&[]);
    f.put(
        "_trace/u/finding/F/1",
        &trace_bytes(
            "unit",
            "u/finding/F",
            1,
            "2026-12-15T10:30:00.000000Z",
            Change::NotSaid,
            None,
            None,
            &finding_old,
        ),
    );
    let (job, _) = job_of(Job::RecordEvents, &["u"], &[]);
    let out = text_answer(&f, &job);
    assert_eq!(
        out,
        "events of u in order of time:\n  2026-12-15 10:02 UTC unit begun: Old objective\n  2026-12-15 10:04 UTC scope s begun: A scope\n  2026-12-15 10:05 UTC scope p begun: Plan scope\n  2026-12-15 10:06 UTC scope q begun: Tick scope\n  2026-12-15 10:07 UTC note n1: A note\n  2026-12-15 10:08 UTC wait w1 on Selin: whether numbers change\n  2026-12-15 10:09 UTC finding F settled: A fact\n  2026-12-15 10:14 UTC scope s concluded: Done it\n  2026-12-15 10:26 UTC plan of p: added do it\n  2026-12-15 10:30 UTC finding F withdrawn: settled too early\n  2026-12-15 10:32 UTC wait w1 arrived: issued numbers never change\n  2026-12-15 10:34 UTC wait w2 on human: the ruling\n  2026-12-15 10:34 UTC wait w2 arrived: the ruling, read at the finding F\n  2026-12-15 10:44 UTC updated unit#u, part objective, changed: human\n  2026-12-15 10:46 UTC plan of q: ticked step\n"
    );
}

#[test]
fn events_of_one_minute_sort_by_full_time_then_key() {
    let mut f = Fake::new();
    f.record(
        "u",
        &record(
            vec![
                line_field("objective", &["A unit"]),
                line_field("status", &["active"]),
            ],
            Some("2026-12-15T10:00:00.000000Z"),
            1,
        ),
    );
    f.record(
        "u/scope/s",
        &record(
            vec![
                line_field("objective", &["A scope"]),
                line_field("status", &["in_hand"]),
                line_field("part_of", &["unit#u"]),
            ],
            Some("2026-12-15T10:00:01.000001Z"),
            1,
        ),
    );
    f.record(
        "u/note/n",
        &record(
            vec![
                block_field("text", "A note"),
                line_field("status", &["in_front"]),
            ],
            Some("2026-12-15T10:00:01.000002Z"),
            1,
        ),
    );
    let (job, _) = job_of(Job::RecordEvents, &["u"], &[]);
    let out = text_answer(&f, &job);
    assert_eq!(
        out,
        "events of u in order of time:\n  2026-12-15 10:00 UTC unit begun: A unit\n  2026-12-15 10:00 UTC scope s begun: A scope\n  2026-12-15 10:00 UTC note n: A note\n"
    );
}

#[test]
fn events_refuses_missing_unit_with_the_pinned_line() {
    let f = Fake::new();
    let (job, _) = job_of(Job::RecordEvents, &["nope"], &[]);
    let (line, code) = refused(&f, &job);
    assert_eq!(
        line,
        "refused: events: unit nope names nothing; check the name (ctx unit list)"
    );
    assert_eq!(code.as_bytes(), b"ERR_ENTITY_NOT_FOUND");
}

// ---------------------------------------------------------------- search

fn garden_sensors() -> Fake {
    let mut f = Fake::new();
    f.record(
        "garden-sensors",
        &record(
            vec![
                line_field("objective", &["Watch the garden"]),
                line_field("status", &["active"]),
            ],
            Some("2026-10-02T09:00:00.000001Z"),
            1,
        ),
    );
    f.record(
        "garden-sensors/scope/wire-sensors",
        &record(
            vec![
                line_field("objective", &["Wire two sensors to the ESP32"]),
                line_field("status", &["concluded"]),
                line_field("outcome", &["Done"]),
                line_field("part_of", &["unit#garden-sensors"]),
            ],
            Some("2026-10-02T09:01:00.000002Z"),
            1,
        ),
    );
    f.record(
        "garden-sensors/scope/calibrate",
        &record(
            vec![
                line_field(
                    "objective",
                    &["Calibrate both sensors against dry and soaked soil"],
                ),
                line_field("status", &["concluded"]),
                line_field("outcome", &["Calibrated"]),
                line_field("part_of", &["unit#garden-sensors"]),
            ],
            Some("2026-10-03T09:01:00.000002Z"),
            1,
        ),
    );
    f.record(
        "garden-sensors/note/n1",
        &record(
            vec![
                block_field(
                    "text",
                    "Sensor A: dry soil reads 3.1 V, soaked soil 1.4 V, shade lid on",
                ),
                line_field("status", &["in_front"]),
                line_field("about", &["unit#garden-sensors/scope/calibrate"]),
            ],
            Some("2026-10-02T09:02:00.000003Z"),
            1,
        ),
    );
    f.record(
        "garden-sensors/finding/SENSOR_MODEL",
        &record(
            vec![
                line_field(
                    "statement",
                    &["Capacitive v1.2 sensors, not resistive ones, since resistive probes corrode within a season"],
                ),
                line_field("status", &["stands"]),
            ],
            Some("2026-10-02T09:03:00.000004Z"),
            1,
        ),
    );
    f.record(
        "garden-sensors/finding/SECOND_SENSOR_BED",
        &record(
            vec![
                line_field(
                    "statement",
                    &["The second sensor sits in bed 3, the tomatoes"],
                ),
                line_field("status", &["stands"]),
            ],
            Some("2026-10-04T09:03:00.000004Z"),
            1,
        ),
    );
    f.record(
        "garden-sensors/entry/2026-10-02-boot-a1",
        &record(
            vec![
                line_field("what", &["Boot at A1: unit begun, wire-sensors first"]),
                line_field("date", &["2026-10-02"]),
                line_field("period", &["A1"]),
                line_field("group", &["boot"]),
                line_field("status", &["in_front"]),
            ],
            None,
            1,
        ),
    );
    f.record(
        "garden-sensors/entry/2026-10-02-event-1796100001",
        &record(
            vec![
                line_field("what", &["backlog/wire-sensors: DONE (two capacitive sensors on the ESP32, readings every 10 minutes)"]),
                line_field("date", &["2026-10-02"]),
                line_field("period", &["A1"]),
                line_field("group", &["receipt"]),
                line_field("status", &["in_front"]),
            ],
            None,
            1,
        ),
    );
    f.record(
        "garden-sensors/entry/2026-10-05-asked-pelin-which-bed",
        &record(
            vec![
                line_field(
                    "what",
                    &["Asked Pelin which bed gets the second sensor. THREAD: Pelin answers"],
                ),
                line_field("date", &["2026-10-05"]),
                line_field("period", &["A1"]),
                line_field("status", &["digested"]),
                line_field("left_why", &["digested by finding SECOND_SENSOR_BED"]),
            ],
            None,
            2,
        ),
    );
    f
}

#[test]
fn search_labels_standing_and_old_entries_with_the_pinned_lines() {
    let f = garden_sensors();
    let (job, _) = job_of(
        Job::RecordSearch,
        &["sensor"],
        &[("unit", Some("garden-sensors"))],
    );
    assert_eq!(
        text_answer(&f, &job),
        "search garden-sensors for 'sensor':\n  unit#garden-sensors/note/n1 [no longer stands: left with calibrate]: Sensor A: dry soil reads 3.1 V, soaked soil 1.4 V, shade lid on\n  unit#garden-sensors/finding/SENSOR_MODEL [stands]: Capacitive v1.2 sensors, not resistive ones, since resistive probes corrode within a season\n  unit#garden-sensors/finding/SECOND_SENSOR_BED [stands]: The second sensor sits in bed 3, the tomatoes\n  unit#garden-sensors/entry/2026-10-02-boot-a1 [old entry, in front]: Boot at A1: unit begun, wire-sensors first\n  unit#garden-sensors/entry/2026-10-02-event-1796100001 [old entry, in front]: backlog/wire-sensors: DONE (two capacitive sensors on the ESP32, readings every 10 minutes)\n  unit#garden-sensors/entry/2026-10-05-asked-pelin-which-bed [old entry, digested by finding SECOND_SENSOR_BED]: Asked Pelin which bed gets the second sensor. THREAD: Pelin answers\n  unit#garden-sensors/scope/wire-sensors [concluded]: Wire two sensors to the ESP32\n  unit#garden-sensors/scope/calibrate [concluded]: Calibrate both sensors against dry and soaked soil\n"
    );
}

#[test]
fn search_answers_json_and_honours_type_limit_and_all() {
    let mut f = garden_sensors();
    f.record(
        "closed-unit",
        &record(
            vec![
                line_field("objective", &["Closed unit"]),
                line_field("status", &["closed"]),
            ],
            Some("2026-10-01T09:00:00.000001Z"),
            1,
        ),
    );
    f.record(
        "closed-unit/finding/OUTSIDE",
        &record(
            vec![
                line_field("statement", &["A sensor in a closed unit"]),
                line_field("status", &["stands"]),
            ],
            Some("2026-10-01T09:01:00.000002Z"),
            1,
        ),
    );
    let (djob, _) = job_of(
        Job::RecordSearch,
        &["sensor"],
        &[("unit", Some("garden-sensors")), ("type", Some("finding"))],
    );
    let out = text_answer(&f, &djob);
    assert_eq!(
        out,
        "search garden-sensors for 'sensor':\n  unit#garden-sensors/finding/SENSOR_MODEL [stands]: Capacitive v1.2 sensors, not resistive ones, since resistive probes corrode within a season\n  unit#garden-sensors/finding/SECOND_SENSOR_BED [stands]: The second sensor sits in bed 3, the tomatoes\n"
    );
    let (ljob, _) = job_of(
        Job::RecordSearch,
        &["sensor"],
        &[("unit", Some("garden-sensors")), ("limit", Some("1"))],
    );
    assert_eq!(
        text_answer(&f, &ljob),
        "search garden-sensors for 'sensor':\n  unit#garden-sensors/note/n1 [no longer stands: left with calibrate]: Sensor A: dry soil reads 3.1 V, soaked soil 1.4 V, shade lid on\n"
    );
    let (ajob, _) = job_of(
        Job::RecordSearch,
        &["sensor"],
        &[("all", None), ("type", Some("finding"))],
    );
    let all = text_answer(&f, &ajob);
    assert!(all.contains("unit#closed-unit/finding/OUTSIDE [stands]: A sensor in a closed unit"));
    let (defjob, _) = job_of(Job::RecordSearch, &["sensor"], &[("type", Some("finding"))]);
    let default = text_answer(&f, &defjob);
    assert!(!default.contains("closed-unit"));
    let (jjob, _) = job_of(
        Job::RecordSearch,
        &["sensor"],
        &[
            ("unit", Some("garden-sensors")),
            ("type", Some("finding")),
            ("limit", Some("1")),
            ("json", None),
        ],
    );
    let (d, data) = run(&f, &jjob);
    let plan = match d {
        Decision::Planned(p) => p,
        other => panic!("expected planned, got {other:?}"),
    };
    let mut job2 = jjob.clone();
    if let Job::RecordSearch(j) = &mut job2 {
        j.json = true;
    }
    let json = match job2.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8_lossy(&out).to_string(),
        other => panic!("expected record answer, got {other:?}"),
    };
    assert!(json.starts_with("{\"query\":\"sensor\",\"mode\":\"exact\",\"total\":2,\"rows\":[{\"module\":\"unit\",\"container\":\"garden-sensors/finding/SENSOR_MODEL\",\"type\":\"finding\""));
    assert!(json.contains("\"label\":\"stands\",\"unit\":\"garden-sensors\"}"));
    assert!(json.ends_with("]}\n"));
}

#[test]
fn search_lists_other_labels_and_never_finds_a_removed_thing() {
    let mut f = garden_sensors();
    f.record(
        "garden-sensors/note/n2",
        &record(
            vec![
                block_field("text", "Calendar note let go"),
                line_field("status", &["let_go"]),
                line_field("left_why", &["let go: asked and answered"]),
            ],
            Some("2026-10-02T09:10:00.000000Z"),
            2,
        ),
    );
    f.record(
        "garden-sensors/finding/OLD_ONE",
        &record(
            vec![
                line_field("statement", &["Old calendar idea"]),
                line_field("status", &["withdrawn"]),
                line_field("withdrawn_why", &["no longer true"]),
            ],
            Some("2026-10-02T09:11:00.000000Z"),
            2,
        ),
    );
    f.record(
        "garden-sensors/scope/cal2",
        &record(
            vec![
                line_field("objective", &["Old calendar scope"]),
                line_field("status", &["dropped"]),
                line_field("dropped_why", &["not now"]),
                line_field("part_of", &["unit#garden-sensors"]),
            ],
            Some("2026-10-02T09:12:00.000000Z"),
            1,
        ),
    );
    f.put(
        "_trace/garden-sensors/note/n9/removed",
        b"removed: \"true\"\nwhy: \"calendar removed\"\nat: \"2026-12-25T09:40:03.120544Z\"\n",
    );
    let (job, _) = job_of(
        Job::RecordSearch,
        &["calendar"],
        &[("unit", Some("garden-sensors"))],
    );
    let out = text_answer(&f, &job);
    assert!(out.contains("unit#garden-sensors/note/n2 [no longer stands: let go: asked and answered]: Calendar note let go"));
    assert!(out.contains(
        "unit#garden-sensors/finding/OLD_ONE [no longer stands: no longer true]: Old calendar idea"
    ));
    assert!(out.contains("unit#garden-sensors/scope/cal2 [dropped]: Old calendar scope"));
    assert!(!out.contains("n9"));
    assert!(!out.contains("removed]"));
    let (rjob, _) = job_of(
        Job::RecordSearch,
        &["removed"],
        &[("unit", Some("garden-sensors"))],
    );
    let (d, _) = run(&f, &rjob);
    assert!(matches!(d, Decision::Planned(_)));
}

#[test]
fn search_refusals_are_pinned() {
    let f = garden_sensors();
    let (j, _) = job_of(Job::RecordSearch, &[""], &[]);
    assert_eq!(
        refused(&f, &j).0,
        "refused: search: the query is empty; give a query (\"<query>\")"
    );
    let (j, _) = job_of(
        Job::RecordSearch,
        &["x"],
        &[("all", None), ("unit", Some("garden-sensors"))],
    );
    assert_eq!(
        refused(&f, &j).0,
        "refused: search: --all and --unit name two scopes; give one"
    );
    let (j, _) = job_of(Job::RecordSearch, &["calendar"], &[("tree", None)]);
    assert_eq!(
        refused(&f, &j).0,
        "refused: search: unknown flag --tree; read the shared search syntax in ctx unit help search"
    );
    let (j, _) = job_of(Job::RecordSearch, &["calendar"], &[("mode", Some("fuzzy"))]);
    assert_eq!(
        refused(&f, &j).0,
        "refused: search: fuzzy is not a mode; the one mode is exact"
    );
    let (j, _) = job_of(Job::RecordSearch, &["calendar"], &[("unit", Some("nope"))]);
    let (line, code) = refused(&f, &j);
    assert_eq!(
        line,
        "refused: search: unit nope names nothing; check the name (ctx unit list)"
    );
    assert_eq!(code.as_bytes(), b"ERR_ENTITY_NOT_FOUND");
}

#[test]
fn search_fetches_only_the_units_in_scope() {
    let mut f = scope_fake();
    f.put("c-closed/note/broken", b"not a record at all\n");
    let (job, _) = job_of(Job::RecordSearch, &["zzshared"], &[]);
    let out = text_answer(&f, &job);
    assert!(out.contains("unit#a-active/note/n1 [in front]: zzshared active note"));
    assert!(!out.contains("c-closed"));
    let keys = fetched_keys(&f);
    assert!(keys.iter().any(|k| k == "a-active/note/n1"));
    assert!(keys.iter().any(|k| k == "c-closed"));
    assert!(
        !keys.iter().any(|k| k.starts_with("c-closed/")),
        "the active search fetches no record of the closed unit: {keys:?}"
    );

    let alone = scope_fake();
    let (ujob, _) = job_of(
        Job::RecordSearch,
        &["zzshared"],
        &[("unit", Some("c-closed"))],
    );
    let out = text_answer(&alone, &ujob);
    assert!(out.contains("unit#c-closed/note/n1"));
    assert!(out.contains("zzshared closed note"));
    assert!(!out.contains("a-active"));
    let keys = fetched_keys(&alone);
    assert!(keys.iter().any(|k| k == "c-closed"));
    assert!(keys.iter().any(|k| k == "c-closed/note/n1"));
    assert!(
        !keys
            .iter()
            .any(|k| k == "a-active" || k.starts_with("a-active/")),
        "--unit fetches the named unit's records alone: {keys:?}"
    );

    let every = scope_fake();
    let (ajob, _) = job_of(Job::RecordSearch, &["zzshared"], &[("all", None)]);
    let out = text_answer(&every, &ajob);
    assert!(out.contains("unit#a-active/note/n1 [in front]: zzshared active note"));
    assert!(out.contains("unit#c-closed/note/n1"));
    assert!(out.contains("zzshared closed note"));
    let keys = fetched_keys(&every);
    assert!(keys.iter().any(|k| k == "a-active/note/n1"));
    assert!(keys.iter().any(|k| k == "c-closed/note/n1"));
}

// ---------------------------------------------------------------- check

#[test]
fn check_answers_clean_and_refuses_unknown_container_and_breaks_pinned() {
    let mut f = Fake::new();
    f.record(
        "garden-sensors",
        &record(
            vec![
                line_field("objective", &["Watch the garden"]),
                line_field("status", &["active"]),
            ],
            Some("2026-10-02T09:00:00.000001Z"),
            1,
        ),
    );
    f.record(
        "garden-sensors/scope/s1",
        &record(
            vec![
                line_field("objective", &["Do it"]),
                line_field("status", &["in_hand"]),
                line_field("part_of", &["unit#garden-sensors"]),
            ],
            Some("2026-10-02T09:01:00.000002Z"),
            1,
        ),
    );
    let (job, _) = job_of(Job::RecordCheck, &["garden-sensors"], &[]);
    assert_eq!(
        text_answer(&f, &job),
        "checked unit garden-sensors against the declarations: 2 records, every one as declared\n"
    );
    let (ujob, _) = job_of(Job::RecordCheck, &["garden-sensors", "notes"], &[]);
    let (line, code) = refused(&f, &ujob);
    assert_eq!(
        line,
        "refused: check: notes is not a declared container; see the declarations (ctx unit check garden-sensors)"
    );
    assert_eq!(code.as_bytes(), b"ERR_INVALID_ARGUMENT");
    let (mjob, _) = job_of(Job::RecordCheck, &["nope"], &[]);
    let (line, code) = refused(&f, &mjob);
    assert_eq!(
        line,
        "refused: check: unit nope names nothing; check the name (ctx unit list)"
    );
    assert_eq!(code.as_bytes(), b"ERR_ENTITY_NOT_FOUND");

    f.record(
        "garden-sensors/scope/calibrate",
        &record(
            vec![
                line_field("objective", &["Calibrate"]),
                line_field("status", &["pending"]),
                line_field("part_of", &["unit#garden-sensors"]),
            ],
            Some("2026-10-03T09:01:00.000002Z"),
            1,
        ),
    );
    let (bjob, _) = job_of(Job::RecordCheck, &["garden-sensors"], &[]);
    assert_eq!(
        answer_err(&f, &bjob),
        "unit garden-sensors: 1 records break their declarations\nrefused: check: unit#garden-sensors/scope/calibrate: status is not one of waiting|in_hand|concluded|dropped (see the declaration of scope)\n"
    );

    f.record(
        "garden-sensors/scope/calibrate-two",
        &record(
            vec![
                line_field("objective", &["Calibrate twice"]),
                line_field("status", &["pending"]),
                line_field("part_of", &["unit#garden-sensors"]),
            ],
            Some("2026-10-03T09:02:00.000003Z"),
            1,
        ),
    );
    let (mjob, _) = job_of(Job::RecordCheck, &["garden-sensors"], &[]);
    assert_eq!(
        answer_err(&f, &mjob),
        "unit garden-sensors: 2 records break their declarations\nrefused: check: unit#garden-sensors/scope/calibrate: status is not one of waiting|in_hand|concluded|dropped (see the declaration of scope)\nrefused: check: unit#garden-sensors/scope/calibrate-two: status is not one of waiting|in_hand|concluded|dropped (see the declaration of scope)\n"
    );
}

#[test]
fn stored_scope_ring_breaks_check_with_the_ring_rule() {
    let mut f = Fake::new();
    f.record(
        "garden",
        &record(
            vec![
                line_field("title", &["garden"]),
                line_field("objective", &["Water the garden"]),
                line_field("status", &["active"]),
            ],
            Some("2026-12-25T09:00:00.000001Z"),
            1,
        ),
    );
    f.record(
        "garden/scope/wire",
        &record(
            vec![
                line_field("title", &["wire"]),
                line_field("objective", &["Wire the sensor"]),
                line_field("status", &["in_hand"]),
                line_field("part_of", &["unit#garden/scope/calibrate"]),
            ],
            Some("2026-12-25T09:01:00.000001Z"),
            1,
        ),
    );
    f.record(
        "garden/scope/calibrate",
        &record(
            vec![
                line_field("title", &["calibrate"]),
                line_field("objective", &["Calibrate both sensors"]),
                line_field("status", &["in_hand"]),
                line_field("part_of", &["unit#garden/scope/wire"]),
            ],
            Some("2026-12-25T09:03:00.000001Z"),
            1,
        ),
    );
    f.record(
        "garden/scope/winter",
        &record(
            vec![
                line_field("title", &["winter"]),
                line_field("objective", &["Winter work"]),
                line_field("status", &["waiting"]),
                line_field("part_of", &["unit#garden"]),
            ],
            Some("2026-12-25T09:02:00.000001Z"),
            1,
        ),
    );
    let (job, _) = job_of(Job::RecordCheck, &["garden"], &[]);
    assert_eq!(
        answer_err(&f, &job),
        "unit garden: 1 records break their declarations\nrefused: check: unit#garden/scope/wire: part_of forms a ring: wire > calibrate > wire (see the declaration of scope)\n"
    );
}

#[test]
fn check_passes_a_finding_with_details_and_old_findings_against_an_earlier_declaration() {
    let mut f = Fake::new();
    f.record(
        "u",
        &record(
            vec![
                line_field("objective", &["A unit"]),
                line_field("status", &["active"]),
            ],
            Some("2026-12-25T09:00:00.000001Z"),
            1,
        ),
    );
    f.record(
        "u/finding/F",
        &record(
            vec![
                line_field("statement", &["A fact"]),
                line_field("status", &["stands"]),
                block_field("details", "the contract's clause 4 says 26 days"),
            ],
            Some("2026-12-25T09:01:00.000002Z"),
            1,
        ),
    );
    let (job, _) = job_of(Job::RecordCheck, &["u"], &[]);
    assert_eq!(
        text_answer(&f, &job),
        "checked unit u against the declarations: 2 records, every one as declared\n"
    );

    let mut old = Fake::new();
    let old_decl = String::from_utf8(
        ctx_core::unit_records::declarations::finding_declaration(NOW.as_bytes()).emit(),
    )
    .expect("utf8")
    .replace("fields: \"details: optional block\"\n", "");
    old.put("_decl/unit/finding", old_decl.as_bytes());
    old.record(
        "u",
        &record(
            vec![
                line_field("objective", &["A unit"]),
                line_field("status", &["active"]),
            ],
            Some("2026-12-25T09:00:00.000001Z"),
            1,
        ),
    );
    old.record(
        "u/finding/OLD_FINDING",
        &record(
            vec![
                line_field("statement", &["An old finding"]),
                line_field("reason", &["an old reason"]),
                line_field("status", &["stands"]),
            ],
            Some("2026-12-25T09:01:00.000002Z"),
            1,
        ),
    );
    let (job, _) = job_of(Job::RecordCheck, &["u"], &[]);
    assert_eq!(
        text_answer(&old, &job),
        "checked unit u against the declarations: 2 records, every one as declared\n"
    );
}

#[test]
fn history_refuses_another_owners_address_saying_whose_history_it_serves() {
    let f = Fake::new();
    let (job, _) = job_of(Job::RecordHistory, &["ideas#idea-1"], &[]);
    let (line, code) = refused(&f, &job);
    assert_eq!(
        line,
        "refused: history: ideas#idea-1 belongs to ideas; history reads unit records and store records only; check the address"
    );
    assert_eq!(code.as_bytes(), b"ERR_ENTITY_NOT_FOUND");
    let (job, _) = job_of(Job::RecordHistory, &["docs#workspace/docs-module"], &[]);
    let (line, _) = refused(&f, &job);
    assert!(
        line.contains("history reads unit records and store records only"),
        "{line}"
    );
}

#[test]
fn store_history_lines_answers_versions_and_a_removed_record_with_when_and_why() {
    let current = record(
        vec![
            line_field("title", &["New title"]),
            line_field("status", &["stands"]),
        ],
        Some("2026-12-15T09:00:00.000001Z"),
        2,
    );
    let old = record(
        vec![
            line_field("title", &["Old title"]),
            line_field("status", &["stands"]),
        ],
        Some("2026-12-15T09:00:00.000001Z"),
        1,
    )
    .emit(&[]);
    let trace = trace_bytes(
        "store",
        "memo/m2",
        1,
        "2026-12-15T10:02:00.000000Z",
        Change::Changed,
        Some("the title moved"),
        Some("title"),
        &old,
    );
    let rows = vec![(b"_trace/memo/m2/1".to_vec(), trace.clone())];
    let current_bytes = current.emit(&[]);
    let out = store_history_lines(
        b"store#memo/m2",
        b"memo/m2",
        Some(&current_bytes),
        &rows,
        None,
    )
    .expect("store history answers");
    let text = String::from_utf8(out).expect("utf8");
    assert!(text.starts_with("history of store#memo/m2\n"), "{text}");
    assert!(
        text.contains(
            "  2026-12-15 10:02 UTC part title, changed: the title moved; before: Old title\n"
        ),
        "{text}"
    );
    let removal_at = "2026-12-16T08:00:00.000000Z";
    let removed = build_removal_record(b"no longer needed", removal_at.as_bytes());
    let out = store_history_lines(b"store#memo/m1", b"memo/m1", None, &rows, Some(&removed))
        .expect("removed store history answers");
    let text = String::from_utf8(out).expect("utf8");
    assert!(text.starts_with("history of store#memo/m1\n"), "{text}");
    assert!(
        text.contains("part title, changed: the title moved"),
        "{text}"
    );
    assert!(
        text.ends_with(&format!("  removed at {removal_at}: no longer needed\n")),
        "{text}"
    );
    let err = store_history_lines(b"store#memo/gone", b"memo/gone", None, &[], None)
        .expect_err("missing names nothing");
    assert_eq!(
        refusal_line(&err),
        "refused: history: store#memo/gone names nothing; check the address"
    );
}

#[test]
fn get_json_shows_the_four_mechanical_fields_null_where_unknown() {
    let mut f = Fake::new();
    f.record(
        "u",
        &record(
            vec![
                line_field("objective", &["A unit"]),
                line_field("status", &["active"]),
            ],
            Some("2026-12-25T09:00:00.000001Z"),
            1,
        ),
    );
    let mut note = vec![
        block_field("text", "A migrated note"),
        line_field("status", &["in_front"]),
    ];
    note.push(line_field("_change", &["not_said"]));
    note.push(line_field("_version", &["1"]));
    f.record("u/note/n1", &Record { fields: note });
    let (job, _) = job_of(Job::RecordGet, &["unit#u/note/n1"], &[("json", None)]);
    let (d, data) = run(&f, &job);
    let plan = match d {
        Decision::Planned(p) => p,
        other => panic!("expected planned, got {other:?}"),
    };
    let mut j = job.clone();
    if let Job::RecordGet(jr) = &mut j {
        jr.json = true;
    }
    let out = match j.answer(&data, &plan, &Landing::all()) {
        Some(Answer::RecordVerb { out, .. }) => String::from_utf8_lossy(&out).to_string(),
        other => panic!("expected record answer, got {other:?}"),
    };
    assert!(
        out.contains(
            "\"_born\":null,\"_changed\":null,\"_change\":\"not_said\",\"_version\":\"1\""
        ),
        "{out}"
    );
}

#[test]
fn get_prints_an_old_lane_journal_entry_multiline_what_as_lines() {
    let mut f = Fake::new();
    f.record(
        "u/lane/l1/journal/e1",
        &record(
            vec![
                line_field("what", &["first line\nsecond line"]),
                line_field("date", &["2026-09-18"]),
            ],
            Some("2026-09-18T09:00:00.000001Z"),
            1,
        ),
    );
    let (job, _) = job_of(Job::RecordGet, &["unit#u/lane/l1/journal/e1"], &[]);
    let out = text_answer(&f, &job);
    assert_eq!(
        out,
        "unit#u/lane/l1/journal/e1: first line\n  second line\n  date: 2026-09-18\n"
    );
    assert!(!out.contains("\\n"), "{out}");
}

#[test]
fn get_refuses_a_lane_report_section_the_report_does_not_hold_in_text_and_json() {
    let mut f = Fake::new();
    f.record(
        "u",
        &record(
            vec![
                line_field("objective", &["A unit"]),
                line_field("status", &["active"]),
            ],
            Some("2026-12-25T09:00:00.000001Z"),
            1,
        ),
    );
    f.record(
        "u/lane/l1",
        &record(
            vec![
                block_field("brief", "goal: Check\nreport: VERDICT :: what it carries"),
                block_field("report", "VERDICT ::\n  done: matched"),
                line_field("handed_from", &["unit#u"]),
            ],
            Some("2026-12-25T09:40:00.000020Z"),
            2,
        ),
    );
    for json in [false, true] {
        let flags: Flags = if json { &[("json", None)] } else { &[] };
        let (mut job, _) = job_of(Job::RecordGet, &["unit#u/lane/l1/report/NO_SUCH"], flags);
        if let Job::RecordGet(jr) = &mut job {
            jr.json = json;
        }
        let (line, code) = refused(&f, &job);
        assert_eq!(
            line,
            "refused: get: unit#u/lane/l1/report/NO_SUCH names nothing; a lane report section address is unit#u/lane/l1/report/<SECTION>, a head the written report holds, and ctx unit get unit#u/lane/l1 shows the brief, journal, and the report's sections (ctx unit lane report u l1 writes the report)"
        );
        assert_eq!(code.as_bytes(), b"ERR_ENTITY_NOT_FOUND");
    }
    let (job, _) = job_of(Job::RecordGet, &["unit#u/lane/l1/report/VERDICT"], &[]);
    let out = text_answer(&f, &job);
    assert!(out.contains("done: matched"), "{out}");
}

#[test]
fn finding_list_shows_every_finding_with_status_and_active_only_leaves_withdrawn_and_replaced_out()
{
    let rows: Vec<(Vec<u8>, Vec<u8>, Record)> = ["A", "B", "C"]
        .iter()
        .map(|name| {
            let fields = match *name {
                "A" => vec![
                    line_field("statement", &["A stands"]),
                    line_field("status", &["stands"]),
                ],
                "B" => vec![
                    line_field("statement", &["B withdrawn"]),
                    line_field("status", &["withdrawn"]),
                    line_field("withdrawn_why", &["settled too early"]),
                ],
                _ => vec![
                    line_field("statement", &["C replaced"]),
                    line_field("status", &["replaced"]),
                    line_field("successor", &["unit#u/finding/A"]),
                ],
            };
            let rec = record(fields, Some("2026-12-25T09:00:00.000001Z"), 1);
            let key = format!("u/finding/{name}").into_bytes();
            let bytes = rec.emit(&[]);
            (key, bytes, rec)
        })
        .collect();
    let all = String::from_utf8(finding_list_text(&rows, false)).expect("utf8");
    assert!(all.starts_with("FINDINGS\n"), "{all}");
    assert!(all.contains("  A: A stands\n    status: stands\n"), "{all}");
    assert!(
        all.contains("  B: B withdrawn\n    status: withdrawn: settled too early\n"),
        "{all}"
    );
    assert!(
        all.contains("  C: C replaced\n    status: replaced: unit#u/finding/A\n"),
        "{all}"
    );
    let active = String::from_utf8(finding_list_text(&rows, true)).expect("utf8");
    assert!(active.contains("A: A stands"), "{active}");
    assert!(!active.contains("B withdrawn"), "{active}");
    assert!(!active.contains("C replaced"), "{active}");
    let all_json = String::from_utf8(finding_list_json(b"u", &rows, false)).expect("utf8");
    assert!(all_json.contains("\"name\":\"B\""), "{all_json}");
    assert!(all_json.contains("\"status\":\"withdrawn\""), "{all_json}");
    assert!(all_json.contains("\"name\":\"C\""), "{all_json}");
    assert!(all_json.contains("\"status\":\"replaced\""), "{all_json}");
    assert!(
        all_json.contains("\"_born\":\"2026-12-25T09:00:00.000001Z\""),
        "{all_json}"
    );
    let active_json = String::from_utf8(finding_list_json(b"u", &rows, true)).expect("utf8");
    assert!(active_json.contains("\"name\":\"A\""), "{active_json}");
    assert!(!active_json.contains("\"name\":\"B\""), "{active_json}");
    assert!(!active_json.contains("\"name\":\"C\""), "{active_json}");
}

#[test]
fn events_times_say_they_are_universal_time() {
    let mut f = Fake::new();
    f.record(
        "u",
        &record(
            vec![
                line_field("objective", &["A unit"]),
                line_field("status", &["active"]),
            ],
            Some("2026-12-15T10:00:00.000000Z"),
            1,
        ),
    );
    let (job, _) = job_of(Job::RecordEvents, &["u"], &[]);
    let out = text_answer(&f, &job);
    assert!(
        out.contains("  2026-12-15 10:00 UTC unit begun: A unit\n"),
        "{out}"
    );
}

// ---------------------------------------------------------------- cleanup-owed drawer

#[test]
fn reads_answer_over_a_cleanup_owed_drawer_and_a_direct_old_address_names_ctx_migrate() {
    let mut f = Fake::new();
    f.record(
        "u",
        &record(
            vec![
                line_field("objective", &["A unit"]),
                line_field("status", &["active"]),
            ],
            Some("2026-12-25T09:00:00.000001Z"),
            1,
        ),
    );
    f.record(
        "u/scope/s",
        &record(
            vec![
                line_field("objective", &["Do the thing"]),
                line_field("status", &["in_hand"]),
                line_field("part_of", &["unit#u"]),
            ],
            Some("2026-12-25T09:01:00.000002Z"),
            1,
        ),
    );
    // Old documents a cleanup still owes stand at their old keys beside the records.
    f.put("u/state", b"@state\nold state document bytes\n");
    f.put("u/backlog", b"old backlog document\n");
    f.put("u/knowledge", b"old knowledge document\n");
    f.put("u/journal", b"old journal document\n");
    f.put("u/lanes/work/recipe", b"GOAL :: old recipe\n");
    f.put("u/lanes/work/journal", b"old lane journal\n");
    f.put("u/lanes/work/report", b"REPORT :: old report\n");
    // check answers clean over the records, skipping the old documents
    let (check, _) = job_of(Job::RecordCheck, &["u"], &[]);
    assert_eq!(
        text_answer(&f, &check),
        "checked unit u against the declarations: 2 records, every one as declared\n"
    );
    // events answers without trying to parse the old documents as records
    let (events, _) = job_of(Job::RecordEvents, &["u"], &[]);
    assert_eq!(
        text_answer(&f, &events),
        "events of u in order of time:\n  2026-12-25 09:00 UTC unit begun: A unit\n  2026-12-25 09:01 UTC scope s begun: Do the thing\n"
    );
    // search and refers answer over the drawer
    let (search, _) = job_of(Job::RecordSearch, &["thing"], &[("unit", Some("u"))]);
    assert!(text_answer(&f, &search).contains("Do the thing"));
    // a direct old-document address refuses naming the old document and ctx migrate
    let (get, _) = job_of(Job::RecordGet, &["u/state"], &[]);
    let (line, code) = refused(&f, &get);
    assert_eq!(
        line,
        "refused: get: an old document stands at 'u/state' beside the records; run ctx migrate to remove it; check the unit's records (ctx unit diagnose)"
    );
    assert_eq!(code.as_bytes(), b"ERR_SCHEMA_VIOLATION");
    let (prefixed, _) = job_of(Job::RecordGet, &["unit#u/lanes/work/recipe"], &[]);
    let (line, _) = refused(&f, &prefixed);
    assert_eq!(
        line,
        "refused: get: an old document stands at 'u/lanes/work/recipe' beside the records; run ctx migrate to remove it; check the unit's records (ctx unit diagnose)"
    );
    // an old-document address that names no old document still names nothing
    let mut clean = Fake::new();
    clean.record(
        "u",
        &record(
            vec![
                line_field("objective", &["A unit"]),
                line_field("status", &["active"]),
            ],
            Some("2026-12-25T09:00:00.000001Z"),
            1,
        ),
    );
    let (absent, _) = job_of(Job::RecordGet, &["u/state"], &[]);
    let (line, code) = refused(&clean, &absent);
    assert_eq!(
        line,
        "refused: get: u/state names nothing; check the address"
    );
    assert_eq!(code.as_bytes(), b"ERR_ENTITY_NOT_FOUND");
    // history and refers answer the same refusal for a standing old document
    let (hist, _) = job_of(Job::RecordHistory, &["unit#u/state"], &[]);
    let (line, _) = refused(&f, &hist);
    assert_eq!(
        line,
        "refused: history: an old document stands at 'u/state' beside the records; run ctx migrate to remove it; check the unit's records (ctx unit diagnose)"
    );
    let (refers, _) = job_of(Job::RecordRefers, &["unit#u/state"], &[]);
    let (line, _) = refused(&f, &refers);
    assert_eq!(
        line,
        "refused: refers: an old document stands at 'u/state' beside the records; run ctx migrate to remove it; check the unit's records (ctx unit diagnose)"
    );
}

// ---------------------------------------------------------------- lane reads

fn lane_reads_fixture() -> Fake {
    let mut f = Fake::new();
    f.record(
        "garden",
        &record(
            vec![
                line_field("objective", &["Water the garden"]),
                line_field("status", &["active"]),
            ],
            Some("2026-12-25T09:00:00.000001Z"),
            1,
        ),
    );
    f.record(
        "garden/lane/silent-lane",
        &record(
            vec![
                block_field(
                    "brief",
                    "goal: Wait for a word\nreport: RESULT :: what it carries",
                ),
                line_field("handed_from", &["unit#garden"]),
            ],
            Some("2026-12-25T09:05:00.000005Z"),
            1,
        ),
    );
    f.record(
        "garden/lane/read-datasheet",
        &record(
            vec![
                block_field(
                    "brief",
                    "goal: Read the datasheet\nreport: RESULT :: what it carries",
                ),
                block_field("report", "RESULT ::\n  3.3 V supply"),
                line_field("handed_from", &["unit#garden"]),
            ],
            Some("2026-12-25T09:05:01.000005Z"),
            1,
        ),
    );
    f.record(
        "garden/lane/read-datasheet/journal/first-read",
        &record(
            vec![
                line_field("what", &["Read page one"]),
                line_field("date", &["2026-12-29"]),
            ],
            Some("2026-12-29T08:00:00.000000Z"),
            1,
        ),
    );
    f
}

fn json_get_answer(fake: &Fake, operands: &[&str]) -> String {
    let (mut job, _) = job_of(Job::RecordGet, operands, &[("json", None)]);
    if let Job::RecordGet(jr) = &mut job {
        jr.json = true;
    }
    text_answer(fake, &job)
}

#[test]
fn unwritten_lane_report_refuses_named_error_in_get_json_history_and_old_paths() {
    let f = lane_reads_fixture();
    let pinned = "refused: get: lane report unit#garden/lane/silent-lane/report is not written yet; write it (ctx unit lane report garden silent-lane)";
    for operands in [
        &["unit#garden/lane/silent-lane/report"][..],
        &["garden/lane/silent-lane/report"][..],
    ] {
        let (job, _) = job_of(Job::RecordGet, operands, &[]);
        let (line, code) = refused(&f, &job);
        assert_eq!(line, pinned, "get {operands:?}");
        assert_eq!(code.as_bytes(), b"ERR_ENTITY_NOT_FOUND");
        let (mut job, _) = job_of(Job::RecordGet, operands, &[("json", None)]);
        if let Job::RecordGet(jr) = &mut job {
            jr.json = true;
        }
        let (line, code) = refused(&f, &job);
        assert_eq!(line, pinned, "get --json {operands:?}");
        assert_eq!(code.as_bytes(), b"ERR_ENTITY_NOT_FOUND");
    }
    let history_pinned = "refused: history: lane report unit#garden/lane/silent-lane/report is not written yet; write it (ctx unit lane report garden silent-lane)";
    for operand in [
        "unit#garden/lane/silent-lane/report",
        "garden/lane/silent-lane/report",
    ] {
        let (job, _) = job_of(Job::RecordHistory, &[operand], &[]);
        let (line, code) = refused(&f, &job);
        assert_eq!(line, history_pinned, "history {operand}");
        assert_eq!(code.as_bytes(), b"ERR_ENTITY_NOT_FOUND");
    }
    // A section address on an unwritten report keeps naming nothing, not the report miss.
    let (job, _) = job_of(
        Job::RecordGet,
        &["unit#garden/lane/silent-lane/report/RESULT"],
        &[],
    );
    let (line, code) = refused(&f, &job);
    assert_eq!(
        line,
        "refused: get: unit#garden/lane/silent-lane/report/RESULT names nothing; a lane report section address is unit#garden/lane/silent-lane/report/<SECTION>, a head the written report holds, and ctx unit get unit#garden/lane/silent-lane shows the brief, journal, and the report's sections (ctx unit lane report garden silent-lane writes the report)",
        "section of an unwritten report"
    );
    assert_eq!(code.as_bytes(), b"ERR_ENTITY_NOT_FOUND");
    // A section absent from a written report still names nothing.
    let (job, _) = job_of(
        Job::RecordGet,
        &["unit#garden/lane/read-datasheet/report/NO_SUCH"],
        &[],
    );
    let (line, code) = refused(&f, &job);
    assert_eq!(
        line,
        "refused: get: unit#garden/lane/read-datasheet/report/NO_SUCH names nothing; a lane report section address is unit#garden/lane/read-datasheet/report/<SECTION>, a head the written report holds, and ctx unit get unit#garden/lane/read-datasheet shows the brief, journal, and the report's sections (ctx unit lane report garden read-datasheet writes the report)"
    );
    assert_eq!(code.as_bytes(), b"ERR_ENTITY_NOT_FOUND");
    // A written report still answers its section.
    assert!(
        json_get_answer(&f, &["unit#garden/lane/read-datasheet/report/RESULT"])
            .contains("\"text\":\"3.3 V supply\"")
    );
}

#[test]
fn empty_lane_journal_answers_one_line_and_json_entries() {
    let f = lane_reads_fixture();
    for operand in [
        "unit#garden/lane/silent-lane/journal",
        "garden/lane/silent-lane/journal",
    ] {
        let (job, _) = job_of(Job::RecordGet, &[operand], &[]);
        let out = text_answer(&f, &job);
        assert_eq!(
            out, "unit#garden/lane/silent-lane/journal: no journal entries yet\n",
            "empty journal {operand}"
        );
    }
    let json = json_get_answer(&f, &["unit#garden/lane/silent-lane/journal"]);
    assert_eq!(
        json,
        "{\"address\":\"unit#garden/lane/silent-lane/journal\",\"container\":\"journal\",\"name\":\"silent-lane\",\"entries\":[]}\n"
    );
    // The lane record itself and its brief still answer as records.
    let out = text_answer(
        &f,
        &job_of(Job::RecordGet, &["unit#garden/lane/silent-lane/brief"], &[]).0,
    );
    assert!(out.starts_with("unit#garden/lane/silent-lane/brief: Wait for a word\n"));
}

#[test]
fn lane_journal_json_carries_entries_and_report_section_json_is_section_alone() {
    let f = lane_reads_fixture();
    let journal = json_get_answer(&f, &["unit#garden/lane/read-datasheet/journal"]);
    assert_eq!(
        journal,
        "{\"address\":\"unit#garden/lane/read-datasheet/journal\",\"container\":\"journal\",\"name\":\"read-datasheet\",\"entries\":[{\"address\":\"unit#garden/lane/read-datasheet/journal/first-read\",\"container\":\"journal\",\"name\":\"first-read\",\"what\":\"Read page one\",\"date\":\"2026-12-29\",\"_born\":\"2026-12-29T08:00:00.000000Z\",\"_changed\":\"2026-12-29T08:00:00.000000Z\",\"_change\":\"not_said\",\"_version\":\"1\"}]}\n"
    );
    let section = json_get_answer(&f, &["unit#garden/lane/read-datasheet/report/RESULT"]);
    assert_eq!(
        section,
        "{\"address\":\"unit#garden/lane/read-datasheet/report/RESULT\",\"container\":\"lane\",\"name\":\"RESULT\",\"text\":\"3.3 V supply\"}\n"
    );
    for absent in [
        "\"brief\"",
        "\"report\"",
        "\"handed_from\"",
        "\"_born\"",
        "\"_version\"",
    ] {
        assert!(
            !section.contains(absent),
            "a report section carries no lane field {absent}: {section}"
        );
    }
}

// ---------------------------------------------------------------- round five task seven

#[test]
fn history_before_walks_every_declared_part_of_every_kind_and_none_when_empty() {
    struct Kind {
        name: &'static str,
        address: &'static str,
        key: &'static str,
        fields: fn() -> Vec<Vec<u8>>,
    }
    let kinds = [
        Kind {
            name: "unit",
            address: "unit#u",
            key: "u",
            fields: ctx_core::wire::unit_decl::unit_fields,
        },
        Kind {
            name: "scope",
            address: "unit#u/scope/s",
            key: "u/scope/s",
            fields: ctx_core::wire::unit_decl::scope_fields,
        },
        Kind {
            name: "note",
            address: "unit#u/note/n1",
            key: "u/note/n1",
            fields: ctx_core::wire::unit_decl::note_fields,
        },
        Kind {
            name: "wait",
            address: "unit#u/wait/w1",
            key: "u/wait/w1",
            fields: ctx_core::wire::unit_decl::wait_fields,
        },
        Kind {
            name: "finding",
            address: "unit#u/finding/F",
            key: "u/finding/F",
            fields: ctx_core::wire::unit_decl::finding_fields,
        },
        Kind {
            name: "entry",
            address: "unit#u/entry/e1",
            key: "u/entry/e1",
            fields: ctx_core::wire::unit_decl::entry_fields,
        },
        Kind {
            name: "lane",
            address: "unit#u/lane/l1",
            key: "u/lane/l1",
            fields: ctx_core::wire::unit_decl::lane_fields,
        },
        Kind {
            name: "journal",
            address: "unit#u/lane/l1/journal/j1",
            key: "u/lane/l1/journal/j1",
            fields: ctx_core::wire::unit_decl::journal_fields,
        },
    ];
    let decl_name = |line: &[u8]| -> String {
        let end = line.iter().position(|&c| c == b':').unwrap_or(line.len());
        String::from_utf8_lossy(&line[..end]).trim().to_string()
    };
    let is_block = |line: &[u8]| line.windows(5).any(|w| w == b"block");
    let summary_names = ["objective", "statement", "text", "what", "for", "title"];
    let baseline = |kind: &str, field: &str| -> Vec<Field> {
        let distractor = summary_names
            .iter()
            .find(|n| **n != field)
            .copied()
            .unwrap_or("objective");
        let mut fields = vec![line_field(distractor, &["THE OTHER PART"])];
        if kind == "lane" && field != "handed_from" {
            fields.push(line_field("handed_from", &["unit#u"]));
        }
        fields
    };
    let field_of = |line: &[u8], value: &str| -> Field {
        let name = decl_name(line);
        if is_block(line) {
            block_field(&name, value)
        } else {
            line_field(&name, &[value])
        }
    };
    for k in &kinds {
        for line in (k.fields)() {
            let field = decl_name(&line);
            let old_val = format!("OLD-{field}");
            let new_val = format!("NEW-{field}");
            let mut old_fields = baseline(k.name, &field);
            old_fields.push(field_of(&line, &old_val));
            let old_bytes = record(old_fields, Some("2026-12-20T09:00:00.000001Z"), 1).emit(&[]);
            let mut cur_fields = baseline(k.name, &field);
            cur_fields.push(field_of(&line, &new_val));
            let mut f = Fake::new();
            f.record(
                k.key,
                &record(cur_fields, Some("2026-12-20T09:00:00.000001Z"), 2),
            );
            f.put(
                &format!("_trace/{}/1", k.key),
                &trace_bytes(
                    "unit",
                    k.key,
                    1,
                    "2026-12-29T12:54:00.000000Z",
                    Change::Changed,
                    Some("sample"),
                    Some(&field),
                    &old_bytes,
                ),
            );
            let (job, _) = job_of(Job::RecordHistory, &[k.address], &[]);
            let out = text_answer(&f, &job);
            let want = format!(
                "  2026-12-29 12:54 UTC part {field}, changed: sample; before: {old_val}\n"
            );
            assert!(out.contains(&want), "{} {field}: {out}", k.name);

            let mut f2 = Fake::new();
            let mut cur_fields = baseline(k.name, &field);
            cur_fields.push(field_of(&line, &new_val));
            f2.record(
                k.key,
                &record(cur_fields, Some("2026-12-20T09:00:00.000001Z"), 2),
            );
            let empty_old = record(
                baseline(k.name, &field),
                Some("2026-12-20T09:00:00.000001Z"),
                1,
            )
            .emit(&[]);
            f2.put(
                &format!("_trace/{}/1", k.key),
                &trace_bytes(
                    "unit",
                    k.key,
                    1,
                    "2026-12-29T12:54:00.000000Z",
                    Change::Changed,
                    Some("sample"),
                    Some(&field),
                    &empty_old,
                ),
            );
            let (job, _) = job_of(Job::RecordHistory, &[k.address], &[]);
            let out = text_answer(&f2, &job);
            let want =
                format!("  2026-12-29 12:54 UTC part {field}, changed: sample; before: none\n");
            assert!(
                out.contains(&want),
                "{} {field} empty before: {out}",
                k.name
            );
        }

        let old_refs = [line_field("ref", &["old-a", "old-b"])];
        let new_refs = [line_field("ref", &["new-a"])];
        let mut old_fields = baseline(k.name, "refs");
        old_fields.extend(old_refs.iter().cloned());
        let old_bytes = record(old_fields, Some("2026-12-20T09:00:00.000001Z"), 1).emit(&[]);
        let mut cur_fields = baseline(k.name, "refs");
        cur_fields.extend(new_refs.iter().cloned());
        let mut f = Fake::new();
        f.record(
            k.key,
            &record(cur_fields, Some("2026-12-20T09:00:00.000001Z"), 2),
        );
        f.put(
            &format!("_trace/{}/1", k.key),
            &trace_bytes(
                "unit",
                k.key,
                1,
                "2026-12-29T12:54:00.000000Z",
                Change::Changed,
                Some("sample"),
                Some("refs"),
                &old_bytes,
            ),
        );
        let (job, _) = job_of(Job::RecordHistory, &[k.address], &[]);
        let out = text_answer(&f, &job);
        assert!(
            out.contains(
                "  2026-12-29 12:54 UTC part refs, changed: sample; before: old-a, old-b\n"
            ),
            "{} refs: {out}",
            k.name
        );
        let mut f2 = Fake::new();
        let mut cur_fields = baseline(k.name, "refs");
        cur_fields.extend(new_refs.iter().cloned());
        f2.record(
            k.key,
            &record(cur_fields, Some("2026-12-20T09:00:00.000001Z"), 2),
        );
        let empty_old = record(
            baseline(k.name, "refs"),
            Some("2026-12-20T09:00:00.000001Z"),
            1,
        )
        .emit(&[]);
        f2.put(
            &format!("_trace/{}/1", k.key),
            &trace_bytes(
                "unit",
                k.key,
                1,
                "2026-12-29T12:54:00.000000Z",
                Change::Changed,
                Some("sample"),
                Some("refs"),
                &empty_old,
            ),
        );
        let (job, _) = job_of(Job::RecordHistory, &[k.address], &[]);
        let out = text_answer(&f2, &job);
        assert!(
            out.contains("  2026-12-29 12:54 UTC part refs, changed: sample; before: none\n"),
            "{} refs empty: {out}",
            k.name
        );
    }

    let mut f = Fake::new();
    f.record(
        "u/scope/s",
        &record(
            vec![
                line_field("objective", &["O"]),
                line_field("status", &["in_hand"]),
                line_field("part_of", &["unit#u"]),
                block_field("plan", "[ ] one\n[x] two"),
            ],
            Some("2026-12-20T09:00:00.000001Z"),
            2,
        ),
    );
    let old_plan = record(
        vec![
            line_field("objective", &["O"]),
            line_field("status", &["in_hand"]),
            line_field("part_of", &["unit#u"]),
            block_field("plan", "[ ] one\n[ ] two"),
        ],
        Some("2026-12-20T09:00:00.000001Z"),
        1,
    )
    .emit(&[]);
    f.put(
        "_trace/u/scope/s/1",
        &trace_bytes(
            "unit",
            "u/scope/s",
            1,
            "2026-12-29T12:54:00.000000Z",
            Change::Changed,
            Some("ticked"),
            Some("plan line 2"),
            &old_plan,
        ),
    );
    let (job, _) = job_of(Job::RecordHistory, &["unit#u/scope/s"], &[]);
    let out = text_answer(&f, &job);
    assert!(
        out.contains("  2026-12-29 12:54 UTC part plan line 2, changed: ticked; before: [ ] two\n"),
        "{out}"
    );
}

#[test]
fn finding_details_set_first_time_history_before_is_none() {
    let mut f = Fake::new();
    f.record(
        "garden/finding/READ_RATE",
        &record(
            vec![
                line_field("statement", &["Readings every five minutes"]),
                line_field("status", &["stands"]),
                block_field("details", "Deep detail body"),
            ],
            Some("2026-12-29T09:00:00.000001Z"),
            2,
        ),
    );
    let old = record(
        vec![
            line_field("statement", &["Readings every five minutes"]),
            line_field("status", &["stands"]),
        ],
        Some("2026-12-29T09:00:00.000001Z"),
        1,
    )
    .emit(&[]);
    f.put(
        "_trace/garden/finding/READ_RATE/1",
        &trace_bytes(
            "unit",
            "garden/finding/READ_RATE",
            1,
            "2026-12-29T12:55:00.000000Z",
            Change::Changed,
            Some("first"),
            Some("details"),
            &old,
        ),
    );
    let (job, _) = job_of(Job::RecordHistory, &["unit#garden/finding/READ_RATE"], &[]);
    assert_eq!(
        text_answer(&f, &job),
        "history of unit#garden/finding/READ_RATE\n  2026-12-29 12:55 UTC part details, changed: first; before: none\n"
    );
}

#[test]
fn store_history_diffs_each_changed_field_and_removed_act_without_not_said_line() {
    let old1 = record(
        vec![
            line_field("title", &["Second memo"]),
            line_field("body", &["stands"]),
        ],
        Some("2026-12-29T09:00:00.000001Z"),
        1,
    )
    .emit(&[]);
    let old2 = record(
        vec![
            line_field("title", &["Second memo, better"]),
            line_field("body", &["stands"]),
        ],
        Some("2026-12-29T09:00:00.000001Z"),
        2,
    )
    .emit(&[]);
    let cur = record(
        vec![
            line_field("title", &["Second memo, better"]),
            line_field("body", &["stands, better"]),
        ],
        Some("2026-12-29T09:00:00.000001Z"),
        3,
    )
    .emit(&[]);
    let rows = vec![
        (
            b"_trace/memo/m2/1".to_vec(),
            trace_bytes(
                "store",
                "memo/m2",
                1,
                "2026-12-29T12:53:00.000000Z",
                Change::NotSaid,
                None,
                None,
                &old1,
            ),
        ),
        (
            b"_trace/memo/m2/2".to_vec(),
            trace_bytes(
                "store",
                "memo/m2",
                2,
                "2026-12-29T12:54:00.000000Z",
                Change::NotSaid,
                None,
                None,
                &old2,
            ),
        ),
    ];
    let out = store_history_lines(b"store#memo/m2", b"memo/m2", Some(&cur), &rows, None)
        .expect("store history answers");
    assert_eq!(
        String::from_utf8(out).unwrap(),
        "history of store#memo/m2\n  2026-12-29 12:53 UTC part title, not said; before: Second memo\n  2026-12-29 12:54 UTC part body, not said; before: stands\n"
    );

    let old_absent = record(
        vec![line_field("title", &["New memo"])],
        Some("2026-12-29T09:00:00.000001Z"),
        1,
    )
    .emit(&[]);
    let cur_body = record(
        vec![
            line_field("title", &["New memo"]),
            line_field("body", &["stands"]),
        ],
        Some("2026-12-29T09:00:00.000001Z"),
        2,
    )
    .emit(&[]);
    let rows_absent = vec![(
        b"_trace/memo/m3/1".to_vec(),
        trace_bytes(
            "store",
            "memo/m3",
            1,
            "2026-12-29T12:53:00.000000Z",
            Change::NotSaid,
            None,
            None,
            &old_absent,
        ),
    )];
    let out = store_history_lines(
        b"store#memo/m3",
        b"memo/m3",
        Some(&cur_body),
        &rows_absent,
        None,
    )
    .expect("store history answers");
    assert!(
        String::from_utf8(out)
            .unwrap()
            .contains("  2026-12-29 12:53 UTC part body, not said; before: none\n"),
        "absent field before none"
    );

    let old_ref = record(
        vec![line_field("title", &["T"]), line_field("ref", &["unit#a"])],
        Some("2026-12-29T09:00:00.000001Z"),
        1,
    )
    .emit(&[]);
    let cur_ref = record(
        vec![line_field("title", &["T"]), line_field("ref", &["unit#b"])],
        Some("2026-12-29T09:00:00.000001Z"),
        2,
    )
    .emit(&[]);
    let rows_ref = vec![(
        b"_trace/memo/m4/1".to_vec(),
        trace_bytes(
            "store",
            "memo/m4",
            1,
            "2026-12-29T12:53:00.000000Z",
            Change::NotSaid,
            None,
            None,
            &old_ref,
        ),
    )];
    let out = store_history_lines(
        b"store#memo/m4",
        b"memo/m4",
        Some(&cur_ref),
        &rows_ref,
        None,
    )
    .expect("store history answers");
    assert!(
        String::from_utf8(out)
            .unwrap()
            .contains("  2026-12-29 12:53 UTC part refs, not said; before: unit#a\n"),
        "refs line before its old address"
    );

    let first = record(
        vec![line_field("title", &["First title"])],
        Some("2026-12-29T09:00:00.000001Z"),
        1,
    )
    .emit(&[]);
    let second = record(
        vec![line_field("title", &["Second title"])],
        Some("2026-12-29T09:00:00.000001Z"),
        2,
    )
    .emit(&[]);
    let removal_at = "2026-12-29T12:54:56.982597Z";
    let removed = build_removal_record(b"let it go", removal_at.as_bytes());
    let rows_removed = vec![
        (
            b"_trace/memo/m1/1".to_vec(),
            trace_bytes(
                "store",
                "memo/m1",
                1,
                "2026-12-29T12:53:00.000000Z",
                Change::Changed,
                Some("title moved"),
                Some("title"),
                &first,
            ),
        ),
        (
            b"_trace/memo/m1/2".to_vec(),
            trace_bytes(
                "store",
                "memo/m1",
                2,
                removal_at,
                Change::NotSaid,
                Some("let it go"),
                None,
                &second,
            ),
        ),
    ];
    let out = store_history_lines(
        b"store#memo/m1",
        b"memo/m1",
        None,
        &rows_removed,
        Some(&removed),
    )
    .expect("removed store history answers");
    let text = String::from_utf8(out).unwrap();
    assert_eq!(
        text,
        format!(
            "history of store#memo/m1\n  2026-12-29 12:53 UTC part title, changed: title moved; before: First title\n  removed at {removal_at}: let it go\n"
        )
    );
    assert!(!text.contains("not said"), "{text}");
}

#[test]
fn store_declaration_history_answers_field_lines_no_traces_and_dropped_state() {
    use ctx_core::record_write::declaration::DeclarationRecord;
    use ctx_core::store_decl::declaration_history_lines;
    let decl = |desc: &str, state: Option<&str>, version: u64| -> Vec<u8> {
        let mut dr = DeclarationRecord::new(b"store", b"", b"memo", desc.as_bytes(), b"given")
            .with_fields(vec![b"title: required line".to_vec()])
            .with_remove_never()
            .with_mechanical(vec![
                line_field("_born", &["2026-12-20T09:00:00.000001Z"]),
                line_field("_changed", &["2026-12-20T09:00:00.000001Z"]),
                line_field("_change", &["not_said"]),
                line_field("_version", &[&version.to_string()]),
            ]);
        dr.state = state.map(|s| s.as_bytes().to_vec());
        dr.emit()
    };
    let current = decl("Short memos", None, 1);
    let out = declaration_history_lines(b"store#containers/memo", Some(&current), &[], None)
        .expect("declaration history answers");
    assert_eq!(
        String::from_utf8(out).unwrap(),
        "history of store#containers/memo\n  no traces\n"
    );
    let old = decl("Short memos", None, 1);
    let current2 = decl("Short memos, better", None, 2);
    let trace = trace_bytes(
        "store",
        "_decl/memo",
        1,
        "2026-12-29T12:53:00.000000Z",
        Change::NotSaid,
        None,
        None,
        &old,
    );
    let out = declaration_history_lines(
        b"store#containers/memo",
        Some(&current2),
        &[(b"_trace/_decl/memo/1".to_vec(), trace)],
        None,
    )
    .expect("declaration history answers");
    assert_eq!(
        String::from_utf8(out).unwrap(),
        "history of store#containers/memo\n  2026-12-29 12:53 UTC part description, not said; before: Short memos\n"
    );
    let old_live = decl("Short memos, better", None, 2);
    let dropped = decl("Short memos, better", Some("dropped"), 3);
    let drop_trace = trace_bytes(
        "store",
        "_decl/memo",
        2,
        "2026-12-29T12:54:00.000000Z",
        Change::NotSaid,
        Some("let it go"),
        None,
        &old_live,
    );
    let removed = build_removal_record(b"let it go", b"2026-12-29T12:54:00.000000Z");
    let out = declaration_history_lines(
        b"store#containers/memo",
        Some(&dropped),
        &[(b"_trace/_decl/memo/2".to_vec(), drop_trace)],
        Some(&removed),
    )
    .expect("dropped declaration history answers");
    assert_eq!(
        String::from_utf8(out).unwrap(),
        "history of store#containers/memo\n  2026-12-29 12:54 UTC part state, dropped: let it go; before: none\n  removed at 2026-12-29T12:54:00.000000Z: let it go\n"
    );
    let err = declaration_history_lines(b"store#containers/nope", None, &[], None)
        .expect_err("missing declaration names nothing");
    assert_eq!(
        refusal_line(&err),
        "refused: history: store#containers/nope names nothing; check the address"
    );
}

#[test]
fn status_act_history_shows_the_act_and_why_from_the_record() {
    let make = |unit: &str,
                kind: &str,
                id: &str,
                old_fields: Vec<Field>,
                new_fields: Vec<Field>|
     -> String {
        let mut f = Fake::new();
        f.record(
            unit,
            &record(
                vec![
                    line_field("objective", &["A unit"]),
                    line_field("status", &["active"]),
                ],
                Some("2026-12-25T09:00:00.000001Z"),
                1,
            ),
        );
        let key = format!("{unit}/{kind}/{id}");
        f.record(
            &key,
            &record(new_fields, Some("2026-12-25T09:01:00.000002Z"), 2),
        );
        let old = record(old_fields, Some("2026-12-25T09:01:00.000002Z"), 1).emit(&[]);
        f.put(
            &format!("_trace/{key}/1"),
            &trace_bytes(
                "unit",
                &key,
                1,
                "2026-12-29T12:54:00.000000Z",
                Change::NotSaid,
                None,
                None,
                &old,
            ),
        );
        let address = format!("unit#{key}");
        let (job, _) = job_of(Job::RecordHistory, &[&address], &[]);
        text_answer(&f, &job)
    };
    let scope = make(
        "u",
        "scope",
        "winter",
        vec![
            line_field("objective", &["Do the thing"]),
            line_field("status", &["waiting"]),
            line_field("part_of", &["unit#u"]),
        ],
        vec![
            line_field("objective", &["Do the thing"]),
            line_field("status", &["dropped"]),
            line_field("part_of", &["unit#u"]),
            line_field("dropped_why", &["nowhere"]),
        ],
    );
    assert!(
        scope.contains("  2026-12-29 12:54 UTC part status, dropped: nowhere; before: waiting\n"),
        "{scope}"
    );
    let wait = make(
        "u",
        "wait",
        "w2",
        vec![
            line_field("on", &["human"]),
            line_field("for", &["the ruling"]),
            line_field("status", &["open"]),
        ],
        vec![
            line_field("on", &["human"]),
            line_field("for", &["the ruling"]),
            line_field("status", &["let_go"]),
            line_field("why", &["no budget"]),
        ],
    );
    assert!(
        wait.contains("part status, let go: no budget; before: open\n"),
        "{wait}"
    );
    let finding = make(
        "u",
        "finding",
        "SENSOR_MODEL",
        vec![
            line_field("statement", &["A finding"]),
            line_field("status", &["stands"]),
        ],
        vec![
            line_field("statement", &["A finding"]),
            line_field("status", &["withdrawn"]),
            line_field("withdrawn_why", &["wrong material"]),
        ],
    );
    assert!(
        finding.contains("part status, withdrawn: wrong material; before: stands\n"),
        "{finding}"
    );
    let note = make(
        "u",
        "note",
        "n1",
        vec![
            block_field("text", "A note"),
            line_field("status", &["in_front"]),
        ],
        vec![
            block_field("text", "A note"),
            line_field("status", &["let_go"]),
            line_field("left_why", &["let go: stale"]),
        ],
    );
    assert!(
        note.contains("part status, let go: stale; before: in_front\n"),
        "{note}"
    );
    let entry = make(
        "u",
        "entry",
        "e1",
        vec![
            line_field("what", &["An old entry"]),
            line_field("date", &["2026-12-01"]),
            line_field("status", &["in_front"]),
        ],
        vec![
            line_field("what", &["An old entry"]),
            line_field("date", &["2026-12-01"]),
            line_field("status", &["left"]),
            line_field("left_why", &["let go: dismissed"]),
        ],
    );
    assert!(
        entry.contains("part status, let go: dismissed; before: in_front\n"),
        "{entry}"
    );
}

#[test]
fn scope_reopen_event_reads_reopened() {
    let mut f = Fake::new();
    f.record(
        "u",
        &record(
            vec![
                line_field("objective", &["A unit"]),
                line_field("status", &["active"]),
            ],
            Some("2026-12-29T08:00:00.000001Z"),
            1,
        ),
    );
    let v1 = record(
        vec![
            line_field("objective", &["Winter work"]),
            line_field("status", &["waiting"]),
            line_field("part_of", &["unit#u"]),
        ],
        Some("2026-12-29T08:01:00.000001Z"),
        1,
    )
    .emit(&[]);
    let v2 = record(
        vec![
            line_field("objective", &["Winter work"]),
            line_field("status", &["dropped"]),
            line_field("part_of", &["unit#u"]),
            line_field("dropped_why", &["nowhere"]),
        ],
        Some("2026-12-29T08:01:00.000001Z"),
        2,
    )
    .emit(&[]);
    let cur = record(
        vec![
            line_field("objective", &["Winter work"]),
            line_field("status", &["waiting"]),
            line_field("part_of", &["unit#u"]),
            line_field("dropped_why", &["nowhere"]),
        ],
        Some("2026-12-29T08:01:00.000001Z"),
        3,
    );
    f.record("u/scope/winter", &cur);
    f.put(
        "_trace/u/scope/winter/1",
        &trace_bytes(
            "unit",
            "u/scope/winter",
            1,
            "2026-12-29T12:53:00.000000Z",
            Change::NotSaid,
            Some("nowhere"),
            None,
            &v1,
        ),
    );
    f.put(
        "_trace/u/scope/winter/2",
        &trace_bytes(
            "unit",
            "u/scope/winter",
            2,
            "2026-12-29T12:54:00.000000Z",
            Change::Changed,
            Some("back"),
            None,
            &v2,
        ),
    );
    let (job, _) = job_of(Job::RecordEvents, &["u"], &[]);
    let out = text_answer(&f, &job);
    assert!(out.contains("scope winter dropped: nowhere\n"), "{out}");
    assert!(
        out.contains("reopened unit#u/scope/winter, changed: back\n"),
        "{out}"
    );
    assert!(
        !out.contains("part status, changed: back"),
        "a reopened scope reads reopened, never an update: {out}"
    );
}

#[test]
fn lane_brief_report_and_section_history_show_their_part_alone() {
    let handed = line_field("handed_from", &["unit#u/scope/s"]);
    let v1 = record(
        vec![
            block_field("brief", "goal: Old goal\nbranch: main"),
            handed.clone(),
        ],
        Some("2026-12-29T08:00:00.000001Z"),
        1,
    )
    .emit(&[]);
    let v2 = record(
        vec![
            block_field("brief", "goal: New goal\nbranch: main"),
            handed.clone(),
        ],
        Some("2026-12-29T08:00:00.000001Z"),
        2,
    )
    .emit(&[]);
    let v3 = record(
        vec![
            block_field("brief", "goal: New goal\nbranch: main"),
            block_field("report", "RESULT ::\n  3.3 V supply"),
            handed.clone(),
        ],
        Some("2026-12-29T08:00:00.000001Z"),
        3,
    )
    .emit(&[]);
    let cur = record(
        vec![
            block_field("brief", "goal: New goal\nbranch: main"),
            block_field("report", "RESULT ::\n  5 V supply"),
            handed,
        ],
        Some("2026-12-29T08:00:00.000001Z"),
        4,
    );
    let mut f = Fake::new();
    f.record("u/lane/l1", &cur);
    f.put(
        "_trace/u/lane/l1/1",
        &trace_bytes(
            "unit",
            "u/lane/l1",
            1,
            "2026-12-29T12:50:00.000000Z",
            Change::NotSaid,
            None,
            None,
            &v1,
        ),
    );
    f.put(
        "_trace/u/lane/l1/2",
        &trace_bytes(
            "unit",
            "u/lane/l1",
            2,
            "2026-12-29T12:51:00.000000Z",
            Change::NotSaid,
            None,
            None,
            &v2,
        ),
    );
    f.put(
        "_trace/u/lane/l1/3",
        &trace_bytes(
            "unit",
            "u/lane/l1",
            3,
            "2026-12-29T12:52:00.000000Z",
            Change::NotSaid,
            None,
            None,
            &v3,
        ),
    );
    let brief = text_answer(
        &f,
        &job_of(Job::RecordHistory, &["unit#u/lane/l1/brief"], &[]).0,
    );
    assert_eq!(
        brief,
        "history of unit#u/lane/l1/brief\n  2026-12-29 12:50 UTC part brief, not said; before: goal: Old goal branch: main\n"
    );
    assert!(!brief.contains("handed_from"), "{brief}");
    let report = text_answer(
        &f,
        &job_of(Job::RecordHistory, &["unit#u/lane/l1/report"], &[]).0,
    );
    assert_eq!(
        report,
        "history of unit#u/lane/l1/report\n  2026-12-29 12:51 UTC part report, not said; before: none\n  2026-12-29 12:52 UTC part report, not said; before: RESULT :: 3.3 V supply\n"
    );
    assert!(!report.contains("handed_from"), "{report}");
    let section = text_answer(
        &f,
        &job_of(Job::RecordHistory, &["unit#u/lane/l1/report/RESULT"], &[]).0,
    );
    assert_eq!(
        section,
        "history of unit#u/lane/l1/report/RESULT\n  2026-12-29 12:51 UTC part report/RESULT, not said; before: none\n  2026-12-29 12:52 UTC part report/RESULT, not said; before: 3.3 V supply\n"
    );
    assert!(!section.contains("handed_from"), "{section}");
}

#[test]
fn reopened_active_unit_get_omits_outcome_until_closed() {
    let mut f = Fake::new();
    f.record(
        "gone",
        &record(
            vec![
                line_field("title", &["gone"]),
                line_field("objective", &["A unit that closes"]),
                line_field("status", &["active"]),
                line_field("outcome", &["nothing was needed"]),
            ],
            Some("2026-12-25T09:00:00.000001Z"),
            3,
        ),
    );
    let active = text_answer(&f, &job_of(Job::RecordGet, &["unit#gone"], &[]).0);
    assert!(active.contains("  status: active\n"), "{active}");
    assert!(!active.contains("outcome:"), "{active}");
    let active_json = json_get_answer(&f, &["unit#gone"]);
    assert!(!active_json.contains("\"outcome\""), "{active_json}");
    f.record(
        "gone",
        &record(
            vec![
                line_field("title", &["gone"]),
                line_field("objective", &["A unit that closes"]),
                line_field("status", &["closed"]),
                line_field("outcome", &["nothing was needed"]),
            ],
            Some("2026-12-25T09:00:00.000001Z"),
            4,
        ),
    );
    let closed = text_answer(&f, &job_of(Job::RecordGet, &["unit#gone"], &[]).0);
    assert!(
        closed.contains("  outcome: nothing was needed\n"),
        "{closed}"
    );
    let closed_json = json_get_answer(&f, &["unit#gone"]);
    assert!(
        closed_json.contains("\"outcome\":\"nothing was needed\""),
        "{closed_json}"
    );
}

#[test]
fn refers_closed_unit_refusal_notes_closed_units_left_out() {
    let mut f = Fake::new();
    f.record(
        "closedu",
        &record(
            vec![
                line_field("objective", &["Closed unit"]),
                line_field("status", &["closed"]),
            ],
            Some("2026-12-25T09:00:00.000001Z"),
            1,
        ),
    );
    f.record(
        "closedu/scope/first",
        &record(
            vec![
                line_field("objective", &["First scope"]),
                line_field("status", &["concluded"]),
                line_field("part_of", &["unit#closedu"]),
            ],
            Some("2026-12-25T09:01:00.000002Z"),
            1,
        ),
    );
    f.record(
        "closedu/finding/F",
        &record(
            vec![
                line_field("statement", &["Refers to first"]),
                line_field("status", &["stands"]),
                line_field("ref", &["unit#closedu/scope/first"]),
            ],
            Some("2026-12-25T09:02:00.000003Z"),
            1,
        ),
    );
    let (job, _) = job_of(Job::RecordRefers, &["unit#closedu/scope/first"], &[]);
    let (line, code) = refused(&f, &job);
    assert_eq!(
        line,
        "refused: refers: nothing refers to unit#closedu/scope/first; closed units were left out (add --all); check the address or read it whole (ctx unit get unit#closedu/scope/first)"
    );
    assert_eq!(code.as_bytes(), b"ERR_ENTITY_NOT_FOUND");
    let (all_job, _) = job_of(
        Job::RecordRefers,
        &["unit#closedu/scope/first"],
        &[("all", None)],
    );
    assert_eq!(
        text_answer(&f, &all_job),
        "what refers to unit#closedu/scope/first:\n  unit#closedu/finding/F\n"
    );
}
