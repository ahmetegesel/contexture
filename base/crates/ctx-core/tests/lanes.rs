//! The lane create and record decisions and answers called with data: the recipe composed from a
//! brief or handed in by a door, the reference walk, the unit listing, the lane's existence or its
//! unstarted journal, the appended entry, and the record's data protocol bytes. Nothing here
//! starts a program, reads a file at run time, or reaches a store.

#![cfg(test)]

use ctx_core::contract::{
    AddressOutcome, Ask, Data, Decision, Function, GroupAnswer, Key, Lacked, Landing, ListAnswer,
    Plan, Ref, Refusal, RefusalKind, RhythmAnswer, RhythmStep, TurnSet, Unit, Write,
    ERR_ENTITY_EXISTS, ERR_ENTITY_NOT_FOUND, ERR_INVALID_ARGUMENT, ERR_INVALID_TRANSITION,
    ERR_STORAGE_READ, ERR_UNIT_CLOSED,
};
use ctx_core::job::{
    Caller, Job, LaneBrief, LaneCreate, LaneGet, LaneRecord, LaneSource, LaneWriteReport, Listed,
    Refs,
};
use ctx_core::lanes::{
    answer_lane_create, answer_lane_get, answer_lane_record, answer_lane_write_report,
    decide_lane_create, decide_lane_get, decide_lane_record, decide_lane_write_report,
};
use ctx_core::model::{Art, BlockKind};

const U: &str = "u1";
const STATE: &[u8] = b"status: ACTIVE\ncurrent_anchor: A1\nobjective: \"the unit\"\nrepos: []\n";
const CLOSED: &[u8] = b"status: CLOSED\ncurrent_anchor: A1\nobjective: \"the unit\"\nrepos: []\n";
const DOC: &[u8] = b"# recipe grammar\nMISSION\n  GOAL: \"a handed recipe\"\n";

fn unit() -> Unit {
    Unit::new(U.as_bytes()).expect("the unit")
}

fn prefix() -> Key {
    Key::unit_prefix(&unit())
}

fn rel_key(rel: &str) -> Key {
    Key::new(format!("{U}/{rel}").into_bytes())
}

fn group(d: &mut Data, keys: Vec<Key>, values: Vec<Option<Vec<u8>>>) {
    d.add(Ask::Group {
        keys,
        answer: GroupAnswer::Keys(values),
    });
}

/// A fetched round over a listing: the prefix's keys in their order, then one group per key.
fn fetched(listing: &[(&str, &[u8])]) -> Data {
    let mut d = Data::new();
    d.add(Ask::Prefix {
        prefix: prefix(),
        answer: ListAnswer::Keys(
            listing
                .iter()
                .map(|(rel, _)| rel_key(rel).as_bytes().to_vec())
                .collect(),
        ),
    });
    for (rel, value) in listing {
        group(&mut d, vec![rel_key(rel)], vec![Some(value.to_vec())]);
    }
    d
}

/// A fetched round driven by the decision's own asks: the prefix listing's keys in their order,
/// then each single-key group the decision asks, recorded and answered from the listing.
fn asked(
    listing: &[(&str, &[u8])],
    decide: impl Fn(&Data) -> Decision,
) -> (Decision, Vec<Vec<u8>>) {
    let mut d = Data::new();
    d.add(Ask::Prefix {
        prefix: prefix(),
        answer: ListAnswer::Keys(
            listing
                .iter()
                .map(|(rel, _)| rel_key(rel).as_bytes().to_vec())
                .collect(),
        ),
    });
    let mut seen: Vec<Vec<u8>> = Vec::new();
    loop {
        match decide(&d) {
            Decision::Lacked(Lacked::Group { keys }) => {
                seen.push(keys[0].as_bytes().to_vec());
                let value = listing
                    .iter()
                    .find(|(rel, _)| rel_key(rel) == keys[0])
                    .map(|(_, v)| v.to_vec());
                group(&mut d, keys, vec![value]);
            }
            other => return (other, seen),
        }
    }
}

fn brief() -> LaneBrief {
    LaneBrief {
        goal: b"the goal".to_vec(),
        branch: b"the branch at abc1234".to_vec(),
        writes: b"read only".to_vec(),
        rhythm: Vec::new(),
        substrate: Vec::new(),
        scope: vec![b"one step".to_vec()],
        report: vec![b"VERDICT :: why".to_vec()],
        refs: Vec::new(),
        tasks: Vec::new(),
        decisions: Vec::new(),
        facts: Vec::new(),
    }
}

fn rich_brief() -> LaneBrief {
    LaneBrief {
        goal: b"the goal".to_vec(),
        branch: b"the branch at abc1234".to_vec(),
        writes: b"read only".to_vec(),
        rhythm: b"work 1 GO".to_vec(),
        substrate: b"the branch at abc1234; tests only".to_vec(),
        scope: vec![b"one step".to_vec()],
        report: vec![b"VERDICT :: why".to_vec()],
        refs: vec![b"file#./README.md".to_vec()],
        tasks: vec![b"unit#u1/task/t1".to_vec()],
        decisions: vec![b"unit#u1/entry/e1".to_vec()],
        facts: vec![b"a fact".to_vec()],
    }
}

fn rich_data() -> Data {
    let mut d = fetched(&[("state", STATE)]);
    d.add(Ask::Rhythm {
        name: b"work".to_vec(),
        answer: Ok(RhythmAnswer::Steps {
            declared: b"work".to_vec(),
            steps: vec![RhythmStep {
                step: 1,
                gate: b"GO".to_vec(),
                outcome: b"go".to_vec(),
            }],
        }),
    });
    for address in ["file#./README.md", "unit#u1/task/t1", "unit#u1/entry/e1"] {
        d.add(Ask::Address {
            address: Ref::new(address.as_bytes()).expect("the address"),
            answer: Ok(AddressOutcome::Seen),
        });
    }
    d
}

const RECIPE_TAIL: &str = r#"
BOOT (read only, before any work) ::
  the loader's law layer and both overlays (AGENTS.md, AGENTS.workspace.md, AGENTS.local.md); ctx unit load u1 until a page reads complete; this recipe (ctx lane show u1 lane-1 recipe); every REF it names, and each TASKS and DECISIONS item whole (ctx unit get <path>, the path everything after unit# in the address), since the load carries only the live journal and the open tasks whole. Your first lane journal entry is the load receipt: the refs loaded ride as --ref lines on that entry, never one per line inside the WHAT; an unresolved REF is a brief defect: stop and report it.

JOURNAL ::
  ctx lane record u1 lane-1 at action granularity as things happen: every command whose result is not obvious, every claim, decision point, and drift notice; each WHAT carries the action, its result, and why the next step follows; an entry awaiting an act outside the lane carries --thread.

REPORT (ctx lane report u1 lane-1, the body on stdin; self-sufficient: the dispatcher reads only the report) ::
  @report lane-1
  VERDICT :: done, partial, or drifted, with one line why
  each section opens at column 0 as <NAME> ::, its text on that line or its body indented two spaces below, so unit#u1/lane/lane-1/report/<NAME> resolves it (ctx unit get u1/lane/lane-1/report/<NAME>)
  VERDICT :: why
  The report and the journal land no matter the outcome; return a short summary only.
"#;

const BOUNDARY_RULES: &str = r#"BOUNDARY (hard rules) ::
  1. never use /tmp or any path outside the workspace; scratch only under .contexture/tmp/u1/lane-1/; a harness permission prompt for a path outside the workspace is the signal to stop and report, never an ask to reach
  2. every raw shell command runs through ctx run <cmd>, or piped through it, and ctx verbs run directly; never leave a background process running when you finish; a command that hangs is stopped, never abandoned
  3. the record only through ctx: your record writes are your lane journal (ctx lane record u1 lane-1) and your report (ctx lane report u1 lane-1), plus only what the write scope adds
  4. write scope: read only
  5. a decision within this recipe is yours: decide it and journal it; a wall or a decision beyond it is drift: stop and report, never improvise past it
"#;

const RICH_RECIPE: &str = r#"@recipe lane-1
  UNIT: u1
  LANE: lane-1
  BRANCH: the branch at abc1234
  RHYTHM: work 1 GO
  TASKS: unit#u1/task/t1
  DECISIONS: unit#u1/entry/e1

GOAL ::
  the goal

REFS ::
  file#./README.md

SCOPE ::
  1. one step

FACTS ::
  a fact

SUBSTRATE ::
  the branch at abc1234; tests only

"#;

const MINIMAL_RECIPE: &str = r#"@recipe lane-1
  UNIT: u1
  LANE: lane-1
  BRANCH: the branch at abc1234

GOAL ::
  the goal

SCOPE ::
  1. one step

