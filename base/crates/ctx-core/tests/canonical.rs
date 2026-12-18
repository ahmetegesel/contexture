//! The core's canonical read and write rules, the one quote rule for one-line fields, and the
//! block trailing whitespace rule: model and text rules called directly from data with no storage.

#![cfg(test)]

use ctx_core::contract::{Ask, Data, Decision, GroupAnswer, Key, Part, Plan, Unit};
use ctx_core::job::{Add, Caller, FindingAdd, Job, Refs, Stamp, Update};
use ctx_core::model::{
    anchor_json, board_json, entry_json, entryitem_json, finding_json, findingitem_json, item_text,
    laneentry_json, next_kind, task_json, taskitem_json, Art, BlockKind, State,
};
use ctx_core::text::nb;

fn unit() -> Unit {
    Unit::new(b"u").expect("the unit")
}

fn state_bytes() -> Vec<u8> {
    b"status: ACTIVE\ncurrent_anchor: A2\nobjective: \"a unit\"\nrepos: []\n".to_vec()
}

fn planned(d: Decision) -> Plan {
    match d {
        Decision::Planned(p) => p,
        other => panic!("expected a plan, got {other:?}"),
    }
}

fn put(plan: &Plan, part: Part) -> Vec<u8> {
    plan.put(&Key::unit_part(&unit(), &part))
        .expect("the plan's write")
        .to_vec()
}

fn task_data(backlog: &str) -> Data {
    Data::with(vec![Ask::Group {
        keys: vec![
            Key::unit_part(&unit(), &Part::state()),
            Key::unit_part(&unit(), &Part::backlog()),
        ],
        answer: GroupAnswer::Keys(vec![Some(state_bytes()), Some(backlog.as_bytes().to_vec())]),
    }])
}

fn finding_data(knowledge: &str) -> Data {
    Data::with(vec![Ask::Group {
        keys: vec![
            Key::unit_part(&unit(), &Part::state()),
            Key::unit_part(&unit(), &Part::knowledge()),
        ],
        answer: GroupAnswer::Keys(vec![
            Some(state_bytes()),
            Some(knowledge.as_bytes().to_vec()),
        ]),
    }])
}

fn stamp_data(state: &[u8], journal: &str) -> Data {
    Data::with(vec![Ask::Group {
        keys: vec![
            Key::unit_part(&unit(), &Part::state()),
            Key::unit_part(&unit(), &Part::journal()),
        ],
        answer: GroupAnswer::Keys(vec![
            Some(state.to_vec()),
            Some(journal.as_bytes().to_vec()),
        ]),
    }])
}

const LEGACY_STATE: &str = "status: ACTIVE\ncurrent_anchor: A2\nnext_action: \"plan the legacy unit\"\nobjective: Legacy objective;\n  continued on a second line\nrepos: [cl]\n";
const LEGACY_BACKLOG: &str = "# backlog grammar\n\n@task cl-task\n  OBJECTIVE: \"legacy task\"\n  STATUS: TODO\n  REFS: a#b c#d\n  DESCRIPTION ::\n    legacy body\n\n\n@task cl-other\n  STATUS: TODO\n  OBJECTIVE: \"other task\"\n";
const LEGACY_KNOWLEDGE: &str =
    "@finding CL_FIND\n  SUMMARY ::\n    a legacy summary\n  REF: \"journal#2026-09-20-cl-zero\"\n";
const LEGACY_JOURNAL: &str = "@anchor A1 (\"unit birth\", attention: legacy)\n\n@entry 2026-09-20-cl-zero\n  ANCHOR: A1\n  WHAT: \"the closed target\"\n  THREAD: none\n\n@entry 2026-09-20-cl-one\n  ANCHOR: A1\n  GROUP: cl\n  STATUS: DONE\n  WHAT: unquoted legacy what\n  NOTE: an unknown field\n  CLOSES: 2026-09-20-cl-zero (done: a (nested) reason, kept)\n  THREAD: none\n@anchor A2 (\"continues A1\", attention: second)\n";
const LEGACY_LANE_JOURNAL: &str = "@anchor A0 (\"lane boot, no parent anchor\")\n\n@entry 2026-09-20-cl-lane\n  ANCHOR: A2\n  GROUP: cl\n  WHAT :: a head line with text\n    and a body line\n  RESULT: kept\n";

