//! ctx unit search called with data: the scope from the active listing, the namespace listing it
//! reuses or asks for, the state check, one batched document group, the shared exact line rule,
//! and today's merged rows. A fixed namespace, no storage and no process.

#![cfg(test)]

use std::collections::{HashMap, HashSet};

use ctx_core::contract::{
    ident_valid, Answer, Ask, Data, Decision, Function, GroupAnswer, Key, Lacked, Landing,
    ListAnswer, Plan, ReadCall, Refusal, RefusalKind, ERR_ENTITY_NOT_FOUND, ERR_INVALID_ARGUMENT,
    ERR_STORAGE_READ,
};
use ctx_core::job::{Caller, Search};
use ctx_core::search::{answer_search, decide_search};

fn state_bytes(status: &str) -> Vec<u8> {
    format!("status: {status}\ncurrent_anchor: A1\nobjective: \"state objective\"\nrepos: []\n")
        .into_bytes()
}

fn key(full: &str) -> Key {
    Key::new(full.as_bytes().to_vec())
}

fn add_scalar(data: &mut Data, full: &str, value: Option<Vec<u8>>) {
    data.add(Ask::Group {
        keys: vec![key(full)],
        answer: GroupAnswer::Keys(vec![value]),
    });
}

fn add_listing(data: &mut Data, keys: &[String]) {
    data.add(Ask::Prefix {
        prefix: Key::new(Vec::new()),
        answer: ListAnswer::Keys(keys.iter().map(|k| k.as_bytes().to_vec()).collect()),
    });
}

fn search(query: &str) -> Search {
    Search {
        caller: Caller::default(),
        query: query.as_bytes().to_vec(),
        unit: Vec::new(),
        all: false,
        etype: Vec::new(),
        mode: b"exact".to_vec(),
        limit: b"20".to_vec(),
        fanout: false,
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

fn refused(d: Decision) -> Refusal {
    match d {
        Decision::Refused(r) => *r,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).to_string()
}

fn answer(job: &Search, data: &Data) -> Answer {
    answer_search(job, data, &Plan::read(), &Landing::all()).expect("the search answers")
}

fn artifacts_for(unit: &str, listing: &[String]) -> Vec<(String, String)> {
    let uprefix = format!("{unit}/");
    let mut found = Vec::new();
    for full in listing {
        let Some(rel) = full.strip_prefix(&uprefix) else {
            continue;
        };
        if matches!(rel, "state" | "backlog" | "knowledge" | "journal") {
            found.push((rel.to_string(), full.clone()));
        } else if let Some(rest) = rel.strip_prefix("lanes/") {
            if let Some((lane, art)) = rest.split_once('/') {
                if matches!(art, "recipe" | "journal" | "report") && ident_valid(lane.as_bytes()) {
                    found.push((format!("lane/{lane}/{art}"), full.clone()));
                }
            }
        }
    }
    found
}

type UnitParts<'a> = (&'a str, &'a str, Vec<(&'a str, Vec<u8>)>);

struct World {
    listing: Vec<String>,
    states: HashMap<String, String>,
    values: HashMap<String, Vec<u8>>,
}

