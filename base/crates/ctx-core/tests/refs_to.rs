//! session.refs_to called with data: the whole namespace, every unit's state, each scope unit's
//! prefix and artifacts, and today's referrers wire. A fixed namespace of two units, no storage
//! and no process.

#![cfg(test)]

use ctx_core::contract::{
    Answer, Ask, Data, Decision, Function, GroupAnswer, Key, Lacked, Landing, ListAnswer, Plan,
    ReadFailed, Refusal, RefusalKind, ERR_INVALID_ARGUMENT, ERR_STORAGE_READ,
};
use ctx_core::job::{Caller, Job, Mode, RefsTo};
use ctx_core::refs_to::{answer_refs_to, decide_refs_to};

fn key(unit: &str, part: &str) -> Key {
    Key::new(format!("{unit}/{part}").into_bytes())
}

fn prefix(data: &mut Data, prefix: Key, keys: &[&str]) {
    data.add(Ask::Prefix {
        prefix,
        answer: ListAnswer::Keys(keys.iter().map(|k| k.as_bytes().to_vec()).collect()),
    });
}

fn one(data: &mut Data, key: Key, value: Option<Vec<u8>>) {
    data.add(Ask::Group {
        keys: vec![key],
        answer: GroupAnswer::Keys(vec![value]),
    });
}

fn answered(data: &Data, key: &Key) -> bool {
    data.group(std::slice::from_ref(key)).is_some()
}

fn state(status: &str, refs: &str) -> Vec<u8> {
    format!("status: {status}\ncurrent_anchor: A1\nobjective: \"a unit\"\nrepos: []\nref_sessions: {refs}\n")
        .into_bytes()
}