// CL-a [the-record-r20]
#[test]
fn canonical_answers_carry_no_verbatim_key_and_entries_answer_their_empty_extras() {
    let backlog = Art::value(
        true,
        b"@task a\n  STATUS: TODO\n  OBJECTIVE: \"a task\"\n",
        Some(BlockKind::Backlog),
    );
    let journal = Art::value(
        true,
        b"@entry 2026-09-27-a\n  ANCHOR: A1\n  WHAT: \"a what\"\n  THREAD: none\n",
        Some(BlockKind::Journal),
    );
    let knowledge = Art::value(
        true,
        b"@finding A_F\n  SUMMARY ::\n    a summary\n",
        Some(BlockKind::Knowledge),
    );
    let lane = Art::value(
        true,
        b"@entry 2026-09-27-a-lane\n  ANCHOR: A1\n  WHAT: \"a lane what\"\n  THREAD: none\n",
        Some(BlockKind::LaneJournal),
    );
    let parts = vec![
        task_json(&backlog, 0),
        taskitem_json(&backlog.items[0]),
        entry_json(&journal, 0, true),
        entryitem_json(&journal.items[0]),
        finding_json(&knowledge, 0),
        findingitem_json(&knowledge, &knowledge.items[0]),
        board_json(b"u", &backlog, &journal, false),
        laneentry_json(&lane, 0, b"lane"),
    ];
    for part in &parts {
        let text = String::from_utf8_lossy(part);
        assert!(!text.contains("\"verbatim\""), "{text}");
    }
    for part in [
        task_json(&backlog, 0),
        entry_json(&journal, 0, true),
        finding_json(&knowledge, 0),
        board_json(b"u", &backlog, &journal, false),
        laneentry_json(&lane, 0, b"lane"),
    ] {
        let text = String::from_utf8_lossy(&part);
        assert!(
            text.contains("\"extra_fields\":[],\"head_text\":null,\"extra_lines\":[]"),
            "{text}"
        );
    }
}

