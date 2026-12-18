//! The knowledge's two reads called with data: finding.get and finding.list decide from a
//! fetched round and answer in the record's data protocol bytes, the finding's full shape and the
//! list's item shape included. A fixed knowledge, no storage and no process.

#![cfg(test)]

use ctx_core::contract::{
    Answer, Ask, Data, Decision, Function, GroupAnswer, Key, Lacked, Landing, Part, ReadCall,
    ReadFailed, Refusal, RefusalKind, TurnSet, Unit,
};
use ctx_core::job::{FindingList, FindingShow, Job, Mode};
use ctx_core::model::{finding_json, findingitem_json, Art, BlockKind, Kind};
use ctx_core::text::q_join;

fn unit() -> Unit {
    Unit::new(b"u").expect("the unit")
}

fn state() -> Vec<u8> {
    b"status: ACTIVE\ncurrent_anchor: A2\nobjective: \"a unit\"\nrepos: []\n".to_vec()
}

const KNOWLEDGE: &str = "@finding F_ALPHA\n  REF: \"file#docs/a.md\"\n  SUMMARY ::\n    alpha summary\n\n@finding F_BETA\n  SUPERSEDES: F_ALPHA (superseded)\n  REF: \"file#docs/b.md\"\n  SUMMARY ::\n    beta summary\n";

fn keys() -> Vec<Key> {
    vec![
        Key::unit_part(&unit(), &Part::state()),
        Key::unit_part(&unit(), &Part::knowledge()),
    ]
}

fn data(knowledge: &str) -> Data {
    Data::with(vec![Ask::Group {
        keys: keys(),
        answer: GroupAnswer::Keys(vec![Some(state()), Some(knowledge.as_bytes().to_vec())]),
    }])
}

fn absent() -> Data {
    Data::with(vec![Ask::Group {
        keys: keys(),
        answer: GroupAnswer::Keys(vec![None, None]),
    }])
}

/// The wire expectation's parsed knowledge, as answers read it.
fn art(knowledge: &str) -> Art {
    Art::value(true, knowledge.as_bytes(), Some(BlockKind::Knowledge))
}

fn show(name: &[u8]) -> FindingShow {
    FindingShow {
        caller: ctx_core::job::Caller::default(),
        unit: b"u".to_vec(),
        name: name.to_vec(),
    }
}

fn list(which: &[u8]) -> FindingList {
    FindingList {
        caller: ctx_core::job::Caller::default(),
        unit: b"u".to_vec(),
        which: which.to_vec(),
    }
}

