//! The record data wire's argument grammar, moved from the outside unit-record suite: the
//! frozen shell's refusals for the same words, options, counts and flags, answered by the
//! record engine in process.

#![cfg(test)]

mod support;

use std::path::PathBuf;

const U: &str = "wr";

/// The seeded unit the outside wire-refusals file built: two tasks, one finding and two
/// entries, so the cases that accept an argument read real data.
fn seed(label: &str) -> PathBuf {
    let sb = support::root(&format!("wire-{label}"));
    support::ok(
        &sb,
        "session.create",
        U,
        &[],
        &[
            ("objective", "compliance unit wr"),
            ("attention", "compliance fixture"),
        ],
    );
    support::ok(&sb, "task.add", U, &["t1"], &[("objective", "one")]);
    support::ok(&sb, "task.add", U, &["t2"], &[("objective", "two")]);
    support::ok(&sb, "finding.add", U, &["F1"], &[("summary", "a fact")]);
    support::ok(
        &sb,
        "entry.record",
        U,
        &[],
        &[
            ("what", "a first entry"),
            ("thread", "none"),
            ("date", "2026-09-27"),
            ("epoch", "1"),
        ],
    );
    support::ok(
        &sb,
        "entry.record",
        U,
        &[],
        &[
            ("what", "a second entry"),
            ("thread", "waiting"),
            ("date", "2026-09-27"),
            ("epoch", "2"),
        ],
    );
    sb
}

fn count(hay: &str, needle: &str) -> usize {
    hay.match_indices(needle).count()
}

#[test]
fn task_list_takes_the_four_words_it_took_never_any_other() {
    let sb = seed("words");
    support::refused(
        &sb,
        "task.list",
        U,
        &["bogus"],
        &[],
        "ERR_INVALID_ARGUMENT",
        "task.list takes TODO, IN_PROGRESS, DONE, or all: 'bogus'",
    );
    support::refused(
        &sb,
        "task.list",
        U,
        &["in_progress"],
        &[],
        "ERR_INVALID_ARGUMENT",
        "task.list takes TODO, IN_PROGRESS, DONE, or all: 'in_progress'",
    );
    let all = support::ok(&sb, "task.list", U, &["TODO"], &[]);
    assert!(all.contains("\"slug\":\"t1\""), "{all}");
    support::refused(
        &sb,
        "finding.list",
        U,
        &["bogus"],
        &[],
        "ERR_INVALID_ARGUMENT",
        "finding.list takes active or all: 'bogus'",
    );
    support::refused(
        &sb,
        "session.units",
        "/repo",
        &[],
        &[],
        "ERR_INVALID_ARGUMENT",
        "malformed repo '/repo'",
    );
}

#[test]
fn entry_list_takes_anchor_and_group_alone_and_reads_them() {
    let sb = seed("options");
    support::refused(
        &sb,
        "entry.list",
        U,
        &["--bogus"],
        &[],
        "ERR_INVALID_ARGUMENT",
        "unknown option '--bogus'",
    );
    support::refused(
        &sb,
        "entry.list",
        U,
        &["--anchor=AX"],
        &[],
        "ERR_INVALID_ARGUMENT",
        "unknown option '--anchor=AX'",
    );
    support::refused(
        &sb,
        "entry.list",
        U,
        &["--group=a.b"],
        &[],
        "ERR_INVALID_ARGUMENT",
        "malformed group in '--group=a.b'",
    );
    let anchored = support::ok(&sb, "entry.list", U, &["--anchor=A1"], &[]);
    assert_eq!(count(&anchored, "\"slug\":"), 2, "{anchored}");
    let grouped = support::ok(&sb, "entry.list", U, &["--group=g"], &[]);
    assert_eq!(count(&grouped, "\"slug\":"), 0, "{grouped}");
}

#[test]
fn task_add_refuses_an_argument_it_does_not_take() {
    let sb = seed("extra-task-add");
    support::refused(
        &sb,
        "task.add",
        U,
        &["t3", "extra"],
        &[],
        "ERR_INVALID_ARGUMENT",
        "unexpected argument 'extra'",
    );
}

#[test]
fn task_list_refuses_an_argument_it_does_not_take() {
    let sb = seed("extra-task-list");
    support::refused(
        &sb,
        "task.list",
        U,
        &["all", "extra"],
        &[],
        "ERR_INVALID_ARGUMENT",
        "unexpected argument 'extra'",
    );
}

#[test]
fn entry_get_refuses_an_argument_it_does_not_take() {
    let sb = seed("extra-entry-get");
    support::refused(
        &sb,
        "entry.get",
        U,
        &["2026-09-27-event-1", "extra"],
        &[],
        "ERR_INVALID_ARGUMENT",
        "unexpected argument 'extra'",
    );
}

#[test]
fn entry_record_refuses_an_argument_it_does_not_take() {
    let sb = seed("extra-entry-record");
    support::refused(
        &sb,
        "entry.record",
        U,
        &["extra"],
        &[],
        "ERR_INVALID_ARGUMENT",
        "unexpected argument 'extra'",
    );
}

