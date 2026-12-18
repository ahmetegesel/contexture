//! The lane create and record decisions and answers called with data: the recipe composed from a
//! brief or handed in by a door, the reference walk, the unit listing, the lane's existence or its
//! unstarted journal, the appended entry, and the record's data protocol bytes. Nothing here
//! starts a program, reads a file at run time, or reaches a store.

#![cfg(test)]

use ctx_core::contract::{
    AddressOutcome, Ask, Data, Decision, Function, GroupAnswer, Key, Lacked, Landing, ListAnswer,
    Plan, Ref, Refusal, RefusalKind, TurnSet, Unit, Write, ERR_ENTITY_EXISTS, ERR_ENTITY_NOT_FOUND,
    ERR_INVALID_ARGUMENT, ERR_INVALID_TRANSITION, ERR_STORAGE_READ, ERR_UNIT_CLOSED,
};
use ctx_core::job::{
    Caller, Job, LaneBrief, LaneCreate, LaneRecord, LaneSource, LaneWriteReport, Listed, Refs,
};
use ctx_core::lanes::{
    answer_lane_create, answer_lane_record, answer_lane_write_report, decide_lane_create,
    decide_lane_record, decide_lane_write_report,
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

// TC52 [the-record-r9, the-record-r11]
// X-o [the-record-r11]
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

fn write_report(body: &[u8]) -> LaneWriteReport {
    LaneWriteReport {
        caller: Caller::default(),
        unit: U.as_bytes().to_vec(),
        lane: b"lane-1".to_vec(),
        body: body.to_vec(),
    }
}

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

const SECTIONS_RECIPE: &[u8] = b"@recipe lane-1\nREPORT ::\n  VERDICT :: one line\n  WHAT_LANDED :: the files\n  THE_TESTS :: the cases\nEND ::\n";
const SECTIONS_BODY: &[u8] = b"VERDICT :: done\nWHAT_LANDED :: the files\nTHE_TESTS :: the cases\n";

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
