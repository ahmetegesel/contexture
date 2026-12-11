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

/// The namespace, both states, and each active unit's prefix and artifacts.
fn ready(j: &RefsTo, all: bool) -> Data {
    let mut d = Data::new();
    assert_eq!(
        lacked(decide_refs_to(j, &d)),
        Lacked::Prefix {
            prefix: Key::new(Vec::new())
        }
    );
    prefix(&mut d, Key::new(Vec::new()), &["u-a/state", "u-b/state"]);
    for (u, st) in [
        ("u-a", "ACTIVE"),
        ("u-b", if all { "CLOSED" } else { "ACTIVE" }),
    ] {
        assert_eq!(
            lacked(decide_refs_to(j, &d)),
            Lacked::Group {
                keys: vec![key(u, "state")]
            }
        );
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
        for k in refs {
            assert_eq!(
                lacked(decide_refs_to(j, &d)),
                Lacked::Group {
                    keys: vec![Key::new(k.as_bytes().to_vec())]
                }
            );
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
            one(&mut d, Key::new(k.as_bytes().to_vec()), value);
        }
    }
    d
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
