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
