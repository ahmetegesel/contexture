//! The unit module's own search (`search.query`) called with data: the mode, the unit's listing,
//! one group per artifact, the unit's existence from the listing, the empty query, and the answer
//! over a fixed unit and its lane. No storage and no process.

#![cfg(test)]

use ctx_core::contract::{
    Answer, Ask, Data, Decision, Function, GroupAnswer, Key, Lacked, Landing, ListAnswer, Plan,
    ReadCall, RefusalKind,
};
use ctx_core::job::{Caller, OwnerQuery};
use ctx_core::owner_query::{answer_owner_query, decide_owner_query};
use ctx_core::store_rule::search::ExactMatcher;
use ctx_core::store_rule::{exact_search, parse_declaration, SearchSchema};

fn key(unit: &str, part: &str) -> Key {
    Key::new(format!("{unit}/{part}").into_bytes())
}

fn one(data: &mut Data, key: Key, value: Option<Vec<u8>>) {
    data.add(Ask::Group {
        keys: vec![key],
        answer: GroupAnswer::Keys(vec![value]),
    });
}

fn listing(data: &mut Data, unit: &str, parts: &[&str]) {
    let mut keys: Vec<Vec<u8>> = parts
        .iter()
        .map(|p| format!("{unit}/{p}").into_bytes())
        .collect();
    keys.push(format!("{unit}/state").into_bytes());
    data.add(Ask::Prefix {
        prefix: Key::new(format!("{unit}/").into_bytes()),
        answer: ListAnswer::Keys(keys),
    });
}

fn owner(query: &str) -> OwnerQuery {
    OwnerQuery {
        caller: Caller::default(),
        unit: b"u-a".to_vec(),
        query: query.as_bytes().to_vec(),
        entity: b"all".to_vec(),
        mode: b"exact".to_vec(),
        limit: 0,
    }
}

fn planned(d: Decision) -> Plan {
    match d {
        Decision::Planned(p) => p,
        other => panic!("expected a plan, got {other:?}"),
    }
}

fn lacked(d: Decision) -> Lacked {
    match d {
        Decision::Lacked(l) => l,
        other => panic!("expected a lack, got {other:?}"),
    }
}

