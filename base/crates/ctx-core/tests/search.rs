//! ctx unit search called with data: the scope from the active listing, one module search per
//! unit in the listing's sorted order, and today's merged rows or the first child's failure. A
//! fixed namespace of two units, no storage and no process.

#![cfg(test)]

use ctx_core::contract::{
    Answer, Ask, Data, Decision, Function, GroupAnswer, Key, Lacked, Landing, ListAnswer, Plan,
    ReadFailed, SearchLine,
};
use ctx_core::job::{Caller, Mode, Search};
use ctx_core::search::{answer_search, decide_search};

fn state(status: &str) -> Vec<u8> {
    format!("status: {status}\ncurrent_anchor: A1\nobjective: \"a unit\"\nrepos: []\n").into_bytes()
}

fn key(unit: &str, part: &str) -> Key {
    Key::new(format!("{unit}/{part}").into_bytes())
}

fn prefix(data: &mut Data, keys: &[&str]) {
    data.add(Ask::Prefix {
        prefix: Key::new(Vec::new()),
        answer: ListAnswer::Keys(keys.iter().map(|k| k.as_bytes().to_vec()).collect()),
    });
}

fn one(data: &mut Data, key: Key, value: Option<Vec<u8>>) {
    data.add(Ask::Group {
        keys: vec![key],
        answer: GroupAnswer::Keys(vec![value]),
    });
}

