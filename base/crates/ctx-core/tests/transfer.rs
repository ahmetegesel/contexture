//! unit.transfer called with data: the two units' turn, the plan's changed artifacts, the answer's
//! wire, the dry run's empty plan, the refusals and their order, and the selectors a door lists.
//! A fixed world, no storage and no process.

#![cfg(test)]

use ctx_core::contract::{
    Answer, Ask, Data, Decision, Function, GroupAnswer, Key, Lacked, Landing, ListAnswer, Plan,
    Refusal, RefusalKind, RhythmInForce, SelectorWord, TurnSet, Unit, Write,
};
use ctx_core::job::{Board, Caller, Job, Listed, Mode, SelectorList, Transfer};
use ctx_core::model::{Art, BlockKind};

fn state(anchor: &str, status: &str) -> String {
    format!(
        "status: {status}\ncurrent_anchor: {anchor}\nobjective: \"a unit naming unit#xa/task/t1\"\nrepos: []\n"
    )
}

const SRC_BACKLOG: &str = "@task t1\n  STATUS: TODO\n  OBJECTIVE: \"the moving task\"\n  REFS: [unit#xa/entry/2026-09-27-e1]\n\n@task t2\n  STATUS: DONE\n  OBJECTIVE: \"the done task\"\n";
const SRC_KNOWLEDGE: &str =
    "@finding F1\n  REF: \"unit#xa/task/t1\"\n  SUMMARY ::\n    the finding\n";
const SRC_JOURNAL: &str = "@entry 2026-09-27-e1\n  ANCHOR: A1\n  WHAT: \"the first\"\n  THREAD: none\n  REF: \"unit#xa/task/t1\"\n\n@entry 2026-09-27-e2\n  ANCHOR: A1\n  WHAT: \"the closed one\"\n  THREAD: none\n\n@entry 2026-09-27-e3\n  ANCHOR: A1\n  WHAT: \"closes the second\"\n  THREAD: none\n  CLOSES: 2026-09-27-e2 (done: closed)\n";
const RECIPE: &str = "@recipe l1 for unit#xa/task/t1\n  UNIT: xa\n  TASKS: unit#xa/task/t1\n\nREFS ::\n  unit#xa/task/t1 the first task\n";
const OTHER_BACKLOG: &str =
    "@task u1t\n  STATUS: TODO\n  OBJECTIVE: \"the outside task\"\n  REFS: [unit#xa/task/t1]\n";
const OTHER_JOURNAL: &str = "@entry u1e\n  ANCHOR: A1\n  WHAT: \"the outside entry\"\n  THREAD: none\n  REF: \"unit#xa/task/t1\"\n";
const OTHER_RECIPE: &str = "@recipe ol for unit#xa/task/t1\n  TASKS: unit#xa/task/t1\n";

struct Fixture {
    src_state: String,
    tgt_state: String,
    src_backlog: String,
    src_knowledge: String,
    src_journal: String,
    tgt_backlog: Option<String>,
    tgt_knowledge: Option<String>,
    tgt_journal: Option<String>,
    lane: Option<String>,
    lane_journal: Option<String>,
    lane_report: Option<String>,
    src_journal_absent: bool,
    other: bool,
    closed_other: bool,
    tasks: Vec<Vec<u8>>,
    findings: Vec<Vec<u8>>,
    entries: Vec<Vec<u8>>,
    groups: Vec<Vec<u8>>,
    dry: bool,
    source: Vec<u8>,
    target: Vec<u8>,
    date: Option<Vec<u8>>,
    epoch: Option<Vec<u8>>,
}

impl Fixture {
    fn new() -> Fixture {
        Fixture {
            src_state: state("A1", "ACTIVE"),
            tgt_state: state("A2", "ACTIVE"),
            src_backlog: SRC_BACKLOG.to_string(),
            src_knowledge: SRC_KNOWLEDGE.to_string(),
            src_journal: SRC_JOURNAL.to_string(),
            tgt_backlog: None,
            tgt_knowledge: None,
            tgt_journal: Some(String::new()),
            lane: Some(RECIPE.to_string()),
            lane_journal: None,
            lane_report: None,
            src_journal_absent: false,
            other: false,
            closed_other: false,
            tasks: vec![b"t1".to_vec()],
            findings: vec![b"F1".to_vec()],
            entries: vec![b"2026-09-27-e1".to_vec()],
            groups: Vec::new(),
            dry: false,
            source: b"xa".to_vec(),
            target: b"xb".to_vec(),
            date: Some(b"2026-09-27".to_vec()),
            epoch: Some(b"1790000200".to_vec()),
        }
    }

    fn job(&self) -> Transfer {
        Transfer {
            caller: Caller::default(),
            source: self.source.clone(),
            target: self.target.clone(),
            dry: self.dry,
            tasks: SelectorList::Handed(self.tasks.clone()),
            findings: SelectorList::Handed(self.findings.clone()),
            entries: SelectorList::Handed(self.entries.clone()),
            groups: SelectorList::Handed(self.groups.clone()),
            date: self.date.clone(),
            epoch: self.epoch.clone(),
            extra: Vec::new(),
        }
    }

    fn data(&self) -> Data {
        let mut asks = Vec::new();
        asks.push(group(
            &[b"xa/state"],
            vec![Some(self.src_state.clone().into_bytes())],
        ));
        asks.push(group(
            &[b"xb/state"],
            vec![Some(self.tgt_state.clone().into_bytes())],
        ));
        let mut src = vec![b"xa/state".to_vec(), b"xa/backlog".to_vec()];
        if !self.src_journal_absent {
            src.push(b"xa/journal".to_vec());
        }
        src.push(b"xa/knowledge".to_vec());
        if self.lane.is_some() {
            src.push(b"xa/lanes/l1/recipe".to_vec());
        }
        if self.lane_journal.is_some() {
            src.push(b"xa/lanes/l1/journal".to_vec());
        }
        if self.lane_report.is_some() {
            src.push(b"xa/lanes/l1/report".to_vec());
        }
        asks.push(prefix(b"xa/", &src));
        asks.push(group(
            &[b"xa/state"],
            vec![Some(self.src_state.clone().into_bytes())],
        ));
        asks.push(group(
            &[b"xa/backlog"],
            vec![Some(self.src_backlog.clone().into_bytes())],
        ));
        if !self.src_journal_absent {
            asks.push(group(
                &[b"xa/journal"],
                vec![Some(self.src_journal.clone().into_bytes())],
            ));
        }
        asks.push(group(
            &[b"xa/knowledge"],
            vec![Some(self.src_knowledge.clone().into_bytes())],
        ));
        if let Some(recipe) = &self.lane {
            asks.push(group(
                &[b"xa/lanes/l1/recipe"],
                vec![Some(recipe.clone().into_bytes())],
            ));
        }
        if let Some(j) = &self.lane_journal {
            asks.push(group(
                &[b"xa/lanes/l1/journal"],
                vec![Some(j.clone().into_bytes())],
            ));
        }
        if let Some(r) = &self.lane_report {
            asks.push(group(
                &[b"xa/lanes/l1/report"],
                vec![Some(r.clone().into_bytes())],
            ));
        }
        let mut tgt = vec![b"xb/state".to_vec()];
        if let Some(b) = &self.tgt_backlog {
            tgt.push(b"xb/backlog".to_vec());
            let _ = b;
        }
        if self.tgt_journal.is_some() {
            tgt.push(b"xb/journal".to_vec());
        }
        if self.tgt_knowledge.is_some() {
            tgt.push(b"xb/knowledge".to_vec());
        }
        asks.push(prefix(b"xb/", &tgt));
        asks.push(group(
            &[b"xb/state"],
            vec![Some(self.tgt_state.clone().into_bytes())],
        ));
        if let Some(b) = &self.tgt_backlog {
            asks.push(group(&[b"xb/backlog"], vec![Some(b.clone().into_bytes())]));
        }
        if let Some(j) = &self.tgt_journal {
            asks.push(group(&[b"xb/journal"], vec![Some(j.clone().into_bytes())]));
        }
        if let Some(k) = &self.tgt_knowledge {
            asks.push(group(
                &[b"xb/knowledge"],
                vec![Some(k.clone().into_bytes())],
            ));
        }
        let mut all = vec![b"xa/state".to_vec(), b"xb/state".to_vec()];
        if self.other {
            all.push(b"u1/state".to_vec());
        }
        if self.closed_other {
            all.push(b"u2/state".to_vec());
        }
        asks.push(prefix(b"", &all));
        asks.push(group(
            &[b"xa/state"],
            vec![Some(self.src_state.clone().into_bytes())],
        ));
        asks.push(group(
            &[b"xb/state"],
            vec![Some(self.tgt_state.clone().into_bytes())],
        ));
        if self.other {
            asks.push(group(
                &[b"u1/state"],
                vec![Some(state("A1", "ACTIVE").into_bytes())],
            ));
        }
        if self.closed_other {
            asks.push(group(
                &[b"u2/state"],
                vec![Some(state("A1", "CLOSED").into_bytes())],
            ));
        }
        if self.other {
            asks.push(prefix(
                b"u1/",
                &[
                    b"u1/state".to_vec(),
                    b"u1/backlog".to_vec(),
                    b"u1/journal".to_vec(),
                    b"u1/lanes/ol/recipe".to_vec(),
                ],
            ));
            asks.push(group(
                &[b"u1/state"],
                vec![Some(state("A1", "ACTIVE").into_bytes())],
            ));
            asks.push(group(
                &[b"u1/backlog"],
                vec![Some(OTHER_BACKLOG.as_bytes().to_vec())],
            ));
            asks.push(group(
                &[b"u1/journal"],
                vec![Some(OTHER_JOURNAL.as_bytes().to_vec())],
            ));
            asks.push(group(
                &[b"u1/lanes/ol/recipe"],
                vec![Some(OTHER_RECIPE.as_bytes().to_vec())],
            ));
        }
        Data::with(asks)
    }
}