// CL-b [the-record-r20]
#[test]
fn legacy_items_read_canonical_with_every_value_kept() {
    let backlog = Art::value(true, LEGACY_BACKLOG.as_bytes(), Some(BlockKind::Backlog));
    let task = backlog.find_task(b"cl-task").expect("the legacy task");
    let task_text =
        String::from_utf8_lossy(&item_text(&backlog.items[task], next_kind(&backlog, task)))
            .to_string();
    assert_eq!(
        task_text,
        "@task cl-task\n  STATUS: TODO\n  OBJECTIVE: \"legacy task\"\n  REFS: [a#b, c#d]\n  DESCRIPTION ::\n    legacy body\n\n"
    );
    let task_json_text = String::from_utf8_lossy(&task_json(&backlog, task)).to_string();
    assert!(
        task_json_text.contains("\"objective\":\"legacy task\""),
        "{task_json_text}"
    );
    assert!(
        task_json_text.contains("\"description\":\"legacy body\""),
        "{task_json_text}"
    );
    assert!(
        task_json_text.contains("\"refs\":[\"a#b\",\"c#d\"]"),
        "{task_json_text}"
    );
    assert!(!task_json_text.contains("\"verbatim\""), "{task_json_text}");

    let knowledge = Art::value(
        true,
        LEGACY_KNOWLEDGE.as_bytes(),
        Some(BlockKind::Knowledge),
    );
    let finding = knowledge
        .find_finding(b"CL_FIND")
        .expect("the legacy finding");
    assert_eq!(
        String::from_utf8_lossy(&item_text(&knowledge.items[finding], None)),
        "@finding CL_FIND\n  REF: \"journal#2026-09-20-cl-zero\"\n  SUMMARY ::\n    a legacy summary\n"
    );
    let finding_json_text = String::from_utf8_lossy(&finding_json(&knowledge, finding)).to_string();
    assert!(
        finding_json_text.contains("\"summary\":\"a legacy summary\""),
        "{finding_json_text}"
    );
    assert!(
        finding_json_text.contains("\"refs\":[\"journal#2026-09-20-cl-zero\"]"),
        "{finding_json_text}"
    );

    let journal = Art::value(true, LEGACY_JOURNAL.as_bytes(), Some(BlockKind::Journal));
    let one = journal
        .last_occurrence(b"2026-09-20-cl-one")
        .expect("the legacy entry");
    assert_eq!(
        String::from_utf8_lossy(&item_text(&journal.items[one], next_kind(&journal, one))),
        "@entry 2026-09-20-cl-one\n  NOTE: an unknown field\n  ANCHOR: A1\n  STATUS: DONE\n  WHAT: \"unquoted legacy what\"\n  GROUP: cl\n  THREAD: none\n  CLOSES: 2026-09-20-cl-zero (done: a (nested) reason, kept)\n"
    );
    let entry_json_text = String::from_utf8_lossy(&entry_json(&journal, one, true)).to_string();
    assert!(
        !entry_json_text.contains("\"verbatim\""),
        "{entry_json_text}"
    );
    assert!(
        entry_json_text.contains(
            "\"legacy_status\":\"DONE\",\"refs\":[],\"closers\":[{\"kind\":\"CLOSES\",\"targets\":[\"2026-09-20-cl-zero\"],\"verdict\":\"done\",\"reason\":\"a (nested) reason, kept\",\"extra_text\":null}],\"extra_fields\":[{\"key\":\"NOTE\",\"value\":\"an unknown field\"}]"
        ),
        "{entry_json_text}"
    );
    let zero = journal
        .last_occurrence(b"2026-09-20-cl-zero")
        .expect("the closed legacy entry");
    assert_eq!(
        String::from_utf8_lossy(&item_text(&journal.items[zero], next_kind(&journal, zero))),
        "@entry 2026-09-20-cl-zero\n  ANCHOR: A1\n  WHAT: \"the closed target\"\n  THREAD: none\n\n"
    );

    let state_art = Art::value(true, LEGACY_STATE.as_bytes(), None);
    assert_eq!(
        String::from_utf8_lossy(&State::from_art(&state_art).text()),
        "status: ACTIVE\ncurrent_anchor: A2\nobjective: \"Legacy objective;\n  continued on a second line\"\nrepos: [cl]\n"
    );

    let lane = Art::value(
        true,
        LEGACY_LANE_JOURNAL.as_bytes(),
        Some(BlockKind::LaneJournal),
    );
    let anchor = String::from_utf8_lossy(&anchor_json(&lane, 0)).to_string();
    assert!(
        anchor.contains("\"head_text\":\"(\\\"lane boot, no parent anchor\\\")\""),
        "{anchor}"
    );
    let lane_entry = lane
        .last_occurrence(b"2026-09-20-cl-lane")
        .expect("the legacy lane entry");
    assert_eq!(
        String::from_utf8_lossy(&item_text(
            &lane.items[lane_entry],
            next_kind(&lane, lane_entry)
        )),
        "@entry 2026-09-20-cl-lane\n  RESULT: kept\n  ANCHOR: A2\n  WHAT ::\n    a head line with text\n    and a body line\n  GROUP: cl\n"
    );
    let lane_json =
        String::from_utf8_lossy(&laneentry_json(&lane, lane_entry, b"cl-lane")).to_string();
    assert!(!lane_json.contains("\"verbatim\""), "{lane_json}");
}