fn refused(d: Decision) -> Refusal {
    match d {
        Decision::Refused(r) => *r,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn planned(d: Decision) -> ctx_core::contract::Plan {
    match d {
        Decision::Planned(p) => p,
        other => panic!("expected a plan, got {other:?}"),
    }
}

fn lack(d: Decision) -> Lacked {
    match d {
        Decision::Lacked(l) => l,
        other => panic!("expected a lack, got {other:?}"),
    }
}

fn wire(a: Option<Answer>) -> Vec<u8> {
    a.expect("the answer").wire()
}

fn at(a: &Art, name: &[u8]) -> usize {
    a.find_finding(name).expect("the finding")
}

// ---------------------------------------------------------------- the reads' shape

#[test]
fn the_two_reads_are_read_mode_jobs_over_the_unit_they_name() {
    assert_eq!(Job::FindingShow(show(b"F_ALPHA")).mode(), Mode::Read);
    assert_eq!(Job::FindingList(list(b"all")).mode(), Mode::Read);
    assert_eq!(
        Job::FindingShow(show(b"F_ALPHA")).function(),
        Function::FindingGet
    );
    assert_eq!(
        Job::FindingList(list(b"all")).function(),
        Function::FindingList
    );
    // a read names its unit, so the turn set is the unit; the loop takes nothing for a read
    assert_eq!(
        Job::FindingShow(show(b"F_ALPHA")).turn_set(),
        TurnSet::Units(vec![unit()])
    );
    assert_eq!(
        Job::FindingList(list(b"all")).turn_set(),
        TurnSet::Units(vec![unit()])
    );
}

// ---------------------------------------------------------------- show

// TC14 [the-record-r20]
// GET-ENTITY-FINDING [the-record-r-l81i1]
// S6 [the-record-r14]
#[test]
fn show_answers_the_finding_with_its_chain_fields() {
    let job = show(b"F_ALPHA");
    let d = data(KNOWLEDGE);
    let p = planned(Job::FindingShow(job.clone()).decide(&d));
    assert!(p.writes.is_empty() && p.hooks.is_empty());
    let a = art(KNOWLEDGE);
    let want = q_join(&[
        b"{\"unit\":",
        &ctx_core::text::jstr(b"u"),
        b",\"finding\":",
        &finding_json(&a, at(&a, b"F_ALPHA")),
        b"}",
    ]);
    let got = wire(Job::FindingShow(job.clone()).answer(&d, &p, &Landing::all()));
    assert_eq!(got, want);
    // the superseded finding names its successor and reads inactive
    assert!(String::from_utf8_lossy(&got).contains("\"superseded_by\":\"F_BETA\",\"active\":false"));
    // one answer, read twice, is the same bytes
    assert_eq!(
        wire(Job::FindingShow(job).answer(&d, &p, &Landing::all())),
        got
    );
}

#[test]
fn show_answers_an_active_finding_with_the_null_successor() {
    let job = show(b"F_BETA");
    let d = data(KNOWLEDGE);
    let p = planned(Job::FindingShow(job.clone()).decide(&d));
    let a = art(KNOWLEDGE);
    let want = q_join(&[
        b"{\"unit\":",
        &ctx_core::text::jstr(b"u"),
        b",\"finding\":",
        &finding_json(&a, at(&a, b"F_BETA")),
        b"}",
    ]);
    let got = wire(Job::FindingShow(job).answer(&d, &p, &Landing::all()));
    assert_eq!(got, want);
    assert!(String::from_utf8_lossy(&got).contains("\"superseded_by\":null,\"active\":true"));
}

// TC14 [the-record-r20]
// GET-MISS-ENTRY [the-record-r-l81i1]
// GET-MISS-FINDING [the-record-r-l81i1]
// GET-MISS-LANE-REPORT [the-record-r-l81i1]
// GET-MISS-JOURNAL-ENTRY [the-record-r-l81i1]
// GET-MISS-REPORT-SECTION [the-record-r-l81i1]
// GET-MISS-TASK [the-record-r-l81i1]
// GET-MISS-UNIT [the-record-r-l81i1]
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
#[test]
fn show_refuses_todays_missing_unit_name_and_finding() {
    let empty = FindingShow {
        unit: Vec::new(),
        ..show(b"F_ALPHA")
    };
    assert_eq!(
        refused(Job::FindingShow(empty).decide(&Data::new())).kind,
        RefusalKind::MissingUnit
    );
    assert_eq!(
        refused(Job::FindingShow(show(b"")).decide(&Data::new())).kind,
        RefusalKind::MissingFindingName
    );
    // the NAME rule comes before the unit's shape, as today's record read it
    let bad_name = show(b"bad name");
    assert_eq!(
        refused(Job::FindingShow(bad_name).decide(&Data::new())).kind,
        RefusalKind::MalformedFindingName {
            name: b"bad name".to_vec()
        }
    );
    let bad_unit = FindingShow {
        unit: b"bad unit".to_vec(),
        ..show(b"F_ALPHA")
    };
    assert_eq!(
        refused(Job::FindingShow(bad_unit).decide(&Data::new())).kind,
        RefusalKind::MalformedUnit {
            unit: b"bad unit".to_vec()
        }
    );
    assert_eq!(
        refused(Job::FindingShow(show(b"F_ALPHA")).decide(&absent())).kind,
        RefusalKind::UnitNotFound {
            unit: b"u".to_vec()
        }
    );
    assert_eq!(
        refused(Job::FindingShow(show(b"F_ABSENT")).decide(&data(KNOWLEDGE))).kind,
        RefusalKind::FindingNotFound {
            name: b"F_ABSENT".to_vec(),
            unit: b"u".to_vec()
        }
    );
}

#[test]
fn a_failed_group_read_is_a_refusal_and_the_smaller_asks_are_read() {
    // round one: no answer at all reads as the whole group asked
    assert_eq!(
        lack(Job::FindingShow(show(b"F_ALPHA")).decide(&Data::new())),
        Lacked::Group { keys: keys() }
    );
    // the group failed: the state alone is asked next
    let failed = Ask::Group {
        keys: keys(),
        answer: GroupAnswer::Failed(ReadFailed {
            code: 2,
            line: b"store.get: error: gone (ERR_STORAGE_READ)\n".to_vec(),
        }),
    };
    assert_eq!(
        lack(Job::FindingShow(show(b"F_ALPHA")).decide(&Data::with(vec![failed.clone()]))),
        Lacked::Group {
            keys: vec![keys()[0].clone()]
        }
    );
    // the state answered absent: the unit is not found and no part is read
    let absent_state = Data::with(vec![
        failed.clone(),
        Ask::Group {
            keys: vec![keys()[0].clone()],
            answer: GroupAnswer::Keys(vec![None]),
        },
    ]);
    assert_eq!(
        refused(Job::FindingShow(show(b"F_ALPHA")).decide(&absent_state)).kind,
        RefusalKind::UnitNotFound {
            unit: b"u".to_vec()
        }
    );
    // the state read but the knowledge's own read failing is a storage refusal carrying its code
    let knowledge_failed = Data::with(vec![
        failed,
        Ask::Group {
            keys: vec![keys()[0].clone()],
            answer: GroupAnswer::Keys(vec![Some(state())]),
        },
        Ask::Group {
            keys: vec![keys()[1].clone()],
            answer: GroupAnswer::Failed(ReadFailed {
                code: 126,
                line: b"store.get: error: gone (ERR_STORAGE_READ)\n".to_vec(),
            }),
        },
    ]);
    let r = refused(Job::FindingShow(show(b"F_ALPHA")).decide(&knowledge_failed));
    assert_eq!(
        r.kind,
        RefusalKind::ReadFailed {
            call: ReadCall::Get,
            code: 126,
            line: b"store.get: error: gone (ERR_STORAGE_READ)\n".to_vec()
        }
    );
}

// ---------------------------------------------------------------- list

// TC15 [the-record-r-agqjp]
#[test]
fn list_answers_every_finding_in_knowledge_order() {
    let job = list(b"all");
    let d = data(KNOWLEDGE);
    let p = planned(Job::FindingList(job.clone()).decide(&d));
    assert!(p.writes.is_empty() && p.hooks.is_empty());
    let a = art(KNOWLEDGE);
    let mut rows = vec![b'['];
    for it in a.items.iter() {
        if it.kind() != Kind::Finding {
            continue;
        }
        if rows.len() > 1 {
            rows.push(b',');
        }
        rows.extend_from_slice(&findingitem_json(&a, it));
    }
    rows.push(b']');
    let want = q_join(&[
        b"{\"unit\":",
        &ctx_core::text::jstr(b"u"),
        b",\"findings\":",
        &rows,
        b"}",
    ]);
    let got = wire(Job::FindingList(job.clone()).answer(&d, &p, &Landing::all()));
    assert_eq!(got, want);
    assert!(String::from_utf8_lossy(&got).contains(
        "\"name\":\"F_ALPHA\",\"summary\":\"alpha summary\",\"refs\":[\"file#docs/a.md\"],\"supersedes\":null,\"active\":false"
    ));
    assert_eq!(
        wire(Job::FindingList(job).answer(&d, &p, &Landing::all())),
        got
    );
}

// TC15 [the-record-r-agqjp]
// TC72 [the-record-r11]
#[test]
fn list_active_leaves_the_superseded_finding_out() {
    let job = list(b"active");
    let d = data(KNOWLEDGE);
    let p = planned(Job::FindingList(job.clone()).decide(&d));
    let body = wire(Job::FindingList(job).answer(&d, &p, &Landing::all()));
    let text = String::from_utf8_lossy(&body);
    assert!(!text.contains("\"name\":\"F_ALPHA\""));
    assert!(text.contains("\"name\":\"F_BETA\""));
    // a chain of two leaves only its last active
    let chained = format!("{KNOWLEDGE}\n@finding F_GAMMA\n  SUPERSEDES: F_BETA (superseded)\n  SUMMARY ::\n    gamma summary\n");
    let chain_job = list(b"active");
    let chain_data = data(&chained);
    let chain_plan = planned(Job::FindingList(chain_job.clone()).decide(&chain_data));
    let chain_body =
        wire(Job::FindingList(chain_job).answer(&chain_data, &chain_plan, &Landing::all()));
    let chain_text = String::from_utf8_lossy(&chain_body);
    assert!(chain_text.contains("\"name\":\"F_GAMMA\""));
    assert!(!chain_text.contains("\"name\":\"F_BETA\""));
    assert!(!chain_text.contains("\"name\":\"F_ALPHA\""));
}

#[test]
fn list_refuses_todays_word_unit_and_name_rules_in_order() {
    let cases: [(&[u8], RefusalKind); 3] = [
        (
            b"some",
            RefusalKind::FindingListWord {
                word: b"some".to_vec(),
            },
        ),
        (b"", RefusalKind::MissingFindingName),
        (
            b"ACTIVE",
            RefusalKind::FindingListWord {
                word: b"ACTIVE".to_vec(),
            },
        ),
    ];
    for (word, kind) in cases {
        let r = refused(Job::FindingList(list(word)).decide(&Data::new()));
        assert_eq!(r.function, Function::FindingList);
        assert_eq!(r.kind, kind);
    }
    // the word is checked before the unit's shape and before any read
    let bad = FindingList {
        unit: b"bad unit".to_vec(),
        ..list(b"some")
    };
    assert_eq!(
        refused(Job::FindingList(bad).decide(&Data::new())).kind,
        RefusalKind::FindingListWord {
            word: b"some".to_vec()
        }
    );
    // an empty unit is the missing unit, as today's dispatch read it
    let empty = FindingList {
        unit: Vec::new(),
        ..list(b"all")
    };
    assert_eq!(
        refused(Job::FindingList(empty).decide(&Data::new())).kind,
        RefusalKind::MissingUnit
    );
    // a good word on an absent unit reads the group, then refuses the unit
    assert_eq!(
        refused(Job::FindingList(list(b"all")).decide(&absent())).kind,
        RefusalKind::UnitNotFound {
            unit: b"u".to_vec()
        }
    );
    // a malformed unit refuses before the storage read
    let malformed = FindingList {
        unit: b"bad unit".to_vec(),
        ..list(b"all")
    };
    assert_eq!(
        refused(Job::FindingList(malformed).decide(&Data::new())).kind,
        RefusalKind::MalformedUnit {
            unit: b"bad unit".to_vec()
        }
    );
}

// ---------------------------------------------------------------- the landing

#[test]
fn a_landing_that_did_not_happen_answers_nothing() {
    let job = show(b"F_ALPHA");
    let d = data(KNOWLEDGE);
    let p = planned(Job::FindingShow(job.clone()).decide(&d));
    let refused_landing = Landing {
        writes: ctx_core::contract::Landed::NotAtAll {
            refusal: Refusal::new(
                Function::FindingGet,
                ctx_core::contract::ERR_STORAGE_WRITE,
                RefusalKind::LandingFailed {
                    line: b"store.batch: error: gone\n".to_vec(),
                },
            ),
        },
        upkeep: None,
        notice: None,
    };
    assert!(Job::FindingShow(job)
        .answer(&d, &p, &refused_landing)
        .is_none());
}