fn group(keys: &[&[u8]], vals: Vec<Option<Vec<u8>>>) -> Ask {
    Ask::Group {
        keys: keys.iter().map(|k| Key::new(k.to_vec())).collect(),
        answer: GroupAnswer::Keys(vals),
    }
}

fn prefix(p: &[u8], keys: &[Vec<u8>]) -> Ask {
    Ask::Prefix {
        prefix: Key::new(p.to_vec()),
        answer: ListAnswer::Keys(keys.to_vec()),
    }
}

fn planned(d: Decision) -> Plan {
    match d {
        Decision::Planned(p) => p,
        other => panic!("expected a plan, got {other:?}"),
    }
}

fn refused(d: Decision) -> Refusal {
    match d {
        Decision::Refused(r) => *r,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn keys(plan: &Plan) -> Vec<String> {
    plan.writes
        .iter()
        .map(|w| match w {
            Write::Put { key, .. } => String::from_utf8_lossy(key.as_bytes()).to_string(),
            _ => "?".to_string(),
        })
        .collect()
}

fn put<'a>(plan: &'a Plan, key: &[u8]) -> &'a [u8] {
    plan.put(&Key::new(key.to_vec())).expect("the write")
}

fn answer_wire(job: &Transfer, data: &Data) -> String {
    let answer = ctx_core::transfer::answer_transfer(job, data, &Plan::read(), &Landing::all())
        .expect("the answer");
    String::from_utf8(answer.wire()).expect("the wire's bytes")
}

#[test]
fn the_transfer_writes_and_names_the_two_units_turn_in_name_order() {
    let mut f = Fixture::new();
    let job = Job::Transfer(f.job());
    assert_eq!(job.mode(), Mode::Write);
    assert_eq!(job.function(), Function::Transfer);
    assert_eq!(
        job.turn_set(),
        TurnSet::Units(vec![
            Unit::new(b"xa").expect("the source"),
            Unit::new(b"xb").expect("the target")
        ])
    );
    f.dry = true;
    assert_eq!(Job::Transfer(f.job()).turn_set(), TurnSet::none());
}

// TR-10 [the-record-r-xfer1]
// TR-31 [the-record-r-xfer1]
// TR-32 [the-record-r-xfer1]
// TR-34 [the-record-r-xfer1]
#[test]
fn the_full_move_plans_both_units_and_answers_todays_wire() {
    let f = Fixture::new();
    let job = f.job();
    let data = f.data();
    let plan = planned(Job::Transfer(job.clone()).decide(&data));
    let mut got = keys(&plan);
    got.sort();
    assert_eq!(
        got,
        vec![
            "xa/backlog",
            "xa/journal",
            "xa/knowledge",
            "xa/lanes/l1/recipe",
            "xa/state",
            "xb/backlog",
            "xb/journal",
            "xb/knowledge",
            "xb/state",
        ]
    );
    let target_journal = String::from_utf8_lossy(put(&plan, b"xb/journal")).to_string();
    assert!(
        target_journal.starts_with("@entry 2026-09-27-e1\n  ANCHOR: A2\n  WHAT: \"the first\"\n")
    );
    assert!(target_journal.contains("  REF: \"unit#xb/task/t1\"\n"));
    assert!(target_journal.contains("  REF: \"unit#xa/entry/2026-09-27-e1\"\n"));
    assert!(!target_journal.contains("CLOSES"));
    let target_backlog = String::from_utf8_lossy(put(&plan, b"xb/backlog")).to_string();
    assert!(target_backlog.starts_with("@task t1\n  STATUS: TODO\n"));
    assert!(target_backlog.contains("  REFS: [unit#xa/entry/2026-09-27-e1]\n"));
    let source_backlog = String::from_utf8_lossy(put(&plan, b"xa/backlog")).to_string();
    assert!(!source_backlog.contains("@task t1"));
    assert!(source_backlog.contains("@task t2"));
    let target_knowledge = String::from_utf8_lossy(put(&plan, b"xb/knowledge")).to_string();
    assert!(target_knowledge.contains("@finding F1"));
    assert!(target_knowledge.contains("  REF: \"unit#xb/task/t1\"\n"));
    let source_knowledge = String::from_utf8_lossy(put(&plan, b"xa/knowledge")).to_string();
    assert!(!source_knowledge.contains("@finding F1"));
    let recipe = String::from_utf8_lossy(put(&plan, b"xa/lanes/l1/recipe")).to_string();
    assert!(recipe.contains("  TASKS: unit#xb/task/t1\n"));
    assert!(recipe.contains("  unit#xb/task/t1 the first task\n"));
    assert!(recipe.contains("@recipe l1 for unit#xa/task/t1"));
    let src_state = String::from_utf8_lossy(put(&plan, b"xa/state")).to_string();
    assert!(src_state.contains("objective: \"a unit naming unit#xb/task/t1\""));
    let source_journal = String::from_utf8_lossy(put(&plan, b"xa/journal")).to_string();
    assert!(source_journal.contains("  REF: \"unit#xb/task/t1\"\n"));
    assert!(source_journal.contains("  CLOSES: 2026-09-27-e1 (superseded: moved to unit xb)\n"));
    assert!(source_journal.contains(
        "@entry 2026-09-27-event-1790000200\n  ANCHOR: A1\n  WHAT: \"moved to unit xb: tasks t1; findings F1; entries 2026-09-27-e1\"\n  THREAD: none\n"
    ));
    assert!(source_journal.ends_with("  REF: \"unit#xb/entry/2026-09-27-e1\"\n  REF: \"unit#xb/task/t1\"\n  REF: \"unit#xb/finding/F1\"\n  CLOSES: 2026-09-27-e1 (superseded: moved to unit xb)\n"));
    assert!(plan.hooks.is_empty());
    let wire = answer_wire(&job, &data);
    assert!(wire.starts_with("{\"source\":\"xa\",\"target\":\"xb\",\"dry_run\":false,"));
    assert!(wire.contains("\"tasks\":[\"t1\"]"));
    assert!(wire.contains("\"findings\":[\"F1\"]"));
    assert!(wire.contains("\"entries\":[\"2026-09-27-e1\"]"));
    assert!(wire.contains("\"pointer\":\"2026-09-27-event-1790000200\""));
    assert!(wire.contains("\"forwarded\":7"), "{wire}");
    assert!(wire.contains("\"outside\":[]"));
}

// TR-46 [the-record-r-xfer1]
#[test]
fn a_dry_run_plans_no_write_and_answers_the_same_names() {
    let mut f = Fixture::new();
    f.dry = true;
    let job = f.job();
    let plan = planned(Job::Transfer(job.clone()).decide(&f.data()));
    assert!(plan.writes.is_empty());
    let wire = answer_wire(&job, &f.data());
    assert!(wire.contains("\"dry_run\":true"));
    assert!(wire.contains("\"pointer\":\"2026-09-27-event-1790000200\""));
    assert!(wire.contains("\"forwarded\":7"), "{wire}");
}

// TR-49 [the-record-r-xfer1]
#[test]
fn the_outside_referrers_are_listed_and_never_planned() {
    let mut f = Fixture::new();
    f.other = true;
    f.closed_other = true;
    let job = f.job();
    let plan = planned(Job::Transfer(job.clone()).decide(&f.data()));
    assert!(!keys(&plan).iter().any(|k| k.starts_with("u1/")));
    let wire = answer_wire(&job, &f.data());
    assert!(wire.contains(
        "\"outside\":[{\"unit\":\"u1\",\"kind\":\"task\",\"id\":\"u1t\",\"ref\":\"unit#xa/task/t1\"},{\"unit\":\"u1\",\"kind\":\"entry\",\"id\":\"u1e\",\"ref\":\"unit#xa/task/t1\"},{\"unit\":\"u1\",\"kind\":\"lane_recipe\",\"id\":\"ol\",\"ref\":\"unit#xa/task/t1\"}]"
    ));
    assert!(!wire.contains("u2"));
}