"#;

fn expected_recipe(header_blocks: &str) -> String {
    format!("{header_blocks}{BOUNDARY_RULES}{RECIPE_TAIL}")
}

fn create(source: LaneSource, replace: bool) -> LaneCreate {
    LaneCreate {
        caller: Caller::default(),
        unit: U.as_bytes().to_vec(),
        lane: b"lane-1".to_vec(),
        source,
        replace,
    }
}

fn record(what: &str, slug: Option<&str>, refs: Vec<Vec<u8>>) -> LaneRecord {
    LaneRecord {
        caller: Caller::default(),
        unit: U.as_bytes().to_vec(),
        lane: b"lane-1".to_vec(),
        what: Some(what.as_bytes().to_vec()),
        thread: Some(b"none".to_vec()),
        refs: Some(Refs::Handed(refs)),
        slug: slug.map(|s| s.as_bytes().to_vec()),
        date: Some(b"2026-09-27".to_vec()),
        epoch: Some(b"1790000020".to_vec()),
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

fn lacked(d: Decision) -> Lacked {
    match d {
        Decision::Lacked(l) => l,
        other => panic!("expected a lack, got {other:?}"),
    }
}

fn address(d: &mut Data, r: &str, outcome: AddressOutcome) {
    d.add(Ask::Address {
        address: Ref::new(r.as_bytes()).expect("the address"),
        answer: Ok(outcome),
    });
}

// TC31 [the-engine-r9]
// TC79 [the-record-r19]
#[test]
fn create_composes_the_recipe_from_the_brief_and_plans_the_journal() {
    let job = create(LaneSource::Brief(Box::new(brief())), false);
    let plan = planned(decide_lane_create(&job, &fetched(&[("state", STATE)])));
    assert_eq!(plan.writes.len(), 2);
    let Write::Put { key, value } = &plan.writes[0] else {
        panic!("the recipe is the first put");
    };
    assert_eq!(key.as_bytes(), b"u1/lanes/lane-1/recipe");
    let text = String::from_utf8_lossy(value);
    assert!(text.starts_with(
        "@recipe lane-1\n  UNIT: u1\n  LANE: lane-1\n  BRANCH: the branch at abc1234\n"
    ));
    assert!(text.contains("\nGOAL ::\n  the goal\n"));
    assert!(text.contains("\nSCOPE ::\n  1. one step\n"));
    assert!(text.contains("\nBOUNDARY (hard rules) ::\n"));
    assert!(text.contains("  4. write scope: read only\n"));
    assert!(text.contains("  VERDICT :: why\n"));
    let Write::Put { key, value } = &plan.writes[1] else {
        panic!("the journal is the second put");
    };
    assert_eq!(key.as_bytes(), b"u1/lanes/lane-1/journal");
    assert!(value.is_empty());
    let answer = answer_lane_create(&job, &plan, &Landing::all()).expect("the answer");
    assert_eq!(answer.wire(), br#"{"unit":"u1","lane":"lane-1"}"#.to_vec());
}

// LR-15 [the-record-r15, the-record-r18]
// LR-21 [the-record-r15]
#[test]
fn create_composes_the_exact_recipe_whole_from_the_brief() {
    let job = create(LaneSource::Brief(Box::new(rich_brief())), false);
    let plan = planned(decide_lane_create(&job, &rich_data()));
    assert_eq!(plan.writes.len(), 2);
    let Write::Put { key, value } = &plan.writes[0] else {
        panic!("the recipe is the first put");
    };
    assert_eq!(key.as_bytes(), b"u1/lanes/lane-1/recipe");
    let text = String::from_utf8_lossy(value).to_string();
    assert_eq!(text, expected_recipe(RICH_RECIPE));
    assert!(text.contains("  RHYTHM: work 1 GO\n"));
    assert!(text.contains("  TASKS: unit#u1/task/t1\n"));
    assert!(text.contains("  DECISIONS: unit#u1/entry/e1\n"));
    assert!(text.contains("\nREFS ::\n  file#./README.md\n"));
    assert!(text.contains("\nFACTS ::\n  a fact\n"));
    assert!(text.contains("\nSUBSTRATE ::\n  the branch at abc1234; tests only\n"));
    assert!(text.contains(BOUNDARY_RULES));
    assert!(text.contains(
        "  2. every raw shell command runs through ctx run <cmd>, or piped through it, and ctx verbs run directly; never leave a background process running when you finish; a command that hangs is stopped, never abandoned\n"
    ));
    assert!(
        !text.contains("storage"),
        "a brief recipe names no storage location: {text}"
    );
    assert!(!text.contains("store#"), "{text}");
    assert!(!text.contains("dispatch prompt"), "{text}");
    assert!(
        !text.contains("You are a dispatched subagent"),
        "the dispatch prompt is never stored: {text}"
    );
    let Write::Put { key, value } = &plan.writes[1] else {
        panic!("the journal is the second put");
    };
    assert_eq!(key.as_bytes(), b"u1/lanes/lane-1/journal");
    assert!(value.is_empty());
    let answer = answer_lane_create(&job, &plan, &Landing::all()).expect("the answer");
    assert_eq!(answer.wire(), br#"{"unit":"u1","lane":"lane-1"}"#.to_vec());
}

// LR-16 [the-record-r15]
#[test]
fn create_composes_the_minimal_recipe_with_the_optional_blocks_absent() {
    let job = create(LaneSource::Brief(Box::new(brief())), false);
    let plan = planned(decide_lane_create(&job, &fetched(&[("state", STATE)])));
    let Write::Put { value, .. } = &plan.writes[0] else {
        panic!("the recipe is the first put");
    };
    let text = String::from_utf8_lossy(value).to_string();
    assert_eq!(text, expected_recipe(MINIMAL_RECIPE));
    for absent in [
        "  RHYTHM:",
        "  TASKS:",
        "  DECISIONS:",
        "\nREFS ::\n",
        "\nFACTS ::\n",
        "\nSUBSTRATE ::\n",
    ] {
        assert!(
            !text.contains(absent),
            "{absent} is absent in a minimal recipe"
        );
    }
    assert!(text.contains(BOUNDARY_RULES));
}

// LR-11 [the-record-r-xbt3g, the-record-r-ep8la]
#[test]
fn create_refuses_a_rhythm_that_declares_another_name() {
    let mut b = brief();
    b.rhythm = b"probe 1 GO".to_vec();
    let job = create(LaneSource::Brief(Box::new(b)), false);
    let mut d = Data::new();
    d.add(Ask::Rhythm {
        name: b"probe".to_vec(),
        answer: Ok(RhythmAnswer::Steps {
            declared: b"other".to_vec(),
            steps: vec![RhythmStep {
                step: 1,
                gate: b"GO".to_vec(),
                outcome: b"go".to_vec(),
            }],
        }),
    });
    let r = refused(decide_lane_create(&job, &d));
    assert_eq!(r.function, Function::LaneCreate);
    assert_eq!(r.code, ERR_INVALID_ARGUMENT);
    assert_eq!(
        r.kind,
        RefusalKind::RhythmDeclares {
            name: b"probe".to_vec(),
            declared: b"other".to_vec(),
        }
    );
}

#[test]
fn create_asks_each_reference_before_any_storage_read() {
    let mut b = brief();
    b.refs = vec![b"unit#u1/task/t1".to_vec()];
    let job = create(LaneSource::Brief(Box::new(b)), false);
    let lack = lacked(decide_lane_create(&job, &Data::new()));
    assert!(matches!(lack, Lacked::Address { .. }));
    let mut d = Data::new();
    d.add(Ask::Address {
        address: Ref::new(b"unit#u1/task/t1").expect("the address"),
        answer: Ok(AddressOutcome::Missing),
    });
    let r = refused(decide_lane_create(&job, &d));
    assert_eq!(r.function, Function::LaneCreate);
    assert_eq!(r.code, ERR_ENTITY_NOT_FOUND);
    assert!(matches!(r.kind, RefusalKind::RefTargetMissing { .. }));
    let mut d = Data::new();
    address(&mut d, "unit#u1/task/t1", AddressOutcome::Seen);
    assert!(matches!(
        decide_lane_create(&job, &d),
        Decision::Lacked(Lacked::Prefix { .. })
    ));
}

#[test]
fn create_checks_the_rhythm_before_any_storage_read() {
    let mut b = brief();
    b.rhythm = b"probe one OPEN".to_vec();
    let job = create(LaneSource::Brief(Box::new(b)), false);
    let r = refused(decide_lane_create(&job, &Data::new()));
    assert_eq!(r.function, Function::LaneCreate);
    assert!(matches!(r.kind, RefusalKind::RhythmStepMalformed { .. }));
    assert_eq!(r.code, ERR_INVALID_ARGUMENT);
}

// TC71 [the-record-r11, the-record-r15]
// LR-14 [the-record-r15, the-record-r11]
#[test]
fn create_refuses_an_existing_lane() {
    let job = create(LaneSource::Brief(Box::new(brief())), false);
    let d = fetched(&[
        ("state", STATE),
        ("lanes/lane-1/recipe", b"# the old recipe\n"),
    ]);
    let r = refused(decide_lane_create(&job, &d));
    assert_eq!(r.code, ERR_ENTITY_EXISTS);
    assert!(matches!(r.kind, RefusalKind::LaneExists { .. }));
}

// LR-06 [the-record-r15]
// LR-14 [the-record-r15, the-record-r11]
#[test]
fn replace_rewrites_an_unstarted_lanes_recipe_alone() {
    let job = create(LaneSource::Brief(Box::new(brief())), true);
    let d = fetched(&[
        ("state", STATE),
        ("lanes/lane-1/recipe", b"# the old recipe\n"),
        ("lanes/lane-1/journal", b""),
        ("lanes/lane-1/report", b"the report\n"),
    ]);
    let plan = planned(decide_lane_create(&job, &d));
    assert_eq!(
        plan.writes.len(),
        1,
        "the report and journal stay untouched"
    );
    let Write::Put { key, value } = &plan.writes[0] else {
        panic!("the recipe alone");
    };
    assert_eq!(key.as_bytes(), b"u1/lanes/lane-1/recipe");
    let text = String::from_utf8_lossy(value);
    assert!(text.starts_with("@recipe lane-1\n"), "{text}");
    assert!(text.contains("\nGOAL ::\n  the goal\n"), "{text}");
    assert_ne!(value.as_slice(), b"# the old recipe\n");
    let answer = answer_lane_create(&job, &plan, &Landing::all()).expect("the answer");
    assert_eq!(answer.wire(), br#"{"unit":"u1","lane":"lane-1"}"#.to_vec());
}

// LR-01 [the-record-r15, the-record-r19]
#[test]
fn replace_rewrites_an_unstarted_lane_whose_journal_is_absent() {
    let job = create(LaneSource::Brief(Box::new(brief())), true);
    let listing = [("state", STATE), ("lanes/lane-1/recipe", b"# old\n")];
    let (decision, seen) = asked(&listing, |d| decide_lane_create(&job, d));
    let plan = planned(decision);
    assert_eq!(
        seen,
        vec![
            rel_key("state").as_bytes().to_vec(),
            rel_key("lanes/lane-1/recipe").as_bytes().to_vec(),
        ],
        "an absent journal is not asked and stays absent"
    );
    assert_eq!(plan.writes.len(), 1, "the recipe alone lands");
    let Write::Put { key, value } = &plan.writes[0] else {
        panic!("the recipe alone");
    };
    assert_eq!(key.as_bytes(), b"u1/lanes/lane-1/recipe");
    let text = String::from_utf8_lossy(value);
    assert!(text.starts_with("@recipe lane-1\n"), "{text}");
    let answer = answer_lane_create(&job, &plan, &Landing::all()).expect("the answer");
    assert_eq!(answer.wire(), br#"{"unit":"u1","lane":"lane-1"}"#.to_vec());
}

#[test]
fn create_reads_the_state_and_every_lanes_artifacts_in_the_listings_order() {
    let job = create(LaneSource::Brief(Box::new(brief())), false);
    let listing: [(&str, &[u8]); 5] = [
        ("state", STATE),
        ("lanes/a-lane/recipe", b"# a\n"),
        ("lanes/b-lane/journal", b""),
        ("lanes/b-lane/report", b"the b report\n"),
        ("backlog", b"@task t\n  STATUS: TODO\n"),
    ];
    let (decision, seen) = asked(&listing, |d| decide_lane_create(&job, d));
    assert!(matches!(decision, Decision::Planned(_)));
    let named: Vec<Vec<u8>> = [
        "state",
        "lanes/a-lane/recipe",
        "lanes/b-lane/journal",
        "lanes/b-lane/report",
    ]
    .iter()
    .map(|rel| rel_key(rel).as_bytes().to_vec())
    .collect();
    assert_eq!(seen, named, "a create reads every lane's artifacts");
}

#[test]
fn replace_reads_the_state_and_the_named_lanes_artifacts_alone() {
    let mut job = create(LaneSource::Brief(Box::new(brief())), true);
    job.lane = b"a-lane".to_vec();
    let listing: [(&str, &[u8]); 5] = [
        ("state", STATE),
        ("lanes/a-lane/recipe", b"# a\n"),
        ("lanes/a-lane/journal", b""),
        ("lanes/b-lane/recipe", b"# b\n"),
        ("lanes/b-lane/report", b"the b report\n"),
    ];
    let (decision, seen) = asked(&listing, |d| decide_lane_create(&job, d));
    assert!(matches!(decision, Decision::Planned(_)));
    let named: Vec<Vec<u8>> = ["state", "lanes/a-lane/recipe", "lanes/a-lane/journal"]
        .iter()
        .map(|rel| rel_key(rel).as_bytes().to_vec())
        .collect();
    assert_eq!(
        seen, named,
        "a replace reads the named lane's artifacts alone"
    );
}

// LR-02 [the-record-r15]
// LR-05 [the-record-r15]
// LR-17 [the-record-r15]
// LR-18 [the-record-r15]
#[test]
fn replace_refuses_a_started_lane_and_a_missing_lane() {
    let job = create(LaneSource::Brief(Box::new(brief())), true);
    let d = fetched(&[
        ("state", STATE),
        ("lanes/lane-1/recipe", b"# the old recipe\n"),
        (
            "lanes/lane-1/journal",
            b"@entry 2026-09-20-lane-canon\n  WHAT: \"x\"\n  THREAD: none\n",
        ),
    ]);
    let r = refused(decide_lane_create(&job, &d));
    assert_eq!(r.function, Function::LaneCreate);
    assert_eq!(r.code, ERR_INVALID_TRANSITION);
    assert_eq!(
        r.kind,
        RefusalKind::LaneStarted {
            lane: b"lane-1".to_vec()
        }
    );
    let r = refused(decide_lane_create(&job, &fetched(&[("state", STATE)])));
    assert_eq!(r.code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        r.kind,
        RefusalKind::LaneNotFound {
            lane: b"lane-1".to_vec(),
            unit: U.as_bytes().to_vec(),
        }
    );
}

// LR-04 [the-record-r15]
// LR-19 [the-record-r15]
#[test]
fn replace_refuses_a_journal_holding_an_anchor_alone() {
    let job = create(LaneSource::Brief(Box::new(brief())), true);
    let anchor_only = b"@anchor A1 2026-09-20\n";
    let d = fetched(&[
        ("state", STATE),
        ("lanes/lane-1/recipe", b"# the old recipe\n"),
        ("lanes/lane-1/journal", anchor_only.as_slice()),
    ]);
    let r = refused(decide_lane_create(&job, &d));
    assert_eq!(r.function, Function::LaneCreate);
    assert_eq!(r.code, ERR_INVALID_TRANSITION);
    assert_eq!(
        r.kind,
        RefusalKind::LaneStarted {
            lane: b"lane-1".to_vec()
        }
    );
}

// LR-03 [the-record-r15]
// LR-20 [the-record-r15]
#[test]
fn replace_refuses_a_journal_holding_a_non_empty_preamble() {
    let job = create(LaneSource::Brief(Box::new(brief())), true);
    let pitched = b"the preamble before any block\n";
    let d = fetched(&[
        ("state", STATE),
        ("lanes/lane-1/recipe", b"# the old recipe\n"),
        ("lanes/lane-1/journal", pitched.as_slice()),
    ]);
    let r = refused(decide_lane_create(&job, &d));
    assert_eq!(r.function, Function::LaneCreate);
    assert_eq!(r.code, ERR_INVALID_TRANSITION);
    assert_eq!(
        r.kind,
        RefusalKind::LaneStarted {
            lane: b"lane-1".to_vec()
        }
    );
}

#[test]
fn stray_lane_keys_are_ignored_and_create_plans_only_recipe_and_journal() {
    let job = create(LaneSource::Brief(Box::new(brief())), false);
    let listing: [(&str, &[u8]); 2] = [
        ("state", STATE),
        ("lanes/ghost/notes", b"stray notes are not an artifact\n"),
    ];
    let (decision, seen) = asked(&listing, |d| decide_lane_create(&job, d));
    assert_eq!(
        seen,
        vec![rel_key("state").as_bytes().to_vec()],
        "a stray key under a lane folder is ignored by the gather"
    );
    let plan = planned(decision);
    assert_eq!(
        plan.writes.len(),
        2,
        "the recipe and the empty journal alone"
    );
    let Write::Put { key, value } = &plan.writes[0] else {
        panic!("the recipe is the first put");
    };
    assert_eq!(key.as_bytes(), b"u1/lanes/lane-1/recipe");
    assert!(String::from_utf8_lossy(value).starts_with("@recipe lane-1\n"));
    let Write::Put { key, value } = &plan.writes[1] else {
        panic!("the journal is the second put");
    };
    assert_eq!(key.as_bytes(), b"u1/lanes/lane-1/journal");
    assert!(value.is_empty());
}

// TC52 [the-record-r9, the-record-r11]
// X-o [the-record-r11]
// LR-12 [the-record-r11, the-record-r15]
#[test]
fn a_closed_unit_refuses_every_lane_write() {
    let closed = fetched(&[("state", CLOSED)]);
    let job = create(LaneSource::Brief(Box::new(brief())), false);
    let r = refused(decide_lane_create(&job, &closed));
    assert_eq!(r.function, Function::LaneCreate);
    assert_eq!(r.code, ERR_UNIT_CLOSED);
    assert_eq!(
        r.kind,
        RefusalKind::UnitClosed {
            unit: b"u1".to_vec()
        }
    );
    let job = record("the event", Some("2026-09-27-event-1790000020"), Vec::new());
    let r = refused(decide_lane_record(&job, &closed));
    assert_eq!(r.function, Function::LaneRecord);
    assert_eq!(r.code, ERR_UNIT_CLOSED);
    assert_eq!(
        r.kind,
        RefusalKind::UnitClosed {
            unit: b"u1".to_vec()
        }
    );
    let job = write_report(b"body\n");
    let r = refused(decide_lane_write_report(&job, &closed));
    assert_eq!(r.function, Function::LaneWriteReport);
    assert_eq!(r.code, ERR_UNIT_CLOSED);
    assert_eq!(
        r.kind,
        RefusalKind::UnitClosed {
            unit: b"u1".to_vec()
        }
    );
}

// UP-c [the-record-r16]
#[test]
fn a_handed_recipe_is_stored_byte_for_byte_and_its_refs_block_is_shape_checked() {
    let job = create(LaneSource::Stored(DOC.to_vec()), false);
    let plan = planned(decide_lane_create(&job, &fetched(&[("state", STATE)])));
    let Write::Put { key, value } = &plan.writes[0] else {
        panic!("the recipe");
    };
    assert_eq!(key.as_bytes(), b"u1/lanes/lane-1/recipe");
    assert_eq!(value, DOC);
    let bad = b"# recipe\nREFS ::\n  journal#short\n";
    let job = create(LaneSource::Stored(bad.to_vec()), false);
    let r = refused(decide_lane_create(&job, &fetched(&[("state", STATE)])));
    assert_eq!(r.code, ERR_INVALID_ARGUMENT);
    assert!(matches!(r.kind, RefusalKind::RefShortForm { .. }));
}

// UP-c [the-record-r16]
#[test]
fn a_handed_recipe_ending_in_a_carriage_return_is_stored_byte_for_byte() {
    let doc = b"@recipe lane-1\r\nGOAL ::\r\n  the goal\r\n";
    let job = create(LaneSource::Stored(doc.to_vec()), false);
    let plan = planned(decide_lane_create(&job, &fetched(&[("state", STATE)])));
    assert_eq!(plan.writes.len(), 2);
    let Write::Put { key, value } = &plan.writes[0] else {
        panic!("the recipe is the first put");
    };
    assert_eq!(key.as_bytes(), b"u1/lanes/lane-1/recipe");
    assert_eq!(
        value.as_slice(),
        doc.as_slice(),
        "the CRLF recipe lands byte for byte"
    );
    let Write::Put { key, value } = &plan.writes[1] else {
        panic!("the journal is the second put");
    };
    assert_eq!(key.as_bytes(), b"u1/lanes/lane-1/journal");
    assert!(value.is_empty());
    let answer = answer_lane_create(&job, &plan, &Landing::all()).expect("the answer");
    assert_eq!(answer.wire(), br#"{"unit":"u1","lane":"lane-1"}"#.to_vec());
}

#[test]
fn record_appends_the_entry_and_answers_the_data_protocol() {
    let job = record(
        "the event",
        Some("2026-09-27-event-1790000020"),
        vec![b"unit#u1/task/t1".to_vec()],
    );
    let mut d = fetched(&[("state", STATE), ("lanes/lane-1/recipe", b"# r\n")]);
    address(&mut d, "unit#u1/task/t1", AddressOutcome::Seen);
    // the lane journal is absent from the listing: the entry starts the artifact
    let plan = planned(decide_lane_record(&job, &d));
    assert_eq!(plan.writes.len(), 1);
    let Write::Put { key, value } = &plan.writes[0] else {
        panic!("the journal");
    };
    assert_eq!(key.as_bytes(), b"u1/lanes/lane-1/journal");
    let text = String::from_utf8_lossy(value);
    assert!(text.contains("@entry 2026-09-27-event-1790000020\n"));
    assert!(text.contains("  WHAT: \"the event\"\n"));
    assert!(text.contains("  THREAD: none\n"));
    assert!(text.contains("  REF: \"unit#u1/task/t1\"\n"));
    let answer = answer_lane_record(&job, &d, &plan, &Landing::all()).expect("the answer");
    assert_eq!(
        String::from_utf8_lossy(&answer.wire()),
        format!(
            "{{\"unit\":\"u1\",\"lane\":\"lane-1\",\"entry\":{{\"kind\":\"entry\",\"lane\":\"lane-1\",\"slug\":\"2026-09-27-event-1790000020\",\"occurrence\":1,\"seq\":1,\"anchor\":null,\"what\":\"the event\",\"group\":null,\"rhythm\":null,\"knowledge\":false,\"thread\":\"none\",\"legacy_status\":null,\"refs\":[\"unit#u1/task/t1\"],\"closers\":[],\"extra_fields\":[],\"head_text\":null,\"extra_lines\":[],\"next\":null}}}}"
        )
    );
}

// X-d [the-record-r11, the-record-r16]
#[test]
fn record_refuses_a_missing_lane_a_duplicate_slug_and_a_malformed_slug() {
    let job = record("the event", Some("2026-09-27-event-1790000020"), Vec::new());
    let r = refused(decide_lane_record(&job, &fetched(&[("state", STATE)])));
    assert_eq!(r.code, ERR_ENTITY_NOT_FOUND);
    assert!(matches!(r.kind, RefusalKind::LaneNotFound { .. }));
    let d = fetched(&[
        ("state", STATE),
        (
            "lanes/lane-1/journal",
            b"@entry 2026-09-27-event-1790000020\n  WHAT: \"x\"\n  THREAD: none\n",
        ),
    ]);
    let r = refused(decide_lane_record(&job, &d));
    assert_eq!(r.code, ERR_ENTITY_EXISTS);
    assert!(matches!(r.kind, RefusalKind::LaneEntryExists { .. }));
    let job = record("the event", Some("bad slug"), Vec::new());
    let d = fetched(&[("state", STATE), ("lanes/lane-1/journal", b"")]);
    let r = refused(decide_lane_record(&job, &d));
    assert_eq!(r.code, ERR_INVALID_ARGUMENT);
    assert!(matches!(r.kind, RefusalKind::MalformedLaneSlug { .. }));
}

// X-d [the-record-r11, the-record-r16]
#[test]
fn record_keeps_a_header_and_a_non_none_thread_and_reads_them_back() {
    let mut job = record(
        "the event",
        Some("2026-09-27-event-1790000020"),
        vec![b"unit#u1/task/t1".to_vec()],
    );
    job.thread = Some(b"awaiting the human's answer".to_vec());
    let existing = "@anchor A1 2026-09-27\n\n@entry 2026-09-27-event-1\n  ANCHOR: A1\n  WHAT: \"first\"\n  THREAD: awaiting the review\n";
    let mut d = fetched(&[
        ("state", STATE),
        ("lanes/lane-1/recipe", b"# r\n"),
        ("lanes/lane-1/journal", existing.as_bytes()),
    ]);
    address(&mut d, "unit#u1/task/t1", AddressOutcome::Seen);
    let plan = planned(decide_lane_record(&job, &d));
    let Write::Put { value, .. } = &plan.writes[0] else {
        panic!("the journal");
    };
    let text = String::from_utf8_lossy(value).to_string();
    assert!(
        text.starts_with(existing),
        "the stored header and THREAD lines stay byte for byte: {text}"
    );
    assert!(
        text.contains("@entry 2026-09-27-event-1790000020\n"),
        "{text}"
    );
    assert!(
        text.contains("  THREAD: awaiting the human's answer\n"),
        "{text}"
    );
    let art = Art::value(true, value, Some(BlockKind::LaneJournal));
    let first = art
        .last_occurrence(b"2026-09-27-event-1")
        .expect("the first entry");
    let second = art
        .last_occurrence(b"2026-09-27-event-1790000020")
        .expect("the appended entry");
    assert_eq!(
        art.items[first].thread.as_deref(),
        Some(&b"awaiting the review"[..])
    );
    assert_eq!(
        art.items[second].thread.as_deref(),
        Some(&b"awaiting the human's answer"[..])
    );
    let answer = answer_lane_record(&job, &d, &plan, &Landing::all()).expect("the answer");
    let wire = String::from_utf8_lossy(&answer.wire()).to_string();
    assert!(
        wire.contains("\"thread\":\"awaiting the human's answer\""),
        "{wire}"
    );
    assert!(
        wire.contains("\"slug\":\"2026-09-27-event-1790000020\""),
        "{wire}"
    );
    // lane.get reads the stored journal back with its header line and both non-none THREAD lines
    let get = LaneGet {
        caller: Caller::default(),
        unit: U.as_bytes().to_vec(),
        lane: b"lane-1".to_vec(),
        art: b"journal".to_vec(),
    };
    let mut gd = Data::new();
    gd.add(Ask::Prefix {
        prefix: prefix(),
        answer: ListAnswer::Keys(vec![
            rel_key("state").as_bytes().to_vec(),
            rel_key("lanes/lane-1/journal").as_bytes().to_vec(),
        ]),
    });
    group(&mut gd, vec![rel_key("state")], vec![Some(STATE.to_vec())]);
    group(
        &mut gd,
        vec![rel_key("lanes/lane-1/journal")],
        vec![Some(value.clone())],
    );
    let get_plan = match decide_lane_get(&get, &gd) {
        Decision::Planned(p) => p,
        other => panic!("expected a read plan, got {other:?}"),
    };
    let got = answer_lane_get(&get, &gd, &get_plan, &Landing::all())
        .expect("lane.get answers")
        .wire();
    let got = String::from_utf8_lossy(&got).to_string();
    assert!(got.contains("\"kind\":\"entry\""), "{got}");
    assert!(got.contains("\"thread\":\"awaiting the review\""), "{got}");
    assert!(
        got.contains("\"thread\":\"awaiting the human's answer\""),
        "{got}"
    );
}

#[test]
fn record_generates_the_slug_and_its_occurrence_suffix() {
    let job = record("the event", None, Vec::new());
    let d = fetched(&[
        ("state", STATE),
        (
            "lanes/lane-1/journal",
            b"@entry 2026-09-27-event-1790000020\n  WHAT: \"x\"\n  THREAD: none\n",
        ),
    ]);
    let plan = planned(decide_lane_record(&job, &d));
    let Write::Put { value, .. } = &plan.writes[0] else {
        panic!("the journal");
    };
    let text = String::from_utf8_lossy(value);
    assert!(text.contains("@entry 2026-09-27-event-1790000020-1\n"));
}

#[test]
fn a_doors_listed_refs_are_read_where_todays_record_read_them() {
    let mut job = record("the event", Some("2026-09-27-event-1790000020"), Vec::new());
    job.refs = Some(Refs::Listed(Listed {
        count: b"x".to_vec(),
        items: Vec::new(),
    }));
    let d = fetched(&[("state", STATE), ("lanes/lane-1/journal", b"")]);
    let r = refused(decide_lane_record(&job, &d));
    assert_eq!(r.code, ERR_INVALID_ARGUMENT);
    assert!(matches!(r.kind, RefusalKind::MalformedListCount { .. }));
    job.refs = Some(Refs::Listed(Listed {
        count: b"2".to_vec(),
        items: vec![b"unit#u1/task/t1".to_vec()],
    }));
    let mut d = fetched(&[("state", STATE), ("lanes/lane-1/journal", b"")]);
    address(&mut d, "unit#u1/task/t1", AddressOutcome::Seen);
    let r = refused(decide_lane_record(&job, &d));
    assert_eq!(r.code, ERR_INVALID_ARGUMENT);
    assert!(matches!(
        r.kind,
        RefusalKind::ListLacksElement { element: 2, .. }
    ));
}

fn write_report(body: &[u8]) -> LaneWriteReport {
    LaneWriteReport {
        caller: Caller::default(),
        unit: U.as_bytes().to_vec(),
        lane: b"lane-1".to_vec(),
        body: body.to_vec(),
    }
}

// LR-25 [the-record-r16]
#[test]
fn write_report_plans_the_body_whole_and_answers_its_byte_count() {
    let job = write_report(b"# report\nVERDICT :: done\n");
    let d = fetched(&[("state", STATE), ("lanes/lane-1/recipe", b"# the recipe\n")]);
    let plan = planned(decide_lane_write_report(&job, &d));
    assert_eq!(plan.writes.len(), 1);
    let Write::Put { key, value } = &plan.writes[0] else {
        panic!("the report is the one put");
    };
    assert_eq!(key.as_bytes(), b"u1/lanes/lane-1/report");
    assert_eq!(value, b"# report\nVERDICT :: done\n");
    let answer = answer_lane_write_report(&job, &plan, &Landing::all()).expect("the answer");
    assert_eq!(
        answer.wire(),
        br#"{"unit":"u1","lane":"lane-1","bytes":25}"#.to_vec()
    );
    match answer {
        ctx_core::contract::Answer::LaneReported { bytes, .. } => assert_eq!(bytes, b"25"),
        other => panic!("the report's answer, got {other:?}"),
    }
    let job = Job::LaneWriteReport(job);
    assert_eq!(job.mode(), ctx_core::job::Mode::Write);
    assert_eq!(job.function(), Function::LaneWriteReport);
    assert_eq!(job.function().name(), b"lane.write_report");
    assert_eq!(job.turn_set(), TurnSet::Units(vec![unit()]));
}

// X-p [the-engine-r9]
// LR-25 [the-record-r16]
#[test]
fn write_report_plans_a_two_megabyte_body_whole_and_answers_its_byte_count() {
    let mut body = b"VERDICT :: done\nWHAT_LANDED :: the files\nTHE_TESTS :: ".to_vec();
    let filler = 2 * 1024 * 1024 - body.len() - 1;
    body.extend(std::iter::repeat_n(b'x', filler));
    body.push(b'\n');
    assert_eq!(body.len(), 2 * 1024 * 1024);
    let job = write_report(&body);
    let d = fetched(&[("state", STATE), ("lanes/lane-1/recipe", SECTIONS_RECIPE)]);
    let plan = planned(decide_lane_write_report(&job, &d));
    assert_eq!(plan.writes.len(), 1);
    let Write::Put { key, value } = &plan.writes[0] else {
        panic!("the report is the one put");
    };
    assert_eq!(key.as_bytes(), b"u1/lanes/lane-1/report");
    assert_eq!(value.as_slice(), body.as_slice(), "the whole body lands");
    let answer = answer_lane_write_report(&job, &plan, &Landing::all()).expect("the answer");
    assert_eq!(
        answer.wire(),
        br#"{"unit":"u1","lane":"lane-1","bytes":2097152}"#.to_vec()
    );
    match answer {
        ctx_core::contract::Answer::LaneReported { bytes, .. } => {
            assert_eq!(bytes, b"2097152")
        }
        other => panic!("the report's answer, got {other:?}"),
    }
}

const SECTIONS_RECIPE: &[u8] = b"@recipe lane-1\nREPORT ::\n  VERDICT :: one line\n  WHAT_LANDED :: the files\n  THE_TESTS :: the cases\nEND ::\n";
const SECTIONS_BODY: &[u8] = b"VERDICT :: done\nWHAT_LANDED :: the files\nTHE_TESTS :: the cases\n";

// LR-10 [the-record-r16]
// LR-29 [the-record-r16]
#[test]
fn write_report_refuses_an_empty_body() {
    let job = write_report(b"");
    let d = fetched(&[("state", STATE), ("lanes/lane-1/recipe", SECTIONS_RECIPE)]);
    let r = refused(decide_lane_write_report(&job, &d));
    assert_eq!(r.function, Function::LaneWriteReport);
    assert_eq!(r.code, ERR_INVALID_ARGUMENT);
    match r.kind {
        RefusalKind::LaneReportEmpty { lane } => assert_eq!(lane, b"lane-1"),
        other => panic!("the empty report's kind, got {other:?}"),
    }
}

// LR-10 [the-record-r16]
// LR-28 [the-record-r16]
#[test]
fn write_report_refuses_a_body_of_whitespace_and_newlines() {
    for body in [&b" \t\r\n\x0b\x0c"[..], b"\n\n\n", b"   \t  "] {
        let job = write_report(body);
        let d = fetched(&[("state", STATE), ("lanes/lane-1/recipe", SECTIONS_RECIPE)]);
        let r = refused(decide_lane_write_report(&job, &d));
        assert_eq!(r.code, ERR_INVALID_ARGUMENT);
        assert!(
            matches!(r.kind, RefusalKind::LaneReportEmpty { .. }),
            "a whitespace body is empty, got {:?}",
            r.kind
        );
    }
}

// LR-27 [the-record-r16]
#[test]
fn a_recipe_with_no_report_block_gets_the_empty_check_alone() {
    let job = write_report(b"anything at all\n");
    let d = fetched(&[
        ("state", STATE),
        (
            "lanes/lane-1/recipe",
            b"@recipe lane-1\nGOAL ::\n  the goal\n",
        ),
    ]);
    assert!(matches!(
        decide_lane_write_report(&job, &d),
        Decision::Planned(_)
    ));
    let job = write_report(b"  \n");
    let r = refused(decide_lane_write_report(&job, &d));
    assert!(matches!(r.kind, RefusalKind::LaneReportEmpty { .. }));
}

#[test]
fn a_report_block_naming_no_section_gets_the_empty_check_alone() {
    let recipe = b"@recipe lane-1\nREPORT ::\n  the prose alone\nEND ::\n";
    let job = write_report(b"anything at all\n");
    let d = fetched(&[("state", STATE), ("lanes/lane-1/recipe", recipe)]);
    assert!(matches!(
        decide_lane_write_report(&job, &d),
        Decision::Planned(_)
    ));
    let job = write_report(b"\n");
    let r = refused(decide_lane_write_report(&job, &d));
    assert!(matches!(r.kind, RefusalKind::LaneReportEmpty { .. }));
}

// LR-09 [the-record-r16]
#[test]
fn write_report_names_the_sections_it_misses_in_the_recipes_order() {
    let job = write_report(b"WHAT_LANDED :: the files\n");
    let d = fetched(&[("state", STATE), ("lanes/lane-1/recipe", SECTIONS_RECIPE)]);
    let r = refused(decide_lane_write_report(&job, &d));
    assert_eq!(r.code, ERR_INVALID_ARGUMENT);
    match r.kind {
        RefusalKind::LaneReportSections {
            lane,
            missing,
            empty,
        } => {
            assert_eq!(lane, b"lane-1");
            assert_eq!(missing, vec![b"VERDICT".to_vec(), b"THE_TESTS".to_vec()]);
            assert!(empty.is_empty());
        }
        other => panic!("the sections' kind, got {other:?}"),
    }
}

// LR-09 [the-record-r16]
#[test]
fn write_report_names_the_sections_it_leaves_empty() {
    let job = write_report(b"VERDICT ::\nWHAT_LANDED :: the files\nTHE_TESTS :: the cases\n");
    let d = fetched(&[("state", STATE), ("lanes/lane-1/recipe", SECTIONS_RECIPE)]);
    let r = refused(decide_lane_write_report(&job, &d));
    assert_eq!(r.code, ERR_INVALID_ARGUMENT);
    match r.kind {
        RefusalKind::LaneReportSections {
            lane,
            missing,
            empty,
        } => {
            assert_eq!(lane, b"lane-1");
            assert!(missing.is_empty());
            assert_eq!(empty, vec![b"VERDICT".to_vec()]);
        }
        other => panic!("the sections' kind, got {other:?}"),
    }
}

#[test]
fn write_report_counts_content_after_the_colons_or_indented_below_the_section() {
    let job = write_report(SECTIONS_BODY);
    let d = fetched(&[("state", STATE), ("lanes/lane-1/recipe", SECTIONS_RECIPE)]);
    let plan = planned(decide_lane_write_report(&job, &d));
    let Write::Put { value, .. } = &plan.writes[0] else {
        panic!("the report");
    };
    assert_eq!(value, SECTIONS_BODY);
    let job =
        write_report(b"VERDICT ::\n  done\nWHAT_LANDED :: the files\nTHE_TESTS :: the cases\n");
    let plan = planned(decide_lane_write_report(&job, &d));
    let Write::Put { value, .. } = &plan.writes[0] else {
        panic!("the report");
    };
    assert_eq!(
        value,
        b"VERDICT ::\n  done\nWHAT_LANDED :: the files\nTHE_TESTS :: the cases\n"
    );
}

// LR-24 [the-record-r16]
#[test]
fn write_report_refuses_missing_and_empty_sections_together_in_recipe_order() {
    let recipe = b"@recipe lane-1\nREPORT ::\n  VERDICT :: v\n  WHAT_LANDED :: w\n  THE_TESTS :: t\n  NOTES :: n\nEND ::\n";
    let d = fetched(&[("state", STATE), ("lanes/lane-1/recipe", recipe)]);
    let job = write_report(b"WHAT_LANDED ::\nNOTES ::\n");
    let r = refused(decide_lane_write_report(&job, &d));
    assert_eq!(r.function, Function::LaneWriteReport);
    assert_eq!(r.code, ERR_INVALID_ARGUMENT);
    match r.kind {
        RefusalKind::LaneReportSections {
            lane,
            missing,
            empty,
        } => {
            assert_eq!(lane, b"lane-1");
            assert_eq!(
                missing,
                vec![b"VERDICT".to_vec(), b"THE_TESTS".to_vec()],
                "the missing list keeps the recipe's order"
            );
            assert_eq!(
                empty,
                vec![b"WHAT_LANDED".to_vec(), b"NOTES".to_vec()],
                "the empty list keeps the recipe's order"
            );
        }
        other => panic!("the both-lists kind, got {other:?}"),
    }
}

// LR-08 [the-record-r16]
// LR-26 [the-record-r16]
#[test]
fn write_report_meets_a_family_by_one_or_more_stem_digit_sections_with_content() {
    let recipe = b"REPORT ::\n  VERDICT :: one line\n  SCENARIO_N :: one or more\nEND ::\n";
    let d = fetched(&[("state", STATE), ("lanes/lane-1/recipe", recipe)]);
    for body in [
        &b"VERDICT :: done\nSCENARIO_1 :: a\n"[..],
        b"VERDICT :: done\nSCENARIO_1 ::\n  a\nSCENARIO_2 :: b\n",
    ] {
        let job = write_report(body);
        assert!(
            matches!(decide_lane_write_report(&job, &d), Decision::Planned(_)),
            "a met family passes"
        );
    }
}

// LR-26 [the-record-r16]
#[test]
fn write_report_names_an_unmet_family_as_missing() {
    let recipe = b"REPORT ::\n  VERDICT :: one line\n  SCENARIO_N :: one or more\nEND ::\n";
    let d = fetched(&[("state", STATE), ("lanes/lane-1/recipe", recipe)]);
    for body in [
        &b"VERDICT :: done\nSCENARIO :: a\n"[..],
        b"VERDICT :: done\nSCENARIO_1 ::\n",
        b"VERDICT :: done\n",
    ] {
        let job = write_report(body);
        let r = refused(decide_lane_write_report(&job, &d));
        match r.kind {
            RefusalKind::LaneReportSections { missing, empty, .. } => {
                assert_eq!(missing, vec![b"SCENARIO_N".to_vec()]);
                assert!(empty.is_empty(), "a family is met or missing, never empty");
            }
            other => panic!("the family's kind, got {other:?}"),
        }
    }
}

#[test]
fn write_report_allows_a_section_the_recipe_does_not_name() {
    let job = write_report(
        b"VERDICT :: done\nWHAT_LANDED :: the files\nTHE_TESTS :: the cases\nEXTRA :: allowed\n",
    );
    let d = fetched(&[("state", STATE), ("lanes/lane-1/recipe", SECTIONS_RECIPE)]);
    assert!(matches!(
        decide_lane_write_report(&job, &d),
        Decision::Planned(_)
    ));
}

// LR-07 [the-record-r16]
// LR-23 [the-record-r16, the-record-r-lane1]
#[test]
fn write_report_holds_every_section_name_lane_create_admits() {
    let mut b = brief();
    b.report = vec![
        b"the-change :: what changed".to_vec(),
        b"lower :: the rest".to_vec(),
    ];
    let created = planned(decide_lane_create(
        &create(LaneSource::Brief(Box::new(b)), false),
        &fetched(&[("state", STATE)]),
    ));
    let Write::Put { value: recipe, .. } = &created.writes[0] else {
        panic!("the composed recipe is the first put");
    };
    let d = fetched(&[("state", STATE), ("lanes/lane-1/recipe", recipe.as_slice())]);
    let r = refused(decide_lane_write_report(
        &write_report(b"VERDICT :: done\nlower ::\n"),
        &d,
    ));
    assert_eq!(r.code, ERR_INVALID_ARGUMENT);
    match r.kind {
        RefusalKind::LaneReportSections { missing, empty, .. } => {
            assert_eq!(missing, vec![b"the-change".to_vec()]);
            assert_eq!(empty, vec![b"lower".to_vec()]);
        }
        other => panic!("the sections' kind, got {other:?}"),
    }
    let body = b"VERDICT :: done\nthe-change :: the core\nlower ::\n  the rest\n";
    let plan = planned(decide_lane_write_report(&write_report(body), &d));
    let Write::Put { value, .. } = &plan.writes[0] else {
        panic!("the report");
    };
    assert_eq!(value, body);
}

// LR-13 [the-record-r15, the-record-r-lane1]
// LR-22 [the-record-r16, the-record-r-lane1]
#[test]
fn write_report_reads_a_head_and_a_repeat_as_the_sections_address_does() {
    let recipe = b"REPORT ::\n  VERDICT :: one line\n  lower :: the rest\nEND ::\n";
    let d = fetched(&[("state", STATE), ("lanes/lane-1/recipe", recipe)]);
    let r = refused(decide_lane_write_report(
        &write_report(b"VERDICT ::done\nlower ::\tthe rest\n"),
        &d,
    ));
    match r.kind {
        RefusalKind::LaneReportSections { missing, empty, .. } => {
            assert_eq!(missing, vec![b"VERDICT".to_vec(), b"lower".to_vec()]);
            assert!(empty.is_empty());
        }
        other => panic!("the glued heads' kind, got {other:?}"),
    }
    let r = refused(decide_lane_write_report(
        &write_report(b"VERDICT :: done\nlower :: the rest\nlower ::\n"),
        &d,
    ));
    match r.kind {
        RefusalKind::LaneReportSections { missing, empty, .. } => {
            assert!(missing.is_empty());
            assert_eq!(empty, vec![b"lower".to_vec()]);
        }
        other => panic!("the repeated section's kind, got {other:?}"),
    }
    assert!(matches!(
        decide_lane_write_report(
            &write_report(b"VERDICT :: done\nlower ::\nlower :: the rest\n"),
            &d
        ),
        Decision::Planned(_)
    ));
}

#[test]
fn a_lane_with_no_recipe_gets_the_empty_check_alone() {
    let job = write_report(b"anything at all\n");
    let d = fetched(&[
        ("state", STATE),
        (
            "lanes/lane-1/journal",
            b"@entry 2026-09-27-event-1790000020\n  WHAT: \"x\"\n  THREAD: none\n",
        ),
    ]);
    assert!(matches!(
        decide_lane_write_report(&job, &d),
        Decision::Planned(_)
    ));
    let job = write_report(b" \n");
    let r = refused(decide_lane_write_report(&job, &d));
    assert!(matches!(r.kind, RefusalKind::LaneReportEmpty { .. }));
}

#[test]
fn the_recipe_checked_is_the_named_lanes_part_of_the_fetched_round() {
    // lane-2's recipe is the lax one; lane-1's names a section the body misses, and the refusal
    // must read lane-1's recipe alone.
    let job = write_report(b"VERDICT :: done\n");
    let d = fetched(&[
        ("state", STATE),
        (
            "lanes/lane-1/recipe",
            b"REPORT ::\n  VERDICT :: one line\n  WHAT_LANDED :: the files\nEND ::\n",
        ),
        (
            "lanes/lane-2/recipe",
            b"@recipe lane-2\nGOAL ::\n  the goal\n",
        ),
    ]);
    let r = refused(decide_lane_write_report(&job, &d));
    match r.kind {
        RefusalKind::LaneReportSections { missing, .. } => {
            assert_eq!(missing, vec![b"WHAT_LANDED".to_vec()]);
        }
        other => panic!("lane-1's recipe decides, got {other:?}"),
    }
    // and the named lane's lax recipe wins over another lane's demanding one.
    let d = fetched(&[
        ("state", STATE),
        (
            "lanes/lane-1/recipe",
            b"@recipe lane-1\nGOAL ::\n  the goal\n",
        ),
        (
            "lanes/lane-2/recipe",
            b"REPORT ::\n  WHAT_LANDED :: the files\nEND ::\n",
        ),
    ]);
    assert!(matches!(
        decide_lane_write_report(&job, &d),
        Decision::Planned(_)
    ));
}

#[test]
fn write_report_refuses_absent_and_closed_units_and_absent_lanes() {
    let job = write_report(b"body\n");
    let r = refused(decide_lane_write_report(&job, &fetched(&[])));
    assert_eq!(r.function, Function::LaneWriteReport);
    assert_eq!(r.code, ERR_ENTITY_NOT_FOUND);
    assert!(matches!(r.kind, RefusalKind::UnitNotFound { .. }));
    let r = refused(decide_lane_write_report(
        &job,
        &fetched(&[("state", CLOSED)]),
    ));
    assert_eq!(r.code, ERR_UNIT_CLOSED);
    assert!(matches!(r.kind, RefusalKind::UnitClosed { .. }));
    let r = refused(decide_lane_write_report(
        &job,
        &fetched(&[("state", STATE)]),
    ));
    assert_eq!(r.code, ERR_ENTITY_NOT_FOUND);
    assert!(matches!(r.kind, RefusalKind::LaneNotFound { .. }));
}

#[test]
fn write_report_checks_its_unit_and_lane_shapes_for_a_door() {
    let mut job = write_report(b"body\n");
    job.unit = Vec::new();
    assert!(matches!(
        refused(decide_lane_write_report(&job, &Data::new())).kind,
        RefusalKind::MissingUnit
    ));
    job.unit = b"u1".to_vec();
    job.lane = Vec::new();
    assert!(matches!(
        refused(decide_lane_write_report(&job, &Data::new())).kind,
        RefusalKind::MissingLane
    ));
    job.lane = b"bad lane".to_vec();
    assert!(matches!(
        refused(decide_lane_write_report(&job, &Data::new())).kind,
        RefusalKind::MalformedLane { .. }
    ));
    job.lane = b"lane-1".to_vec();
    job.unit = b"bad unit".to_vec();
    assert!(matches!(
        refused(decide_lane_write_report(&job, &Data::new())).kind,
        RefusalKind::MalformedUnit { .. }
    ));
}

#[test]
fn write_report_refuses_a_failed_read_as_the_storages_refusal_never_as_absent() {
    let job = write_report(b"body\n");
    let mut d = Data::new();
    d.add(Ask::Prefix {
        prefix: prefix(),
        answer: ListAnswer::Keys(vec![rel_key("state").as_bytes().to_vec()]),
    });
    d.add(Ask::Group {
        keys: vec![rel_key("state")],
        answer: GroupAnswer::Failed(ctx_core::contract::ReadFailed {
            code: 2,
            line: b"store.get: the storage layer read failed\n".to_vec(),
        }),
    });
    let r = refused(decide_lane_write_report(&job, &d));
    assert_eq!(r.code, ERR_STORAGE_READ);
    assert!(matches!(r.kind, RefusalKind::ReadFailed { .. }));
}

#[test]
fn write_report_reads_the_state_and_every_lanes_artifacts_in_the_listings_order() {
    let mut job = write_report(b"body\n");
    job.lane = b"a-lane".to_vec();
    let listing: [(&str, &[u8]); 5] = [
        ("state", STATE),
        ("lanes/a-lane/recipe", b"# a\n"),
        ("lanes/b-lane/journal", b""),
        ("lanes/b-lane/report", b"the b report\n"),
        ("backlog", b"@task t\n  STATUS: TODO\n"),
    ];
    let keys: Vec<Vec<u8>> = listing
        .iter()
        .map(|(rel, _)| rel_key(rel).as_bytes().to_vec())
        .collect();
    let mut d = Data::new();
    d.add(Ask::Prefix {
        prefix: prefix(),
        answer: ListAnswer::Keys(keys),
    });
    let mut seen: Vec<Vec<u8>> = Vec::new();
    loop {
        match decide_lane_write_report(&job, &d) {
            Decision::Lacked(Lacked::Group { keys }) => {
                seen.push(keys[0].as_bytes().to_vec());
                let value = listing
                    .iter()
                    .find(|(rel, _)| rel_key(rel) == keys[0])
                    .map(|(_, v)| v.to_vec());
                group(&mut d, keys, vec![value]);
            }
            Decision::Planned(_) => break,
            other => panic!("expected the fetched round's lacks, got {other:?}"),
        }
    }
    let named: Vec<Vec<u8>> = [
        "state",
        "lanes/a-lane/recipe",
        "lanes/b-lane/journal",
        "lanes/b-lane/report",
    ]
    .iter()
    .map(|rel| rel_key(rel).as_bytes().to_vec())
    .collect();
    assert_eq!(seen, named);
    assert!(
        d.group(&[rel_key("backlog")]).is_none(),
        "the report's read skips the unit's own parts, as today's lane fetch did"
    );
}

// ---------------------------------------------------------------- the reference check

const FULL_REFS_DOC: &[u8] = b"# the handed recipe\nREFS ::\n  unit#u1/task/t1\n  file#./README.md -- an annotation beside a full address\n\nREPORT ::\n  VERDICT :: one line\n\nSCOPE ::\n  one step\n";

const GOOD_REFS: [&[u8]; 11] = [
    b"unit#u1/entry/2026-09-27-e3-t",
    b"unit#u1/task/e3-task",
    b"unit#u1/finding/E3_ONE",
    b"unit#u1/lane/e3-lane/recipe",
    b"unit#u1/lane/e3-lane/recipe/GOAL",
    b"unit#u1/lane/e3-lane/journal",
    b"file#.contexture/config",
    b"file#./.contexture/config#dispatch",
    b"file#/no/such/path/outside/the/workspace",
    b"store#notes/n1",
    b"docs#workspace/the-record/header",
];

fn stored_recipe_refusal(doc: &[u8], replace: bool) -> Refusal {
    let job = create(LaneSource::Stored(doc.to_vec()), replace);
    refused(decide_lane_create(&job, &fetched(&[("state", STATE)])))
}

// RC-11 [the-record-r18, the-record-r15]
#[test]
fn a_stored_recipes_refs_block_refuses_freetext_as_the_broken_shape_on_create_and_replace() {
    let doc = b"# recipe\nREFS ::\n  freetext\n";
    for replace in [false, true] {
        let r = stored_recipe_refusal(doc, replace);
        assert_eq!(r.function, Function::LaneCreate);
        assert_eq!(r.code, ERR_INVALID_ARGUMENT);
        assert_eq!(
            r.kind,
            RefusalKind::RefBrokenShape {
                reference: b"freetext".to_vec(),
            }
        );
    }
}

// RC-12 [the-record-r18, the-record-r15]
#[test]
fn a_stored_recipes_refs_block_refuses_the_retired_journal_short_form() {
    let doc = b"# recipe\nREFS ::\n  journal#short\n";
    for replace in [false, true] {
        let r = stored_recipe_refusal(doc, replace);
        assert_eq!(r.function, Function::LaneCreate);
        assert_eq!(r.code, ERR_INVALID_ARGUMENT);
        assert_eq!(
            r.kind,
            RefusalKind::RefShortForm {
                reference: b"journal#short".to_vec(),
            }
        );
    }
}

// RC-13 [the-record-r18, the-record-r15]
#[test]
fn a_stored_recipes_refs_block_takes_the_first_token_before_an_annotation_and_refuses_the_short_form(
) {
    let doc = b"# recipe\nREFS ::\n  knowledge.md#F1 (annotated)\n";
    for replace in [false, true] {
        let r = stored_recipe_refusal(doc, replace);
        assert_eq!(r.function, Function::LaneCreate);
        assert_eq!(r.code, ERR_INVALID_ARGUMENT);
        assert_eq!(
            r.kind,
            RefusalKind::RefShortForm {
                reference: b"knowledge.md#F1".to_vec(),
            }
        );
    }
}

// RC-14 [the-record-r18, the-record-r15]
#[test]
fn a_stored_recipes_refs_block_refuses_a_retired_lanes_path_as_the_broken_shape() {
    let doc = b"# recipe\nREFS ::\n  lanes/x/report\n";
    for replace in [false, true] {
        let r = stored_recipe_refusal(doc, replace);
        assert_eq!(r.function, Function::LaneCreate);
        assert_eq!(r.code, ERR_INVALID_ARGUMENT);
        assert_eq!(
            r.kind,
            RefusalKind::RefBrokenShape {
                reference: b"lanes/x/report".to_vec(),
            }
        );
    }
}

// RC-15 [the-record-r18, the-record-r15]
#[test]
fn a_stored_recipe_with_full_address_refs_and_an_annotation_is_stored_whole_and_a_brief_is_accepted(
) {
    let job = create(LaneSource::Stored(FULL_REFS_DOC.to_vec()), false);
    let plan = planned(decide_lane_create(&job, &fetched(&[("state", STATE)])));
    assert_eq!(plan.writes.len(), 2);
    let Write::Put { key, value } = &plan.writes[0] else {
        panic!("the recipe is the first put");
    };
    assert_eq!(key.as_bytes(), b"u1/lanes/lane-1/recipe");
    assert_eq!(value.as_slice(), FULL_REFS_DOC);

    let job = create(LaneSource::Stored(FULL_REFS_DOC.to_vec()), true);
    let listed = [
        ("state", STATE),
        ("lanes/lane-1/recipe", b"# old\n".as_slice()),
        ("lanes/lane-1/journal", b"".as_slice()),
    ];
    let plan = planned(decide_lane_create(&job, &fetched(&listed)));
    assert_eq!(plan.writes.len(), 1);
    let Write::Put { key, value } = &plan.writes[0] else {
        panic!("the recipe alone");
    };
    assert_eq!(key.as_bytes(), b"u1/lanes/lane-1/recipe");
    assert_eq!(value.as_slice(), FULL_REFS_DOC);

    let mut b = brief();
    b.refs = vec![b"unit#u1/task/t1".to_vec(), b"file#./README.md".to_vec()];
    let job = create(LaneSource::Brief(Box::new(b)), false);
    let mut d = fetched(&[("state", STATE)]);
    address(&mut d, "unit#u1/task/t1", AddressOutcome::Seen);
    address(&mut d, "file#./README.md", AddressOutcome::Seen);
    let plan = planned(decide_lane_create(&job, &d));
    let Write::Put { value, .. } = &plan.writes[0] else {
        panic!("the recipe");
    };
    let recipe = String::from_utf8_lossy(value).to_string();
    assert!(
        recipe.contains("\nREFS ::\n  unit#u1/task/t1\n  file#./README.md\n"),
        "{recipe}"
    );

    // a report carrying REFS-looking text is stored whole, never shape-checked
    let body = b"VERDICT :: done\nREFS ::\n  not a ref at all\n";
    let job = write_report(body);
    let d = fetched(&[("state", STATE), ("lanes/lane-1/recipe", FULL_REFS_DOC)]);
    let plan = planned(decide_lane_write_report(&job, &d));
    let Write::Put { key, value } = &plan.writes[0] else {
        panic!("the report is the one put");
    };
    assert_eq!(key.as_bytes(), b"u1/lanes/lane-1/report");
    assert_eq!(value.as_slice(), body.as_slice());
}

// RC-36 [the-record-r14, the-record-r18]
#[test]
fn lane_record_and_lane_create_land_the_full_addresses_as_written() {
    let refs: Vec<Vec<u8>> = GOOD_REFS.iter().map(|r| r.to_vec()).collect();
    let job = record("e7 lane refs ok", Some("2026-09-27-e7-l"), refs);
    let mut d = fetched(&[("state", STATE), ("lanes/lane-1/recipe", b"# r\n")]);
    for r in &GOOD_REFS {
        let addr = String::from_utf8_lossy(r).into_owned();
        address(&mut d, &addr, AddressOutcome::Seen);
    }
    let plan = planned(decide_lane_record(&job, &d));
    let Write::Put { key, value } = &plan.writes[0] else {
        panic!("the journal");
    };
    assert_eq!(key.as_bytes(), b"u1/lanes/lane-1/journal");
    let text = String::from_utf8_lossy(value).to_string();
    let got: Vec<String> = text
        .lines()
        .filter(|l| l.starts_with("  REF: "))
        .map(str::to_string)
        .collect();
    let want: Vec<String> = GOOD_REFS
        .iter()
        .map(|r| format!("  REF: \"{}\"", String::from_utf8_lossy(r)))
        .collect();
    assert_eq!(got, want);

    let job = create(LaneSource::Stored(FULL_REFS_DOC.to_vec()), false);
    let plan = planned(decide_lane_create(&job, &fetched(&[("state", STATE)])));
    let Write::Put { value, .. } = &plan.writes[0] else {
        panic!("the recipe");
    };
    assert!(String::from_utf8_lossy(value).contains(
        "  unit#u1/task/t1\n  file#./README.md -- an annotation beside a full address\n"
    ));
}
