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
        record: false,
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

/// The active form's data for one unit: the listing, the state, and the one backlog read.
fn active_only_data(state_bytes: Vec<u8>, backlog: Option<Vec<u8>>) -> Data {
    let mut d = Data::new();
    prefix(&mut d, &["u-a/state"]);
    one(&mut d, key("u-a", "state"), Some(state_bytes));
    one(&mut d, key("u-a", "backlog"), backlog);
    d
}

/// The one unit object of a listing wire, from its opening brace through its matching close.
fn unit_object<'a>(wire: &'a str, unit: &str) -> &'a str {
    let marker = format!("{{\"unit\":\"{unit}\"");
    let start = wire
        .find(&marker)
        .expect("the unit object starts the wire object");
    let bytes = wire.as_bytes();
    let mut depth = 0i32;
    let mut in_str = false;
    let mut esc = false;
    for (i, &c) in bytes[start..].iter().enumerate() {
        if in_str {
            if esc {
                esc = false;
            } else if c == b'\\' {
                esc = true;
            } else if c == b'"' {
                in_str = false;
            }
            continue;
        }
        match c {
            b'"' => in_str = true,
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return &wire[start..start + i + 1];
                }
            }
            _ => {}
        }
    }
    panic!("the unit object ends");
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

// TC54 [the-record-r1]
// UD-5 [the-record-r1]
// UD-6 [the-record-r1, the-record-r13]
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

// TC54 [the-record-r1]
// UD-5 [the-record-r1]
// DP-UNKNOWN-STATUS [the-record-r1, the-record-r11]
// DP-NO-BACKLOG [the-record-r1, the-record-r14]
// DP-NEXT-ACTION [the-record-r1]
// DP-FIRST-MOVE [the-record-r1]
// DP-NO-WORK-FORMS [the-record-r1]
// S1-c [the-record-r1]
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

// TC74 [the-record-r-lst33]
// TC28 [the-record-r11]
// TC80 [the-record-r-lst33]
// UD-1 [the-record-r1]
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

// TC67 [the-record-r-lst33, the-record-r-knrac]
// TC80 [the-record-r-lst33]
// LIST-REPO-FILTER [the-record-r-lst33]
// LIST-REPO-ALL-SHOW [the-record-r-lst33]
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

// TC74 [the-record-r-lst33]
#[test]
fn an_empty_store_answers_the_store_word_absent_on_list_and_active() {
    for form in [ListForm::List, ListForm::Active] {
        let mut d = Data::new();
        prefix(&mut d, &[]);
        planned(decide_units(&units(form.clone()), &d));
        let wire = text(&answer(&units(form), &d));
        assert_eq!(wire, "{\"store\":\"absent\",\"units\":[]}");
    }
}

// TC28 [the-record-r11]
// UD-6 [the-record-r1, the-record-r13]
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

// LIST-REPO-MALFORMED [the-record-r-lst33]
// LIST-REPO-UNKNOWN [the-record-r-lst33]
// LIST-REPO-ALL-MISSING [the-record-r-lst33]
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

