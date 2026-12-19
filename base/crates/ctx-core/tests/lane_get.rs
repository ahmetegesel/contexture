//! The get verb's lane read called with data: lane.get decides from the unit's listing and the
//! named lane's artifacts and answers the record's data protocol bytes, its six legacy goldens
//! byte for byte. Nothing here starts a program or reads a file at run time.

#![cfg(test)]

use ctx_core::contract::{
    Ask, Data, Decision, Function, GroupAnswer, Key, Lacked, Landing, ListAnswer, Plan, ReadCall,
    ReadFailed, Refusal, RefusalKind, Unit, ERR_ENTITY_NOT_FOUND, ERR_INVALID_ARGUMENT,
    ERR_STORAGE_READ,
};
use ctx_core::job::{Caller, LaneGet};
use ctx_core::lanes::{answer_lane_get, decide_lane_get};

const U: &str = "legacy-u";
const STATE: &[u8] =
    include_bytes!("../../../../tests/fixtures/compliance/units/legacy-u/state.md");
const RECIPE: &[u8] = include_bytes!(
    "../../../../tests/fixtures/compliance/units/legacy-u/lanes/legacy-lane/recipe.md"
);
const JOURNAL: &[u8] = include_bytes!(
    "../../../../tests/fixtures/compliance/units/legacy-u/lanes/legacy-lane/journal.md"
);
const REPORT: &[u8] = include_bytes!(
    "../../../../tests/fixtures/compliance/units/legacy-u/lanes/legacy-lane/report.md"
);
const GOLDEN_RECIPE: &[u8] = include_bytes!(
    "../../../../tests/fixtures/compliance/golden/legacy-u/lane.get.legacy-lane.recipe.json"
);
const GOLDEN_JOURNAL: &[u8] = include_bytes!(
    "../../../../tests/fixtures/compliance/golden/legacy-u/lane.get.legacy-lane.journal.json"
);
const GOLDEN_REPORT: &[u8] = include_bytes!(
    "../../../../tests/fixtures/compliance/golden/legacy-u/lane.get.legacy-lane.report.json"
);
const BARE_RECIPE: &[u8] = include_bytes!(
    "../../../../tests/fixtures/compliance/units/legacy-u/lanes/bare-lane/recipe.md"
);
const GOLDEN_BARE_RECIPE: &[u8] = include_bytes!(
    "../../../../tests/fixtures/compliance/golden/legacy-u/lane.get.bare-lane.recipe.json"
);
const GOLDEN_BARE_JOURNAL: &[u8] = include_bytes!(
    "../../../../tests/fixtures/compliance/golden/legacy-u/lane.get.bare-lane.journal.json"
);
const GOLDEN_BARE_REPORT: &[u8] = include_bytes!(
    "../../../../tests/fixtures/compliance/golden/legacy-u/lane.get.bare-lane.report.json"
);

fn unit() -> Unit {
    Unit::new(U.as_bytes()).expect("the fixture unit")
}

fn prefix() -> Key {
    Key::unit_prefix(&unit())
}

fn rel_key(rel: &str) -> Key {
    Key::new(format!("{U}/{rel}").into_bytes())
}

fn lane(art: &str) -> LaneGet {
    LaneGet {
        caller: Caller::default(),
        unit: U.as_bytes().to_vec(),
        lane: b"legacy-lane".to_vec(),
        art: art.as_bytes().to_vec(),
    }
}

fn bare(art: &str) -> LaneGet {
    LaneGet {
        caller: Caller::default(),
        unit: U.as_bytes().to_vec(),
        lane: b"bare-lane".to_vec(),
        art: art.as_bytes().to_vec(),
    }
}

fn group(d: &mut Data, keys: Vec<Key>, values: Vec<Option<Vec<u8>>>) {
    d.add(Ask::Group {
        keys,
        answer: GroupAnswer::Keys(values),
    });
}

/// One artifact's fetched round: the unit's listing, its state, and the artifact's key.
fn data(art: &str, bytes: &[u8]) -> Data {
    let mut d = Data::new();
    d.add(Ask::Prefix {
        prefix: prefix(),
        answer: ListAnswer::Keys(vec![
            format!("{U}/state").into_bytes(),
            format!("{U}/lanes/legacy-lane/{art}").into_bytes(),
        ]),
    });
    group(&mut d, vec![rel_key("state")], vec![Some(STATE.to_vec())]);
    group(
        &mut d,
        vec![rel_key(&format!("lanes/legacy-lane/{art}"))],
        vec![Some(bytes.to_vec())],
    );
    d
}