#[test]
fn both_payload_keys_are_needed_before_the_date_is_checked() {
    let mut f = Fixture::new();
    f.date = Some(b"bad".to_vec());
    f.epoch = None;
    let r = refused(Job::Transfer(f.job()).decide(&f.data()));
    assert_eq!(r.code.as_bytes(), b"ERR_INVALID_ARGUMENT");
    assert_eq!(
        r.kind,
        RefusalKind::MissingPayloadKey {
            key: b"epoch".to_vec()
        }
    );

    let mut f = Fixture::new();
    f.date = Some(b"bad".to_vec());
    f.epoch = Some(b"x".to_vec());
    let r = refused(Job::Transfer(f.job()).decide(&f.data()));
    assert_eq!(r.kind, RefusalKind::DateMalformed);
}

// TR-08 [the-record-r-xfer1]
// TR-09 [the-record-r-xfer1]
// TR-11 [the-record-r-xfer1]
// TR-21 [the-record-r-xfer1]
// TR-23 [the-record-r-xfer1]
// TR-28 [the-record-r-xfer1]
// TR-33 [the-record-r-xfer1]
// TR-47 [the-record-r-xfer1]
#[test]
fn the_shape_refusals_name_todays_values() {
    let mut f = Fixture::new();
    f.target = b"xa".to_vec();
    let r = refused(Job::Transfer(f.job()).decide(&f.data()));
    assert_eq!(r.code.as_bytes(), b"ERR_INVALID_ARGUMENT");
    assert_eq!(
        r.kind,
        RefusalKind::TransferSameUnit {
            unit: b"xa".to_vec()
        }
    );

    let mut f = Fixture::new();
    f.tasks.clear();
    f.findings.clear();
    f.entries.clear();
    let r = refused(Job::Transfer(f.job()).decide(&f.data()));
    assert_eq!(r.kind, RefusalKind::TransferNoSelector);

    let mut f = Fixture::new();
    f.tasks = vec![b"t2".to_vec()];
    let r = refused(Job::Transfer(f.job()).decide(&f.data()));
    assert_eq!(r.code.as_bytes(), b"ERR_INVALID_TRANSITION");
    assert_eq!(
        r.kind,
        RefusalKind::TransferDoneTask {
            slug: b"t2".to_vec()
        }
    );

    let mut f = Fixture::new();
    f.entries = vec![b"2026-09-27-e2".to_vec()];
    let r = refused(Job::Transfer(f.job()).decide(&f.data()));
    assert_eq!(
        r.kind,
        RefusalKind::TransferClosedEntry {
            slug: b"2026-09-27-e2".to_vec(),
            unit: b"xa".to_vec()
        }
    );

    let mut f = Fixture::new();
    f.groups = vec![b"nosuch".to_vec()];
    let r = refused(Job::Transfer(f.job()).decide(&f.data()));
    assert_eq!(
        r.kind,
        RefusalKind::TransferEmptyGroup {
            group: b"nosuch".to_vec(),
            unit: b"xa".to_vec()
        }
    );

    let mut f = Fixture::new();
    f.src_knowledge = "@finding F_OLD\n  SUMMARY ::\n    old\n\n@finding F_NEW\n  SUPERSEDES: F_OLD (newer)\n  SUMMARY ::\n    new\n".to_string();
    f.findings = vec![b"F_OLD".to_vec()];
    let r = refused(Job::Transfer(f.job()).decide(&f.data()));
    assert_eq!(
        r.kind,
        RefusalKind::TransferChain {
            name: b"F_OLD".to_vec(),
            unit: b"xa".to_vec()
        }
    );

    let mut f = Fixture::new();
    f.tgt_state = state("B7", "ACTIVE");
    let r = refused(Job::Transfer(f.job()).decide(&f.data()));
    assert_eq!(r.code.as_bytes(), b"ERR_STORAGE_CORRUPT");
    assert_eq!(
        r.kind,
        RefusalKind::UnitAnchorMalformed {
            unit: b"xb".to_vec(),
            anchor: b"B7".to_vec()
        }
    );
}

// TR-19 [the-record-r-xfer1]
#[test]
fn a_legacy_duplicate_refuses_by_entry_and_by_group() {
    let mut f = Fixture::new();
    f.src_journal = "@entry D1\n  ANCHOR: A1\n  WHAT: \"one\"\n  THREAD: none\n  GROUP: g4\n\n@entry D1\n  ANCHOR: A1\n  WHAT: \"two\"\n  THREAD: none\n  GROUP: g4\n".to_string();
    f.entries = vec![b"D1".to_vec()];
    f.tasks.clear();
    f.findings.clear();
    let r = refused(Job::Transfer(f.job()).decide(&f.data()));
    assert_eq!(
        r.kind,
        RefusalKind::TransferLegacyDuplicate {
            slug: b"D1".to_vec(),
            unit: b"xa".to_vec()
        }
    );

    let mut f = Fixture::new();
    f.src_journal = "@entry D1\n  ANCHOR: A1\n  WHAT: \"one\"\n  THREAD: none\n  GROUP: g4\n\n@entry D1\n  ANCHOR: A1\n  WHAT: \"two\"\n  THREAD: none\n  GROUP: g4\n".to_string();
    f.entries.clear();
    f.tasks.clear();
    f.findings.clear();
    f.groups = vec![b"g4".to_vec()];
    let r = refused(Job::Transfer(f.job()).decide(&f.data()));
    assert_eq!(
        r.kind,
        RefusalKind::TransferLegacyDuplicate {
            slug: b"D1".to_vec(),
            unit: b"xa".to_vec()
        }
    );
}

// TR-25 [the-record-r-xfer1]
#[test]
fn a_target_collision_refuses_naming_the_target() {
    let mut f = Fixture::new();
    f.tgt_backlog =
        Some("@task t1\n  STATUS: TODO\n  OBJECTIVE: \"the target task\"\n".to_string());
    let r = refused(Job::Transfer(f.job()).decide(&f.data()));
    assert_eq!(
        r.kind,
        RefusalKind::TaskExists {
            slug: b"t1".to_vec(),
            unit: b"xb".to_vec()
        }
    );

    let mut f = Fixture::new();
    f.tgt_knowledge = Some("@finding F1\n  SUMMARY ::\n    the target finding\n".to_string());
    let r = refused(Job::Transfer(f.job()).decide(&f.data()));
    assert_eq!(
        r.kind,
        RefusalKind::FindingExists {
            name: b"F1".to_vec(),
            unit: b"xb".to_vec()
        }
    );

    let mut f = Fixture::new();
    f.tgt_journal = Some(
        "@entry 2026-09-27-e1\n  ANCHOR: A1\n  WHAT: \"the target entry\"\n  THREAD: none\n"
            .to_string(),
    );
    let r = refused(Job::Transfer(f.job()).decide(&f.data()));
    assert_eq!(
        r.kind,
        RefusalKind::EntryExists {
            slug: b"2026-09-27-e1".to_vec(),
            unit: b"xb".to_vec()
        }
    );
}

#[test]
fn a_door_list_reads_its_count_and_elements_at_the_cores_point() {
    let mut f = Fixture::new();
    f.tasks = Vec::new();
    let mut job = f.job();
    job.tasks = SelectorList::Listed(Listed {
        count: b"x".to_vec(),
        items: Vec::new(),
    });
    let r = refused(Job::Transfer(job).decide(&f.data()));
    assert_eq!(
        r.kind,
        RefusalKind::MalformedListCount {
            key: b"tasks".to_vec()
        }
    );

    let mut job = f.job();
    job.tasks = SelectorList::Listed(Listed {
        count: b"2".to_vec(),
        items: vec![b"t1".to_vec()],
    });
    let r = refused(Job::Transfer(job).decide(&f.data()));
    assert_eq!(
        r.kind,
        RefusalKind::ListLacksElement {
            key: b"tasks".to_vec(),
            element: 2
        }
    );

    let mut job = f.job();
    job.findings = SelectorList::Handed(vec![b"_F".to_vec()]);
    job.tasks = SelectorList::Handed(Vec::new());
    job.entries = SelectorList::Handed(Vec::new());
    let r = refused(Job::Transfer(job).decide(&f.data()));
    assert_eq!(
        r.kind,
        RefusalKind::FindingNotFound {
            name: b"_F".to_vec(),
            unit: b"xa".to_vec()
        }
    );
}