#[test]
fn finding_get_refuses_an_argument_it_does_not_take() {
    let sb = seed("extra-finding-get");
    support::refused(
        &sb,
        "finding.get",
        U,
        &["F1", "extra"],
        &[],
        "ERR_INVALID_ARGUMENT",
        "unexpected argument 'extra'",
    );
}

#[test]
fn finding_list_refuses_an_argument_it_does_not_take() {
    let sb = seed("extra-finding-list");
    support::refused(
        &sb,
        "finding.list",
        U,
        &["all", "extra"],
        &[],
        "ERR_INVALID_ARGUMENT",
        "unexpected argument 'extra'",
    );
}

#[test]
fn session_load_refuses_an_argument_it_does_not_take() {
    let sb = seed("extra-session-load");
    support::refused(
        &sb,
        "session.load",
        U,
        &["extra"],
        &[],
        "ERR_INVALID_ARGUMENT",
        "unexpected argument 'extra'",
    );
}

#[test]
fn session_audit_refuses_an_argument_it_does_not_take() {
    let sb = seed("extra-session-audit");
    support::refused(
        &sb,
        "session.audit",
        U,
        &["extra"],
        &[],
        "ERR_INVALID_ARGUMENT",
        "unexpected argument 'extra'",
    );
}

#[test]
fn session_board_refuses_an_argument_it_does_not_take() {
    let sb = seed("extra-session-board");
    support::refused(
        &sb,
        "session.board",
        U,
        &["extra"],
        &[],
        "ERR_INVALID_ARGUMENT",
        "unexpected argument 'extra'",
    );
}

#[test]
fn the_stamp_door_refuses_an_argument_it_does_not_take() {
    let sb = seed("extra-session-stamp");
    let root = sb.to_string_lossy().into_owned().into_bytes();
    let store = ctx_record::store::Store::open(&root, b"unit");
    let f = ctx_record::sessions_door::stamp_call(
        store,
        U.as_bytes(),
        &[b"extra".to_vec()],
        &std::collections::HashMap::new(),
    )
    .err()
    .expect("an extra argument refuses");
    assert_eq!(
        String::from_utf8_lossy(&f.stderr),
        "session.stamp: error: unexpected argument 'extra' (ERR_INVALID_ARGUMENT)
"
    );
    assert_eq!(f.rc, 1);
}

#[test]
fn the_refs_door_refuses_a_malformed_unit() {
    let sb = seed("malformed-refs");
    let root = sb.to_string_lossy().into_owned().into_bytes();
    let store = ctx_record::store::Store::open(&root, b"unit");
    let f = ctx_record::sessions_door::refs_call(
        store,
        U.as_bytes(),
        &[b"a.b".to_vec()],
        &std::collections::HashMap::new(),
    )
    .err()
    .expect("a malformed ref refuses");
    assert_eq!(
        String::from_utf8_lossy(&f.stderr),
        "session.refs: error: malformed unit 'a.b' (ERR_INVALID_ARGUMENT)
"
    );
    assert_eq!(f.rc, 1);
}

#[test]
fn the_close_door_refuses_an_argument_it_does_not_take() {
    let sb = seed("extra-session-close");
    let root = sb.to_string_lossy().into_owned().into_bytes();
    let store = ctx_record::store::Store::open(&root, b"unit");
    let f = ctx_record::sessions_door::close_call(
        store,
        U.as_bytes(),
        &[b"extra".to_vec()],
        &std::collections::HashMap::new(),
    )
    .err()
    .expect("an extra argument refuses");
    assert_eq!(
        String::from_utf8_lossy(&f.stderr),
        "session.close: error: unexpected argument 'extra' (ERR_INVALID_ARGUMENT)
"
    );
    assert_eq!(f.rc, 1);
}

#[test]
fn the_reopen_door_refuses_a_missing_unit() {
    let sb = seed("missing-session-reopen");
    let root = sb.to_string_lossy().into_owned().into_bytes();
    let store = ctx_record::store::Store::open(&root, b"unit");
    let f =
        ctx_record::sessions_door::reopen_call(store, b"", &[], &std::collections::HashMap::new())
            .err()
            .expect("a missing unit refuses");
    assert_eq!(
        String::from_utf8_lossy(&f.stderr),
        "session.reopen: error: missing the unit (ERR_INVALID_ARGUMENT)
"
    );
    assert_eq!(f.rc, 1);
}

#[test]
fn the_close_and_reopen_doors_answer_todays_bytes() {
    let sb = support::root("session-close-open");
    support::ok(
        &sb,
        "session.create",
        U,
        &[],
        &[
            ("objective", "a unit that closes"),
            ("attention", "the fixture"),
        ],
    );
    assert_eq!(
        support::ok(&sb, "session.close", U, &[], &[]),
        "{\"unit\":\"wr\",\"status\":\"CLOSED\",\"open_tasks\":[],\"audit\":{\"unit\":\"wr\",\"clean\":true,\"findings\":[],\"open_threads\":[]}}\n"
    );
    assert_eq!(
        support::ok(&sb, "session.reopen", U, &[], &[]),
        "{\"unit\":\"wr\",\"status\":\"ACTIVE\"}\n"
    );
}