fn job(target: &str, all: bool) -> RefsTo {
    RefsTo {
        caller: Caller::default(),
        target: target.as_bytes().to_vec(),
        args: if all {
            vec![b"all".to_vec()]
        } else {
            Vec::new()
        },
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

fn journal() -> Vec<u8> {
    b"@entry 2026-09-20-b1\n  ANCHOR: A1\n  WHAT: \"refs a\"\n  THREAD: none\n  REF: \"unit#u-a/task/ta\"\n".to_vec()
}

/// The namespace, both states, and each active unit's prefix and artifacts: the states named as
/// one set, then each unit's prefix and its artifacts as one set, each key its own group.
fn ready(j: &RefsTo, all: bool) -> Data {
    let mut d = Data::new();
    assert_eq!(
        lacked(decide_refs_to(j, &d)),
        Lacked::Prefix {
            prefix: Key::new(Vec::new())
        }
    );
    prefix(&mut d, Key::new(Vec::new()), &["u-a/state", "u-b/state"]);
    assert_eq!(
        lacked(decide_refs_to(j, &d)),
        Lacked::Groups {
            groups: vec![vec![key("u-a", "state")], vec![key("u-b", "state")]]
        }
    );
    for (u, st) in [
        ("u-a", "ACTIVE"),
        ("u-b", if all { "CLOSED" } else { "ACTIVE" }),
    ] {
        one(&mut d, key(u, "state"), Some(state(st, "null")));
    }
    for u in ["u-a", "u-b"] {
        let p = Key::new(format!("{u}/").into_bytes());
        assert_eq!(
            lacked(decide_refs_to(j, &d)),
            Lacked::Prefix { prefix: p.clone() }
        );
        let keys = if u == "u-a" {
            vec![format!("{u}/state"), format!("{u}/backlog")]
        } else {
            vec![format!("{u}/state"), format!("{u}/journal")]
        };
        let refs: Vec<&str> = keys.iter().map(|k| k.as_str()).collect();
        prefix(&mut d, p, &refs);
        let missing: Vec<Vec<Key>> = refs
            .iter()
            .map(|k| Key::new(k.as_bytes().to_vec()))
            .filter(|k| !answered(&d, k))
            .map(|k| vec![k])
            .collect();
        assert_eq!(
            lacked(decide_refs_to(j, &d)),
            Lacked::Groups { groups: missing }
        );
        for k in refs {
            let key = Key::new(k.as_bytes().to_vec());
            if answered(&d, &key) {
                continue;
            }
            let value = if k.ends_with("/state") {
                Some(state(
                    if u == "u-b" && all {
                        "CLOSED"
                    } else {
                        "ACTIVE"
                    },
                    "null",
                ))
            } else if k.ends_with("/journal") {
                Some(journal())
            } else {
                None
            };
            one(&mut d, key, value);
        }
    }
    d
}

/// A loop over a fixed namespace: answers every lack the decision names, one storage call for each
/// key and for each listing, and counts how often the decision is run.
fn drive(j: &RefsTo, listing: &[String], values: &[(String, Vec<u8>)]) -> (Data, usize, usize) {
    let mut d = Data::new();
    let (mut rounds, mut calls) = (0, 0);
    loop {
        rounds += 1;
        assert!(rounds < 10_000, "the decision never planned");
        match decide_refs_to(j, &d) {
            Decision::Planned(_) => return (d, rounds, calls),
            Decision::Lacked(Lacked::Prefix { prefix: p }) => {
                calls += 1;
                let under: Vec<&str> = listing
                    .iter()
                    .filter(|k| k.as_bytes().starts_with(p.as_bytes()))
                    .map(|k| k.as_str())
                    .collect();
                prefix(&mut d, p, &under);
            }
            Decision::Lacked(Lacked::Group { keys }) => {
                calls += 1;
                let k = keys[0].clone();
                let v = values.iter().find(|(n, _)| n.as_bytes() == k.as_bytes());
                one(&mut d, k, v.map(|(_, v)| v.clone()));
            }
            Decision::Lacked(Lacked::Groups { groups }) => {
                for keys in groups {
                    calls += 1;
                    let k = keys[0].clone();
                    let v = values.iter().find(|(n, _)| n.as_bytes() == k.as_bytes());
                    one(&mut d, k, v.map(|(_, v)| v.clone()));
                }
            }
            other => panic!("an unexpected decision {other:?}"),
        }
    }
}

#[test]
fn the_decision_runs_once_for_each_set_and_never_once_for_each_key() {
    let j = job("u-0", false);
    let units = ["u-0", "u-1", "u-2"];
    let mut listing = Vec::new();
    let mut values = Vec::new();
    for u in units {
        listing.push(format!("{u}/state"));
        values.push((format!("{u}/state"), state("ACTIVE", "null")));
        for part in ["backlog", "journal", "knowledge"] {
            listing.push(format!("{u}/{part}"));
        }
        values.push((format!("{u}/journal"), journal()));
        for lane in 0..10 {
            for art in ["recipe", "journal", "report"] {
                listing.push(format!("{u}/lanes/l{lane}/{art}"));
            }
        }
    }
    let (d, rounds, calls) = drive(&j, &listing, &values);
    // The listing, the three states, and for each unit its prefix and its three parts and thirty
    // lane artifacts: the state already answered is reused, one call for each remaining key.
    assert_eq!(calls, 1 + 3 + 3 * (1 + 3 + 30));
    // The listing, the states as one set, each unit's prefix and its artifacts as one set, then
    // the plan: never a run of the decision for each key.
    assert_eq!(rounds, 1 + 1 + 3 * 2 + 1);
    assert_eq!(d.asks().len(), calls);
    assert_eq!(
        answer(&j, &d).matches("\"kind\":\"entry\"").count(),
        0,
        "the journals name u-a, never u-0"
    );
}

#[test]
fn a_failed_read_in_a_set_is_the_refusal_and_no_later_key_is_read() {
    let j = job("u-a", false);
    let mut d = Data::new();
    prefix(&mut d, Key::new(Vec::new()), &["u-a/state", "u-b/state"]);
    d.add(Ask::Group {
        keys: vec![key("u-a", "state")],
        answer: GroupAnswer::Failed(ReadFailed {
            code: 2,
            line: b"store.get: error: cannot read (ERR_STORAGE_READ)\n".to_vec(),
        }),
    });
    let r = refused(decide_refs_to(&j, &d));
    assert_eq!(r.code, ERR_STORAGE_READ);
    assert!(matches!(
        r.kind,
        RefusalKind::ReadFailed {
            call: ctx_core::contract::ReadCall::Get,
            code: 2,
            ..
        }
    ));
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).to_string()
}

fn answer(j: &RefsTo, data: &Data) -> String {
    match answer_refs_to(j, data, &Plan::read(), &Landing::all()) {
        Some(Answer::RefsTo { wire }) => text(&wire),
        other => panic!("expected the refs answer, got {other:?}"),
    }
}

// REFS-TO-READS [the-record-r14]
#[test]
fn the_refs_to_asks_the_listing_then_states_then_each_unit_s_prefix_and_artifacts() {
    let j = job("u-a", false);
    let d = ready(&j, false);
    planned(decide_refs_to(&j, &d));
    assert_eq!(Mode::Read, Job::RefsTo(j.clone()).mode());
    assert_eq!(Function::SessionRefsTo.name(), b"session.refs_to");
    assert_eq!(
        answer(&j, &d),
        "{\"unit\":\"u-a\",\"referrers\":[],\"rows\":[{\"unit\":\"u-b\",\"kind\":\"entry\",\"id\":\"2026-09-20-b1\",\"ref\":\"unit#u-a/task/ta\"}]}"
    );
}

// TC67 [the-record-r-lst33, the-record-r-knrac]
#[test]
fn the_referrers_list_the_units_whose_ref_sessions_name_a_unit() {
    let j = job("u-a", false);
    let mut d = Data::new();
    prefix(&mut d, Key::new(Vec::new()), &["u-a/state", "u-b/state"]);
    one(&mut d, key("u-a", "state"), Some(state("ACTIVE", "null")));
    one(&mut d, key("u-b", "state"), Some(state("ACTIVE", "[u-a]")));
    let p = Key::new(b"u-a/".to_vec());
    prefix(&mut d, p, &["u-a/state"]);
    one(
        &mut d,
        Key::new(b"u-a/state".to_vec()),
        Some(state("ACTIVE", "null")),
    );
    let p = Key::new(b"u-b/".to_vec());
    prefix(&mut d, p, &["u-b/state"]);
    one(
        &mut d,
        Key::new(b"u-b/state".to_vec()),
        Some(state("ACTIVE", "[u-a]")),
    );
    planned(decide_refs_to(&j, &d));
    assert!(answer(&j, &d).starts_with("{\"unit\":\"u-a\",\"referrers\":[\"u-b\"]"));
    assert!(matches!(
        answer_refs_to(&j, &d, &Plan::read(), &Landing::all()),
        Some(Answer::RefsTo { .. })
    ));
}

// REFS-TO-ALL [the-record-r14]
#[test]
fn all_widens_to_a_closed_referrer_and_the_default_leaves_it_out() {
    let j = job("u-a", true);
    let d = ready(&j, true);
    planned(decide_refs_to(&j, &d));
    assert!(answer(&j, &d).contains("\"u-b\",\"kind\":\"entry\""));
    let mut default = Data::new();
    prefix(
        &mut default,
        Key::new(Vec::new()),
        &["u-a/state", "u-b/state"],
    );
    one(
        &mut default,
        key("u-a", "state"),
        Some(state("ACTIVE", "null")),
    );
    one(
        &mut default,
        key("u-b", "state"),
        Some(state("CLOSED", "null")),
    );
    let p = Key::new(b"u-a/".to_vec());
    prefix(&mut default, p, &["u-a/state"]);
    one(
        &mut default,
        Key::new(b"u-a/state".to_vec()),
        Some(state("ACTIVE", "null")),
    );
    let j = job("u-a", false);
    planned(decide_refs_to(&j, &default));
    assert!(!answer(&j, &default).contains("u-b"));
}

// CV-REFS-TO-FULL [the-record-r14]
#[test]
fn the_target_and_word_refusals_are_kinds_with_their_values() {
    let d = Data::new();
    let r = refused(decide_refs_to(&job("", false), &d));
    assert_eq!(r.function, Function::SessionRefsTo);
    assert_eq!(r.code, ERR_INVALID_ARGUMENT);
    assert_eq!(r.kind, RefusalKind::RefsToTakesTarget);
    let mut j = job("u-a", false);
    j.args = vec![b"every".to_vec()];
    assert_eq!(
        refused(decide_refs_to(&j, &d)).kind,
        RefusalKind::RefsToTakesAll {
            argument: b"every".to_vec()
        }
    );
    assert_eq!(
        refused(decide_refs_to(&job("a/b", false), &d)).kind,
        RefusalKind::MalformedTarget {
            target: b"a/b".to_vec()
        }
    );
    let mut j = job("u-a", false);
    j.args = vec![b"all".to_vec(), b"extra".to_vec()];
    assert_eq!(
        refused(decide_refs_to(&j, &d)).kind,
        RefusalKind::RefsToTakesTarget
    );
    assert!(d.asks().is_empty(), "a refusal reads nothing");
}

#[test]
fn a_failed_read_is_the_refs_to_refusal_with_the_calls_line_and_code() {
    let j = job("u-a", false);
    let mut d = Data::new();
    d.add(Ask::Prefix {
        prefix: Key::new(Vec::new()),
        answer: ListAnswer::Failed(ReadFailed {
            code: 2,
            line: b"store.list: error: cannot list the keys (ERR_STORAGE_READ)\n".to_vec(),
        }),
    });
    let r = refused(decide_refs_to(&j, &d));
    assert_eq!(r.code, ERR_STORAGE_READ);
    assert_eq!(
        r.kind,
        RefusalKind::ReadFailed {
            call: ctx_core::contract::ReadCall::List,
            code: 2,
            line: b"store.list: error: cannot list the keys (ERR_STORAGE_READ)\n".to_vec(),
        }
    );
    assert!(matches!(
        answer_refs_to(&j, &d, &Plan::read(), &Landing::all()),
        None | Some(Answer::RefsTo { .. })
    ));
}

// REFS-TO-FILE-TARGET [the-record-r14]
#[test]
fn a_file_target_matches_refs_carrying_a_symbol_below_it_and_never_a_sibling_prefix() {
    let j = job("file#docs/a.md", false);
    let listing = vec![
        "u-b/state".to_string(),
        "u-b/backlog".to_string(),
        "u-b/journal".to_string(),
    ];
    let backlog = b"@task t1\n  STATUS: TODO\n  OBJECTIVE: \"refs\"\n  REFS: [file#docs/a.md, file#docs/a.md#fn, file#docs/a.md2]\n".to_vec();
    let journal = b"@entry 1999-12-31-e1\n  WHAT: \"one\"\n  REF: \"file#docs/a.md\"\n\n@entry 1999-12-31-e2\n  WHAT: \"two\"\n  REF: \"file#docs/a.md#fn\"\n\n@entry 1999-12-31-e3\n  WHAT: \"three\"\n  REF: \"file#docs/a.md2\"\n\n@entry 1999-12-31-e4\n  WHAT: \"four\"\n  REF: \"file#docs/a.md/sub\"\n\n@entry 1999-12-31-e5\n  WHAT: \"five\"\n  REF: \"file#docs/a.md#fn/sub\"\n".to_vec();
    let values = vec![
        ("u-b/state".to_string(), state("ACTIVE", "null")),
        ("u-b/backlog".to_string(), backlog),
        ("u-b/journal".to_string(), journal),
    ];
    let (d, _, _) = drive(&j, &listing, &values);
    planned(decide_refs_to(&j, &d));
    assert_eq!(
        answer(&j, &d),
        "{\"unit\":\"file#docs/a.md\",\"referrers\":[],\"rows\":[{\"unit\":\"u-b\",\"kind\":\"task\",\"id\":\"t1\",\"ref\":\"file#docs/a.md\"},{\"unit\":\"u-b\",\"kind\":\"task\",\"id\":\"t1\",\"ref\":\"file#docs/a.md#fn\"},{\"unit\":\"u-b\",\"kind\":\"entry\",\"id\":\"1999-12-31-e1\",\"ref\":\"file#docs/a.md\"},{\"unit\":\"u-b\",\"kind\":\"entry\",\"id\":\"1999-12-31-e2\",\"ref\":\"file#docs/a.md#fn\"},{\"unit\":\"u-b\",\"kind\":\"entry\",\"id\":\"1999-12-31-e4\",\"ref\":\"file#docs/a.md/sub\"},{\"unit\":\"u-b\",\"kind\":\"entry\",\"id\":\"1999-12-31-e5\",\"ref\":\"file#docs/a.md#fn/sub\"}]}"
    );
}

// REFS-TO-FULL-TARGET [the-record-r14]
#[test]
fn a_full_address_target_matches_itself_and_every_address_below_it_with_its_exact_rows() {
    let j = job("unit#u-a/task/ta", false);
    let listing = vec!["u-b/state".to_string(), "u-b/journal".to_string()];
    let journal = b"@entry 1999-12-31-r1\n  WHAT: \"itself\"\n  REF: \"unit#u-a/task/ta\"\n\n@entry 1999-12-31-r2\n  WHAT: \"below\"\n  REF: \"unit#u-a/task/ta/sub\"\n\n@entry 1999-12-31-r3\n  WHAT: \"sibling prefix\"\n  REF: \"unit#u-a/task/ta2\"\n\n@entry 1999-12-31-r4\n  WHAT: \"another address\"\n  REF: \"unit#u-a/task/tb\"\n".to_vec();
    let values = vec![
        ("u-b/state".to_string(), state("ACTIVE", "null")),
        ("u-b/journal".to_string(), journal),
    ];
    let (d, _, _) = drive(&j, &listing, &values);
    planned(decide_refs_to(&j, &d));
    assert_eq!(
        answer(&j, &d),
        "{\"unit\":\"unit#u-a/task/ta\",\"referrers\":[],\"rows\":[{\"unit\":\"u-b\",\"kind\":\"entry\",\"id\":\"1999-12-31-r1\",\"ref\":\"unit#u-a/task/ta\"},{\"unit\":\"u-b\",\"kind\":\"entry\",\"id\":\"1999-12-31-r2\",\"ref\":\"unit#u-a/task/ta/sub\"}]}"
    );
}