/// A loop over a fixed namespace for a transfer: answers every lack the decision names, one
/// storage call for each key and for each listing, and counts how often the decision is run.
fn drive(job: &Transfer, listing: &[String], values: &[(String, Vec<u8>)]) -> (Data, usize, usize) {
    let mut d = Data::new();
    let (mut rounds, mut calls) = (0, 0);
    loop {
        rounds += 1;
        assert!(rounds < 10_000, "the decision never planned");
        match ctx_core::transfer::decide_transfer(job, &d) {
            Decision::Planned(_) => return (d, rounds, calls),
            Decision::Lacked(Lacked::Prefix { prefix }) => {
                calls += 1;
                let under: Vec<Vec<u8>> = listing
                    .iter()
                    .filter(|k| k.as_bytes().starts_with(prefix.as_bytes()))
                    .map(|k| k.as_bytes().to_vec())
                    .collect();
                d.add(Ask::Prefix {
                    prefix,
                    answer: ListAnswer::Keys(under),
                });
            }
            Decision::Lacked(Lacked::Group { keys }) => {
                calls += 1;
                let vals: Vec<Option<Vec<u8>>> = keys
                    .iter()
                    .map(|k| {
                        values
                            .iter()
                            .find(|(n, _)| n.as_bytes() == k.as_bytes())
                            .map(|(_, v)| v.clone())
                    })
                    .collect();
                d.add(Ask::Group {
                    keys,
                    answer: GroupAnswer::Keys(vals),
                });
            }
            Decision::Lacked(Lacked::Groups { groups }) => {
                for keys in groups {
                    assert_eq!(keys.len(), 1, "every group is one key");
                    calls += 1;
                    let k = &keys[0];
                    let v = values
                        .iter()
                        .find(|(n, _)| n.as_bytes() == k.as_bytes())
                        .map(|(_, v)| v.clone());
                    d.add(Ask::Group {
                        keys,
                        answer: GroupAnswer::Keys(vec![v]),
                    });
                }
            }
            other => panic!("an unexpected decision {other:?}"),
        }
    }
}

#[test]
fn the_decision_runs_once_for_each_set_and_never_once_for_each_key() {
    let f = Fixture::new();
    let job = f.job();
    let listing: Vec<String> = [
        "xa/state",
        "xa/backlog",
        "xa/journal",
        "xa/knowledge",
        "xa/lanes/l1/recipe",
        "xa/lanes/l1/journal",
        "xa/lanes/l1/report",
        "xb/state",
        "xb/journal",
        "o1/state",
        "o1/backlog",
        "o1/journal",
        "o1/lanes/ol/recipe",
        "o2/state",
        "o2/journal",
        "o3/state",
        "o3/backlog",
        "o4/state",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    let empty_journal =
        "@entry e0\n  ANCHOR: A1\n  WHAT: \"an entry\"\n  THREAD: none\n".to_string();
    let values: Vec<(String, Vec<u8>)> = vec![
        ("xa/state".into(), state("A1", "ACTIVE").into_bytes()),
        ("xa/backlog".into(), SRC_BACKLOG.as_bytes().to_vec()),
        ("xa/journal".into(), SRC_JOURNAL.as_bytes().to_vec()),
        ("xa/knowledge".into(), SRC_KNOWLEDGE.as_bytes().to_vec()),
        ("xa/lanes/l1/recipe".into(), RECIPE.as_bytes().to_vec()),
        (
            "xa/lanes/l1/journal".into(),
            empty_journal.as_bytes().to_vec(),
        ),
        ("xa/lanes/l1/report".into(), b"a report\n".to_vec()),
        ("xb/state".into(), state("A2", "ACTIVE").into_bytes()),
        ("xb/journal".into(), Vec::new()),
        ("o1/state".into(), state("A1", "ACTIVE").into_bytes()),
        ("o1/backlog".into(), OTHER_BACKLOG.as_bytes().to_vec()),
        ("o1/journal".into(), OTHER_JOURNAL.as_bytes().to_vec()),
        ("o1/lanes/ol/recipe".into(), OTHER_RECIPE.as_bytes().to_vec()),
        ("o2/state".into(), state("A1", "ACTIVE").into_bytes()),
        (
            "o2/journal".into(),
            b"@entry o2e\n  ANCHOR: A1\n  WHAT: \"x\"\n  THREAD: none\n  REF: \"unit#xa/task/t1\"\n"
                .to_vec(),
        ),
        ("o3/state".into(), state("A1", "ACTIVE").into_bytes()),
        (
            "o3/backlog".into(),
            b"@task o3t\n  STATUS: TODO\n  OBJECTIVE: \"x\"\n".to_vec(),
        ),
        ("o4/state".into(), state("A1", "CLOSED").into_bytes()),
    ];
    let (d, rounds, calls) = drive(&job, &listing, &values);
    // One call per key and per listing: the two state checks, each unit's prefix and remaining
    // keys (the state already answered reused), the whole listing, every other unit's state once,
    // and each active other unit's prefix and remaining keys.
    assert_eq!(calls, 24);
    // The listing and every set are one run each: the states as one set, then each unit's prefix
    // and its artifacts as one set, then the plan, never a run of the decision for each key.
    assert_eq!(rounds, 15);
    assert_eq!(d.asks().len(), calls);
    let wire = answer_wire(&job, &d);
    assert!(wire.contains(
        "\"outside\":[{\"unit\":\"o1\",\"kind\":\"task\",\"id\":\"u1t\",\"ref\":\"unit#xa/task/t1\"}"
    ));
    assert!(wire.contains(
        "{\"unit\":\"o1\",\"kind\":\"entry\",\"id\":\"u1e\",\"ref\":\"unit#xa/task/t1\"}"
    ));
    assert!(wire.contains(
        "{\"unit\":\"o1\",\"kind\":\"lane_recipe\",\"id\":\"ol\",\"ref\":\"unit#xa/task/t1\"}"
    ));
    assert!(wire.contains(
        "{\"unit\":\"o2\",\"kind\":\"entry\",\"id\":\"o2e\",\"ref\":\"unit#xa/task/t1\"}"
    ));
    assert!(!wire.contains("o4"));
}

#[test]
fn a_failed_read_in_a_set_is_the_refusal_and_no_later_key_is_read() {
    let f = Fixture::new();
    let line = b"store.get: error: cannot read key 'xa/backlog' (ERR_STORAGE_READ)\n".to_vec();
    let src_state = state("A1", "ACTIVE").into_bytes();
    let asks = vec![
        group(&[b"xa/state"], vec![Some(src_state.clone())]),
        group(
            &[b"xb/state"],
            vec![Some(state("A2", "ACTIVE").into_bytes())],
        ),
        prefix(
            b"xa/",
            &[
                b"xa/state".to_vec(),
                b"xa/backlog".to_vec(),
                b"xa/journal".to_vec(),
                b"xa/knowledge".to_vec(),
                b"xa/lanes/l1/recipe".to_vec(),
            ],
        ),
        group(&[b"xa/state"], vec![Some(src_state)]),
        Ask::Group {
            keys: vec![Key::new(b"xa/backlog".to_vec())],
            answer: GroupAnswer::Failed(ctx_core::contract::ReadFailed {
                code: 2,
                line: line.clone(),
            }),
        },
    ];
    let r = refused(Job::Transfer(f.job()).decide(&Data::with(asks)));
    assert_eq!(r.code.as_bytes(), b"ERR_STORAGE_READ");
    assert_eq!(
        r.kind,
        RefusalKind::ReadFailed {
            call: ctx_core::contract::ReadCall::Get,
            code: 2,
            line,
        }
    );
}

#[test]
fn a_failed_state_read_is_the_storages_code_and_line() {
    let f = Fixture::new();
    let asks = vec![Ask::Group {
        keys: vec![Key::new(b"xa/state".to_vec())],
        answer: GroupAnswer::Failed(ctx_core::contract::ReadFailed {
            code: 2,
            line: b"store.get: error: cannot read key 'xa/state' (ERR_STORAGE_READ)\n".to_vec(),
        }),
    }];
    let r = refused(Job::Transfer(f.job()).decide(&Data::with(asks)));
    assert_eq!(r.code.as_bytes(), b"ERR_STORAGE_READ");
    assert_eq!(
        r.kind,
        RefusalKind::ReadFailed {
            call: ctx_core::contract::ReadCall::Get,
            code: 2,
            line: b"store.get: error: cannot read key 'xa/state' (ERR_STORAGE_READ)\n".to_vec(),
        }
    );
}

fn text_of(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).to_string()
}