// CL-b [the-record-r20]
#[test]
fn legacy_write_rewrites_the_touched_item_canonical_and_state_erases_next_action() {
    let d = task_data(LEGACY_BACKLOG);
    let update = Job::Update(Update {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        slug: b"cl-task".to_vec(),
        objective: None,
        description: None,
        criteria: Some(b"a criterion".to_vec()),
        details: None,
        refs: None,
    });
    let p = planned(update.decide(&d));
    assert_eq!(
        String::from_utf8_lossy(&put(&p, Part::backlog())),
        "# backlog grammar\n\n@task cl-task\n  STATUS: TODO\n  OBJECTIVE: \"legacy task\"\n  REFS: [a#b, c#d]\n  DESCRIPTION ::\n    legacy body\n  ACCEPTANCE CRITERIA ::\n    a criterion\n\n@task cl-other\n  STATUS: TODO\n  OBJECTIVE: \"other task\"\n"
    );
    let stamp = Job::Stamp(Stamp {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        date: Some(b"1999-12-31".to_vec()),
    });
    let sp = planned(stamp.decide(&stamp_data(
        LEGACY_STATE.as_bytes(),
        "@anchor A1 1999-12-01\n",
    )));
    let state = String::from_utf8_lossy(&put(&sp, Part::state())).to_string();
    assert_eq!(
        state,
        "status: ACTIVE\ncurrent_anchor: A3\nobjective: \"Legacy objective;\n  continued on a second line\"\nrepos: [cl]\n"
    );
    assert!(!state.contains("next_action"));
}

// Y-d [the-record-r20]
#[test]
fn block_values_drop_trailing_whitespace_only_lines() {
    const WS: &[u8] = b"kept line\n   \n\t";
    assert_eq!(nb(WS), b"kept line");
    assert_eq!(nb(b"   \n\t"), b"");
    assert_eq!(nb(b"kept line"), b"kept line");
    let base = "@task t1\n  STATUS: TODO\n  OBJECTIVE: \"first\"\n";
    let add = Job::Add(Add {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        slug: b"y-ws".to_vec(),
        objective: Some(b"trailing blank lines".to_vec()),
        description: Some(WS.to_vec()),
        criteria: None,
        details: None,
        refs: None,
    });
    let p = planned(add.decide(&task_data(base)));
    let backlog = put(&p, Part::backlog());
    let text = String::from_utf8_lossy(&backlog).to_string();
    assert!(
        text.contains(
            "@task y-ws\n  STATUS: TODO\n  OBJECTIVE: \"trailing blank lines\"\n  DESCRIPTION ::\n    kept line\n"
        ),
        "{text}"
    );
    assert!(!text.contains("   \n\t"), "{text:?}");
    let art = Art::value(true, &backlog, Some(BlockKind::Backlog));
    let at = art.find_task(b"y-ws").expect("the task");
    let json = String::from_utf8_lossy(&task_json(&art, at)).to_string();
    assert!(json.contains("\"description\":\"kept line\""), "{json}");
    assert!(!json.contains("\"verbatim\""), "{json}");
    let update = Job::Update(Update {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        slug: b"y-ws".to_vec(),
        objective: None,
        description: None,
        criteria: None,
        details: Some(b"later section".to_vec()),
        refs: None,
    });
    let p2 = planned(update.decide(&task_data(&text)));
    let backlog2 = put(&p2, Part::backlog());
    let text2 = String::from_utf8_lossy(&backlog2).to_string();
    assert!(
        text2.contains(
            "  DESCRIPTION ::\n    kept line\n  IMPLEMENTATION DETAILS ::\n    later section\n"
        ),
        "{text2}"
    );
    let art2 = Art::value(true, &backlog2, Some(BlockKind::Backlog));
    let at2 = art2.find_task(b"y-ws").expect("the task");
    let json2 = String::from_utf8_lossy(&task_json(&art2, at2)).to_string();
    assert!(
        json2.contains(
            "\"description\":\"kept line\",\"criteria\":null,\"details\":\"later section\""
        ),
        "{json2}"
    );
    let add2 = Job::Add(Add {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        slug: b"y-ws2".to_vec(),
        objective: Some(b"a block before another".to_vec()),
        description: Some(WS.to_vec()),
        criteria: Some(b"a criterion".to_vec()),
        details: None,
        refs: None,
    });
    let p3 = planned(add2.decide(&task_data(base)));
    let backlog3 = put(&p3, Part::backlog());
    let art3 = Art::value(true, &backlog3, Some(BlockKind::Backlog));
    let at3 = art3.find_task(b"y-ws2").expect("the task");
    let json3 = String::from_utf8_lossy(&task_json(&art3, at3)).to_string();
    assert!(
        json3.contains("\"description\":\"kept line\",\"criteria\":\"a criterion\""),
        "{json3}"
    );
    let finding = Job::FindingAdd(FindingAdd {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        name: b"Y_WS".to_vec(),
        summary: Some(WS.to_vec()),
        supersedes: None,
        supersedes_reason: None,
        refs: Some(Refs::Handed(Vec::new())),
    });
    let p4 = planned(finding.decide(&finding_data("@finding OTHER\n  SUMMARY ::\n    other\n")));
    let knowledge = put(&p4, Part::knowledge());
    let ktext = String::from_utf8_lossy(&knowledge).to_string();
    assert!(
        ktext.contains("@finding Y_WS\n  SUMMARY ::\n    kept line\n"),
        "{ktext}"
    );
    let kart = Art::value(true, &knowledge, Some(BlockKind::Knowledge));
    let kat = kart.find_finding(b"Y_WS").expect("the finding");
    let kjson = String::from_utf8_lossy(&finding_json(&kart, kat)).to_string();
    assert!(kjson.contains("\"summary\":\"kept line\""), "{kjson}");
    assert!(!kjson.contains("\"verbatim\""), "{kjson}");
}