// UD-1 [the-record-r1]
#[test]
fn two_active_units_and_a_task_answer_the_listing_exactly() {
    let mut d = Data::new();
    prefix(&mut d, &["u1/state", "u2/state"]);
    one(
        &mut d,
        key("u1", "state"),
        Some(state("ACTIVE", "A1", "unit u1", "alpha")),
    );
    one(
        &mut d,
        key("u2", "state"),
        Some(state("ACTIVE", "A1", "unit u2", "alpha")),
    );
    one(
        &mut d,
        key("u1", "journal"),
        Some(b"@entry 1999-12-31-event\n  WHAT: \"a note\"\n  THREAD: none\n".to_vec()),
    );
    one(&mut d, key("u2", "journal"), None);
    let wire = text(&answer(&units(ListForm::List), &d));
    assert_eq!(
        wire,
        "{\"store\":\"present\",\"units\":[{\"unit\":\"u1\",\"status\":\"ACTIVE\",\"current_anchor\":\"A1\",\"objective\":\"unit u1\",\"repos\":[\"alpha\"],\"ref_sessions\":null,\"extra_fields\":[],\"extra_lines\":[],\"last_event\":\"1999-12-31\"},{\"unit\":\"u2\",\"status\":\"ACTIVE\",\"current_anchor\":\"A1\",\"objective\":\"unit u2\",\"repos\":[\"alpha\"],\"ref_sessions\":null,\"extra_fields\":[],\"extra_lines\":[],\"last_event\":null}]}"
    );

    let mut d = Data::new();
    prefix(&mut d, &["u1/state", "u2/state"]);
    one(
        &mut d,
        key("u1", "state"),
        Some(state("ACTIVE", "A1", "unit u1", "alpha")),
    );
    one(
        &mut d,
        key("u2", "state"),
        Some(state("ACTIVE", "A1", "unit u2", "alpha")),
    );
    one(
        &mut d,
        key("u1", "backlog"),
        Some(b"@task t1\n  STATUS: TODO\n  OBJECTIVE: \"a needle task\"\n".to_vec()),
    );
    one(&mut d, key("u2", "backlog"), Some(Vec::new()));
    let wire = text(&answer(&units(ListForm::Active), &d));
    assert_eq!(wire.matches("\"unit\":\"").count(), 2, "{wire}");
    assert_eq!(wire.matches("\"next_task\":").count(), 2, "{wire}");
    assert!(
        wire.contains("{\"slug\":\"t1\",\"status\":\"TODO\"}"),
        "{wire}"
    );
    assert!(
        wire.contains("\"task_count\":1,\"backlog_present\":true"),
        "{wire}"
    );
    assert!(
        wire.contains("\"task_count\":0,\"backlog_present\":true"),
        "{wire}"
    );
}

// TC54 [the-record-r1]
#[test]
fn the_active_listing_derives_the_first_in_progress_task_and_never_asks_a_journal() {
    let backlog = b"@task t-todo\n  STATUS: TODO\n  OBJECTIVE: \"later\"\n\n@task t-run\n  STATUS: IN_PROGRESS\n  OBJECTIVE: \"running\"\n\n@task t-run2\n  STATUS: IN_PROGRESS\n  OBJECTIVE: \"second running\"\n".to_vec();
    let d = active_only_data(state("ACTIVE", "A1", "a unit", ""), Some(backlog));
    let job = units(ListForm::Active);
    planned(decide_units(&job, &d));
    let mut asked = Vec::new();
    for ask in d.asks() {
        if let Ask::Group { keys, .. } = ask {
            let names: Vec<String> = keys.iter().map(|k| text(k.as_bytes())).collect();
            asked.push(names.join(","));
        }
    }
    assert_eq!(
        asked,
        vec!["u-a/state".to_string(), "u-a/backlog".to_string()]
    );
    for ask in d.asks() {
        assert!(
            !format!("{ask:?}").contains("journal"),
            "the active listing asks no journal: {ask:?}"
        );
    }
    let wire = text(&answer(&job, &d));
    assert!(
        wire.contains(
            "\"next_task\":{\"slug\":\"t-run\",\"status\":\"IN_PROGRESS\"},\"task_count\":3,\"backlog_present\":true"
        ),
        "{wire}"
    );
}

// UD-5 [the-record-r1]
#[test]
fn the_first_open_todo_is_the_move_when_none_is_in_progress() {
    let backlog = b"@task t-done\n  STATUS: DONE\n  OBJECTIVE: \"done\"\n\n@task t-first\n  STATUS: TODO\n  OBJECTIVE: \"first open\"\n\n@task t-second\n  STATUS: TODO\n  OBJECTIVE: \"second open\"\n".to_vec();
    let d = active_only_data(state("ACTIVE", "A1", "a unit", ""), Some(backlog));
    let job = units(ListForm::Active);
    planned(decide_units(&job, &d));
    let wire = text(&answer(&job, &d));
    assert!(
        wire.contains(
            "\"next_task\":{\"slug\":\"t-first\",\"status\":\"TODO\"},\"task_count\":3,\"backlog_present\":true"
        ),
        "{wire}"
    );
    assert!(!wire.contains("\"slug\":\"t-done\""), "{wire}");
}