fn audit_result(unit: &[u8], backlog: &[u8], journal: &[u8]) -> (bool, String) {
    let verdict = ctx_core::audit::audit(
        unit,
        &Art::value(true, backlog, Some(BlockKind::Backlog)),
        &Art::value(true, journal, Some(BlockKind::Journal)),
    );
    (verdict.clean, text_of(&verdict.wire))
}

fn board_wire(unit: &[u8], state_bytes: &[u8], backlog: &[u8], journal: &[u8]) -> String {
    let keys = vec![
        Key::new([unit, b"/state"].concat()),
        Key::new([unit, b"/backlog"].concat()),
        Key::new([unit, b"/journal"].concat()),
    ];
    let data = Data::with(vec![
        Ask::Group {
            keys,
            answer: GroupAnswer::Keys(vec![
                Some(state_bytes.to_vec()),
                Some(backlog.to_vec()),
                Some(journal.to_vec()),
            ]),
        },
        Ask::RhythmInForce {
            name: None,
            answer: Ok(RhythmInForce::Absent),
        },
    ]);
    let answer = ctx_core::board::answer_board(
        &Board {
            caller: Caller::default(),
            unit: unit.to_vec(),
        },
        &data,
        &Plan::read(),
        &Landing::all(),
    )
    .expect("the board answers");
    match answer {
        Answer::Boarded { wire, .. } => text_of(&wire),
        other => panic!("expected a board answer, got {other:?}"),
    }
}

// TR-06 [the-record-r-xfer1, the-record-r-9rk9q]
#[test]
fn a_knowledge_flagged_entry_moves_with_the_flag_live_and_the_pointer_supersedes_it_outside_record()
{
    let mut f = Fixture::new();
    f.src_backlog = "@task t1\n  STATUS: TODO\n  OBJECTIVE: \"the open task\"\n".to_string();
    f.src_journal =
        "@entry 2026-09-27-e1\n  ANCHOR: A1\n  WHAT: \"the flagged one\"\n  THREAD: none\n  KNOWLEDGE: true\n"
            .to_string();
    f.tasks.clear();
    f.findings.clear();
    f.entries = vec![b"2026-09-27-e1".to_vec()];
    f.groups.clear();
    let plan = planned(Job::Transfer(f.job()).decide(&f.data()));
    let source_journal = put(&plan, b"xa/journal");
    let target_journal = put(&plan, b"xb/journal");
    let source_text = text_of(source_journal);
    let target_text = text_of(target_journal);
    assert!(source_text.contains("  CLOSES: 2026-09-27-e1 (superseded: moved to unit xb)\n"));
    assert!(source_text.contains("  KNOWLEDGE: true\n"));
    assert!(target_text.contains("  ANCHOR: A2\n"));
    assert!(target_text.contains("  KNOWLEDGE: true\n"));
    assert!(!target_text.contains("CLOSES"));
    let (source_clean, source_wire) = audit_result(b"xa", f.src_backlog.as_bytes(), source_journal);
    assert!(source_clean, "{source_wire}");
    let (target_clean, target_wire) = audit_result(b"xb", b"", target_journal);
    assert!(!target_clean, "{target_wire}");
    assert!(target_wire.contains("\"code\":\"UNHARVESTED_KNOWLEDGE\""));
    assert!(target_wire.contains("\"slug\":\"2026-09-27-e1\""));
}

// TR-07 [the-record-r-xfer1]
#[test]
fn a_closed_source_or_target_refuses_unit_closed_naming_the_unit_first() {
    let mut f = Fixture::new();
    f.src_state = state("A1", "CLOSED");
    let r = refused(Job::Transfer(f.job()).decide(&f.data()));
    assert_eq!(r.function, Function::Transfer);
    assert_eq!(r.code.as_bytes(), b"ERR_UNIT_CLOSED");
    assert_eq!(
        r.kind,
        RefusalKind::UnitClosed {
            unit: b"xa".to_vec()
        }
    );

    let mut f = Fixture::new();
    f.tgt_state = state("A2", "CLOSED");
    let r = refused(Job::Transfer(f.job()).decide(&f.data()));
    assert_eq!(r.code.as_bytes(), b"ERR_UNIT_CLOSED");
    assert_eq!(
        r.kind,
        RefusalKind::UnitClosed {
            unit: b"xb".to_vec()
        }
    );

    let mut f = Fixture::new();
    f.src_state = state("B7", "CLOSED");
    f.tgt_state = state("A2", "CLOSED");
    let r = refused(Job::Transfer(f.job()).decide(&f.data()));
    assert_eq!(
        r.kind,
        RefusalKind::UnitClosed {
            unit: b"xa".to_vec()
        }
    );
}

// TR-13 [the-record-r-xfer1]
#[test]
fn a_malformed_task_selector_refuses_the_selector_kind_before_the_payload_keys() {
    let mut f = Fixture::new();
    f.tasks = vec![b"bad slug".to_vec()];
    f.findings.clear();
    f.entries.clear();
    f.groups.clear();
    f.date = Some(b"bad".to_vec());
    f.epoch = None;
    let r = refused(Job::Transfer(f.job()).decide(&f.data()));
    assert_eq!(r.function, Function::Transfer);
    assert_eq!(r.code.as_bytes(), b"ERR_INVALID_ARGUMENT");
    assert_eq!(
        r.kind,
        RefusalKind::MalformedSelector {
            what: SelectorWord::TaskSlug,
            value: b"bad slug".to_vec(),
        }
    );
}

// TR-14 [the-record-r-xfer1]
// TR-15 [the-record-r-xfer1]
// TR-18 [the-record-r-xfer1]
#[test]
fn missing_entries_findings_and_tasks_refuse_with_exact_kinds_and_values() {
    let mut f = Fixture::new();
    f.tasks = vec![b"nope".to_vec()];
    f.findings.clear();
    f.entries.clear();
    f.groups.clear();
    let r = refused(Job::Transfer(f.job()).decide(&f.data()));
    assert_eq!(r.function, Function::Transfer);
    assert_eq!(r.code.as_bytes(), b"ERR_ENTITY_NOT_FOUND");
    assert_eq!(
        r.kind,
        RefusalKind::TaskNotFound {
            slug: b"nope".to_vec(),
            unit: b"xa".to_vec(),
        }
    );

    let mut f = Fixture::new();
    f.tasks.clear();
    f.findings = vec![b"NOPE".to_vec()];
    f.entries.clear();
    f.groups.clear();
    let r = refused(Job::Transfer(f.job()).decide(&f.data()));
    assert_eq!(r.code.as_bytes(), b"ERR_ENTITY_NOT_FOUND");
    assert_eq!(
        r.kind,
        RefusalKind::FindingNotFound {
            name: b"NOPE".to_vec(),
            unit: b"xa".to_vec(),
        }
    );

    let mut f = Fixture::new();
    f.tasks.clear();
    f.findings.clear();
    f.entries = vec![b"2026-09-27-nope".to_vec()];
    f.groups.clear();
    let r = refused(Job::Transfer(f.job()).decide(&f.data()));
    assert_eq!(r.code.as_bytes(), b"ERR_ENTITY_NOT_FOUND");
    assert_eq!(
        r.kind,
        RefusalKind::EntryNotFound {
            slug: b"2026-09-27-nope".to_vec(),
            unit: b"xa".to_vec(),
        }
    );

    let mut f = Fixture::new();
    f.src_backlog = "@task t1\n  STATUS: TODO\n  OBJECTIVE: \"the task\"\n".to_string();
    f.tasks = vec![b"missing".to_vec()];
    f.findings = vec![b"missingF".to_vec()];
    f.entries.clear();
    f.groups.clear();
    f.tgt_backlog = Some("@task t1\n  STATUS: TODO\n  OBJECTIVE: \"collision\"\n".to_string());
    let r = refused(Job::Transfer(f.job()).decide(&f.data()));
    assert_eq!(
        r.kind,
        RefusalKind::TaskNotFound {
            slug: b"missing".to_vec(),
            unit: b"xa".to_vec(),
        }
    );
}