#[test]
fn search_query_takes_a_number_a_listed_entity_and_a_lowercase_mode() {
    let sb = seed("search");
    let q = [("query", "entry")];
    support::refused(
        &sb,
        "search.query",
        U,
        &["--limit=x"],
        &q,
        "ERR_INVALID_ARGUMENT",
        "--limit takes a number, 0 for every result: 'x'",
    );
    support::refused(
        &sb,
        "search.query",
        U,
        &["--entity=bogus"],
        &q,
        "ERR_INVALID_ARGUMENT",
        "unknown entity type 'bogus' (session, task, entry, finding, lane, lane_entry, all)",
    );
    support::refused(
        &sb,
        "search.query",
        U,
        &["--mode=Fuzzy"],
        &q,
        "ERR_INVALID_ARGUMENT",
        "malformed mode 'Fuzzy'",
    );
    support::refused(
        &sb,
        "search.query",
        U,
        &["--bogus"],
        &q,
        "ERR_INVALID_ARGUMENT",
        "unknown option '--bogus'",
    );
    let limited = support::ok(&sb, "search.query", U, &["--limit=1"], &q);
    assert!(limited.contains("\"total_matches\":2"), "{limited}");
    assert_eq!(count(&limited, "\"entity_id\":"), 1, "{limited}");
}

#[test]
fn the_closer_index_is_named_in_a_target_refusal_as_the_shell_did() {
    let sb = seed("closer");
    support::refused(
        &sb,
        "entry.record",
        U,
        &[],
        &[
            ("what", "closing"),
            ("date", "2026-09-27"),
            ("epoch", "3"),
            ("closers.count", "1"),
            ("closers.1.kind", "CLOSES"),
            ("closers.1.targets.count", "1"),
            ("closers.1.targets.1", "t1"),
            ("closers.1.verdict", "done"),
            ("closers.1.reason", "closes it"),
        ],
        "ERR_INVALID_ARGUMENT",
        "closers.1 target 't1' is not a date-slug",
    );
}

#[test]
fn no_state_refs_wire_is_answered_as_the_shell_refused_it() {
    let sb = seed("staterefs");
    let f = match support::call(&sb, "state.refs", U, &[], &[], b"") {
        Ok(_) => panic!("state.refs answered"),
        Err(f) => f,
    };
    assert_eq!(
        String::from_utf8_lossy(&f.stderr),
        "state.refs: error: unknown function 'state.refs' (ERR_CAPABILITY_UNSUPPORTED)\n"
    );
    assert_eq!(f.rc, 2);
}

#[test]
fn the_shells_own_lines_stay_for_the_arguments_around_a_target_a_ref_and_a_refload() {
    let sb = seed("targets");
    support::refused(
        &sb,
        "session.refs_to",
        "",
        &[],
        &[],
        "ERR_INVALID_ARGUMENT",
        "session.refs_to takes the target and an optional all",
    );
    support::refused(
        &sb,
        "session.refs_to",
        U,
        &["all", "extra"],
        &[],
        "ERR_INVALID_ARGUMENT",
        "session.refs_to takes the target and an optional all",
    );
    support::refused(
        &sb,
        "session.refs_to",
        U,
        &["every"],
        &[],
        "ERR_INVALID_ARGUMENT",
        "session.refs_to takes all or nothing after the target: 'every'",
    );
    let all = support::ok(&sb, "session.refs_to", U, &["all"], &[]);
    assert!(all.contains("\"unit\":\"wr\""), "{all}");
    support::refused(
        &sb,
        "session.refload",
        "",
        &[],
        &[],
        "ERR_INVALID_ARGUMENT",
        "missing the unit",
    );
    support::refused(
        &sb,
        "task.get",
        "",
        &[],
        &[],
        "ERR_INVALID_ARGUMENT",
        "missing the unit",
    );
    support::refused(
        &sb,
        "task.get",
        U,
        &[],
        &[],
        "ERR_INVALID_ARGUMENT",
        "missing the task slug",
    );
    support::refused(
        &sb,
        "finding.get",
        U,
        &[],
        &[],
        "ERR_INVALID_ARGUMENT",
        "missing the finding NAME",
    );
    support::refused(
        &sb,
        "lane.get",
        U,
        &[],
        &[],
        "ERR_INVALID_ARGUMENT",
        "missing the lane",
    );
    support::refused(
        &sb,
        "finding.supersede",
        U,
        &["F1"],
        &[],
        "ERR_INVALID_ARGUMENT",
        "finding.supersede takes the unit, OLD, and NEW",
    );
    support::refused(
        &sb,
        "session.units",
        "",
        &[],
        &[],
        "ERR_INVALID_ARGUMENT",
        "missing the repo",
    );
}

#[test]
fn an_empty_search_mode_is_no_mode_at_all() {
    let sb = seed("mode");
    support::refused(
        &sb,
        "search.query",
        U,
        &["--mode="],
        &[("query", "entry")],
        "ERR_CAPABILITY_UNSUPPORTED",
        "mode '' is not supported; answerable modes: exact",
    );
}