fn answer(job: &LaneGet, data: &Data) -> Vec<u8> {
    answer_lane_get(job, data, &Plan::read(), &Landing::all())
        .expect("the lane answers")
        .wire()
}

fn lacked(d: Decision) -> Lacked {
    match d {
        Decision::Lacked(l) => l,
        other => panic!("expected a lack, got {other:?}"),
    }
}

fn refused(d: Decision) -> Refusal {
    match d {
        Decision::Refused(r) => *r,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

// GET-LANE-JOURNAL-ENTRY [the-record-r-l81i1]
#[test]
fn the_lane_read_asks_the_listing_then_the_state_then_each_named_artifact_in_listing_order() {
    let job = lane("recipe");
    let mut d = Data::new();
    assert_eq!(
        lacked(decide_lane_get(&job, &d)),
        Lacked::Prefix { prefix: prefix() }
    );
    d.add(Ask::Prefix {
        prefix: prefix(),
        answer: ListAnswer::Keys(vec![
            format!("{U}/state").into_bytes(),
            format!("{U}/lanes/legacy-lane/recipe").into_bytes(),
            format!("{U}/lanes/legacy-lane/journal").into_bytes(),
            format!("{U}/lanes/legacy-lane/report").into_bytes(),
        ]),
    });
    group(&mut d, vec![rel_key("state")], vec![Some(STATE.to_vec())]);
    for art in ["recipe", "journal", "report"] {
        assert_eq!(
            lacked(decide_lane_get(&job, &d)),
            Lacked::Group {
                keys: vec![rel_key(&format!("lanes/legacy-lane/{art}"))]
            }
        );
        group(
            &mut d,
            vec![rel_key(&format!("lanes/legacy-lane/{art}"))],
            vec![Some(RECIPE.to_vec())],
        );
    }
    match decide_lane_get(&job, &d) {
        Decision::Planned(p) => assert!(p.writes.is_empty() && p.hooks.is_empty()),
        other => panic!("expected a plan, got {other:?}"),
    }
}

// GET-ENTITY-LANE-JOURNAL [the-record-r-l81i1]
// GET-ENTITY-REPORT-SECTION [the-record-r-l81i1]
// GET-LANE-JOURNAL [the-record-r-l81i1]
// GET-LANE-RECIPE [the-record-r-l81i1]
// GET-LANE-REPORT [the-record-r-l81i1]
#[test]
fn the_lane_read_answers_the_six_legacy_goldens_byte_for_byte() {
    for (art, bytes, golden) in [
        ("recipe", RECIPE, GOLDEN_RECIPE),
        ("journal", JOURNAL, GOLDEN_JOURNAL),
        ("report", REPORT, GOLDEN_REPORT),
    ] {
        let mut got = answer(&lane(art), &data(art, bytes));
        got.push(b'\n');
        assert_eq!(
            String::from_utf8_lossy(&got),
            String::from_utf8_lossy(golden),
            "lane.get {art} against its golden"
        );
    }
}

// GET-LANE-EMPTY-JOURNAL [the-record-r-l81i1]
// TC71 [the-record-r11, the-record-r15]
#[test]
fn the_bare_lane_s_absent_journal_and_report_answer_their_goldens() {
    let mut d = Data::new();
    d.add(Ask::Prefix {
        prefix: prefix(),
        answer: ListAnswer::Keys(vec![
            format!("{U}/state").into_bytes(),
            format!("{U}/lanes/bare-lane/recipe").into_bytes(),
        ]),
    });
    group(&mut d, vec![rel_key("state")], vec![Some(STATE.to_vec())]);
    group(
        &mut d,
        vec![rel_key("lanes/bare-lane/recipe")],
        vec![Some(BARE_RECIPE.to_vec())],
    );
    for (art, golden) in [
        ("recipe", GOLDEN_BARE_RECIPE),
        ("journal", GOLDEN_BARE_JOURNAL),
        ("report", GOLDEN_BARE_REPORT),
    ] {
        let mut got = answer(&bare(art), &d);
        got.push(b'\n');
        assert_eq!(
            String::from_utf8_lossy(&got),
            String::from_utf8_lossy(golden),
            "lane.get bare-lane {art} against its golden"
        );
    }
}

// GET-MISS-UNIT [the-record-r-l81i1]
#[test]
fn a_unit_the_storage_lacks_refuses_not_found_before_a_lane_is_named() {
    let mut d = Data::new();
    d.add(Ask::Prefix {
        prefix: prefix(),
        answer: ListAnswer::Keys(vec![format!("{U}/lanes/legacy-lane/recipe").into_bytes()]),
    });
    group(&mut d, vec![rel_key("state")], vec![None]);
    group(
        &mut d,
        vec![rel_key("lanes/legacy-lane/recipe")],
        vec![Some(RECIPE.to_vec())],
    );
    let r = refused(decide_lane_get(&lane("recipe"), &d));
    assert_eq!(r.function, Function::LaneGet);
    assert_eq!(r.code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        r.kind,
        RefusalKind::UnitNotFound {
            unit: U.as_bytes().to_vec()
        }
    );
}

// GET-MISS-ENTRY [the-record-r-l81i1]
// GET-MISS-FINDING [the-record-r-l81i1]
// GET-MISS-LANE-REPORT [the-record-r-l81i1]
// GET-MISS-JOURNAL-ENTRY [the-record-r-l81i1]
// GET-MISS-REPORT-SECTION [the-record-r-l81i1]
// GET-MISS-TASK [the-record-r-l81i1]
// GET-MISS-SECTION-REPORT-FINDINGS [the-record-r-l81i1]
// GET-MISS-JOURNAL-KL9 [the-record-r-l81i1]
// GET-MISS-JOURNAL-FINDINGS [the-record-r-l81i1]
// GET-MISS-RECIPE-FINDINGS [the-record-r-l81i1]
// GET-MISS-REPORT-ABSENT [the-record-r-l81i1]
// GET-MISS-REPORT-INNER [the-record-r-l81i1]
// GET-MISS-REPORT-NOPE [the-record-r-l81i1]
// GET-MISS-NOSUCH-JOURNAL [the-record-r-l81i1]
// GET-MISS-NOSUCH-JOURNAL-ENTRY [the-record-r-l81i1]
// GET-MISS-NOSUCH-RECIPE [the-record-r-l81i1]
// GET-MISS-NOSUCH-RECIPE-GOAL [the-record-r-l81i1]
// GET-MISS-RLANE-RECIPE [the-record-r-l81i1]
// GET-MISS-RLANE-RECIPE-GOAL [the-record-r-l81i1]
// GET-MISS-RLANE-REPORT-VERDICT [the-record-r-l81i1]
// TC79 [the-record-r19]
#[test]
fn a_lane_no_artifact_of_which_the_unit_holds_refuses_not_found() {
    let mut d = Data::new();
    d.add(Ask::Prefix {
        prefix: prefix(),
        answer: ListAnswer::Keys(vec![format!("{U}/state").into_bytes()]),
    });
    group(&mut d, vec![rel_key("state")], vec![Some(STATE.to_vec())]);
    let r = refused(decide_lane_get(&lane("recipe"), &d));
    assert_eq!(
        r.kind,
        RefusalKind::LaneNotFound {
            lane: b"legacy-lane".to_vec(),
            unit: U.as_bytes().to_vec(),
        }
    );
}

// TC79 [the-record-r19]
#[test]
fn stray_non_artifact_keys_are_ignored_and_a_lane_with_none_refuses_not_found() {
    let mut d = Data::new();
    d.add(Ask::Prefix {
        prefix: prefix(),
        answer: ListAnswer::Keys(vec![
            format!("{U}/state").into_bytes(),
            format!("{U}/lanes/ghost/notes").into_bytes(),
            format!("{U}/lanes/ghost/other").into_bytes(),
        ]),
    });
    group(&mut d, vec![rel_key("state")], vec![Some(STATE.to_vec())]);
    let r = refused(decide_lane_get(&lane("recipe"), &d));
    assert_eq!(r.function, Function::LaneGet);
    assert_eq!(r.code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        r.kind,
        RefusalKind::LaneNotFound {
            lane: b"legacy-lane".to_vec(),
            unit: U.as_bytes().to_vec(),
        }
    );
    let gd: Vec<_> = d
        .asks()
        .iter()
        .filter_map(|a| match a {
            Ask::Group { keys, .. } => Some(keys.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(
        gd,
        vec![vec![rel_key("state")]],
        "a stray non-artifact key is never asked for"
    );
    // a valid named lane beside a stray key answers its own artifact and still never asks the stray
    let mut d = Data::new();
    d.add(Ask::Prefix {
        prefix: prefix(),
        answer: ListAnswer::Keys(vec![
            format!("{U}/state").into_bytes(),
            format!("{U}/lanes/legacy-lane/recipe").into_bytes(),
            format!("{U}/lanes/ghost/notes").into_bytes(),
        ]),
    });
    group(&mut d, vec![rel_key("state")], vec![Some(STATE.to_vec())]);
    group(
        &mut d,
        vec![rel_key("lanes/legacy-lane/recipe")],
        vec![Some(RECIPE.to_vec())],
    );
    let plan = match decide_lane_get(&lane("recipe"), &d) {
        Decision::Planned(p) => p,
        other => panic!("expected a read plan, got {other:?}"),
    };
    let got = answer_lane_get(&lane("recipe"), &d, &plan, &Landing::all())
        .expect("the lane answers")
        .wire();
    assert!(String::from_utf8_lossy(&got).contains("\"artifact\":\"recipe\""));
    let asked: Vec<_> = d
        .asks()
        .iter()
        .filter_map(|a| match a {
            Ask::Group { keys, .. } => Some(keys.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(
        asked,
        vec![
            vec![rel_key("state")],
            vec![rel_key("lanes/legacy-lane/recipe")]
        ],
        "the stray key is skipped by the gather"
    );
}

#[test]
fn the_lane_and_artifact_refusals_are_kinds_with_their_values_and_read_nothing() {
    let d = Data::new();
    let r = refused(decide_lane_get(
        &LaneGet {
            caller: Caller::default(),
            unit: U.as_bytes().to_vec(),
            lane: b"bad lane".to_vec(),
            art: b"recipe".to_vec(),
        },
        &d,
    ));
    assert_eq!(r.code, ERR_INVALID_ARGUMENT);
    assert_eq!(
        r.kind,
        RefusalKind::MalformedLane {
            lane: b"bad lane".to_vec()
        }
    );
    let r = refused(decide_lane_get(
        &LaneGet {
            caller: Caller::default(),
            unit: U.as_bytes().to_vec(),
            lane: b"legacy-lane".to_vec(),
            art: b"notes".to_vec(),
        },
        &d,
    ));
    assert_eq!(
        r.kind,
        RefusalKind::LaneGetTakes {
            artifact: b"notes".to_vec()
        }
    );
    let r = refused(decide_lane_get(
        &LaneGet {
            caller: Caller::default(),
            unit: b"bad unit".to_vec(),
            lane: b"legacy-lane".to_vec(),
            art: b"recipe".to_vec(),
        },
        &d,
    ));
    assert_eq!(
        r.kind,
        RefusalKind::MalformedUnit {
            unit: b"bad unit".to_vec()
        }
    );
    assert!(d.asks().is_empty(), "a refusal reads nothing");
}

#[test]
fn a_failed_read_is_a_storage_refusal_with_the_calls_line_and_never_an_absent_part() {
    let mut d = Data::new();
    d.add(Ask::Prefix {
        prefix: prefix(),
        answer: ListAnswer::Failed(ReadFailed {
            code: 2,
            line: b"store.list: error: cannot list the keys (ERR_STORAGE_READ)\n".to_vec(),
        }),
    });
    let r = refused(decide_lane_get(&lane("recipe"), &d));
    assert_eq!(r.code, ERR_STORAGE_READ);
    assert_eq!(
        r.kind,
        RefusalKind::ReadFailed {
            call: ReadCall::List,
            code: 2,
            line: b"store.list: error: cannot list the keys (ERR_STORAGE_READ)\n".to_vec(),
        }
    );
    let mut d = Data::new();
    d.add(Ask::Prefix {
        prefix: prefix(),
        answer: ListAnswer::Keys(vec![format!("{U}/state").into_bytes()]),
    });
    d.add(Ask::Group {
        keys: vec![rel_key("state")],
        answer: GroupAnswer::Failed(ReadFailed {
            code: 126,
            line: b"driver-resolver: the driver is gone\n".to_vec(),
        }),
    });
    let r = refused(decide_lane_get(&lane("recipe"), &d));
    assert_eq!(
        r.kind,
        RefusalKind::ReadFailed {
            call: ReadCall::Get,
            code: 126,
            line: b"driver-resolver: the driver is gone\n".to_vec(),
        }
    );
}
