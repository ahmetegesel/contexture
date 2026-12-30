//! The knowledge's four writes called with data: each decision's plan of the whole knowledge, the
//! four flows' refusals and their order, the refs a command line hands walked and a door lists
//! unwalked, and each answer's wire bytes. A fixed unit, no storage and no process.

#![cfg(test)]

use ctx_core::contract::{
    Answer, Ask, Data, Decision, Function, GroupAnswer, Key, Landing, Part, Plan, ReadCall,
    Refusal, RefusalKind, TurnSet, Unit,
};
use ctx_core::job::{
    Caller, FindingAdd, FindingDrop, FindingSupersede, FindingUpdate, Job, Listed, Refs,
};
use ctx_core::model::{finding_json, Art, BlockKind};
use ctx_core::text::{jstr, q_join};

fn unit() -> Unit {
    Unit::new(b"u").expect("the unit")
}

fn state(status: &str) -> Vec<u8> {
    format!("status: {status}\ncurrent_anchor: A2\nobjective: \"a unit\"\nrepos: []\n").into_bytes()
}

const KNOWLEDGE: &str = "@finding OLD_F\n  REF: \"file#./README\"\n  SUMMARY ::\n    old summary\n\n@finding OTHER_F\n  SUMMARY ::\n    other summary\n";

fn group(state: Option<Vec<u8>>, knowledge: Option<Vec<u8>>) -> Ask {
    Ask::Group {
        keys: vec![
            Key::unit_part(&unit(), &Part::state()),
            Key::unit_part(&unit(), &Part::knowledge()),
        ],
        answer: GroupAnswer::Keys(vec![state, knowledge]),
    }
}

fn data(status: &str, knowledge: &str) -> Data {
    Data::with(vec![group(
        Some(state(status)),
        Some(knowledge.as_bytes().to_vec()),
    )])
}

fn absent() -> Data {
    Data::with(vec![group(None, None)])
}

fn add() -> FindingAdd {
    FindingAdd {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        name: b"NEW_F".to_vec(),
        summary: Some(b"new summary".to_vec()),
        supersedes: None,
        supersedes_reason: None,
        refs: Some(Refs::Handed(vec![b"file#./README".to_vec()])),
    }
}

fn update() -> FindingUpdate {
    FindingUpdate {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        name: b"OLD_F".to_vec(),
        summary: Some(b"new summary".to_vec()),
        refs: None,
    }
}

fn supersede() -> FindingSupersede {
    FindingSupersede {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        old: b"OLD_F".to_vec(),
        new: b"NEW_F".to_vec(),
        summary: Some(b"new summary".to_vec()),
        reason: None,
        refs: Some(Refs::Handed(Vec::new())),
    }
}

fn drop() -> FindingDrop {
    FindingDrop {
        caller: Caller::default(),
        unit: b"u".to_vec(),
        name: b"OLD_F".to_vec(),
    }
}