fn search(query: &str) -> Search {
    Search {
        caller: Caller::default(),
        query: query.as_bytes().to_vec(),
        unit: Vec::new(),
        all: false,
        etype: b"task".to_vec(),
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

fn lines(index: usize, ty: &str, id: &str, sec: &str, snip: &str) -> Vec<SearchLine> {
    [
        ("entity_type", ty),
        ("entity_id", id),
        ("section", sec),
        ("snippet", snip),
    ]
    .into_iter()
    .map(|(f, v)| SearchLine {
        index,
        field: f.as_bytes().to_vec(),
        value: v.as_bytes().to_vec(),
    })
    .collect()
}

/// The listing and both units' states, the active unit's backlog, then one module answer each.
fn ready(job: &Search) -> Data {
    ready_lines(job, lines(1, "task", "u-a-task", "backlog", "the needle"))
}

/// The same round with the active unit's module answer given whole.
fn ready_lines(job: &Search, ua: Vec<SearchLine>) -> Data {
    let mut d = Data::new();
    assert_eq!(
        lacked(decide_search(job, &d)),
        Lacked::Prefix {
            prefix: Key::new(Vec::new())
        }
    );
    prefix(&mut d, &["u-a/state", "u-b/state"]);
    for (u, st) in [("u-a", "ACTIVE"), ("u-b", "CLOSED")] {
        assert_eq!(
            lacked(decide_search(job, &d)),
            Lacked::Group {
                keys: vec![key(u, "state")]
            }
        );
        one(&mut d, key(u, "state"), Some(state(st)));
    }
    assert_eq!(
        lacked(decide_search(job, &d)),
        Lacked::Group {
            keys: vec![key("u-a", "backlog")]
        }
    );
    one(&mut d, key("u-a", "backlog"), None);
    assert_eq!(
        lacked(decide_search(job, &d)),
        Lacked::OwnerSearch {
            owner: b"unit".to_vec(),
            unit: b"u-a".to_vec(),
            mode: b"exact".to_vec(),
            query: job.query.clone(),
        }
    );
    d.add(Ask::OwnerSearch {
        unit: b"u-a".to_vec(),
        answer: Ok(ua),
    });
    d
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).to_string()
}

fn answer(job: &Search, data: &Data) -> Answer {
    answer_search(job, data, &Plan::read(), &Landing::all()).expect("the search answers")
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
fn the_search_asks_the_listing_then_the_scope_then_one_module_search_in_unit_order() {
    let job = search("needle");
    let data = ready(&job);
    planned(decide_search(&job, &data));
    assert_eq!(Mode::Read, ctx_core::job::Job::Search(job.clone()).mode());
    assert_eq!(Function::Search.name(), b"search");
    assert_eq!(
        text(&answer(&job, &data).wire()),
        "{\"query\":\"needle\",\"mode\":\"exact\",\"total\":1,\"rows\":[{\"module\":\"unit\",\"container\":\"u-a/backlog\",\"type\":\"task\",\"id\":\"u-a-task\",\"address\":\"unit#u-a/task/u-a-task\",\"snippet\":\"the needle\",\"read\":\"ctx unit get u-a/task/u-a-task\"}]}"
    );
}

// X-m-SCOPE [the-record-r13]
#[test]
fn all_widens_to_the_closed_unit_and_its_row_carries_the_closed_label() {
    let mut job = search("needle");
    job.all = true;
    let mut d = ready(&job);
    d.add(Ask::OwnerSearch {
        unit: b"u-b".to_vec(),
        answer: Ok(lines(1, "task", "u-b-task", "backlog", "the needle")),
    });
    planned(decide_search(&job, &d));
    let wire = text(&answer(&job, &d).wire());
    assert!(wire.contains("\"u-a-task\""), "{wire}");
    assert!(wire.contains("\"u-b-task\""), "{wire}");
    assert!(wire.contains("\"label\":\"closed\""), "{wire}");
}

// SEARCH-MODE-UNIT [the-record-r13]
#[test]
fn the_named_unit_is_searched_even_when_the_listing_lacks_it() {
    let mut job = search("needle");
    job.unit = b"u-none".to_vec();
    let mut d = Data::new();
    assert_eq!(
        lacked(decide_search(&job, &d)),
        Lacked::Group {
            keys: vec![key("u-none", "state")]
        }
    );
    one(&mut d, key("u-none", "state"), None);
    assert_eq!(
        lacked(decide_search(&job, &d)),
        Lacked::OwnerSearch {
            owner: b"unit".to_vec(),
            unit: b"u-none".to_vec(),
            mode: b"exact".to_vec(),
            query: b"needle".to_vec(),
        }
    );
    d.add(Ask::OwnerSearch {
        unit: b"u-none".to_vec(),
        answer: Ok(Vec::new()),
    });
    planned(decide_search(&job, &d));
    assert_eq!(
        text(&answer(&job, &d).wire()),
        "{\"query\":\"needle\",\"mode\":\"exact\",\"total\":0,\"rows\":[]}"
    );
}

#[test]
fn a_failed_child_stops_the_fan_out_and_the_answer_carries_its_line_and_code() {
    let job = search("needle");
    let d = ready(&job);
    // a second unit in scope fails: the failure answer carries it and no later unit is asked
    let mut job2 = job.clone();
    job2.all = true;
    let mut d2 = ready(&job2);
    d2.add(Ask::OwnerSearch {
        unit: b"u-b".to_vec(),
        answer: Err(ReadFailed {
            code: 1,
            line: b"search.query: error: unit 'u-b' not found (ERR_ENTITY_NOT_FOUND)\n".to_vec(),
        }),
    });
    planned(decide_search(&job2, &d2));
    match answer(&job2, &d2) {
        Answer::Searched { wire, failure } => {
            assert!(wire.is_none());
            let f = failure.expect("the failure");
            assert_eq!(f.code, 1);
            assert_eq!(
                f.line,
                b"search.query: error: unit 'u-b' not found (ERR_ENTITY_NOT_FOUND)\n".to_vec()
            );
        }
        other => panic!("expected the searched answer, got {other:?}"),
    }
    // the same job without a second unit is planned and answers
    planned(decide_search(&job, &d));
    assert!(matches!(
        answer(&job, &d),
        Answer::Searched { wire: Some(_), .. }
    ));
}

// X-m-FANOUT [the-record-r13]
#[test]
fn the_fan_out_s_unknown_type_asks_no_unit_and_answers_zero_rows() {
    let mut job = search("needle");
    job.fanout = true;
    job.etype = b"doc".to_vec();
    let mut d = Data::new();
    prefix(&mut d, &["u-a/state"]);
    one(&mut d, key("u-a", "state"), Some(state("ACTIVE")));
    one(&mut d, key("u-a", "backlog"), None);
    planned(decide_search(&job, &d));
    assert_eq!(
        text(&answer(&job, &d).wire()),
        "{\"query\":\"needle\",\"mode\":\"exact\",\"total\":0,\"rows\":[]}"
    );
}

// SEARCH-ID-BACKSLASH [the-record-r13]
// SEARCH-ID-COMMON [the-record-r13]
// SEARCH-ID-ENTRY-SLUG [the-record-r13]
// SEARCH-ID-FIELD [the-record-r13]
// SEARCH-ID-FINDING [the-record-r13]
// SEARCH-ID-RARE [the-record-r13]
// SEARCH-ID-SUCCESSOR [the-record-r13]
// SEARCH-ID-TASK-SLUG [the-record-r13]
// SEARCH-ID-ZERO [the-record-r13]
// X-m-LIMIT [the-record-r13]
#[test]
fn the_limit_applies_once_over_the_merged_rows_and_total_counts_every_one() {
    let mut job = search("needle");
    job.limit = b"1".to_vec();
    // a second matching section for u-a: both are counted, one shown
    let mut both = lines(1, "task", "u-a-task", "backlog", "the needle");
    both.extend(lines(
        2,
        "task",
        "u-a-second",
        "journal",
        "the needle again",
    ));
    let d = ready_lines(&job, both);
    planned(decide_search(&job, &d));
    let wire = text(&answer(&job, &d).wire());
    assert!(wire.contains("\"total\":2"), "{wire}");
    assert!(wire.contains("u-a-task"), "{wire}");
    assert!(!wire.contains("u-a-second"), "{wire}");
}

// X-m-TYPE [the-record-r13]
#[test]
fn the_exact_wire_rows_cover_entity_types_and_lane_artifacts() {
    let mut job = search("needle");
    job.etype = b"all".to_vec();
    let mut ua = lines(1, "task", "t1", "backlog", "a needle task");
    ua.extend(lines(2, "entry", "e1", "journal", "a needle entry"));
    ua.extend(lines(3, "finding", "F1", "knowledge", "a needle finding"));
    ua.extend(lines(4, "lane", "x-lane", "lane_recipe", "a needle recipe"));
    ua.extend(lines(5, "lane", "x-lane", "lane_report", "a needle report"));
    ua.extend(lines(
        6,
        "lane_entry",
        "x-lane/1999-12-31-l1",
        "lane_journal",
        "a needle lane entry",
    ));
    ua.extend(lines(7, "session", "u-a", "journal", "a needle anchor"));
    let d = ready_lines(&job, ua);
    planned(decide_search(&job, &d));
    assert_eq!(
        text(&answer(&job, &d).wire()),
        concat!(
            "{\"query\":\"needle\",\"mode\":\"exact\",\"total\":7,\"rows\":[",
            "{\"module\":\"unit\",\"container\":\"u-a/backlog\",\"type\":\"task\",\"id\":\"t1\",\"address\":\"unit#u-a/task/t1\",\"snippet\":\"a needle task\",\"read\":\"ctx unit get u-a/task/t1\"},",
            "{\"module\":\"unit\",\"container\":\"u-a/journal\",\"type\":\"entry\",\"id\":\"e1\",\"address\":\"unit#u-a/entry/e1\",\"snippet\":\"a needle entry\",\"read\":\"ctx unit get u-a/entry/e1\"},",
            "{\"module\":\"unit\",\"container\":\"u-a/knowledge\",\"type\":\"finding\",\"id\":\"F1\",\"address\":\"unit#u-a/finding/F1\",\"snippet\":\"a needle finding\",\"read\":\"ctx unit get u-a/finding/F1\"},",
            "{\"module\":\"unit\",\"container\":\"u-a/lane/x-lane/recipe\",\"type\":\"lane\",\"id\":\"x-lane/recipe\",\"address\":\"unit#u-a/lane/x-lane/recipe\",\"snippet\":\"a needle recipe\",\"read\":\"ctx unit get u-a/lane/x-lane/recipe\"},",
            "{\"module\":\"unit\",\"container\":\"u-a/lane/x-lane/report\",\"type\":\"lane\",\"id\":\"x-lane/report\",\"address\":\"unit#u-a/lane/x-lane/report\",\"snippet\":\"a needle report\",\"read\":\"ctx unit get u-a/lane/x-lane/report\"},",
            "{\"module\":\"unit\",\"container\":\"u-a/lane/x-lane/journal\",\"type\":\"lane_entry\",\"id\":\"x-lane/journal/1999-12-31-l1\",\"address\":\"unit#u-a/lane/x-lane/journal/1999-12-31-l1\",\"snippet\":\"a needle lane entry\",\"read\":\"ctx unit get u-a/lane/x-lane/journal/1999-12-31-l1\"},",
            "{\"module\":\"unit\",\"container\":\"u-a/journal\",\"type\":\"session\",\"id\":\"u-a\",\"snippet\":\"a needle anchor\",\"read\":\"ctx unit load u-a\"}",
            "]}"
        )
    );
}

// X-m-TYPE [the-record-r13]
#[test]
fn the_entity_type_filter_keeps_one_type_and_the_anchor_row_carries_no_address() {
    let mut job = search("needle");
    job.etype = b"finding".to_vec();
    let mut ua = lines(1, "task", "t1", "backlog", "a needle task");
    ua.extend(lines(2, "finding", "F1", "knowledge", "a needle finding"));
    let d = ready_lines(&job, ua);
    planned(decide_search(&job, &d));
    assert_eq!(
        text(&answer(&job, &d).wire()),
        "{\"query\":\"needle\",\"mode\":\"exact\",\"total\":1,\"rows\":[{\"module\":\"unit\",\"container\":\"u-a/knowledge\",\"type\":\"finding\",\"id\":\"F1\",\"address\":\"unit#u-a/finding/F1\",\"snippet\":\"a needle finding\",\"read\":\"ctx unit get u-a/finding/F1\"}]}"
    );

    let mut job = search("needle");
    job.etype = b"session".to_vec();
    let d = ready_lines(
        &job,
        lines(1, "session", "u-a", "journal", "a needle anchor"),
    );
    planned(decide_search(&job, &d));
    let wire = text(&answer(&job, &d).wire());
    assert_eq!(
        wire,
        "{\"query\":\"needle\",\"mode\":\"exact\",\"total\":1,\"rows\":[{\"module\":\"unit\",\"container\":\"u-a/journal\",\"type\":\"session\",\"id\":\"u-a\",\"snippet\":\"a needle anchor\",\"read\":\"ctx unit load u-a\"}]}"
    );
    assert!(
        !wire.contains("\"address\""),
        "the anchor row carries no address"
    );
}

// X-m-ZERO-HITS [the-record-r13]
#[test]
fn zero_hits_is_an_answer_with_the_empty_rows_wire_and_no_failure() {
    let job = search("needle");
    let d = ready_lines(&job, Vec::new());
    planned(decide_search(&job, &d));
    match answer(&job, &d) {
        Answer::Searched { wire, failure } => {
            assert!(failure.is_none(), "zero hits is not a failure");
            assert_eq!(
                text(&wire.expect("the zero-hit wire")),
                "{\"query\":\"needle\",\"mode\":\"exact\",\"total\":0,\"rows\":[]}"
            );
        }
        other => panic!("expected the searched answer, got {other:?}"),
    }
}

// X-m-FANOUT [the-record-r13]
#[test]
fn a_registered_fan_out_type_asks_the_unit_and_the_fan_out_keeps_entities_only() {
    let mut job = search("needle");
    job.fanout = true;
    job.etype = b"all".to_vec();
    let mut ua = lines(1, "task", "t1", "backlog", "a needle task");
    ua.extend(lines(2, "lane", "x-lane", "lane_recipe", "a needle recipe"));
    ua.extend(lines(
        3,
        "lane_entry",
        "x-lane/1999-12-31-l1",
        "lane_journal",
        "a needle lane entry",
    ));
    ua.extend(lines(4, "session", "u-a", "journal", "a needle anchor"));
    let d = ready_lines(&job, ua);
    assert!(
        d.asks().iter().any(|a| matches!(
            a,
            Ask::OwnerSearch { unit, .. } if unit.as_slice() == b"u-a"
        )),
        "a registered type keeps the unit in scope"
    );
    planned(decide_search(&job, &d));
    assert_eq!(
        text(&answer(&job, &d).wire()),
        concat!(
            "{\"query\":\"needle\",\"mode\":\"exact\",\"total\":2,\"rows\":[",
            "{\"module\":\"unit\",\"container\":\"u-a/backlog\",\"type\":\"task\",\"id\":\"t1\",\"address\":\"unit#u-a/task/t1\",\"snippet\":\"a needle task\",\"read\":\"ctx unit get u-a/task/t1\"},",
            "{\"module\":\"unit\",\"container\":\"u-a/lane/x-lane/recipe\",\"type\":\"lane\",\"id\":\"x-lane/recipe\",\"address\":\"unit#u-a/lane/x-lane/recipe\",\"snippet\":\"a needle recipe\",\"read\":\"ctx unit get u-a/lane/x-lane/recipe\"}",
            "]}"
        ),
        "under fan-out the lane entry and session rows stay out"
    );

    let mut registered = search("needle");
    registered.fanout = true;
    registered.etype = b"lane_entry".to_vec();
    let d = ready_lines(
        &registered,
        lines(
            1,
            "lane_entry",
            "x-lane/1999-12-31-l1",
            "lane_journal",
            "a needle lane entry",
        ),
    );
    assert!(
        d.asks().iter().any(|a| matches!(
            a,
            Ask::OwnerSearch { unit, .. } if unit.as_slice() == b"u-a"
        )),
        "the registered lane_entry type is in scope"
    );
    planned(decide_search(&registered, &d));
    assert_eq!(
        text(&answer(&registered, &d).wire()),
        "{\"query\":\"needle\",\"mode\":\"exact\",\"total\":0,\"rows\":[]}"
    );
}

// X-m-CASE-TWIN [the-record-r13]
// X-m-MISSING-UNIT [the-record-r13]
#[test]
fn a_named_unit_the_store_lacks_is_asked_and_its_owner_refusal_is_carried() {
    let mut job = search("needle");
    job.unit = b"u-none".to_vec();
    let mut d = Data::new();
    assert_eq!(
        lacked(decide_search(&job, &d)),
        Lacked::Group {
            keys: vec![key("u-none", "state")]
        }
    );
    one(&mut d, key("u-none", "state"), None);
    assert_eq!(
        lacked(decide_search(&job, &d)),
        Lacked::OwnerSearch {
            owner: b"unit".to_vec(),
            unit: b"u-none".to_vec(),
            mode: b"exact".to_vec(),
            query: b"needle".to_vec(),
        }
    );
    let line = b"search.query: error: unit 'u-none' not found (ERR_ENTITY_NOT_FOUND)\n".to_vec();
    d.add(Ask::OwnerSearch {
        unit: b"u-none".to_vec(),
        answer: Err(ReadFailed {
            code: 1,
            line: line.clone(),
        }),
    });
    planned(decide_search(&job, &d));
    match answer(&job, &d) {
        Answer::Searched { wire, failure } => {
            assert!(wire.is_none());
            let f = failure.expect("the owner's failure is carried");
            assert_eq!(f.code, 1);
            assert_eq!(f.line, line);
        }
        other => panic!("expected the searched answer, got {other:?}"),
    }
}

// X-m-SCOPE [the-record-r13]
#[test]
fn the_scope_forms_are_the_active_units_all_units_and_one_named_unit() {
    let job = search("needle");
    let mut d = Data::new();
    assert_eq!(
        lacked(decide_search(&job, &d)),
        Lacked::Prefix {
            prefix: Key::new(Vec::new())
        }
    );
    prefix(&mut d, &["u-a/state", "u-b/state"]);
    one(&mut d, key("u-a", "state"), Some(state("ACTIVE")));
    assert_eq!(
        lacked(decide_search(&job, &d)),
        Lacked::Group {
            keys: vec![key("u-b", "state")]
        }
    );
    one(&mut d, key("u-b", "state"), Some(state("CLOSED")));
    assert_eq!(
        lacked(decide_search(&job, &d)),
        Lacked::Group {
            keys: vec![key("u-a", "backlog")]
        }
    );
    one(&mut d, key("u-a", "backlog"), None);
    assert_eq!(
        lacked(decide_search(&job, &d)),
        Lacked::OwnerSearch {
            owner: b"unit".to_vec(),
            unit: b"u-a".to_vec(),
            mode: b"exact".to_vec(),
            query: b"needle".to_vec(),
        }
    );
    d.add(Ask::OwnerSearch {
        unit: b"u-a".to_vec(),
        answer: Ok(lines(1, "task", "u-a-task", "backlog", "the needle")),
    });
    planned(decide_search(&job, &d));
    let wire = text(&answer(&job, &d).wire());
    assert!(wire.contains("u-a-task"), "{wire}");
    assert!(
        !wire.contains("u-b"),
        "the default scope is the active units only: {wire}"
    );

    let mut all = job.clone();
    all.all = true;
    let mut d = Data::new();
    prefix(&mut d, &["u-a/state", "u-b/state"]);
    one(&mut d, key("u-a", "state"), Some(state("ACTIVE")));
    one(&mut d, key("u-b", "state"), Some(state("CLOSED")));
    one(&mut d, key("u-a", "backlog"), None);
    for u in ["u-a", "u-b"] {
        assert_eq!(
            lacked(decide_search(&all, &d)),
            Lacked::OwnerSearch {
                owner: b"unit".to_vec(),
                unit: u.as_bytes().to_vec(),
                mode: b"exact".to_vec(),
                query: b"needle".to_vec(),
            }
        );
        d.add(Ask::OwnerSearch {
            unit: u.as_bytes().to_vec(),
            answer: Ok(lines(
                1,
                "task",
                &format!("{u}-task"),
                "backlog",
                "the needle",
            )),
        });
    }
    planned(decide_search(&all, &d));
    let wire = text(&answer(&all, &d).wire());
    assert!(wire.contains("u-a-task"), "{wire}");
    assert!(wire.contains("u-b-task"), "{wire}");
    assert!(wire.contains("\"label\":\"closed\""), "{wire}");
    assert_eq!(wire.matches("\"label\":\"closed\"").count(), 1, "{wire}");

    let mut one_job = search("needle");
    one_job.unit = b"u-b".to_vec();
    let mut d = Data::new();
    assert_eq!(
        lacked(decide_search(&one_job, &d)),
        Lacked::Group {
            keys: vec![key("u-b", "state")]
        }
    );
    one(&mut d, key("u-b", "state"), Some(state("CLOSED")));
    assert_eq!(
        lacked(decide_search(&one_job, &d)),
        Lacked::OwnerSearch {
            owner: b"unit".to_vec(),
            unit: b"u-b".to_vec(),
            mode: b"exact".to_vec(),
            query: b"needle".to_vec(),
        },
        "a closed named unit is searched without reading a backlog"
    );
    d.add(Ask::OwnerSearch {
        unit: b"u-b".to_vec(),
        answer: Ok(lines(1, "task", "u-b-task", "backlog", "the needle")),
    });
    planned(decide_search(&one_job, &d));
    let wire = text(&answer(&one_job, &d).wire());
    assert!(wire.contains("u-b-task"), "{wire}");
    assert!(wire.contains("\"label\":\"closed\""), "{wire}");
    assert!(!wire.contains("u-a"), "{wire}");
}