// TR-16 [the-record-r-xfer1]
// TR-17 [the-record-r-xfer1]
#[test]
fn missing_source_or_target_refuses_unit_not_found_in_source_then_target_order() {
    let f = Fixture::new();
    let data = Data::with(vec![group(&[b"xa/state"], vec![None])]);
    let r = refused(Job::Transfer(f.job()).decide(&data));
    assert_eq!(r.function, Function::Transfer);
    assert_eq!(r.code.as_bytes(), b"ERR_ENTITY_NOT_FOUND");
    assert_eq!(
        r.kind,
        RefusalKind::UnitNotFound {
            unit: b"xa".to_vec()
        }
    );

    let data = Data::with(vec![
        group(&[b"xa/state"], vec![Some(f.src_state.clone().into_bytes())]),
        group(&[b"xb/state"], vec![None]),
    ]);
    let r = refused(Job::Transfer(f.job()).decide(&data));
    assert_eq!(r.code.as_bytes(), b"ERR_ENTITY_NOT_FOUND");
    assert_eq!(
        r.kind,
        RefusalKind::UnitNotFound {
            unit: b"xb".to_vec()
        }
    );

    let mut job = f.job();
    job.tasks = SelectorList::Handed(vec![b"bad slug".to_vec()]);
    let data = Data::with(vec![group(&[b"xa/state"], vec![None])]);
    let r = refused(Job::Transfer(job).decide(&data));
    assert_eq!(
        r.kind,
        RefusalKind::UnitNotFound {
            unit: b"xa".to_vec()
        }
    );
}

// TR-10 [the-record-r-xfer1]
#[test]
fn a_finding_lands_whole_in_the_target_and_leaves_the_source_block_exact() {
    const F1_BLOCK: &str = "@finding F1\n  REF: \"unit#xa/entry/2026-09-27-e1\"\n  SUMMARY ::\n    the finding\n    second line\n";
    const F2_BLOCK: &str = "@finding F2\n  SUMMARY ::\n    stays\n";
    let mut f = Fixture::new();
    f.src_knowledge = format!("{F1_BLOCK}\n{F2_BLOCK}");
    f.tasks.clear();
    f.findings = vec![b"F1".to_vec()];
    f.entries.clear();
    f.groups.clear();
    let plan = planned(Job::Transfer(f.job()).decide(&f.data()));
    let target = put(&plan, b"xb/knowledge");
    let source = put(&plan, b"xa/knowledge");
    assert_eq!(text_of(target), F1_BLOCK);
    assert_eq!(text_of(source), F2_BLOCK);
}

// TR-12 [the-record-r-xfer1]
#[test]
fn a_held_pointer_slug_takes_a_suffix_and_no_open_entry_carries_no_closer_line() {
    let mut f = Fixture::new();
    f.src_journal = format!(
        "{SRC_JOURNAL}\n@entry 2026-09-27-event-1790000200\n  ANCHOR: A1\n  WHAT: \"held\"\n  THREAD: none\n"
    );
    let job = f.job();
    let plan = planned(Job::Transfer(job.clone()).decide(&f.data()));
    let source_journal = text_of(put(&plan, b"xa/journal"));
    assert!(source_journal.contains(
        "@entry 2026-09-27-event-1790000200-1\n  ANCHOR: A1\n  WHAT: \"moved to unit xb:"
    ));
    let wire = answer_wire(&job, &f.data());
    assert!(wire.contains("\"pointer\":\"2026-09-27-event-1790000200-1\""));

    let mut f = Fixture::new();
    f.entries.clear();
    let plan = planned(Job::Transfer(f.job()).decide(&f.data()));
    let source_journal = text_of(put(&plan, b"xa/journal"));
    assert!(source_journal.contains("WHAT: \"moved to unit xb: tasks t1; findings F1\""));
    let pointer_start = source_journal
        .rfind("@entry 2026-09-27-event-1790000200")
        .expect("the pointer entry");
    assert!(!source_journal[pointer_start..].contains("CLOSES"));
    assert!(!keys(&plan).iter().any(|k| k == "xb/journal"));
}

// TR-20 [the-record-r-xfer1]
#[test]
fn an_absent_source_journal_gains_the_pointer_as_its_one_receipt() {
    let mut f = Fixture::new();
    f.src_journal_absent = true;
    f.tasks = vec![b"t1".to_vec()];
    f.findings.clear();
    f.entries.clear();
    f.groups.clear();
    let plan = planned(Job::Transfer(f.job()).decide(&f.data()));
    let journal = put(&plan, b"xa/journal");
    assert_eq!(
        text_of(journal),
        "@entry 2026-09-27-event-1790000200\n  ANCHOR: A1\n  WHAT: \"moved to unit xb: tasks t1\"\n  THREAD: none\n  REF: \"unit#xb/task/t1\"\n"
    );
    let parsed = Art::value(true, journal, Some(BlockKind::Journal));
    assert_eq!(parsed.items.len(), 1);
    assert_eq!(parsed.items[0].slug(), b"2026-09-27-event-1790000200");
}

// TR-22 [the-record-r-xfer1]
#[test]
fn a_superseding_finding_refuses_as_a_chain_and_writes_nothing() {
    let mut f = Fixture::new();
    f.src_knowledge =
        "@finding F_OLD\n  SUMMARY ::\n    old\n\n@finding F_NEW\n  SUPERSEDES: F_OLD (newer)\n  SUMMARY ::\n    new\n"
            .to_string();
    f.tasks.clear();
    f.findings = vec![b"F_NEW".to_vec()];
    f.entries.clear();
    f.groups.clear();
    let r = refused(Job::Transfer(f.job()).decide(&f.data()));
    assert_eq!(r.function, Function::Transfer);
    assert_eq!(r.code.as_bytes(), b"ERR_INVALID_TRANSITION");
    assert_eq!(
        r.kind,
        RefusalKind::TransferChain {
            name: b"F_NEW".to_vec(),
            unit: b"xa".to_vec(),
        }
    );
}

// TR-24 [the-record-r-xfer1]
#[test]
fn both_audits_stay_clean_after_a_move_over_the_audits_own_check() {
    let mut f = Fixture::new();
    f.src_backlog = "@task t1\n  STATUS: TODO\n  OBJECTIVE: \"the moving task\"\n  REFS: [unit#xa/entry/2026-09-27-e1]\n".to_string();
    f.src_knowledge = "@finding F1\n  SUMMARY ::\n    the finding\n".to_string();
    f.src_journal = "@entry 2026-09-27-e1\n  ANCHOR: A1\n  WHAT: \"the first\"\n  THREAD: none\n  REF: \"unit#xa/task/t1\"\n".to_string();
    f.tasks = vec![b"t1".to_vec()];
    f.findings.clear();
    f.entries = vec![b"2026-09-27-e1".to_vec()];
    f.groups.clear();
    f.tgt_journal = Some(String::new());
    let (source_before, source_before_wire) =
        audit_result(b"xa", f.src_backlog.as_bytes(), f.src_journal.as_bytes());
    assert!(source_before, "{source_before_wire}");
    let (target_before, target_before_wire) = audit_result(
        b"xb",
        b"",
        f.tgt_journal.as_deref().unwrap_or("").as_bytes(),
    );
    assert!(target_before, "{target_before_wire}");
    let plan = planned(Job::Transfer(f.job()).decide(&f.data()));
    let xa_backlog = put(&plan, b"xa/backlog");
    let xa_journal = put(&plan, b"xa/journal");
    let xb_backlog = put(&plan, b"xb/backlog");
    let xb_journal = put(&plan, b"xb/journal");
    let (source_clean, source_wire) = audit_result(b"xa", xa_backlog, xa_journal);
    assert!(source_clean, "{source_wire}");
    let (target_clean, target_wire) = audit_result(b"xb", xb_backlog, xb_journal);
    assert!(target_clean, "{target_wire}");
}

// TR-26 [the-record-r-xfer1]
#[test]
fn an_open_thread_stays_open_only_on_the_copy_and_both_boards_read_it() {
    let mut f = Fixture::new();
    f.src_backlog = "@task t1\n  STATUS: TODO\n  OBJECTIVE: \"the moving task\"\n".to_string();
    f.src_journal = "@entry 2026-09-27-e1\n  ANCHOR: A1\n  WHAT: \"asks\"\n  THREAD: the human's answer\n  REF: \"unit#xa/task/t1\"\n".to_string();
    f.tasks.clear();
    f.findings.clear();
    f.entries = vec![b"2026-09-27-e1".to_vec()];
    f.groups.clear();
    let plan = planned(Job::Transfer(f.job()).decide(&f.data()));
    let source_journal = put(&plan, b"xa/journal");
    let target_journal = put(&plan, b"xb/journal");
    let source_board = board_wire(
        b"xa",
        f.src_state.as_bytes(),
        f.src_backlog.as_bytes(),
        source_journal,
    );
    let target_board = board_wire(b"xb", f.tgt_state.as_bytes(), b"", target_journal);
    assert!(
        source_board.contains("\"open_threads\":[]"),
        "{source_board}"
    );
    assert!(
        !source_board.contains("the human's answer"),
        "{source_board}"
    );
    assert!(
        target_board.contains(
            "{\"slug\":\"2026-09-27-e1\",\"anchor\":\"A2\",\"thread\":\"the human's answer\"}"
        ),
        "{target_board}"
    );
}