fn refused(d: Decision) -> RefusalKind {
    match d {
        Decision::Refused(r) => r.kind,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn state() -> Vec<u8> {
    b"status: ACTIVE\ncurrent_anchor: A1\nobjective: \"a unit\"\nrepos: []\n".to_vec()
}

fn backlog() -> Vec<u8> {
    b"@task t-one\n  STATUS: TODO\n  OBJECTIVE: \"a needle objective\"\n".to_vec()
}

fn knowledge() -> Vec<u8> {
    b"@finding FINDING_ALPHA\n  SUMMARY ::\n    a needle summary\n".to_vec()
}

fn journal() -> Vec<u8> {
    b"@entry 2026-12-12-event-1790000000\n  WHAT: \"a needle event\"\n  THREAD: none\n".to_vec()
}

fn lane_journal() -> Vec<u8> {
    b"@entry 2026-12-12-lane-1\n  WHAT: \"a lane needle\"\n  THREAD: none\n".to_vec()
}

fn lane_recipe() -> Vec<u8> {
    b"# a needle comment never matches\nGOAL: \"thread the needle\"\n".to_vec()
}

fn lane_report() -> Vec<u8> {
    b"the needle report\n".to_vec()
}

/// The unit's listing and every artifact's answer: backlog, knowledge, journal, and the lane's
/// journal, recipe, and report.
fn ready(unit: &str) -> Data {
    let mut d = Data::new();
    listing(
        &mut d,
        unit,
        &[
            "backlog",
            "journal",
            "knowledge",
            "lanes/l/journal",
            "lanes/l/recipe",
            "lanes/l/report",
        ],
    );
    one(&mut d, key(unit, "backlog"), Some(backlog()));
    one(&mut d, key(unit, "journal"), Some(journal()));
    one(&mut d, key(unit, "knowledge"), Some(knowledge()));
    one(&mut d, key(unit, "lanes/l/journal"), Some(lane_journal()));
    one(&mut d, key(unit, "lanes/l/recipe"), Some(lane_recipe()));
    one(&mut d, key(unit, "lanes/l/report"), Some(lane_report()));
    one(&mut d, key(unit, "state"), Some(state()));
    d
}

fn scan(job: &OwnerQuery, data: &Data) -> Answer {
    answer_owner_query(job, data, &Plan::read(), &Landing::all()).expect("the search answers")
}

fn wire(answer: &Answer) -> String {
    String::from_utf8(answer.wire()).expect("the wire's bytes")
}

#[test]
fn the_decision_asks_the_listing_then_one_group_per_artifact_in_listing_order() {
    let job = owner("needle");
    let mut d = Data::new();
    assert_eq!(
        lacked(decide_owner_query(&job, &d)),
        Lacked::Prefix {
            prefix: Key::new(b"u-a/".to_vec()),
        }
    );
    listing(&mut d, "u-a", &["backlog", "lanes/l/recipe"]);
    assert_eq!(
        lacked(decide_owner_query(&job, &d)),
        Lacked::Group {
            keys: vec![key("u-a", "backlog")]
        }
    );
    one(&mut d, key("u-a", "backlog"), Some(backlog()));
    assert_eq!(
        lacked(decide_owner_query(&job, &d)),
        Lacked::Group {
            keys: vec![key("u-a", "lanes/l/recipe")]
        }
    );
    one(&mut d, key("u-a", "lanes/l/recipe"), Some(lane_recipe()));
    assert_eq!(
        lacked(decide_owner_query(&job, &d)),
        Lacked::Group {
            keys: vec![key("u-a", "state")]
        }
    );
    one(&mut d, key("u-a", "state"), Some(state()));
    planned(decide_owner_query(&job, &d));
    assert_eq!(
        ctx_core::job::Job::OwnerQuery(job.clone()).function(),
        Function::SearchQuery
    );
    assert_eq!(Function::SearchQuery.name(), b"search.query");
    assert_eq!(
        ctx_core::job::Job::OwnerQuery(job).mode(),
        ctx_core::job::Mode::Read
    );
}

// TC39 [the-record-r13]
// UD-11 [the-record-r13]
// SEARCH-MODE-ALL [the-record-r13]
// SEARCH-MODE-JSON [the-record-r13]
// SEARCH-MODE-ACTIVE [the-record-r13]
// SEARCH-MODE-UNIT [the-record-r13]
// X-m-RANKED [the-record-r13]
#[test]
fn a_mode_other_than_exact_refuses_before_any_read_as_todays_program_did() {
    let mut job = owner("needle");
    job.mode = b"Fuzzy".to_vec();
    let d = Data::new();
    assert_eq!(
        refused(decide_owner_query(&job, &d)),
        RefusalKind::SearchModeUnsupported {
            mode: b"Fuzzy".to_vec()
        }
    );
}

// UD-11 [the-record-r13]
// X-m-CASE-TWIN [the-record-r13]
// X-m-MISSING-UNIT [the-record-r13]
#[test]
fn a_malformed_unit_refuses_before_the_listing_and_a_missing_one_after_it() {
    let mut job = owner("needle");
    job.unit = b"bad unit".to_vec();
    assert_eq!(
        refused(decide_owner_query(&job, &Data::new())),
        RefusalKind::MalformedUnit {
            unit: b"bad unit".to_vec()
        }
    );
    let job = owner("needle");
    let mut d = Data::new();
    assert!(matches!(
        decide_owner_query(&job, &d),
        Decision::Lacked(Lacked::Prefix { .. })
    ));
    d.add(Ask::Prefix {
        prefix: Key::new(b"u-a/".to_vec()),
        answer: ListAnswer::Keys(vec![b"u-a/backlog".to_vec()]),
    });
    assert_eq!(
        refused(decide_owner_query(&job, &d)),
        RefusalKind::UnitNotFound {
            unit: b"u-a".to_vec()
        }
    );
}

// TC38 [the-record-r13]
// X-m-EMPTY-QUERY [the-record-r13]
#[test]
fn a_blank_query_refuses_after_the_reads() {
    let job = owner("  \t ");
    let d = ready("u-a");
    assert_eq!(
        refused(decide_owner_query(&job, &d)),
        RefusalKind::SearchQueryEmpty
    );
}

#[test]
fn a_failed_listing_or_group_is_the_storage_refusal_with_its_code() {
    let job = owner("needle");
    let mut d = Data::new();
    let under = Key::new(b"u-a/".to_vec());
    d.add(Ask::Prefix {
        prefix: under.clone(),
        answer: ListAnswer::Failed(ctx_core::contract::ReadFailed {
            code: 2,
            line: b"store.list: error: cannot read the key listing (ERR_STORAGE_READ)\n".to_vec(),
        }),
    });
    match decide_owner_query(&job, &d) {
        Decision::Refused(r) => {
            assert_eq!(r.code, ctx_core::contract::ERR_STORAGE_READ);
            assert!(matches!(
                r.kind,
                RefusalKind::ReadFailed {
                    call: ReadCall::List,
                    ..
                }
            ));
        }
        other => panic!("expected a refusal, got {other:?}"),
    }
    let mut d = Data::new();
    listing(&mut d, "u-a", &["backlog"]);
    d.add(Ask::Group {
        keys: vec![key("u-a", "backlog")],
        answer: GroupAnswer::Failed(ctx_core::contract::ReadFailed {
            code: 2,
            line: b"store.get: error: cannot read key 'u-a/backlog' (ERR_STORAGE_READ)\n".to_vec(),
        }),
    });
    match decide_owner_query(&job, &d) {
        Decision::Refused(r) => {
            assert_eq!(r.code, ctx_core::contract::ERR_STORAGE_READ);
            assert!(matches!(
                r.kind,
                RefusalKind::ReadFailed {
                    call: ReadCall::Get,
                    ..
                }
            ));
        }
        other => panic!("expected a refusal, got {other:?}"),
    }
}

// TC20 [the-record-r13]
// TC39 [the-record-r13]
// TC69 [the-record-r13]
// SEARCH-ID-BACKSLASH [the-record-r13]
// SEARCH-ID-COMMON [the-record-r13]
// SEARCH-ID-ENTRY-SLUG [the-record-r13]
// SEARCH-ID-FIELD [the-record-r13]
// SEARCH-ID-FINDING [the-record-r13]
// SEARCH-ID-RARE [the-record-r13]
// SEARCH-ID-SUCCESSOR [the-record-r13]
// SEARCH-ID-TASK-SLUG [the-record-r13]
// SEARCH-ID-ZERO [the-record-r13]
// X-m-TYPE [the-record-r13]
#[test]
fn the_answer_is_the_data_protocols_bytes_over_the_artifacts_and_the_lane() {
    let job = owner("needle");
    let answer = scan(&job, &ready("u-a"));
    assert_eq!(
        wire(&answer),
        concat!(
            "{\"unit\":\"u-a\",\"query\":\"needle\",\"mode\":\"exact\",\"total_matches\":6,\"results\":[",
            "{\"entity_type\":\"task\",\"entity_id\":\"t-one\",\"section\":\"backlog\",\"snippet\":\"a needle objective\",\"score\":0},",
            "{\"entity_type\":\"finding\",\"entity_id\":\"FINDING_ALPHA\",\"section\":\"knowledge\",\"snippet\":\"a needle summary\",\"score\":0},",
            "{\"entity_type\":\"entry\",\"entity_id\":\"2026-12-12-event-1790000000\",\"section\":\"journal\",\"snippet\":\"a needle event\",\"score\":0},",
            "{\"entity_type\":\"lane\",\"entity_id\":\"l\",\"section\":\"lane_recipe\",\"snippet\":\"thread the needle\",\"score\":0},",
            "{\"entity_type\":\"lane_entry\",\"entity_id\":\"l/2026-12-12-lane-1\",\"section\":\"lane_journal\",\"snippet\":\"a lane needle\",\"score\":0},",
            "{\"entity_type\":\"lane\",\"entity_id\":\"l\",\"section\":\"lane_report\",\"snippet\":\"the needle report\",\"score\":0}]}"
        )
    );
}

// TC38 [the-record-r13]
// X-m-TYPE [the-record-r13]
#[test]
fn the_entity_filter_and_the_limit_narrow_the_shown_rows_never_the_total() {
    let mut job = owner("needle");
    job.entity = b"task".to_vec();
    let answer = scan(&job, &ready("u-a"));
    assert!(wire(&answer).contains("\"total_matches\":1,"));
    assert!(wire(&answer).contains("\"entity_type\":\"task\""));
    assert!(!wire(&answer).contains("\"entity_type\":\"finding\""));
    let mut job = owner("needle");
    job.limit = 2;
    let answer = scan(&job, &ready("u-a"));
    let text = wire(&answer);
    assert!(text.contains("\"total_matches\":6,"));
    assert_eq!(text.matches("\"score\":0").count(), 2);
}

// TC38 [the-record-r13]
// X-m-STATE [the-record-r13]
#[test]
fn the_state_is_read_and_never_searched_and_a_comment_line_never_matches() {
    let job = owner("ACTIVE");
    let answer = scan(&job, &ready("u-a"));
    assert!(wire(&answer).contains("\"total_matches\":0,"));
    let job = owner("a needle comment never matches");
    let answer = scan(&job, &ready("u-a"));
    assert!(wire(&answer).contains("\"total_matches\":0,"));
}

#[test]
fn the_search_is_a_read_whose_plan_carries_no_write() {
    let job = owner("needle");
    let plan = planned(decide_owner_query(&job, &ready("u-a")));
    assert!(plan.writes.is_empty());
    assert_eq!(plan.upkeep, None);
    assert_eq!(plan.hooks, Vec::new());
}

// X-m-STATE [the-record-r13]
#[test]
fn an_anchor_line_is_a_session_row_and_the_state_is_never_searched() {
    let journal = "@anchor A1 1999-12-01\n\n@entry 1999-12-31-lane-1\n  ANCHOR: A1\n  WHAT: \"a lane needle\"\n  THREAD: none\n";
    let mut d = Data::new();
    listing(&mut d, "u-a", &["journal"]);
    one(
        &mut d,
        key("u-a", "journal"),
        Some(journal.as_bytes().to_vec()),
    );
    one(&mut d, key("u-a", "state"), Some(state()));
    let job = owner("1999-12-01");
    let answer = scan(&job, &d);
    assert_eq!(
        wire(&answer),
        "{\"unit\":\"u-a\",\"query\":\"1999-12-01\",\"mode\":\"exact\",\"total_matches\":1,\"results\":[{\"entity_type\":\"session\",\"entity_id\":\"u-a\",\"section\":\"journal\",\"snippet\":\"@anchor A1 1999-12-01\",\"score\":0}]}"
    );

    let job = owner("ACTIVE");
    let answer = scan(&job, &ready("u-a"));
    assert_eq!(
        wire(&answer),
        "{\"unit\":\"u-a\",\"query\":\"ACTIVE\",\"mode\":\"exact\",\"total_matches\":0,\"results\":[]}",
        "the state's own words are never searched"
    );
}

// TC20 [the-record-r13]
// SEARCH-ID-BACKSLASH [the-record-r13]
// SEARCH-ID-COMMON [the-record-r13]
// SEARCH-ID-ENTRY-SLUG [the-record-r13]
// SEARCH-ID-FIELD [the-record-r13]
// SEARCH-ID-FINDING [the-record-r13]
// SEARCH-ID-RARE [the-record-r13]
// SEARCH-ID-SUCCESSOR [the-record-r13]
// SEARCH-ID-TASK-SLUG [the-record-r13]
// SEARCH-ID-ZERO [the-record-r13]
#[test]
fn the_store_exact_search_and_the_unit_owner_query_share_the_one_exact_line_rule() {
    let lines: Vec<Vec<u8>> = [
        "the common needle line".as_bytes().to_vec(),
        "a rare çalışma needle".as_bytes().to_vec(),
        "a\\b backslash needle".as_bytes().to_vec(),
        "LEGACY_CANON needle".as_bytes().to_vec(),
        "SEARCH_V2 needle".as_bytes().to_vec(),
        "entry-slug needle line".as_bytes().to_vec(),
        "task-slug needle line".as_bytes().to_vec(),
        "  STATUS: TODO".as_bytes().to_vec(),
        "# comment needle never matches".as_bytes().to_vec(),
        "  WHAT: \"  a quoted needle  \"  ".as_bytes().to_vec(),
        "a carriage\rreturn needle".as_bytes().to_vec(),
        "nothing here matches".as_bytes().to_vec(),
    ]
    .to_vec();
    let content = lines
        .iter()
        .flat_map(|l| l.iter().copied().chain(std::iter::once(b'\n')))
        .collect::<Vec<u8>>();
    let schema = {
        let d = parse_declaration(
            b"key: <a>/<b>\nsearch: flat\nformat: text\n",
            b"data",
            b"searchdoc",
            false,
        )
        .unwrap();
        SearchSchema::from_declaration(&d)
    };
    let unit_job = |query: &str| {
        let mut job = owner(query);
        job.unit = b"u-a".to_vec();
        job
    };
    let data = {
        let mut d = Data::new();
        listing(&mut d, "u-a", &["lanes/l/report"]);
        d.add(Ask::Group {
            keys: vec![key("u-a", "lanes/l/report"), key("u-a", "state")],
            answer: GroupAnswer::Keys(vec![Some(content.clone()), Some(state())]),
        });
        d
    };
    let cases: [(&str, Option<&[u8]>); 15] = [
        ("needle", Some(b"the common needle line")),
        ("the", Some(b"the common needle line")),
        ("çalışma", Some("a rare çalışma needle".as_bytes())),
        ("a\\b", Some("a\\b backslash needle".as_bytes())),
        ("LEGACY_CANON", Some(b"LEGACY_CANON needle")),
        ("SEARCH_V2", Some(b"SEARCH_V2 needle")),
        ("entry-slug", Some(b"entry-slug needle line")),
        ("task-slug", Some(b"task-slug needle line")),
        ("STATUS", Some(b"TODO")),
        ("status", Some(b"TODO")),
        ("NEEDLE", Some(b"the common needle line")),
        ("quoted", Some(b"a quoted needle")),
        ("carriage", Some(b"a carriage\rreturn needle")),
        ("comment", None),
        ("zero", None),
    ];
    for (query, expected) in cases {
        let matcher = ExactMatcher::new(query.as_bytes());
        let direct: Vec<&Vec<u8>> = lines.iter().filter(|l| matcher.matches(l)).collect();
        if let Some(snip) = expected {
            assert_eq!(
                direct.first().map(|l| matcher.snippet(l)),
                Some(snip.to_vec()),
                "{query}"
            );
        } else {
            assert!(direct.is_empty(), "{query}");
        }
        let store = exact_search(
            &schema,
            &[(b"doc/one".to_vec(), content.clone())],
            query.as_bytes(),
            20,
        )
        .unwrap();
        let owner_answer = scan(&unit_job(query), &data);
        let owner_wire = wire(&owner_answer);
        if let Some(snip) = expected {
            assert_eq!(store.total_matches, 1, "{query}");
            assert_eq!(store.hits[0].snippet, snip, "{query}");
            assert_eq!(store.hits[0].score, 0, "{query}");
            let quoted = String::from_utf8(ctx_core::text::jstr(snip)).unwrap();
            assert!(
                owner_wire.contains(&format!("\"snippet\":{quoted}")),
                "{query}: {owner_wire}"
            );
            assert!(owner_wire.contains("\"total_matches\":1,"), "{query}");
            assert!(owner_wire.contains("\"score\":0"), "{query}");
        } else {
            assert_eq!(store.total_matches, 0, "{query}");
            assert!(owner_wire.contains("\"total_matches\":0,"), "{query}");
            assert!(!owner_wire.contains("\"score\":0"), "{query}");
        }
    }
}

// X-m-STATE [the-record-r13]
#[test]
fn a_crlf_legacy_value_renders_canonical_and_an_absent_artifact_is_skipped() {
    let backlog = b"@task t-crlf\r\n  STATUS: TODO\r\n  OBJECTIVE: \"a crlf needle\"\r\n";
    let mut d = Data::new();
    listing(&mut d, "u-a", &["backlog", "knowledge"]);
    d.add(Ask::Group {
        keys: vec![
            key("u-a", "backlog"),
            key("u-a", "knowledge"),
            key("u-a", "state"),
        ],
        answer: GroupAnswer::Keys(vec![Some(backlog.to_vec()), None, Some(state())]),
    });
    let job = owner("crlf needle");
    let answer = scan(&job, &d);
    assert_eq!(
        wire(&answer),
        "{\"unit\":\"u-a\",\"query\":\"crlf needle\",\"mode\":\"exact\",\"total_matches\":1,\"results\":[{\"entity_type\":\"task\",\"entity_id\":\"t-crlf\",\"section\":\"backlog\",\"snippet\":\"a crlf needle\",\"score\":0}]}"
    );
}
