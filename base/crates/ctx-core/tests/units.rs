//! The unit listings called with data: session.list, session.active, and session.units decide
//! from a fetched round and answer in the record's data protocol bytes. A fixed namespace of
//! four units, no storage and no process.

#![cfg(test)]

use ctx_core::contract::{
    Ask, Data, Decision, Function, GroupAnswer, Key, Lacked, Landing, ListAnswer, Plan, ReadCall,
    ReadFailed, Refusal, RefusalKind, ERR_INVALID_ARGUMENT, ERR_STORAGE_READ,
};
use ctx_core::job::{Caller, Job, ListForm, Mode, Units};
use ctx_core::units::{answer_units, decide_units};

const LISTING: &[&str] = &["u-a/state", "u-b/state", "u-c/state", "u-d/state"];

fn state(status: &str, anchor: &str, objective: &str, repos: &str) -> Vec<u8> {
    format!("status: {status}\ncurrent_anchor: {anchor}\nobjective: \"{objective}\"\nrepos: [{repos}]\n")
        .into_bytes()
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

fn group(data: &mut Data, keys: Vec<Key>, values: Vec<Option<Vec<u8>>>) {
    data.add(Ask::Group {
        keys,
        answer: GroupAnswer::Keys(values),
    });
}

fn one(data: &mut Data, key: Key, value: Option<Vec<u8>>) {
    group(data, vec![key], vec![value]);
}

fn units(form: ListForm) -> Units {
    Units {
        caller: Caller::default(),
        form,
    }
}

fn planned(d: Decision) -> Plan {
    match d {
        Decision::Planned(p) => p,
        other => panic!("expected a plan, got {other:?}"),
    }
}

fn refused(d: Decision) -> Refusal {
    match d {
        Decision::Refused(r) => *r,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn lacked(d: Decision) -> Lacked {
    match d {
        Decision::Lacked(l) => l,
        other => panic!("expected a lack, got {other:?}"),
    }
}

fn answer(job: &Units, data: &Data) -> Vec<u8> {
    answer_units(job, data, &Plan::read(), &Landing::all())
        .expect("the listing answers")
        .wire()
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).to_string()
}

fn journal_a() -> Vec<u8> {
    b"@anchor A2 2026-09-01\n\n@entry 2026-09-20-alpha\n  ANCHOR: A2\n  WHAT: \"an event\"\n  THREAD: none\n".to_vec()
}

fn journal_b() -> Vec<u8> {
    b"@entry dateless\n  WHAT: \"a dateless last\"\n  THREAD: none\n".to_vec()
}

fn backlog_a() -> Vec<u8> {
    b"@task t-run\n  STATUS: IN_PROGRESS\n  OBJECTIVE: \"running\"\n\n@task t-open\n  STATUS: TODO\n  OBJECTIVE: \"open\"\n\n@task t-done\n  STATUS: DONE\n  OBJECTIVE: \"done\"\n".to_vec()
}

/// The active form's fetched round: the whole namespace, then each active unit's backlog.
fn active_data() -> Data {
    let mut d = Data::new();
    prefix(&mut d, LISTING);
    one(
        &mut d,
        key("u-a", "state"),
        Some(state("ACTIVE", "A2", "the alpha", "alpha, beta")),
    );
    one(
        &mut d,
        key("u-b", "state"),
        Some(state("ACTIVE", "A1", "the beta", "beta")),
    );
    one(
        &mut d,
        key("u-c", "state"),
        Some(state("CLOSED", "A3", "the closed", "alpha")),
    );
    one(
        &mut d,
        key("u-d", "state"),
        Some(state("ACTIVE", "A1", "the delta", "gamma")),
    );
    one(&mut d, key("u-a", "backlog"), Some(backlog_a()));
    one(&mut d, key("u-b", "backlog"), Some(Vec::new()));
    one(&mut d, key("u-d", "backlog"), None);
    d
}

#[test]
fn the_active_listing_asks_the_listing_then_each_state_then_each_active_backlog() {
    let job = units(ListForm::Active);
    let mut data = Data::new();
    assert_eq!(
        lacked(decide_units(&job, &data)),
        Lacked::Prefix {
            prefix: Key::new(Vec::new())
        }
    );
    prefix(&mut data, LISTING);
    for u in ["u-a", "u-b", "u-c", "u-d"] {
        assert_eq!(
            lacked(decide_units(&job, &data)),
            Lacked::Group {
                keys: vec![key(u, "state")]
            }
        );
        let status = if u == "u-c" { "CLOSED" } else { "ACTIVE" };
        one(
            &mut data,
            key(u, "state"),
            Some(state(status, "A1", "a unit", "")),
        );
    }
    for u in ["u-a", "u-b", "u-d"] {
        assert_eq!(
            lacked(decide_units(&job, &data)),
            Lacked::Group {
                keys: vec![key(u, "backlog")]
            }
        );
        one(&mut data, key(u, "backlog"), None);
    }
    planned(decide_units(&job, &data));
    assert_eq!(Mode::Read, Job::Units(job.clone()).mode());
}

#[test]
fn the_active_listing_answers_todays_wire_with_the_next_move_and_the_nulls() {
    let job = units(ListForm::Active);
    let wire = text(&answer(&job, &active_data()));
    let fields = |u: &str, status: &str, a: &str, o: &str, repos: &str| {
        format!(
            "\"unit\":\"{u}\",\"status\":\"{status}\",\"current_anchor\":\"{a}\",\"objective\":\"{o}\",\"repos\":[{repos}],\"ref_sessions\":null,\"extra_fields\":[],\"extra_lines\":[]"
        )
    };
    let want = format!(
        "{{\"store\":\"present\",\"units\":[{}]}}",
        [
            format!(
                "{{{},\"next_task\":{{\"slug\":\"t-run\",\"status\":\"IN_PROGRESS\"}},\"task_count\":3,\"backlog_present\":true}}",
                fields("u-a", "ACTIVE", "A2", "the alpha", "\"alpha\",\"beta\"")
            ),
            format!(
                "{{{},\"next_task\":null,\"task_count\":0,\"backlog_present\":true}}",
                fields("u-b", "ACTIVE", "A1", "the beta", "\"beta\"")
            ),
            format!(
                "{{{},\"next_task\":null,\"task_count\":null,\"backlog_present\":null}}",
                fields("u-c", "CLOSED", "A3", "the closed", "\"alpha\"")
            ),
            format!(
                "{{{},\"next_task\":null,\"task_count\":0,\"backlog_present\":false}}",
                fields("u-d", "ACTIVE", "A1", "the delta", "\"gamma\"")
            ),
        ]
        .join(",")
    );
    assert_eq!(wire, want);
    assert_eq!(Function::SessionActive.name(), b"session.active");
}

#[test]
fn the_list_answers_each_journal_s_last_event_after_each_state() {
    let mut d = Data::new();
    prefix(&mut d, &["u-a/state", "u-b/state"]);
    one(
        &mut d,
        key("u-a", "state"),
        Some(state("ACTIVE", "A2", "the alpha", "alpha")),
    );
    one(
        &mut d,
        key("u-b", "state"),
        Some(state("ACTIVE", "A1", "the beta", "beta")),
    );
    one(&mut d, key("u-a", "journal"), Some(journal_a()));
    one(&mut d, key("u-b", "journal"), Some(journal_b()));
    let wire = text(&answer(&units(ListForm::List), &d));
    assert!(
        wire.starts_with("{\"store\":\"present\",\"units\":[{\"unit\":\"u-a\""),
        "{wire}"
    );
    assert!(wire.contains("\"last_event\":\"2026-09-20\""), "{wire}");
    assert!(wire.contains("\"unit\":\"u-b\""), "{wire}");
    assert!(wire.contains("\"last_event\":null"), "{wire}");
    assert!(wire.ends_with("]}"), "{wire}");
}

#[test]
fn the_by_repo_form_answers_the_match_in_store_order_and_every_known_repo_sorted() {
    let mut d = Data::new();
    prefix(&mut d, LISTING);
    one(
        &mut d,
        key("u-a", "state"),
        Some(state("ACTIVE", "A2", "the alpha", "alpha, beta")),
    );
    one(
        &mut d,
        key("u-b", "state"),
        Some(state("ACTIVE", "A1", "the beta", "beta")),
    );
    one(
        &mut d,
        key("u-c", "state"),
        Some(state("CLOSED", "A3", "the closed", "alpha")),
    );
    one(
        &mut d,
        key("u-d", "state"),
        Some(state("ACTIVE", "A1", "the delta", "gamma")),
    );
    let wire = text(&answer(&units(ListForm::Repo(b"beta".to_vec())), &d));
    assert!(wire.starts_with("{\"repo\":\"beta\",\"units\":["), "{wire}");
    assert!(wire.contains("\"unit\":\"u-a\""), "{wire}");
    assert!(wire.contains("\"unit\":\"u-b\""), "{wire}");
    assert!(!wire.contains("\"unit\":\"u-c\""), "{wire}");
    assert!(
        wire.ends_with("\"known_repos\":[\"alpha\",\"beta\",\"gamma\"]}"),
        "{wire}"
    );
}

#[test]
fn the_named_active_form_answers_an_absent_unit_as_the_absent_store_and_takes_no_backlog_for_a_closed_one(
) {
    let mut d = Data::new();
    one(&mut d, key("u-none", "state"), None);
    let wire = text(&answer(&units(ListForm::One(b"u-none".to_vec())), &d));
    assert_eq!(wire, "{\"store\":\"absent\",\"units\":[]}");
    let mut d = Data::new();
    one(
        &mut d,
        key("u-c", "state"),
        Some(state("CLOSED", "A3", "the closed", "alpha")),
    );
    let wire = text(&answer(&units(ListForm::One(b"u-c".to_vec())), &d));
    assert!(
        wire.contains("\"next_task\":null,\"task_count\":null,\"backlog_present\":null"),
        "{wire}"
    );
}

#[test]
fn the_repo_and_unit_refusals_are_kinds_with_their_values() {
    let d = Data::new();
    let r = refused(decide_units(&units(ListForm::Repo(b"/repo".to_vec())), &d));
    assert_eq!(r.function, Function::SessionUnits);
    assert_eq!(r.code, ERR_INVALID_ARGUMENT);
    assert_eq!(
        r.kind,
        RefusalKind::MalformedRepo {
            repo: b"/repo".to_vec()
        }
    );
    let r = refused(decide_units(&units(ListForm::Repo(Vec::new())), &d));
    assert_eq!(r.kind, RefusalKind::MissingRepo);
    let r = refused(decide_units(
        &units(ListForm::One(b"bad unit".to_vec())),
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
fn a_failed_group_inside_either_list_set_is_a_read_refusal_and_no_later_key_is_read() {
    for (state_failure, listing) in [
        (true, ["u-a/state", "u-b/state", "u-c/state"].to_vec()),
        (false, ["u-a/state", "u-b/state", "u-c/state"].to_vec()),
    ] {
        let line: &[u8] = if state_failure {
            b"store.get: error: cannot read key 'u-b/state' in namespace 'unit' (ERR_STORAGE_READ)\n"
        } else {
            b"store.get: error: cannot read key 'u-b/journal' in namespace 'unit' (ERR_STORAGE_READ)\n"
        };
        let mut d = Data::new();
        prefix(&mut d, &listing);
        one(
            &mut d,
            key("u-a", "state"),
            Some(state("ACTIVE", "A1", "a unit", "")),
        );
        if state_failure {
            d.add(Ask::Group {
                keys: vec![key("u-b", "state")],
                answer: GroupAnswer::Failed(ReadFailed {
                    code: 2,
                    line: line.to_vec(),
                }),
            });
        } else {
            one(
                &mut d,
                key("u-b", "state"),
                Some(state("CLOSED", "A1", "a unit", "")),
            );
            one(
                &mut d,
                key("u-c", "state"),
                Some(state("ACTIVE", "A1", "a unit", "")),
            );
            one(&mut d, key("u-a", "journal"), Some(journal_a()));
            d.add(Ask::Group {
                keys: vec![key("u-b", "journal")],
                answer: GroupAnswer::Failed(ReadFailed {
                    code: 2,
                    line: line.to_vec(),
                }),
            });
        }
        let asks = d.asks().len();
        let r = refused(decide_units(&units(ListForm::List), &d));
        assert_eq!(r.code, ERR_STORAGE_READ);
        assert_eq!(
            r.kind,
            RefusalKind::ReadFailed {
                call: ReadCall::Get,
                code: 2,
                line: line.to_vec(),
            }
        );
        assert_eq!(d.asks().len(), asks, "no later key was asked");
    }
}

#[test]
fn a_failed_prefix_and_a_failed_group_are_storage_read_refusals_with_the_calls_line() {
    let mut d = Data::new();
    d.add(Ask::Prefix {
        prefix: Key::new(Vec::new()),
        answer: ListAnswer::Failed(ReadFailed {
            code: 2,
            line: b"store.list: error: cannot list the keys (ERR_STORAGE_READ)\n".to_vec(),
        }),
    });
    let r = refused(decide_units(&units(ListForm::Active), &d));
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
    prefix(&mut d, LISTING);
    d.add(Ask::Group {
        keys: vec![key("u-a", "state")],
        answer: GroupAnswer::Failed(ReadFailed {
            code: 2,
            line: b"store.get: error: cannot read the key (ERR_STORAGE_READ)\n".to_vec(),
        }),
    });
    let r = refused(decide_units(&units(ListForm::Active), &d));
    assert_eq!(
        r.kind,
        RefusalKind::ReadFailed {
            call: ReadCall::Get,
            code: 2,
            line: b"store.get: error: cannot read the key (ERR_STORAGE_READ)\n".to_vec(),
        }
    );
}