// TR-27 [the-record-r-xfer1]
// TR-32 [the-record-r-xfer1]
#[test]
fn several_open_entries_land_in_source_order_with_the_target_anchor_and_provenance_ref() {
    let mut f = Fixture::new();
    f.src_journal = "@entry 2026-09-27-e1\n  ANCHOR: A1\n  WHAT: \"the first\"\n  GROUP: g1\n  THREAD: none\n  REF: \"unit#xa/entry/2026-09-27-e0\"\n\n@entry 2026-09-27-e2\n  ANCHOR: A1\n  WHAT: \"the second\"\n  GROUP: g1\n  RHYTHM: work 1 DRAW\n  THREAD: the human's answer\n  NOTE: keep the note\n  REF: \"unit#xa/entry/2026-09-27-e1\"\n".to_string();
    f.tasks.clear();
    f.findings.clear();
    f.entries = vec![b"2026-09-27-e2".to_vec(), b"2026-09-27-e1".to_vec()];
    f.groups.clear();
    let plan = planned(Job::Transfer(f.job()).decide(&f.data()));
    let target_journal = text_of(put(&plan, b"xb/journal"));
    assert_eq!(
        target_journal,
        "@entry 2026-09-27-e1\n  ANCHOR: A2\n  WHAT: \"the first\"\n  GROUP: g1\n  THREAD: none\n  REF: \"unit#xa/entry/2026-09-27-e0\"\n  REF: \"unit#xa/entry/2026-09-27-e1\"\n\n@entry 2026-09-27-e2\n  NOTE: keep the note\n  ANCHOR: A2\n  WHAT: \"the second\"\n  GROUP: g1\n  RHYTHM: work 1 DRAW\n  THREAD: the human's answer\n  REF: \"unit#xa/entry/2026-09-27-e1\"\n  REF: \"unit#xa/entry/2026-09-27-e2\"\n"
    );
    assert!(!target_journal.contains("CLOSES"));
    let source_journal = text_of(put(&plan, b"xa/journal"));
    assert!(source_journal.ends_with(
        "@entry 2026-09-27-event-1790000200\n  ANCHOR: A1\n  WHAT: \"moved to unit xb: entries 2026-09-27-e1, 2026-09-27-e2\"\n  THREAD: none\n  REF: \"unit#xb/entry/2026-09-27-e1\"\n  REF: \"unit#xb/entry/2026-09-27-e2\"\n  CLOSES: 2026-09-27-e1 2026-09-27-e2 (superseded: moved to unit xb)\n"
    ));
}

// TR-29 [the-record-r-xfer1]
#[test]
fn open_tasks_of_any_status_but_done_move_whole_with_every_field_kept() {
    let mut f = Fixture::new();
    f.src_backlog = "@task t1\n  STATUS: IN_PROGRESS\n  OBJECTIVE: \"the moving task\"\n  REFS: [unit#xa/entry/2026-09-27-e1]\n  DESCRIPTION ::\n    line one\n  ACCEPTANCE CRITERIA ::\n    a check\n  IMPLEMENTATION DETAILS ::\n    a detail\n\n@task t2\n  STATUS: DONE\n  OBJECTIVE: \"the done task\"\n\n@task t-live\n  STATUS: BLOCKED\n  OBJECTIVE: \"a legacy status task\"\n  REFS: [unit#xa/task/t1, unit#xa/entry/2026-09-27-e1]\n".to_string();
    f.tasks = vec![b"t-live".to_vec(), b"t1".to_vec(), b"t-live".to_vec()];
    f.findings.clear();
    f.entries.clear();
    f.groups.clear();
    let plan = planned(Job::Transfer(f.job()).decide(&f.data()));
    let target_backlog = text_of(put(&plan, b"xb/backlog"));
    assert_eq!(
        target_backlog,
        "@task t1\n  STATUS: IN_PROGRESS\n  OBJECTIVE: \"the moving task\"\n  REFS: [unit#xa/entry/2026-09-27-e1]\n  DESCRIPTION ::\n    line one\n  ACCEPTANCE CRITERIA ::\n    a check\n  IMPLEMENTATION DETAILS ::\n    a detail\n\n@task t-live\n  STATUS: BLOCKED\n  OBJECTIVE: \"a legacy status task\"\n  REFS: [unit#xb/task/t1, unit#xa/entry/2026-09-27-e1]\n"
    );
    assert_eq!(
        text_of(put(&plan, b"xa/backlog")),
        "@task t2\n  STATUS: DONE\n  OBJECTIVE: \"the done task\"\n"
    );
    let source_journal = text_of(put(&plan, b"xa/journal"));
    assert!(source_journal.contains("WHAT: \"moved to unit xb: tasks t1, t-live\""));
    assert!(source_journal.ends_with("  REF: \"unit#xb/task/t-live\"\n"));
    assert_eq!(source_journal.matches("@entry ").count(), 4);
    let pointer_start = source_journal
        .rfind("@entry 2026-09-27-event-1790000200")
        .expect("the pointer entry");
    assert!(!source_journal[pointer_start..].contains("CLOSES"));
}

// TR-30 [the-record-r-xfer1]
// TR-48 [the-record-r-xfer1]
#[test]
fn the_answer_names_each_selection_once_in_source_order_with_pointer_count_and_no_outside_row() {
    let mut f = Fixture::new();
    f.src_backlog = "@task t1\n  STATUS: TODO\n  OBJECTIVE: \"the first\"\n  REFS: [unit#xa/task/t3]\n\n@task t3\n  STATUS: TODO\n  OBJECTIVE: \"the third\"\n".to_string();
    f.src_knowledge = "@finding F1\n  REF: \"unit#xa/task/t1\"\n  SUMMARY ::\n    the first finding\n\n@finding F2\n  REF: \"unit#xa/task/t3\"\n  SUMMARY ::\n    the second finding\n".to_string();
    f.src_journal = "@entry 2026-09-27-e1\n  ANCHOR: A1\n  WHAT: \"the first\"\n  THREAD: none\n  GROUP: g1\n  REF: \"unit#xa/task/t1\"\n\n@entry 2026-09-27-e2\n  ANCHOR: A1\n  WHAT: \"the second\"\n  THREAD: none\n  GROUP: g1\n  REF: \"unit#xa/task/t3\"\n".to_string();
    f.tasks = vec![b"t3".to_vec(), b"t1".to_vec(), b"t3".to_vec()];
    f.findings = vec![b"F2".to_vec(), b"F1".to_vec(), b"F2".to_vec()];
    f.entries = vec![b"2026-09-27-e2".to_vec()];
    f.groups = vec![b"g1".to_vec()];
    let job = f.job();
    let data = f.data();
    assert_eq!(
        answer_wire(&job, &data),
        "{\"source\":\"xa\",\"target\":\"xb\",\"dry_run\":false,\"tasks\":[\"t1\",\"t3\"],\"findings\":[\"F1\",\"F2\"],\"entries\":[\"2026-09-27-e1\",\"2026-09-27-e2\"],\"pointer\":\"2026-09-27-event-1790000200\",\"forwarded\":11,\"outside\":[]}"
    );
    let plan = planned(Job::Transfer(job).decide(&data));
    assert_eq!(
        keys(&plan),
        vec![
            "xb/journal",
            "xb/backlog",
            "xa/backlog",
            "xb/knowledge",
            "xa/knowledge",
            "xa/state",
            "xa/journal",
            "xa/lanes/l1/recipe",
            "xb/state",
        ]
    );
}

