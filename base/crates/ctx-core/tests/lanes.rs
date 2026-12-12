//! The lane create and record decisions and answers called with data: the recipe composed from a
//! brief or handed in by a door, the reference walk, the unit listing, the lane's existence or its
//! unstarted journal, the appended entry, and the record's data protocol bytes. Nothing here
//! starts a program, reads a file at run time, or reaches a store.

#![cfg(test)]

use ctx_core::contract::{
    AddressOutcome, Ask, Data, Decision, Function, GroupAnswer, Key, Lacked, Landing, ListAnswer,
    Plan, Ref, Refusal, RefusalKind, Unit, Write, ERR_ENTITY_EXISTS, ERR_ENTITY_NOT_FOUND,
    ERR_INVALID_ARGUMENT, ERR_INVALID_TRANSITION, ERR_UNIT_CLOSED,
};
use ctx_core::job::{Caller, LaneBrief, LaneCreate, LaneRecord, LaneSource, Listed, Refs};
use ctx_core::lanes::{
    answer_lane_create, answer_lane_record, decide_lane_create, decide_lane_record,
};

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
        outcome,
    });
}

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
        outcome: AddressOutcome::Missing,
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
    assert_eq!(plan.writes.len(), 1);
    let Write::Put { key, .. } = &plan.writes[0] else {
        panic!("the recipe alone");
    };
    assert_eq!(key.as_bytes(), b"u1/lanes/lane-1/recipe");
}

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
    assert_eq!(r.code, ERR_INVALID_TRANSITION);
    assert!(matches!(r.kind, RefusalKind::LaneStarted { .. }));
    let r = refused(decide_lane_create(&job, &fetched(&[("state", STATE)])));
    assert_eq!(r.code, ERR_ENTITY_NOT_FOUND);
    assert!(matches!(r.kind, RefusalKind::LaneNotFound { .. }));
}

#[test]
fn a_closed_unit_refuses_every_lane_write() {
    let job = create(LaneSource::Brief(Box::new(brief())), false);
    let r = refused(decide_lane_create(&job, &fetched(&[("state", CLOSED)])));
    assert_eq!(r.code, ERR_UNIT_CLOSED);
    assert!(matches!(r.kind, RefusalKind::UnitClosed { .. }));
}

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