// DP-UNKNOWN-STATUS [the-record-r1, the-record-r11]
#[test]
fn an_unknown_task_status_is_the_first_open_task_printed_as_stored() {
    let backlog = b"@task t-blocked\n  STATUS: BLOCKED\n  OBJECTIVE: \"blocked\"\n\n@task t-todo\n  STATUS: TODO\n  OBJECTIVE: \"todo\"\n".to_vec();
    let d = active_only_data(state("ACTIVE", "A1", "a unit", ""), Some(backlog));
    let job = units(ListForm::Active);
    planned(decide_units(&job, &d));
    let wire = text(&answer(&job, &d));
    assert!(
        wire.contains(
            "\"next_task\":{\"slug\":\"t-blocked\",\"status\":\"BLOCKED\"},\"task_count\":2,\"backlog_present\":true"
        ),
        "{wire}"
    );
}

// DP-NO-BACKLOG [the-record-r1, the-record-r14]
#[test]
fn an_active_unit_without_a_backlog_reads_the_none_form() {
    let d = active_only_data(state("ACTIVE", "A1", "a unit", ""), None);
    let job = units(ListForm::Active);
    planned(decide_units(&job, &d));
    let wire = text(&answer(&job, &d));
    assert!(
        wire.contains("\"next_task\":null,\"task_count\":0,\"backlog_present\":false"),
        "{wire}"
    );
    for ask in d.asks() {
        assert!(!format!("{ask:?}").contains("journal"), "{ask:?}");
    }
}

// DP-NO-WORK-FORMS [the-record-r1]
#[test]
fn the_no_work_forms_read_in_the_unit_block_and_a_stamped_unit_stays_backlog_free() {
    let cases: [(&str, Option<Vec<u8>>, &str); 4] = [
        (
            "empty backlog",
            Some(Vec::new()),
            "\"next_task\":null,\"task_count\":0,\"backlog_present\":true",
        ),
        (
            "TODO only",
            Some(b"@task t-only\n  STATUS: TODO\n  OBJECTIVE: \"only\"\n".to_vec()),
            "\"next_task\":{\"slug\":\"t-only\",\"status\":\"TODO\"},\"task_count\":1,\"backlog_present\":true",
        ),
        (
            "all DONE",
            Some(
                b"@task t-one\n  STATUS: DONE\n  OBJECTIVE: \"one\"\n\n@task t-two\n  STATUS: DONE\n  OBJECTIVE: \"two\"\n"
                    .to_vec(),
            ),
            "\"next_task\":null,\"task_count\":2,\"backlog_present\":true",
        ),
        (
            "stamp backlog-free",
            None,
            "\"next_task\":null,\"task_count\":0,\"backlog_present\":false",
        ),
    ];
    for (label, backlog, want) in cases {
        let d = active_only_data(state("ACTIVE", "A1", "a unit", ""), backlog);
        let job = units(ListForm::Active);
        planned(decide_units(&job, &d));
        let wire = text(&answer(&job, &d));
        assert!(wire.contains(want), "{label}: {wire}");
    }
}

// DP-NEXT-ACTION [the-record-r1]
#[test]
fn a_legacy_next_action_line_is_ignored_by_the_listing() {
    let st = b"status: ACTIVE\ncurrent_anchor: A1\nobjective: \"a unit\"\nrepos: []\nnext_action: \"t-legacy\"\n".to_vec();
    let backlog = b"@task t-open\n  STATUS: TODO\n  OBJECTIVE: \"open\"\n".to_vec();
    let d = active_only_data(st, Some(backlog));
    let job = units(ListForm::Active);
    planned(decide_units(&job, &d));
    let wire = text(&answer(&job, &d));
    assert!(!wire.contains("next_action"), "{wire}");
    assert!(!wire.contains("t-legacy"), "{wire}");
    assert!(
        wire.contains("\"next_task\":{\"slug\":\"t-open\",\"status\":\"TODO\"}"),
        "{wire}"
    );
}