impl World {
    fn new(listing: &[&str], units: &[UnitParts<'_>]) -> World {
        let mut states = HashMap::new();
        let mut values = HashMap::new();
        for (name, status, parts) in units {
            states.insert((*name).to_string(), (*status).to_string());
            for (part, val) in parts {
                values.insert(format!("{name}/{part}"), val.clone());
            }
        }
        World {
            listing: listing.iter().map(|s| (*s).to_string()).collect(),
            states,
            values,
        }
    }

    fn value(&self, full: &str) -> Option<Vec<u8>> {
        for (unit, status) in &self.states {
            if let Some(rel) = full.strip_prefix(&format!("{unit}/")) {
                if rel == "state" {
                    return Some(state_bytes(status));
                }
                return self.values.get(full).cloned();
            }
        }
        None
    }

    fn candidates(&self) -> Vec<String> {
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for k in &self.listing {
            let Some(unit) = k.strip_suffix("/state") else {
                continue;
            };
            if unit.contains('/') || !ident_valid(unit.as_bytes()) {
                continue;
            }
            if seen.insert(unit.to_string()) {
                out.push(unit.to_string());
            }
        }
        out
    }
}

fn known_type(job: &Search) -> bool {
    matches!(
        job.etype.as_slice(),
        b"" | b"all" | b"session" | b"task" | b"entry" | b"finding" | b"lane" | b"lane_entry"
    )
}

/// The whole round's answers as the loop would give them: the active listing and its scope reads,
/// the named unit's state, the listing a named unit adds, and the one batched document group.
fn ready(job: &Search, world: &World) -> Data {
    let mut d = Data::new();
    let job_unit = text(&job.unit);
    let mut scope_units: Vec<String> = Vec::new();
    if !job_unit.is_empty() {
        let status = world.states.get(&job_unit).cloned();
        add_scalar(
            &mut d,
            &format!("{job_unit}/state"),
            status.as_ref().map(|s| state_bytes(s)),
        );
        if status.as_deref() == Some("ACTIVE") {
            add_scalar(
                &mut d,
                &format!("{job_unit}/backlog"),
                world.values.get(&format!("{job_unit}/backlog")).cloned(),
            );
        }
        add_listing(&mut d, &world.listing);
        scope_units.push(job_unit);
    } else {
        add_listing(&mut d, &world.listing);
        let candidates = world.candidates();
        for u in &candidates {
            let status = world.states.get(u).cloned().unwrap_or_default();
            add_scalar(&mut d, &format!("{u}/state"), Some(state_bytes(&status)));
        }
        for u in &candidates {
            if world.states.get(u).map(String::as_str) == Some("ACTIVE") {
                add_scalar(
                    &mut d,
                    &format!("{u}/backlog"),
                    world.values.get(&format!("{u}/backlog")).cloned(),
                );
            }
        }
        scope_units = candidates
            .into_iter()
            .filter(|u| job.all || world.states.get(u).map(String::as_str) == Some("ACTIVE"))
            .collect();
    }
    scope_units.sort();
    if job.fanout && !known_type(job) {
        scope_units.clear();
    }
    let mut keys = Vec::new();
    let mut values = Vec::new();
    for unit in &scope_units {
        for (_, full) in artifacts_for(unit, &world.listing) {
            keys.push(key(&full));
            values.push(world.value(&full));
        }
    }
    if !keys.is_empty() {
        d.add(Ask::Group {
            keys,
            answer: GroupAnswer::Keys(values),
        });
    }
    d
}

fn wire_for(job: &Search, world: &World) -> String {
    let data = ready(job, world);
    planned(decide_search(job, &data));
    match answer(job, &data) {
        Answer::Searched { wire, failure } => {
            assert!(failure.is_none(), "no failure answer expected");
            text(&wire.expect("the wire"))
        }
        other => panic!("expected the searched answer, got {other:?}"),
    }
}

fn assert_order(wire: &str, needles: &[&str]) {
    let mut at = 0;
    for needle in needles {
        let Some(found) = wire[at..].find(needle) else {
            panic!("missing {needle:?} in order in {wire}");
        };
        at += found + needle.len();
    }
}

fn backlog_full() -> Vec<u8> {
    "# a needle comment never matches\na preamble needle line\n@task t-one\n  STATUS: TODO\n  OBJECTIVE: \"a needle objective the common the çalışma a\\b path\"\n  DESCRIPTION ::\n    a needle line\n"
        .as_bytes()
        .to_vec()
}

fn knowledge_full() -> Vec<u8> {
    "@finding LEGACY_CANON\n  SUMMARY ::\n    a legacy needle summary\n@finding SEARCH_V2\n  SUMMARY ::\n    a successor needle v2\n"
        .as_bytes()
        .to_vec()
}

fn journal_full() -> Vec<u8> {
    "@anchor A1 1999-12-01\n\n@entry 2026-12-12-entry-slug\n  ANCHOR: A1\n  WHAT: \"a needle journal entry\"\n  THREAD: none\n"
        .as_bytes()
        .to_vec()
}

const FULL_LISTING: &[&str] = &[
    "u-a/state",
    "u-a/backlog",
    "u-a/knowledge",
    "u-a/journal",
    "u-a/lanes/z-lane/report",
    "u-a/lanes/a-lane/journal",
    "u-a/lanes/z-lane/recipe",
    "u-a/lanes/a-lane/recipe",
    "u-a/lanes/z-lane/journal",
    "u-a/lanes/a-lane/report",
];

fn full_world() -> World {
    World::new(
        FULL_LISTING,
        &[(
            "u-a",
            "ACTIVE",
            vec![
                ("backlog", backlog_full()),
                ("knowledge", knowledge_full()),
                ("journal", journal_full()),
                ("lanes/z-lane/report", b"a z needle report\n".to_vec()),
                (
                    "lanes/a-lane/journal",
                    b"@entry 2026-12-12-a1\n  WHAT: \"an a lane needle\"\n  THREAD: none\n"
                        .to_vec(),
                ),
                (
                    "lanes/z-lane/recipe",
                    b"# a needle comment never matches\nGOAL: \"thread the needle z\"\n".to_vec(),
                ),
                (
                    "lanes/a-lane/recipe",
                    b"@task fake-task\nWHAT: \"a needle task line in recipe\"\n@finding FAKE_FINDING\nWHAT: \"a needle finding line in recipe\"\n"
                        .to_vec(),
                ),
                (
                    "lanes/z-lane/journal",
                    b"@entry 2026-12-12-z1\n  WHAT: \"a z lane needle\"\n  THREAD: none\n"
                        .to_vec(),
                ),
                (
                    "lanes/a-lane/report",
                    b"a plain needle report line\n@entry 2026-12-12-ar\nWHAT: \"a needle after report head\"\nWHAT: \"  a needle quoted  \"\nWHAT: \"a needle with cr\rinside\"\n"
                        .to_vec(),
                ),
            ],
        )],
    )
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
fn the_decision_reuses_the_scope_listing_and_asks_one_batched_group_in_listing_order() {
    let job = search("needle");
    let mut d = Data::new();
    assert_eq!(
        lacked(decide_search(&job, &d)),
        Lacked::Prefix {
            prefix: Key::new(Vec::new())
        }
    );
    let listing: Vec<String> = ["u-a/state", "u-a/journal", "u-b/state", "u-a/backlog"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    add_listing(&mut d, &listing);
    assert_eq!(
        lacked(decide_search(&job, &d)),
        Lacked::Group {
            keys: vec![key("u-a/state")]
        }
    );
    add_scalar(&mut d, "u-a/state", Some(state_bytes("ACTIVE")));
    assert_eq!(
        lacked(decide_search(&job, &d)),
        Lacked::Group {
            keys: vec![key("u-b/state")]
        }
    );
    add_scalar(&mut d, "u-b/state", Some(state_bytes("CLOSED")));
    assert_eq!(
        lacked(decide_search(&job, &d)),
        Lacked::Group {
            keys: vec![key("u-a/backlog")]
        }
    );
    add_scalar(&mut d, "u-a/backlog", None);
    assert_eq!(
        lacked(decide_search(&job, &d)),
        Lacked::Group {
            keys: vec![key("u-a/state"), key("u-a/journal"), key("u-a/backlog"),]
        },
        "one group of the active scope unit's keys in the listing's order"
    );
    d.add(Ask::Group {
        keys: vec![key("u-a/state"), key("u-a/journal"), key("u-a/backlog")],
        answer: GroupAnswer::Keys(vec![
            Some(state_bytes("ACTIVE")),
            None,
            Some(backlog_full()),
        ]),
    });
    let plan = planned(decide_search(&job, &d));
    assert!(plan.writes.is_empty());
    assert_eq!(plan.upkeep, None);
    assert_eq!(plan.hooks, Vec::new());
    assert!(
        !d.asks().iter().any(|a| matches!(
            a,
            Ask::Prefix { prefix, .. } if prefix.as_bytes() == b"u-a/"
        )),
        "no per-unit prefix listing is asked"
    );
    assert_eq!(
        d.asks()
            .iter()
            .filter(|a| matches!(a, Ask::Prefix { .. }))
            .count(),
        1,
        "the scope's one namespace listing is reused, never asked twice"
    );
}

// SEARCH-MODE-UNIT [the-record-r13]
#[test]
fn a_named_unit_asks_one_empty_prefix_listing_then_the_batched_group() {
    let mut job = search("needle");
    job.unit = b"u-b".to_vec();
    let mut d = Data::new();
    assert_eq!(
        lacked(decide_search(&job, &d)),
        Lacked::Group {
            keys: vec![key("u-b/state")]
        }
    );
    add_scalar(&mut d, "u-b/state", Some(state_bytes("CLOSED")));
    assert_eq!(
        lacked(decide_search(&job, &d)),
        Lacked::Prefix {
            prefix: Key::new(Vec::new())
        },
        "the named scope never listed the namespace, so one empty prefix listing is asked"
    );
    let listing: Vec<String> = ["u-b/state", "u-b/backlog"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    add_listing(&mut d, &listing);
    assert_eq!(
        lacked(decide_search(&job, &d)),
        Lacked::Group {
            keys: vec![key("u-b/state"), key("u-b/backlog")]
        }
    );
    d.add(Ask::Group {
        keys: vec![key("u-b/state"), key("u-b/backlog")],
        answer: GroupAnswer::Keys(vec![
            Some(state_bytes("CLOSED")),
            Some(b"@task b1\n  STATUS: TODO\n  OBJECTIVE: \"a needle\"\n".to_vec()),
        ]),
    });
    planned(decide_search(&job, &d));
}

// X-m-CASE-TWIN [the-record-r13]
// X-m-MISSING-UNIT [the-record-r13]
#[test]
fn a_missing_named_unit_refuses_unit_not_found_before_any_unreadable_part() {
    let mut job = search("needle");
    job.unit = b"u-none".to_vec();
    let mut d = Data::new();
    assert_eq!(
        lacked(decide_search(&job, &d)),
        Lacked::Group {
            keys: vec![key("u-none/state")]
        }
    );
    add_scalar(&mut d, "u-none/state", None);
    assert_eq!(
        lacked(decide_search(&job, &d)),
        Lacked::Prefix {
            prefix: Key::new(Vec::new())
        }
    );
    let listing: Vec<String> = vec!["u-none/backlog".to_string()];
    add_listing(&mut d, &listing);
    let r = refused(decide_search(&job, &d));
    assert_eq!(r.function, Function::SearchQuery);
    assert_eq!(r.code, ERR_ENTITY_NOT_FOUND);
    assert_eq!(
        r.kind,
        RefusalKind::UnitNotFound {
            unit: b"u-none".to_vec()
        }
    );
    assert!(
        !d.asks()
            .iter()
            .any(|a| matches!(a, Ask::Group { keys, .. } if keys.len() == 1 && keys[0] == key("u-none/backlog"))),
        "the unreadable backlog is never read after the state is known gone"
    );
}

#[test]
fn a_failed_document_group_refuses_as_search_query_get_with_the_storage_line() {
    let mut job = search("needle");
    job.unit = b"u-b".to_vec();
    let mut d = Data::new();
    add_scalar(&mut d, "u-b/state", Some(state_bytes("CLOSED")));
    let listing: Vec<String> = ["u-b/state", "u-b/backlog"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    add_listing(&mut d, &listing);
    let line =
        b"store.get: error: cannot read key 'u-b/backlog' in namespace 'unit' (ERR_STORAGE_READ)\n"
            .to_vec();
    d.add(Ask::Group {
        keys: vec![key("u-b/state"), key("u-b/backlog")],
        answer: GroupAnswer::Failed(ctx_core::contract::ReadFailed {
            code: 2,
            line: line.clone(),
        }),
    });
    let r = refused(decide_search(&job, &d));
    assert_eq!(r.function, Function::SearchQuery);
    assert_eq!(r.code, ERR_STORAGE_READ);
    assert_eq!(
        r.kind,
        RefusalKind::ReadFailed {
            call: ReadCall::Get,
            code: 2,
            line,
        }
    );
}

// X-m-SCOPE [the-record-r13]
#[test]
fn scope_failures_stay_session_active_and_named_listing_failures_search_query() {
    let job = search("needle");
    let mut d = Data::new();
    d.add(Ask::Prefix {
        prefix: Key::new(Vec::new()),
        answer: ListAnswer::Failed(ctx_core::contract::ReadFailed {
            code: 2,
            line: b"store.list: error: cannot read the key listing (ERR_STORAGE_READ)\n".to_vec(),
        }),
    });
    let r = refused(decide_search(&job, &d));
    assert_eq!(r.function, Function::SessionActive);
    assert!(matches!(
        r.kind,
        RefusalKind::ReadFailed {
            call: ReadCall::List,
            ..
        }
    ));

    let mut job = search("needle");
    job.unit = b"u-b".to_vec();
    let mut d = Data::new();
    add_scalar(&mut d, "u-b/state", Some(state_bytes("CLOSED")));
    let line = b"store.list: error: cannot read the key listing (ERR_STORAGE_READ)\n".to_vec();
    d.add(Ask::Prefix {
        prefix: Key::new(Vec::new()),
        answer: ListAnswer::Failed(ctx_core::contract::ReadFailed {
            code: 2,
            line: line.clone(),
        }),
    });
    let r = refused(decide_search(&job, &d));
    assert_eq!(r.function, Function::SearchQuery);
    assert_eq!(r.code, ERR_STORAGE_READ);
    assert_eq!(
        r.kind,
        RefusalKind::ReadFailed {
            call: ReadCall::List,
            code: 2,
            line,
        }
    );
}

#[test]
fn an_unreadable_active_state_stays_the_session_active_label() {
    let job = search("needle");
    let mut d = Data::new();
    let listing: Vec<String> = vec!["u-a/state".to_string()];
    add_listing(&mut d, &listing);
    let line =
        b"store.get: error: cannot read key 'u-a/state' in namespace 'unit' (ERR_STORAGE_READ)\n"
            .to_vec();
    d.add(Ask::Group {
        keys: vec![key("u-a/state")],
        answer: GroupAnswer::Failed(ctx_core::contract::ReadFailed { code: 2, line }),
    });
    let r = refused(decide_search(&job, &d));
    assert_eq!(r.function, Function::SessionActive);
    assert!(matches!(
        r.kind,
        RefusalKind::ReadFailed {
            call: ReadCall::Get,
            ..
        }
    ));
}

#[test]
fn mode_malformed_and_blank_query_refusals_keep_todays_order_and_write_nothing() {
    let mut fuzzy = search("needle");
    fuzzy.mode = b"Fuzzy".to_vec();
    let d = Data::new();
    let r = refused(decide_search(&fuzzy, &d));
    assert_eq!(r.function, Function::SearchQuery);
    assert_eq!(
        r.kind,
        RefusalKind::SearchModeUnsupported {
            mode: b"Fuzzy".to_vec()
        }
    );
    assert!(d.asks().is_empty(), "the mode refuses before any read");

    let mut bad = search("needle");
    bad.unit = b"bad unit".to_vec();
    let d = Data::new();
    let r = refused(decide_search(&bad, &d));
    assert_eq!(r.function, Function::SearchQuery);
    assert_eq!(
        r.kind,
        RefusalKind::MalformedUnit {
            unit: b"bad unit".to_vec()
        }
    );
    assert!(d.asks().is_empty(), "the unit refuses before any read");

    let blank = search(" \t\r\n");
    let mut d = Data::new();
    let listing: Vec<String> = ["u-a/state", "u-a/backlog"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    add_listing(&mut d, &listing);
    add_scalar(&mut d, "u-a/state", Some(state_bytes("ACTIVE")));
    add_scalar(&mut d, "u-a/backlog", None);
    assert_eq!(
        lacked(decide_search(&blank, &d)),
        Lacked::Group {
            keys: vec![key("u-a/state"), key("u-a/backlog")]
        },
        "the query is checked after the document reads"
    );
    d.add(Ask::Group {
        keys: vec![key("u-a/state"), key("u-a/backlog")],
        answer: GroupAnswer::Keys(vec![Some(state_bytes("ACTIVE")), None]),
    });
    let r = refused(decide_search(&blank, &d));
    assert_eq!(r.function, Function::SearchQuery);
    assert_eq!(r.kind, RefusalKind::SearchQueryEmpty);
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
// X-m-TYPE [the-record-r13]
#[test]
fn the_answer_is_the_exact_wire_rows_over_real_artifacts_and_lane_order() {
    let listing = [
        "u-a/state",
        "u-a/backlog",
        "u-a/knowledge",
        "u-a/journal",
        "u-a/lanes/l/recipe",
        "u-a/lanes/l/journal",
        "u-a/lanes/l/report",
    ];
    let world = World::new(
        &listing,
        &[(
            "u-a",
            "ACTIVE",
            vec![
                (
                    "backlog",
                    b"a needle preamble\n@task t1\n  STATUS: TODO\n  OBJECTIVE: \"a needle task\"\n"
                        .to_vec(),
                ),
                (
                    "knowledge",
                    b"@finding F1\n  SUMMARY ::\n    a needle finding\n".to_vec(),
                ),
                (
                    "journal",
                    b"@anchor A1 1999-12-01\n@entry 2026-12-12-e1\n  WHAT: \"a needle entry\"\n  THREAD: none\n"
                        .to_vec(),
                ),
                (
                    "lanes/l/recipe",
                    b"GOAL: \"a needle recipe\"\n".to_vec(),
                ),
                (
                    "lanes/l/journal",
                    b"@entry 2026-12-12-l1\n  WHAT: \"a needle lane entry\"\n  THREAD: none\n"
                        .to_vec(),
                ),
                ("lanes/l/report", b"a needle report\n".to_vec()),
            ],
        )],
    );
    let job = search("needle");
    let wire = wire_for(&job, &world);
    assert_eq!(
        wire,
        concat!(
            "{\"query\":\"needle\",\"mode\":\"exact\",\"total\":7,\"rows\":[",
            "{\"module\":\"unit\",\"container\":\"u-a/backlog\",\"type\":\"session\",\"id\":\"u-a\",\"snippet\":\"a needle preamble\",\"read\":\"ctx unit load u-a\"},",
            "{\"module\":\"unit\",\"container\":\"u-a/backlog\",\"type\":\"task\",\"id\":\"t1\",\"address\":\"unit#u-a/task/t1\",\"snippet\":\"a needle task\",\"read\":\"ctx unit get u-a/task/t1\"},",
            "{\"module\":\"unit\",\"container\":\"u-a/knowledge\",\"type\":\"finding\",\"id\":\"F1\",\"address\":\"unit#u-a/finding/F1\",\"snippet\":\"a needle finding\",\"read\":\"ctx unit get u-a/finding/F1\"},",
            "{\"module\":\"unit\",\"container\":\"u-a/journal\",\"type\":\"entry\",\"id\":\"2026-12-12-e1\",\"address\":\"unit#u-a/entry/2026-12-12-e1\",\"snippet\":\"a needle entry\",\"read\":\"ctx unit get u-a/entry/2026-12-12-e1\"},",
            "{\"module\":\"unit\",\"container\":\"u-a/lane/l/recipe\",\"type\":\"lane\",\"id\":\"l/recipe\",\"address\":\"unit#u-a/lane/l/recipe\",\"snippet\":\"a needle recipe\",\"read\":\"ctx unit get u-a/lane/l/recipe\"},",
            "{\"module\":\"unit\",\"container\":\"u-a/lane/l/journal\",\"type\":\"lane_entry\",\"id\":\"l/journal/2026-12-12-l1\",\"address\":\"unit#u-a/lane/l/journal/2026-12-12-l1\",\"snippet\":\"a needle lane entry\",\"read\":\"ctx unit get u-a/lane/l/journal/2026-12-12-l1\"},",
            "{\"module\":\"unit\",\"container\":\"u-a/lane/l/report\",\"type\":\"lane\",\"id\":\"l/report\",\"address\":\"unit#u-a/lane/l/report\",\"snippet\":\"a needle report\",\"read\":\"ctx unit get u-a/lane/l/report\"}",
            "]}"
        )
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
// X-m-TYPE [the-record-r13]
// X-m-STATE [the-record-r13]
// X-m-ZERO-HITS [the-record-r13]
#[test]
fn the_query_classes_match_by_the_one_exact_rule_across_the_record() {
    let world = full_world();
    let wire = wire_for(&search("needle"), &world);
    assert!(wire.contains("\"total\":13,"), "{wire}");
    assert_eq!(wire.matches("\"snippet\":").count(), 13, "{wire}");
    assert_order(
        &wire,
        &[
            "a preamble needle line",
            "a needle objective the common the çalışma a\\\\b path",
            "a legacy needle summary",
            "a successor needle v2",
            "a needle journal entry",
            "thread the needle z",
            "a z lane needle",
            "a z needle report",
            "a needle task line in recipe",
            "a needle finding line in recipe",
            "an a lane needle",
            "a plain needle report line",
            "a needle after report head",
        ],
    );

    let the = wire_for(&search("the"), &world);
    assert!(the.contains("\"total\":2,"), "{the}");
    assert!(the.contains("\"id\":\"t-one\""), "{the}");
    assert!(the.matches("\"id\":\"t-one\"").count() == 1, "{the}");
    assert!(
        the.contains("\"snippet\":\"a needle objective the common the çalışma a\\\\b path\""),
        "{the}"
    );
    assert!(the.contains("\"snippet\":\"thread the needle z\""), "{the}");

    for (query, snippet) in [
        (
            "çalışma",
            "a needle objective the common the çalışma a\\\\b path",
        ),
        (
            "a\\b",
            "a needle objective the common the çalışma a\\\\b path",
        ),
        ("LEGACY_CANON", "@finding LEGACY_CANON"),
        ("SEARCH_V2", "@finding SEARCH_V2"),
        ("entry-slug", "@entry 2026-12-12-entry-slug"),
        ("t-one", "@task t-one"),
        ("STATUS", "TODO"),
        ("1999-12-01", "@anchor A1 1999-12-01"),
        ("quoted", "a needle quoted"),
    ] {
        let wire = wire_for(&search(query), &world);
        assert!(wire.contains("\"total\":1,"), "{query}: {wire}");
        assert!(
            wire.contains(&format!("\"snippet\":\"{snippet}\"")),
            "{query}: {wire}"
        );
    }
    let wire = wire_for(&search("with cr"), &world);
    assert!(wire.contains("\"total\":1,"), "{wire}");
    assert!(
        wire.contains("\"snippet\":\"a needle with cr\\rinside\""),
        "{wire}"
    );
    let wire = wire_for(&search("a needle after report head"), &world);
    assert!(wire.contains("\"total\":1,"), "{wire}");
    assert!(wire.contains("\"type\":\"lane_entry\""), "{wire}");
    assert!(
        wire.contains("\"id\":\"a-lane/journal/2026-12-12-ar\""),
        "{wire}"
    );
    assert!(
        wire.contains("\"container\":\"u-a/lane/a-lane/report\""),
        "{wire}"
    );

    let zero = wire_for(&search("zero"), &world);
    assert_eq!(
        zero,
        "{\"query\":\"zero\",\"mode\":\"exact\",\"total\":0,\"rows\":[]}"
    );
    let comment = wire_for(&search("comment never matches"), &world);
    assert!(comment.contains("\"total\":0,"), "{comment}");
    let state = wire_for(&search("current_anchor"), &world);
    assert!(state.contains("\"total\":0,"), "{state}");

    let lower = wire_for(&search("needle"), &world);
    let upper = wire_for(&search("NEEDLE"), &world);
    assert_eq!(
        upper.replace("\"query\":\"NEEDLE\"", "\"query\":\"needle\""),
        lower,
        "case folding matches the same rows"
    );
}

// X-m-TYPE [the-record-r13]
// X-m-LIMIT [the-record-r13]
#[test]
fn the_entity_filter_and_limit_narrow_the_shown_rows_never_the_total() {
    let world = full_world();
    let mut job = search("needle");
    job.etype = b"finding".to_vec();
    job.limit = b"1".to_vec();
    let wire = wire_for(&job, &world);
    assert!(wire.contains("\"total\":3,"), "{wire}");
    assert_eq!(wire.matches("\"snippet\":").count(), 1, "{wire}");
    assert!(wire.contains("\"id\":\"LEGACY_CANON\""), "{wire}");
    assert!(!wire.contains("SEARCH_V2"), "{wire}");
    assert!(!wire.contains("FAKE_FINDING"), "{wire}");

    let mut job = search("needle");
    job.etype = b"task".to_vec();
    let wire = wire_for(&job, &world);
    assert!(wire.contains("\"total\":2,"), "{wire}");
    assert!(wire.contains("\"id\":\"t-one\""), "{wire}");
    assert!(wire.contains("\"id\":\"fake-task\""), "{wire}");

    let mut job = search("needle");
    job.etype = b"lane_entry".to_vec();
    let wire = wire_for(&job, &world);
    assert!(wire.contains("\"total\":3,"), "{wire}");
    assert!(wire.contains("z-lane/journal/2026-12-12-z1"), "{wire}");
    assert!(wire.contains("a-lane/journal/2026-12-12-a1"), "{wire}");
    assert!(wire.contains("a-lane/journal/2026-12-12-ar"), "{wire}");

    let mut job = search("needle");
    job.etype = b"session".to_vec();
    let wire = wire_for(&job, &world);
    assert!(wire.contains("\"total\":1,"), "{wire}");
    assert!(wire.contains("\"read\":\"ctx unit load u-a\""), "{wire}");
    assert!(!wire.contains("\"address\""), "{wire}");
}

// X-m-FANOUT [the-record-r13]
#[test]
fn fan_out_drops_lane_entries_and_sessions_and_unknown_type_answers_zero_rows() {
    let world = full_world();
    let mut job = search("needle");
    job.fanout = true;
    job.etype = b"all".to_vec();
    let wire = wire_for(&job, &world);
    assert!(wire.contains("\"total\":9,"), "{wire}");
    assert!(!wire.contains("\"type\":\"lane_entry\""), "{wire}");
    assert!(!wire.contains("\"type\":\"session\""), "{wire}");
    assert!(wire.contains("\"type\":\"task\""), "{wire}");
    assert!(wire.contains("\"type\":\"lane\""), "{wire}");

    let mut job = search("needle");
    job.fanout = true;
    job.etype = b"doc".to_vec();
    let wire = wire_for(&job, &world);
    assert_eq!(
        wire,
        "{\"query\":\"needle\",\"mode\":\"exact\",\"total\":0,\"rows\":[]}"
    );

    let mut job = search("needle");
    job.fanout = true;
    job.etype = b"lane_entry".to_vec();
    let wire = wire_for(&job, &world);
    assert_eq!(
        wire,
        "{\"query\":\"needle\",\"mode\":\"exact\",\"total\":0,\"rows\":[]}"
    );
}

// X-m-SCOPE [the-record-r13]
// X-m-LIMIT [the-record-r13]
#[test]
fn all_widens_to_a_closed_unit_and_its_row_carries_the_closed_label_once() {
    let listing = ["u-a/state", "u-a/backlog", "u-b/state", "u-b/backlog"];
    let world = World::new(
        &listing,
        &[
            (
                "u-a",
                "ACTIVE",
                vec![(
                    "backlog",
                    b"@task a1\n  STATUS: TODO\n  OBJECTIVE: \"a needle active\"\n".to_vec(),
                )],
            ),
            (
                "u-b",
                "CLOSED",
                vec![(
                    "backlog",
                    b"@task b1\n  STATUS: TODO\n  OBJECTIVE: \"a needle closed\"\n".to_vec(),
                )],
            ),
        ],
    );
    let default_wire = wire_for(&search("needle"), &world);
    assert!(default_wire.contains("\"id\":\"a1\""), "{default_wire}");
    assert!(!default_wire.contains("b1"), "{default_wire}");

    let mut all = search("needle");
    all.all = true;
    let wire = wire_for(&all, &world);
    assert!(wire.contains("\"id\":\"a1\""), "{wire}");
    assert!(wire.contains("\"id\":\"b1\""), "{wire}");
    assert_eq!(wire.matches("\"label\":\"closed\"").count(), 1, "{wire}");

    let mut named = search("needle");
    named.unit = b"u-b".to_vec();
    let wire = wire_for(&named, &world);
    assert!(wire.contains("\"id\":\"b1\""), "{wire}");
    assert!(wire.contains("\"label\":\"closed\""), "{wire}");
    assert!(!wire.contains("a1"), "{wire}");
}

// X-m-STATE [the-record-r13]
#[test]
fn absent_artifacts_are_skipped_and_crlf_legacy_values_render_canonical() {
    let listing = [
        "u-a/state",
        "u-a/backlog",
        "u-a/knowledge",
        "u-a/lanes/l/report",
    ];
    let world = World::new(
        &listing,
        &[(
            "u-a",
            "ACTIVE",
            vec![
                (
                    "backlog",
                    b"@task t-crlf\r\n  STATUS: TODO\r\n  OBJECTIVE: \"a crlf needle\"\r\n"
                        .to_vec(),
                ),
                ("lanes/l/report", b"a crlf needle line\r\n".to_vec()),
            ],
        )],
    );
    let wire = wire_for(&search("crlf needle"), &world);
    assert!(wire.contains("\"total\":2,"), "{wire}");
    assert!(wire.contains("\"snippet\":\"a crlf needle\""), "{wire}");
    assert!(
        wire.contains("\"snippet\":\"a crlf needle line\""),
        "{wire}"
    );
    assert!(!wire.contains("\\r"), "{wire}");
}

#[test]
fn the_answer_carries_no_failure_and_an_unlanded_landing_answers_nothing() {
    let world = full_world();
    let job = search("needle");
    let data = ready(&job, &world);
    let unlanded = Landing {
        writes: ctx_core::contract::Landed::NotAtAll {
            refusal: Refusal::new(
                Function::SearchQuery,
                ERR_INVALID_ARGUMENT,
                RefusalKind::UnitNotFound {
                    unit: b"u-a".to_vec(),
                },
            ),
        },
        upkeep: None,
        notice: None,
    };
    assert!(answer_search(&job, &data, &Plan::read(), &unlanded).is_none());
    planned(decide_search(&job, &data));
    match answer(&job, &data) {
        Answer::Searched { wire, failure } => {
            assert!(failure.is_none());
            assert!(wire.is_some());
        }
        other => panic!("expected the searched answer, got {other:?}"),
    }
}

// X-m-STATE [the-record-r13]
#[test]
fn an_anchor_line_after_a_task_or_entry_in_the_same_section_resets_attribution_to_a_session_row() {
    let listing = ["u-a/state", "u-a/backlog", "u-a/journal"];
    let world = World::new(
        &listing,
        &[(
            "u-a",
            "ACTIVE",
            vec![
                (
                    "backlog",
                    concat!(
                        "@task t-before\n",
                        "  STATUS: TODO\n",
                        "  OBJECTIVE: \"a needle before the task anchor\"\n",
                        "@anchor A2 2026-12-31\n",
                        "  WHAT: \"a needle after the task anchor\"\n",
                        "# a needle comment never matches\n",
                        "@task t-after\n",
                        "  STATUS: TODO\n",
                        "  OBJECTIVE: \"a needle after the second task\"\n",
                    )
                    .as_bytes()
                    .to_vec(),
                ),
                (
                    "journal",
                    concat!(
                        "@entry 2026-12-12-e-before\n",
                        "  WHAT: \"a needle before the entry anchor\"\n",
                        "  THREAD: none\n",
                        "@anchor A2 2026-12-31\n",
                        "  WHAT: \"a needle after the entry anchor\"\n",
                        "@entry 2026-12-12-e-after\n",
                        "  WHAT: \"a needle after the second entry\"\n",
                        "  THREAD: none\n",
                    )
                    .as_bytes()
                    .to_vec(),
                ),
            ],
        )],
    );
    let wire = wire_for(&search("needle"), &world);
    assert_eq!(
        wire,
        concat!(
            "{\"query\":\"needle\",\"mode\":\"exact\",\"total\":6,\"rows\":[",
            "{\"module\":\"unit\",\"container\":\"u-a/backlog\",\"type\":\"task\",\"id\":\"t-before\",\"address\":\"unit#u-a/task/t-before\",\"snippet\":\"a needle before the task anchor\",\"read\":\"ctx unit get u-a/task/t-before\"},",
            "{\"module\":\"unit\",\"container\":\"u-a/backlog\",\"type\":\"session\",\"id\":\"u-a\",\"snippet\":\"a needle after the task anchor\",\"read\":\"ctx unit load u-a\"},",
            "{\"module\":\"unit\",\"container\":\"u-a/backlog\",\"type\":\"task\",\"id\":\"t-after\",\"address\":\"unit#u-a/task/t-after\",\"snippet\":\"a needle after the second task\",\"read\":\"ctx unit get u-a/task/t-after\"},",
            "{\"module\":\"unit\",\"container\":\"u-a/journal\",\"type\":\"entry\",\"id\":\"2026-12-12-e-before\",\"address\":\"unit#u-a/entry/2026-12-12-e-before\",\"snippet\":\"a needle before the entry anchor\",\"read\":\"ctx unit get u-a/entry/2026-12-12-e-before\"},",
            "{\"module\":\"unit\",\"container\":\"u-a/journal\",\"type\":\"session\",\"id\":\"u-a\",\"snippet\":\"a needle after the entry anchor\",\"read\":\"ctx unit load u-a\"},",
            "{\"module\":\"unit\",\"container\":\"u-a/journal\",\"type\":\"entry\",\"id\":\"2026-12-12-e-after\",\"address\":\"unit#u-a/entry/2026-12-12-e-after\",\"snippet\":\"a needle after the second entry\",\"read\":\"ctx unit get u-a/entry/2026-12-12-e-after\"}",
            "]}"
        )
    );
    let anchor = wire_for(&search("2026-12-31"), &world);
    assert_eq!(
        anchor,
        concat!(
            "{\"query\":\"2026-12-31\",\"mode\":\"exact\",\"total\":2,\"rows\":[",
            "{\"module\":\"unit\",\"container\":\"u-a/backlog\",\"type\":\"session\",\"id\":\"u-a\",\"snippet\":\"@anchor A2 2026-12-31\",\"read\":\"ctx unit load u-a\"},",
            "{\"module\":\"unit\",\"container\":\"u-a/journal\",\"type\":\"session\",\"id\":\"u-a\",\"snippet\":\"@anchor A2 2026-12-31\",\"read\":\"ctx unit load u-a\"}",
            "]}"
        )
    );
    let comment = wire_for(&search("comment never matches"), &world);
    assert_eq!(
        comment,
        "{\"query\":\"comment never matches\",\"mode\":\"exact\",\"total\":0,\"rows\":[]}"
    );
}