// U-a [the-record-r12]
#[test]
fn task_objective_double_quotes_round_trip_through_add_and_update() {
    let base = "@task t1\n  STATUS: TODO\n  OBJECTIVE: \"first\"\n";
    let add = Job::Add(Add {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        slug: b"u-b".to_vec(),
        objective: Some(b"an \"appended\" objective".to_vec()),
        description: None,
        criteria: None,
        details: None,
        refs: None,
    });
    let p = planned(add.decide(&task_data(base)));
    let backlog = put(&p, Part::backlog());
    let text = String::from_utf8_lossy(&backlog).to_string();
    assert!(
        text.contains("  OBJECTIVE: \"an \"appended\" objective\"\n"),
        "{text}"
    );
    let art = Art::value(true, &backlog, Some(BlockKind::Backlog));
    let at = art.find_task(b"u-b").expect("the task");
    let json = String::from_utf8_lossy(&task_json(&art, at)).to_string();
    assert!(
        json.contains("\"objective\":\"an \\\"appended\\\" objective\""),
        "{json}"
    );
    let update = Job::Update(Update {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        slug: b"u-b".to_vec(),
        objective: Some(b"an \"amended\" objective".to_vec()),
        description: None,
        criteria: None,
        details: None,
        refs: None,
    });
    let p2 = planned(update.decide(&task_data(&text)));
    let backlog2 = put(&p2, Part::backlog());
    let text2 = String::from_utf8_lossy(&backlog2).to_string();
    assert!(
        text2.contains("  OBJECTIVE: \"an \"amended\" objective\"\n"),
        "{text2}"
    );
    let art2 = Art::value(true, &backlog2, Some(BlockKind::Backlog));
    let at2 = art2.find_task(b"u-b").expect("the task");
    let json2 = String::from_utf8_lossy(&task_json(&art2, at2)).to_string();
    assert!(
        json2.contains("\"objective\":\"an \\\"amended\\\" objective\""),
        "{json2}"
    );
}