// UD-6 [the-record-r1, the-record-r13]
#[test]
fn the_named_active_form_narrows_to_that_unit_with_the_same_entry_bytes() {
    let full = text(&answer(&units(ListForm::Active), &active_data()));
    let cases = [
        (
            "u-a",
            state("ACTIVE", "A2", "the alpha", "alpha, beta"),
            Some(Some(backlog_a())),
        ),
        (
            "u-b",
            state("ACTIVE", "A1", "the beta", "beta"),
            Some(Some(Vec::new())),
        ),
        ("u-c", state("CLOSED", "A3", "the closed", "alpha"), None),
        (
            "u-d",
            state("ACTIVE", "A1", "the delta", "gamma"),
            Some(None),
        ),
    ];
    for (u, st, backlog_read) in cases {
        let mut d = Data::new();
        one(&mut d, key(u, "state"), Some(st));
        if let Some(value) = backlog_read {
            one(&mut d, key(u, "backlog"), value);
        }
        let job = units(ListForm::One(u.as_bytes().to_vec()));
        planned(decide_units(&job, &d));
        let wire = text(&answer(&job, &d));
        let want = format!(
            "{{\"store\":\"present\",\"units\":[{}]}}",
            unit_object(&full, u)
        );
        assert_eq!(wire, want, "{u} narrows to its own entry");
        assert_eq!(wire.matches("\"unit\":\"").count(), 1, "{u}: {wire}");
    }
    for other in ["u-a", "u-d", "u-c"] {
        assert!(!text(&answer(&units(ListForm::One(b"u-b".to_vec())), &{
            let mut d = Data::new();
            one(
                &mut d,
                key("u-b", "state"),
                Some(state("ACTIVE", "A1", "the beta", "beta")),
            );
            one(&mut d, key("u-b", "backlog"), Some(Vec::new()));
            d
        }))
        .contains(&format!("\"unit\":\"{other}\"")));
    }
}

// ---- record-shaped listings (format 2) ----

fn record_unit_bytes(unit: &str, status: &str, objective: &str, repos: &[&str]) -> Vec<u8> {
    let mut s = format!("title: \"{unit}\"\nobjective: \"{objective}\"\nstatus: \"{status}\"\n");
    for r in repos {
        s.push_str(&format!("repos: \"{r}\"\n"));
    }
    s.push_str("_born: \"2026-12-25T08:00:00.000000Z\"\n_changed: \"2026-12-25T08:00:00.000000Z\"\n_change: \"not_said\"\n_version: \"1\"\n");
    s.into_bytes()
}

fn record_scope_bytes(objective: &str, status: &str, part_of: &str) -> Vec<u8> {
    format!("objective: \"{objective}\"\nstatus: \"{status}\"\npart_of: \"{part_of}\"\n_born: \"2026-12-25T08:00:00.000000Z\"\n_changed: \"2026-12-25T08:00:00.000000Z\"\n_change: \"not_said\"\n_version: \"1\"\n").into_bytes()
}

fn record_data(
    keys: &[&str],
    units: &[(&str, Vec<u8>)],
    scope_groups: &[&[(&str, Vec<u8>)]],
) -> Data {
    let mut d = Data::new();
    prefix(&mut d, keys);
    let ukeys: Vec<Key> = units
        .iter()
        .map(|(k, _)| Key::new(k.as_bytes().to_vec()))
        .collect();
    let uvals: Vec<Option<Vec<u8>>> = units.iter().map(|(_, v)| Some(v.clone())).collect();
    group(&mut d, ukeys, uvals);
    for g in scope_groups {
        let skeys: Vec<Key> = g
            .iter()
            .map(|(k, _)| Key::new(k.as_bytes().to_vec()))
            .collect();
        let svals: Vec<Option<Vec<u8>>> = g.iter().map(|(_, v)| Some(v.clone())).collect();
        group(&mut d, skeys, svals);
    }
    d
}