fn refused(d: Decision) -> Refusal {
    match d {
        Decision::Refused(r) => *r,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn planned(d: Decision) -> Plan {
    match d {
        Decision::Planned(p) => p,
        other => panic!("expected a plan, got {other:?}"),
    }
}

fn knowledge_of(plan: &Plan) -> Vec<u8> {
    plan.put(&Key::unit_part(&unit(), &Part::knowledge()))
        .expect("the knowledge's write")
        .to_vec()
}

fn wire(a: Option<Answer>) -> Vec<u8> {
    a.expect("the answer").wire()
}

fn answer_finding_bytes(a: Option<Answer>) -> Vec<u8> {
    match a.expect("the answer") {
        Answer::FindingAdded { finding, .. }
        | Answer::FindingUpdated { finding, .. }
        | Answer::FindingSuperseded { finding, .. } => finding.wire(),
        other => panic!("expected a finding answer, got {other:?}"),
    }
}

// ---------------------------------------------------------------- the jobs

#[test]
fn the_four_jobs_write_their_one_unit_and_name_their_functions() {
    for (job, function) in [
        (Job::FindingAdd(add()), Function::FindingAdd),
        (Job::FindingUpdate(update()), Function::FindingUpdate),
        (
            Job::FindingSupersede(supersede()),
            Function::FindingSupersede,
        ),
        (Job::FindingDrop(drop()), Function::FindingDrop),
    ] {
        assert_eq!(job.function(), function);
        assert_eq!(job.mode(), ctx_core::job::Mode::Write);
        assert_eq!(job.turn_set(), TurnSet::Units(vec![unit()]));
    }
}

// ---------------------------------------------------------------- add

// TC13 [the-record-r14]
// X-j [the-engine-r16]
#[test]
fn finding_add_plans_one_put_of_the_whole_knowledge_and_answers_the_finding() {
    let job = add();
    let d = data("ACTIVE", KNOWLEDGE);
    let p = planned(Job::FindingAdd(job.clone()).decide(&d));
    assert_eq!(p.writes.len(), 1);
    assert!(p.hooks.is_empty());
    let want = format!(
        "{KNOWLEDGE}\n@finding NEW_F\n  REF: \"file#./README\"\n  SUMMARY ::\n    new summary\n"
    );
    assert_eq!(String::from_utf8_lossy(&knowledge_of(&p)), want);
    let knowledge = Art::value(true, &knowledge_of(&p), Some(BlockKind::Knowledge));
    let at = knowledge.find_finding(b"NEW_F").expect("the new finding");
    let want_wire = q_join(&[
        b"{\"unit\":",
        &jstr(b"u"),
        b",\"finding\":",
        &finding_json(&knowledge, at),
        b"}",
    ]);
    assert_eq!(
        wire(Job::FindingAdd(job.clone()).answer(&d, &p, &Landing::all())),
        want_wire
    );
    // one answer, read twice, is the same bytes
    assert_eq!(
        wire(Job::FindingAdd(job).answer(&d, &p, &Landing::all())),
        want_wire
    );
    assert_eq!(
        answer_finding_bytes(Some(
            Job::FindingAdd(add())
                .answer(&d, &p, &Landing::all())
                .expect("the answer")
        )),
        finding_json(&knowledge, at)
    );
}

// TC52 [the-record-r9, the-record-r11]
// X-o [the-record-r11]
// TC32 [the-record-r11]
// X-c [the-record-r11]
#[test]
fn finding_add_checks_todays_rules_in_todays_order() {
    let d = data("ACTIVE", KNOWLEDGE);
    let with = |f: fn(&mut FindingAdd)| {
        let mut job = add();
        f(&mut job);
        Job::FindingAdd(job)
    };
    assert_eq!(
        refused(with(|j| j.unit = Vec::new()).decide(&absent())).kind,
        RefusalKind::MissingUnit
    );
    assert_eq!(
        refused(with(|j| j.unit = b"bad unit".to_vec()).decide(&Data::new())).kind,
        RefusalKind::MalformedUnit {
            unit: b"bad unit".to_vec()
        }
    );
    assert_eq!(
        refused(with(|_| {}).decide(&absent())).kind,
        RefusalKind::UnitNotFound {
            unit: b"u".to_vec()
        }
    );
    assert_eq!(
        refused(with(|_| {}).decide(&data("CLOSED", KNOWLEDGE))).kind,
        RefusalKind::UnitClosed {
            unit: b"u".to_vec()
        }
    );
    assert_eq!(
        refused(with(|j| j.name = b"bad name".to_vec()).decide(&d)).kind,
        RefusalKind::MalformedFindingName {
            name: b"bad name".to_vec()
        }
    );
    assert_eq!(
        refused(with(|j| j.name = b"OLD_F".to_vec()).decide(&d)).kind,
        RefusalKind::FindingExists {
            name: b"OLD_F".to_vec(),
            unit: b"u".to_vec()
        }
    );
    assert_eq!(
        refused(with(|j| j.supersedes = Some(b"NO_SUCH".to_vec())).decide(&d)).kind,
        RefusalKind::FindingNotFound {
            name: b"NO_SUCH".to_vec(),
            unit: b"u".to_vec()
        }
    );
    assert_eq!(
        refused(with(|j| j.supersedes = Some(b"bad name".to_vec())).decide(&d)).kind,
        RefusalKind::SupersedesName {
            name: b"bad name".to_vec()
        }
    );
    assert_eq!(
        refused(with(|j| j.summary = None).decide(&d)).kind,
        RefusalKind::MissingPayloadKey {
            key: b"summary".to_vec()
        }
    );
    assert_eq!(
        refused(with(|j| j.summary = Some(b"a\rb".to_vec())).decide(&d)).kind,
        RefusalKind::HoldsCarriageReturn {
            field: ctx_core::contract::Field::Summary
        }
    );
    assert_eq!(
        refused(
            with(|j| {
                j.refs = Some(Refs::Listed(Listed {
                    count: b"x".to_vec(),
                    items: Vec::new(),
                }))
            })
            .decide(&d)
        )
        .kind,
        RefusalKind::MalformedListCount {
            key: b"refs".to_vec()
        }
    );
    assert_eq!(
        refused(
            with(|j| {
                j.refs = Some(Refs::Listed(Listed {
                    count: b"2".to_vec(),
                    items: vec![b"file#./README".to_vec()],
                }))
            })
            .decide(&d)
        )
        .kind,
        RefusalKind::ListLacksElement {
            key: b"refs".to_vec(),
            element: 2
        }
    );
    assert_eq!(
        refused(with(|j| j.refs = Some(Refs::Handed(vec![b"a b".to_vec()]))).decide(&d)).kind,
        RefusalKind::RefBrokenShape {
            reference: b"a b".to_vec()
        }
    );
}

#[test]
fn finding_add_appends_a_supersedes_line_and_its_reason() {
    let job = FindingAdd {
        name: b"NEW_F".to_vec(),
        supersedes: Some(b"OLD_F".to_vec()),
        supersedes_reason: Some(b"replaced".to_vec()),
        summary: Some(b"new summary".to_vec()),
        refs: Some(Refs::Handed(Vec::new())),
        ..add()
    };
    let p = planned(Job::FindingAdd(job.clone()).decide(&data("ACTIVE", KNOWLEDGE)));
    let want = format!(
        "{KNOWLEDGE}\n@finding NEW_F\n  SUPERSEDES: OLD_F (replaced)\n  SUMMARY ::\n    new summary\n"
    );
    assert_eq!(String::from_utf8_lossy(&knowledge_of(&p)), want);
    let knowledge = Art::value(true, &knowledge_of(&p), Some(BlockKind::Knowledge));
    assert_eq!(
        knowledge.successor(b"OLD_F"),
        Some(&b"NEW_F"[..]),
        "the predecessor names its successor"
    );
}

#[test]
fn finding_add_never_asks_an_address_even_for_a_door_list() {
    let job = FindingAdd {
        refs: Some(Refs::Listed(Listed {
            count: b"1".to_vec(),
            items: vec![b"file#./README".to_vec()],
        })),
        ..add()
    };
    let p = planned(Job::FindingAdd(job).decide(&data("ACTIVE", KNOWLEDGE)));
    assert!(String::from_utf8_lossy(&knowledge_of(&p)).contains("  REF: \"file#./README\"\n"));
}

// ---------------------------------------------------------------- update

// TC33 [the-record-r14, the-record-r20]
// RF1 [the-record-r14, the-record-r20]
#[test]
fn finding_update_rewrites_the_summary_and_the_refs() {
    let job = FindingUpdate {
        refs: Some(Refs::Handed(vec![b"file#./new".to_vec()])),
        ..update()
    };
    let p = planned(Job::FindingUpdate(job.clone()).decide(&data("ACTIVE", KNOWLEDGE)));
    let want = "@finding OLD_F\n  REF: \"file#./new\"\n  SUMMARY ::\n    new summary\n\n@finding OTHER_F\n  SUMMARY ::\n    other summary\n";
    assert_eq!(String::from_utf8_lossy(&knowledge_of(&p)), want);
    let knowledge = Art::value(true, &knowledge_of(&p), Some(BlockKind::Knowledge));
    let at = knowledge.find_finding(b"OLD_F").expect("the finding");
    assert_eq!(
        wire(Job::FindingUpdate(job).answer(&data("ACTIVE", KNOWLEDGE), &p, &Landing::all())),
        q_join(&[
            b"{\"unit\":",
            &jstr(b"u"),
            b",\"finding\":",
            &finding_json(&knowledge, at),
            b"}",
        ])
    );
}

#[test]
fn finding_update_keeps_the_refs_when_its_list_is_absent_and_replaces_them_with_an_empty_one() {
    let kept = planned(Job::FindingUpdate(update()).decide(&data("ACTIVE", KNOWLEDGE)));
    assert!(String::from_utf8_lossy(&knowledge_of(&kept)).contains("  REF: \"file#./README\"\n"));
    let empty = FindingUpdate {
        summary: None,
        refs: Some(Refs::Handed(Vec::new())),
        ..update()
    };
    let cleared = planned(Job::FindingUpdate(empty).decide(&data("ACTIVE", KNOWLEDGE)));
    assert!(!String::from_utf8_lossy(&knowledge_of(&cleared)).contains("  REF:"));
    // today's update never shape-checked its refs; a door's malformed value lands as stored
    let raw = FindingUpdate {
        refs: Some(Refs::Listed(Listed {
            count: b"1".to_vec(),
            items: vec![b"a b".to_vec()],
        })),
        ..update()
    };
    let p = planned(Job::FindingUpdate(raw).decide(&data("ACTIVE", KNOWLEDGE)));
    assert!(String::from_utf8_lossy(&knowledge_of(&p)).contains("  REF: \"a b\"\n"));
}

#[test]
fn finding_update_refuses_a_missing_name_a_carriage_return_and_a_malformed_list() {
    let d = data("ACTIVE", KNOWLEDGE);
    assert_eq!(
        refused(
            Job::FindingUpdate(FindingUpdate {
                name: b"NO_SUCH".to_vec(),
                ..update()
            })
            .decide(&d)
        )
        .kind,
        RefusalKind::FindingNotFound {
            name: b"NO_SUCH".to_vec(),
            unit: b"u".to_vec()
        }
    );
    assert_eq!(
        refused(
            Job::FindingUpdate(FindingUpdate {
                summary: Some(b"a\rb".to_vec()),
                ..update()
            })
            .decide(&d)
        )
        .kind,
        RefusalKind::HoldsCarriageReturn {
            field: ctx_core::contract::Field::Summary
        }
    );
    assert_eq!(
        refused(
            Job::FindingUpdate(FindingUpdate {
                refs: Some(Refs::Listed(Listed {
                    count: b"x".to_vec(),
                    items: Vec::new(),
                })),
                ..update()
            })
            .decide(&d)
        )
        .kind,
        RefusalKind::MalformedListCount {
            key: b"refs".to_vec()
        }
    );
}

// ---------------------------------------------------------------- supersede

// TC33 [the-record-r14, the-record-r20]
// TC72 [the-record-r11]
#[test]
fn finding_supersede_appends_the_successor_and_answers_both_names() {
    let job = supersede();
    let p = planned(Job::FindingSupersede(job.clone()).decide(&data("ACTIVE", KNOWLEDGE)));
    let want = format!(
        "{KNOWLEDGE}\n@finding NEW_F\n  SUPERSEDES: OLD_F (superseded)\n  SUMMARY ::\n    new summary\n"
    );
    assert_eq!(String::from_utf8_lossy(&knowledge_of(&p)), want);
    let knowledge = Art::value(true, &knowledge_of(&p), Some(BlockKind::Knowledge));
    let at = knowledge.find_finding(b"NEW_F").expect("the successor");
    assert_eq!(
        wire(Job::FindingSupersede(job).answer(&data("ACTIVE", KNOWLEDGE), &p, &Landing::all())),
        q_join(&[
            b"{\"unit\":",
            &jstr(b"u"),
            b",\"superseded\":",
            &jstr(b"OLD_F"),
            b",\"finding\":",
            &finding_json(&knowledge, at),
            b"}",
        ])
    );
    assert_eq!(knowledge.successor(b"OLD_F"), Some(&b"NEW_F"[..]));
    assert_eq!(knowledge.successor(b"NEW_F"), None);
}

// X-k [the-record-r9]
// TC21 [the-record-r5, the-record-r9]
#[test]
fn finding_supersede_checks_todays_rules() {
    let d = data("ACTIVE", KNOWLEDGE);
    assert_eq!(
        refused(
            Job::FindingSupersede(FindingSupersede {
                old: b"NO_SUCH".to_vec(),
                ..supersede()
            })
            .decide(&d)
        )
        .kind,
        RefusalKind::FindingNotFound {
            name: b"NO_SUCH".to_vec(),
            unit: b"u".to_vec()
        }
    );
    assert_eq!(
        refused(
            Job::FindingSupersede(FindingSupersede {
                new: b"OTHER_F".to_vec(),
                ..supersede()
            })
            .decide(&d)
        )
        .kind,
        RefusalKind::FindingExists {
            name: b"OTHER_F".to_vec(),
            unit: b"u".to_vec()
        }
    );
    assert_eq!(
        refused(
            Job::FindingSupersede(FindingSupersede {
                summary: None,
                ..supersede()
            })
            .decide(&d)
        )
        .kind,
        RefusalKind::MissingPayloadKey {
            key: b"summary".to_vec()
        }
    );
    assert_eq!(
        refused(
            Job::FindingSupersede(FindingSupersede {
                reason: Some(b"a\nb".to_vec()),
                ..supersede()
            })
            .decide(&d)
        )
        .kind,
        RefusalKind::TakesOneLine {
            field: ctx_core::contract::Field::Reason
        }
    );
    assert_eq!(
        refused(
            Job::FindingSupersede(FindingSupersede {
                refs: Some(Refs::Handed(vec![b"a b".to_vec()])),
                ..supersede()
            })
            .decide(&d)
        )
        .kind,
        RefusalKind::RefBrokenShape {
            reference: b"a b".to_vec()
        }
    );
}

// ---------------------------------------------------------------- drop

// TC33 [the-record-r14, the-record-r20]
#[test]
fn finding_drop_removes_the_block_and_answers_the_name() {
    let job = drop();
    let p = planned(Job::FindingDrop(job.clone()).decide(&data("ACTIVE", KNOWLEDGE)));
    let want = "@finding OTHER_F\n  SUMMARY ::\n    other summary\n";
    assert_eq!(String::from_utf8_lossy(&knowledge_of(&p)), want);
    assert_eq!(
        wire(Job::FindingDrop(job).answer(&data("ACTIVE", KNOWLEDGE), &p, &Landing::all())),
        q_join(&[
            b"{\"unit\":",
            &jstr(b"u"),
            b",\"name\":",
            &jstr(b"OLD_F"),
            b"}"
        ]),
    );
}

#[test]
fn finding_drop_refuses_a_missing_name_and_a_closed_unit() {
    assert_eq!(
        refused(
            Job::FindingDrop(FindingDrop {
                name: b"NO_SUCH".to_vec(),
                ..drop()
            })
            .decide(&data("ACTIVE", KNOWLEDGE))
        )
        .kind,
        RefusalKind::FindingNotFound {
            name: b"NO_SUCH".to_vec(),
            unit: b"u".to_vec()
        }
    );
    assert_eq!(
        refused(Job::FindingDrop(drop()).decide(&data("CLOSED", KNOWLEDGE))).kind,
        RefusalKind::UnitClosed {
            unit: b"u".to_vec()
        }
    );
}

// ---------------------------------------------------------------- the landing and the wire

#[test]
fn a_landing_that_did_not_happen_answers_nothing() {
    let job = add();
    let d = data("ACTIVE", KNOWLEDGE);
    let p = planned(Job::FindingAdd(job.clone()).decide(&d));
    let refused_landing = Landing {
        writes: ctx_core::contract::Landed::NotAtAll {
            refusal: Refusal::new(
                Function::FindingAdd,
                ctx_core::contract::ERR_STORAGE_WRITE,
                RefusalKind::LandingFailed {
                    line: b"store.batch: error: gone\n".to_vec(),
                },
            ),
        },
        upkeep: None,
        notice: None,
    };
    assert!(Job::FindingAdd(job)
        .answer(&d, &p, &refused_landing)
        .is_none());
}

#[test]
fn the_finding_wire_equals_the_models_bytes_for_every_item() {
    let knowledge = Art::value(true, KNOWLEDGE.as_bytes(), Some(BlockKind::Knowledge));
    for (i, _) in knowledge.items.iter().enumerate() {
        let finding = ctx_core::contract::Finding::of(&knowledge, i).expect("the finding");
        assert_eq!(finding.wire(), finding_json(&knowledge, i));
    }
}

/// One group answer for a unit with no state: the state's absence is the unit's, before the
/// knowledge is looked at; a failed group is carried as the storage's line.
#[test]
fn a_unit_with_no_state_is_not_found_even_when_its_knowledge_is_present() {
    let d = Data::with(vec![group(None, Some(KNOWLEDGE.as_bytes().to_vec()))]);
    assert_eq!(
        refused(Job::FindingAdd(add()).decide(&d)).kind,
        RefusalKind::UnitNotFound {
            unit: b"u".to_vec()
        }
    );
    // a failed group is carried at once under the job's function
    let mut d2 = Data::new();
    d2.add(Ask::Group {
        keys: vec![
            Key::unit_part(&unit(), &Part::state()),
            Key::unit_part(&unit(), &Part::knowledge()),
        ],
        answer: GroupAnswer::Failed(ctx_core::contract::ReadFailed {
            code: 2,
            line: b"store.get: error: gone (ERR_STORAGE_READ)\n".to_vec(),
        }),
    });
    let r = refused(Job::FindingDrop(drop()).decide(&d2));
    assert_eq!(
        r.kind,
        RefusalKind::ReadFailed {
            call: ReadCall::Get,
            code: 2,
            line: b"store.get: error: gone (ERR_STORAGE_READ)\n".to_vec(),
        }
    );
}

// ---------------------------------------------------------------- the reference check

const GOOD_REFS: [&[u8]; 11] = [
    b"unit#u/entry/2026-09-27-e3-t",
    b"unit#u/task/e3-task",
    b"unit#u/finding/E3_ONE",
    b"unit#u/lane/e3-lane/recipe",
    b"unit#u/lane/e3-lane/recipe/GOAL",
    b"unit#u/lane/e3-lane/journal",
    b"file#.contexture/config",
    b"file#./.contexture/config#dispatch",
    b"file#/no/such/path/outside/the/workspace",
    b"store#notes/n1",
    b"docs#workspace/the-record/header",
];

fn ref_lines(refs: &[&[u8]]) -> String {
    refs.iter()
        .map(|r| format!("  REF: \"{}\"\n", String::from_utf8_lossy(r)))
        .collect()
}

// RC-36 [the-record-r14, the-record-r18]
#[test]
fn finding_add_update_and_supersede_land_the_full_addresses_as_ref_lines() {
    let refs: Vec<Vec<u8>> = GOOD_REFS.iter().map(|r| r.to_vec()).collect();
    let lines = ref_lines(&GOOD_REFS);

    let mut job = add();
    job.refs = Some(Refs::Handed(refs.clone()));
    let p = planned(Job::FindingAdd(job).decide(&data("ACTIVE", KNOWLEDGE)));
    let k = String::from_utf8_lossy(&knowledge_of(&p)).to_string();
    let want_add = format!("@finding NEW_F\n{lines}  SUMMARY ::\n    new summary\n");
    assert!(k.contains(&want_add), "{k}");

    let mut job = update();
    job.refs = Some(Refs::Handed(refs.clone()));
    let p = planned(Job::FindingUpdate(job).decide(&data("ACTIVE", KNOWLEDGE)));
    let k = String::from_utf8_lossy(&knowledge_of(&p)).to_string();
    assert!(
        k.starts_with(&format!(
            "@finding OLD_F\n{lines}  SUMMARY ::\n    new summary\n\n"
        )),
        "{k}"
    );
    assert!(
        k.contains("@finding OTHER_F\n  SUMMARY ::\n    other summary\n"),
        "{k}"
    );

    let mut job = supersede();
    job.refs = Some(Refs::Handed(refs));
    let p = planned(Job::FindingSupersede(job).decide(&data("ACTIVE", KNOWLEDGE)));
    let k = String::from_utf8_lossy(&knowledge_of(&p)).to_string();
    let want_supersede = format!(
        "@finding NEW_F\n  SUPERSEDES: OLD_F (superseded)\n{lines}  SUMMARY ::\n    new summary\n"
    );
    assert!(k.contains(&want_supersede), "{k}");
}