// TR-31 [the-record-r-xfer1]
// TR-32 [the-record-r-xfer1]
#[test]
fn the_forward_rewrites_exact_addresses_in_place_keeping_heads_headings_notes_closes_and_longer_slugs(
) {
    let mut f = Fixture::new();
    f.src_state = "status: ACTIVE\ncurrent_anchor: A1\nobjective: \"unit#xa/task/t1 and unit#xa/task/t10 and unit#xa/finding/F1.\"\nrepos: [unit#xa/task/t1]\nref_sessions: [unit#xa/task/t1]\n".to_string();
    f.tgt_state = "status: ACTIVE\ncurrent_anchor: A2\nobjective: \"target unit#xa/task/t1 and unit#xa/finding/F1\"\nrepos: []\n".to_string();
    f.src_backlog = "@task t1\n  STATUS: TODO\n  OBJECTIVE: \"refs unit#xa/task/t1 and unit#xa/task/t10 and unit#xa/finding/F1\"\n  REFS: [unit#xa/task/t1, unit#xa/finding/F1, unit#xa/entry/2026-09-27-e1]\n\n@task t10\n  STATUS: TODO\n  OBJECTIVE: \"longer slug unit#xa/task/t10 and unit#xa/task/t1x stay\"\n".to_string();
    f.src_knowledge = "@finding F1\n  REF: \"unit#xa/task/t1\"\n  SUMMARY ::\n    refs unit#xa/task/t10 and unit#xa/finding/F1\n\n@finding F2\n  SUPERSEDES: F0 (old unit#xa/task/t1)\n  REF: \"unit#xa/entry/2026-09-27-e9\"\n  SUMMARY ::\n    stays unit#xa/task/t1\n".to_string();
    f.src_journal = "@entry 2026-09-27-e1\n  ANCHOR: A1\n  WHAT: \"the first names unit#xa/task/t1 and unit#xa/task/t10\"\n  GROUP: g1\n  THREAD: the human's answer\n  NOTE: unit#xa/task/t1 stays a note\n  CLOSES: 2026-09-27-e0 (done: unit#xa/task/t1)\n  REF: \"unit#xa/task/t1\"\n  REF: \"unit#xa/finding/F1\"\n  REF: \"unit#xa/entry/2026-09-27-e9\"\n\n@entry 2026-09-27-e2\n  ANCHOR: A1\n  WHAT: \"the second names unit#xa/task/t1 and unit#xa/task/t10\"\n  GROUP: g1\n  THREAD: the human's answer\n  REF: \"unit#xa/task/t1.\"\n".to_string();
    f.tasks = vec![b"t1".to_vec()];
    f.findings = vec![b"F1".to_vec()];
    f.entries = vec![b"2026-09-27-e2".to_vec(), b"2026-09-27-e1".to_vec()];
    f.groups.clear();
    f.lane = Some("@recipe l1 for unit#xa/task/t1\n  UNIT: xa\n  TASKS: unit#xa/task/t1, unit#xa/task/t10\n  DECISIONS: unit#xa/finding/F1\n# heading unit#xa/task/t1 stays\n  REFS ::\n    unit#xa/task/t1 the first task\n    unit#xa/entry/2026-09-27-e1 the entry\n".to_string());
    f.lane_journal = Some("@entry 2026-09-27-l1\n  ANCHOR: A1\n  WHAT: \"lane moved unit#xa/task/t1\"\n  THREAD: none\n  NOTE: unit#xa/task/t1 stays\n  CLOSES: 2026-09-27-e0 (done: unit#xa/task/t1)\n  REF: \"unit#xa/task/t1\"\n".to_string());
    f.lane_report = Some("# report unit#xa/task/t1\n  task unit#xa/task/t1 and unit#xa/task/t10 and unit#xa/finding/F1.\n  entry unit#xa/entry/2026-09-27-e9 stays\n".to_string());
    let plan = planned(Job::Transfer(f.job()).decide(&f.data()));
    assert!(plan.hooks.is_empty());
    assert!(plan.upkeep.is_none());
    assert!(plan.writes.iter().all(|w| matches!(w, Write::Put { .. })));
    let mut key_list = keys(&plan);
    key_list.sort();
    assert_eq!(
        key_list,
        vec![
            "xa/backlog",
            "xa/journal",
            "xa/knowledge",
            "xa/lanes/l1/journal",
            "xa/lanes/l1/recipe",
            "xa/lanes/l1/report",
            "xa/state",
            "xb/backlog",
            "xb/journal",
            "xb/knowledge",
            "xb/state",
        ]
    );
    assert_eq!(
        text_of(put(&plan, b"xa/state")),
        "status: ACTIVE\ncurrent_anchor: A1\nobjective: \"unit#xb/task/t1 and unit#xa/task/t10 and unit#xb/finding/F1.\"\nrepos: [unit#xa/task/t1]\nref_sessions: [unit#xa/task/t1]\n"
    );
    assert_eq!(
        text_of(put(&plan, b"xb/state")),
        "status: ACTIVE\ncurrent_anchor: A2\nobjective: \"target unit#xb/task/t1 and unit#xb/finding/F1\"\nrepos: []\n"
    );
    assert_eq!(
        text_of(put(&plan, b"xa/backlog")),
        "@task t10\n  STATUS: TODO\n  OBJECTIVE: \"longer slug unit#xa/task/t10 and unit#xa/task/t1x stay\"\n"
    );
    assert_eq!(
        text_of(put(&plan, b"xb/backlog")),
        "@task t1\n  STATUS: TODO\n  OBJECTIVE: \"refs unit#xb/task/t1 and unit#xa/task/t10 and unit#xb/finding/F1\"\n  REFS: [unit#xb/task/t1, unit#xb/finding/F1, unit#xa/entry/2026-09-27-e1]\n"
    );
    assert_eq!(
        text_of(put(&plan, b"xa/knowledge")),
        "@finding F2\n  SUPERSEDES: F0 (old unit#xa/task/t1)\n  REF: \"unit#xa/entry/2026-09-27-e9\"\n  SUMMARY ::\n    stays unit#xb/task/t1\n"
    );
    assert_eq!(
        text_of(put(&plan, b"xb/knowledge")),
        "@finding F1\n  REF: \"unit#xb/task/t1\"\n  SUMMARY ::\n    refs unit#xa/task/t10 and unit#xb/finding/F1\n"
    );
    assert_eq!(
        text_of(put(&plan, b"xa/lanes/l1/recipe")),
        "@recipe l1 for unit#xa/task/t1\n  UNIT: xa\n  TASKS: unit#xb/task/t1, unit#xa/task/t10\n  DECISIONS: unit#xb/finding/F1\n# heading unit#xa/task/t1 stays\n  REFS ::\n    unit#xb/task/t1 the first task\n    unit#xa/entry/2026-09-27-e1 the entry\n"
    );
    assert_eq!(
        text_of(put(&plan, b"xa/lanes/l1/journal")),
        "@entry 2026-09-27-l1\n  ANCHOR: A1\n  WHAT: \"lane moved unit#xb/task/t1\"\n  THREAD: none\n  NOTE: unit#xa/task/t1 stays\n  CLOSES: 2026-09-27-e0 (done: unit#xa/task/t1)\n  REF: \"unit#xb/task/t1\"\n"
    );
    assert_eq!(
        text_of(put(&plan, b"xa/lanes/l1/report")),
        "# report unit#xa/task/t1\n  task unit#xb/task/t1 and unit#xa/task/t10 and unit#xb/finding/F1.\n  entry unit#xa/entry/2026-09-27-e9 stays\n"
    );
    assert_eq!(
        text_of(put(&plan, b"xb/journal")),
        "@entry 2026-09-27-e1\n  NOTE: unit#xa/task/t1 stays a note\n  ANCHOR: A2\n  WHAT: \"the first names unit#xb/task/t1 and unit#xa/task/t10\"\n  GROUP: g1\n  THREAD: the human's answer\n  REF: \"unit#xb/task/t1\"\n  REF: \"unit#xb/finding/F1\"\n  REF: \"unit#xa/entry/2026-09-27-e9\"\n  REF: \"unit#xa/entry/2026-09-27-e1\"\n\n@entry 2026-09-27-e2\n  ANCHOR: A2\n  WHAT: \"the second names unit#xb/task/t1 and unit#xa/task/t10\"\n  GROUP: g1\n  THREAD: the human's answer\n  REF: \"unit#xb/task/t1.\"\n  REF: \"unit#xa/entry/2026-09-27-e2\"\n"
    );
    assert_eq!(
        text_of(put(&plan, b"xa/journal")),
        "@entry 2026-09-27-e1\n  ANCHOR: A1\n  WHAT: \"the first names unit#xb/task/t1 and unit#xa/task/t10\"\n  GROUP: g1\n  THREAD: the human's answer\n  NOTE: unit#xa/task/t1 stays a note\n  CLOSES: 2026-09-27-e0 (done: unit#xa/task/t1)\n  REF: \"unit#xb/task/t1\"\n  REF: \"unit#xb/finding/F1\"\n  REF: \"unit#xa/entry/2026-09-27-e9\"\n\n@entry 2026-09-27-e2\n  ANCHOR: A1\n  WHAT: \"the second names unit#xb/task/t1 and unit#xa/task/t10\"\n  GROUP: g1\n  THREAD: the human's answer\n  REF: \"unit#xb/task/t1.\"\n\n@entry 2026-09-27-event-1790000200\n  ANCHOR: A1\n  WHAT: \"moved to unit xb: tasks t1; findings F1; entries 2026-09-27-e1, 2026-09-27-e2\"\n  THREAD: none\n  REF: \"unit#xb/entry/2026-09-27-e1\"\n  REF: \"unit#xb/entry/2026-09-27-e2\"\n  REF: \"unit#xb/task/t1\"\n  REF: \"unit#xb/finding/F1\"\n  CLOSES: 2026-09-27-e1 2026-09-27-e2 (superseded: moved to unit xb)\n"
    );
}