type FixtureKeys = Vec<&'static str>;
type FixtureRecords = Vec<(&'static str, Vec<u8>)>;

fn record_fixture() -> (FixtureKeys, FixtureRecords, FixtureRecords) {
    let keys = vec![
        "alpha",
        "alpha/scope/s1",
        "beta",
        "beta/scope/t1",
        "delta",
        "gamma",
        "ghost/state",
    ];
    let units = vec![
        (
            "alpha",
            record_unit_bytes("alpha", "active", "First unit", &["alpha-repo"]),
        ),
        (
            "beta",
            record_unit_bytes("beta", "active", "Second unit", &["beta-repo"]),
        ),
        (
            "delta",
            record_unit_bytes("delta", "closed", "Closed unit", &[]),
        ),
        (
            "gamma",
            record_unit_bytes("gamma", "active", "Third unit", &[]),
        ),
    ];
    let scopes = vec![
        (
            "alpha/scope/s1",
            record_scope_bytes("Do the first thing", "in_hand", "unit#alpha"),
        ),
        (
            "beta/scope/t1",
            record_scope_bytes("Wait for later", "waiting", "none"),
        ),
    ];
    (keys, units, scopes)
}

fn record_job(form: ListForm) -> Units {
    Units {
        caller: Caller::default(),
        form,
        record: true,
    }
}

// ULR-1 [the-record-r1]
#[test]
fn record_units_derive_the_next_move_in_hand_then_waiting_then_none_and_ignore_old_state() {
    let (keys, units, scopes) = record_fixture();
    let d = record_data(&keys, &units, &[&scopes[..]]);
    let job = record_job(ListForm::Active);
    planned(decide_units(&job, &d));
    let wire = text(&answer(&job, &d));
    assert!(wire.contains("\"record\":true"), "{wire}");
    assert!(
        !wire.contains("ghost"),
        "an old state key counts for nothing at format 2: {wire}"
    );
    assert!(
        wire.contains("{\"unit\":\"alpha\",\"status\":\"active\",\"objective\":\"First unit\",\"repos\":[\"alpha-repo\"],\"next_move\":\"the unit > s1\"}"),
        "{wire}"
    );
    assert!(
        wire.contains("{\"unit\":\"beta\",\"status\":\"active\",\"objective\":\"Second unit\",\"repos\":[\"beta-repo\"],\"next_move\":\"nothing > t1\"}"),
        "{wire}"
    );
    assert!(
        wire.contains("{\"unit\":\"gamma\",\"status\":\"active\",\"objective\":\"Third unit\",\"repos\":[],\"next_move\":null}"),
        "{wire}"
    );
    assert!(
        wire.contains("{\"unit\":\"delta\",\"status\":\"closed\",\"objective\":\"Closed unit\",\"repos\":[],\"next_move\":null}"),
        "{wire}"
    );

    let d = record_data(&keys, &units, &[&scopes[..]]);
    let job = record_job(ListForm::List);
    planned(decide_units(&job, &d));
    let wire = text(&answer(&job, &d));
    assert!(wire.contains("\"next_move\":\"the unit > s1\""), "{wire}");
    assert!(wire.contains("\"next_move\":\"nothing > t1\""), "{wire}");
    assert!(wire.contains("\"next_move\":null"), "{wire}");

    let d = record_data(&keys, &units, &[&scopes[1..2]]);
    let job = record_job(ListForm::One(b"beta".to_vec()));
    planned(decide_units(&job, &d));
    let wire = text(&answer(&job, &d));
    assert_eq!(wire.matches("\"unit\":\"").count(), 1, "{wire}");
    assert!(wire.contains("\"unit\":\"beta\""), "{wire}");
    assert!(wire.contains("\"next_move\":\"nothing > t1\""), "{wire}");

    let d = record_data(&keys, &units, &[&scopes[..1]]);
    let job = record_job(ListForm::Repo(b"alpha-repo".to_vec()));
    planned(decide_units(&job, &d));
    let wire = text(&answer(&job, &d));
    assert_eq!(wire.matches("\"unit\":\"").count(), 1, "{wire}");
    assert!(wire.contains("\"unit\":\"alpha\""), "{wire}");
    assert!(
        wire.contains("\"known_repos\":[\"alpha-repo\",\"beta-repo\"]"),
        "{wire}"
    );
    assert!(wire.contains("\"next_move\":\"the unit > s1\""), "{wire}");
}
