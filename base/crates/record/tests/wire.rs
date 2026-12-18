//! The record data wire's argument grammar, moved from the outside unit-record suite: the
//! frozen shell's refusals for the same words, options, counts and flags, answered by the
//! record engine in process.

#![cfg(test)]

mod support;

use std::collections::HashMap;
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

/// One writing door the support harness does not route, called in process over the case's
/// drawer with its one newline, as support::ok answers a routed function.
fn session_answer(
    sb: &std::path::Path,
    verb: &str,
    args: &[&str],
    payload: &[(&str, &str)],
) -> String {
    let root = sb.to_string_lossy().into_owned().into_bytes();
    let store = ctx_record::store::Store::open(&root, b"unit");
    let args: Vec<Vec<u8>> = args.iter().map(|a| a.as_bytes().to_vec()).collect();
    let mut p: HashMap<Vec<u8>, Vec<u8>> = HashMap::new();
    for (k, v) in payload {
        p.insert(k.as_bytes().to_vec(), v.as_bytes().to_vec());
    }
    let answered = match verb {
        "session.stamp" => ctx_record::sessions_door::stamp_call(store, U.as_bytes(), &args, &p),
        "session.objective" => {
            ctx_record::sessions_door::objective_call(store, U.as_bytes(), &args, &p)
        }
        "session.refs" => ctx_record::sessions_door::refs_call(store, U.as_bytes(), &args, &p),
        other => panic!("not a writing door this harness calls directly: {other}"),
    };
    let out = answered
        .unwrap_or_else(|f| panic!("{verb} refused: {}", String::from_utf8_lossy(&f.stderr)))
        .out;
    let mut s = String::from_utf8(out).expect("a utf8 answer");
    if !s.ends_with('\n') {
        s.push('\n');
    }
    s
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
    let todo = support::ok(&sb, "task.list", U, &["TODO"], &[]);
    assert_eq!(
        todo,
        "{\"unit\":\"wr\",\"tasks\":[{\"slug\":\"t1\",\"status\":\"TODO\",\"objective\":\"one\"},{\"slug\":\"t2\",\"status\":\"TODO\",\"objective\":\"two\"}]}\n"
    );
    let all = support::ok(&sb, "task.list", U, &["all"], &[]);
    assert_eq!(
        all,
        "{\"unit\":\"wr\",\"tasks\":[{\"slug\":\"t1\",\"status\":\"TODO\",\"objective\":\"one\"},{\"slug\":\"t2\",\"status\":\"TODO\",\"objective\":\"two\"}]}\n"
    );
    assert_eq!(
        support::ok(&sb, "task.list", U, &["IN_PROGRESS"], &[]),
        "{\"unit\":\"wr\",\"tasks\":[]}\n"
    );
    assert_eq!(
        support::ok(&sb, "task.list", U, &["DONE"], &[]),
        "{\"unit\":\"wr\",\"tasks\":[]}\n"
    );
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
fn task_add_builds_the_add_job_and_puts_its_answer_back() {
    let sb = seed("add");
    let ans = support::ok(&sb, "task.add", U, &["t3"], &[("objective", "three")]);
    assert_eq!(
        ans,
        "{\"unit\":\"wr\",\"task\":{\"slug\":\"t3\",\"ordinal\":3,\"status\":\"TODO\",\"objective\":\"three\",\"refs\":[],\"description\":null,\"criteria\":null,\"details\":null,\"extra_fields\":[],\"head_text\":null,\"extra_lines\":[],\"next\":null}}\n"
    );
    assert_eq!(
        support::ok(&sb, "task.get", U, &["t3"], &[]),
        ans,
        "task.add's answer reads back through task.get"
    );
}

#[test]
fn task_update_builds_the_update_job_and_puts_its_answer_back() {
    let sb = seed("update");
    let ans = support::ok(
        &sb,
        "task.update",
        U,
        &["t1"],
        &[("objective", "one, reworded"), ("desc", "a description")],
    );
    assert_eq!(
        ans,
        "{\"unit\":\"wr\",\"task\":{\"slug\":\"t1\",\"ordinal\":1,\"status\":\"TODO\",\"objective\":\"one, reworded\",\"refs\":[],\"description\":\"a description\",\"criteria\":null,\"details\":null,\"extra_fields\":[],\"head_text\":null,\"extra_lines\":[],\"next\":\"task\"}}\n"
    );
    assert_eq!(
        support::ok(&sb, "task.get", U, &["t1"], &[]),
        ans,
        "task.update's answer reads back through task.get"
    );
}

#[test]
fn task_start_builds_the_start_job_and_puts_its_answer_back() {
    let sb = seed("start");
    let ans = support::ok(&sb, "task.start", U, &["t1"], &[]);
    assert_eq!(
        ans,
        "{\"unit\":\"wr\",\"task\":{\"slug\":\"t1\",\"status\":\"IN_PROGRESS\",\"objective\":\"one\"}}\n"
    );
    assert_eq!(
        support::ok(&sb, "task.get", U, &["t1"], &[]),
        "{\"unit\":\"wr\",\"task\":{\"slug\":\"t1\",\"ordinal\":1,\"status\":\"IN_PROGRESS\",\"objective\":\"one\",\"refs\":[],\"description\":null,\"criteria\":null,\"details\":null,\"extra_fields\":[],\"head_text\":null,\"extra_lines\":[],\"next\":\"task\"}}\n",
        "task.start's landed status reads back through task.get"
    );
}

#[test]
fn task_complete_builds_the_complete_job_and_puts_its_answer_back() {
    let sb = seed("complete");
    let ans = support::ok(
        &sb,
        "task.complete",
        U,
        &["t1"],
        &[("evidence", "ran the suite"), ("date", "1999-12-31")],
    );
    assert_eq!(
        ans,
        "{\"unit\":\"wr\",\"task\":{\"slug\":\"t1\",\"status\":\"DONE\",\"objective\":\"one\"},\"receipt\":{\"kind\":\"entry\",\"slug\":\"1999-12-31-t1-completed\",\"occurrence\":1,\"seq\":4,\"anchor\":\"A1\",\"what\":\"backlog/t1: DONE (ran the suite)\",\"group\":null,\"rhythm\":null,\"knowledge\":false,\"thread\":\"none\",\"legacy_status\":null,\"refs\":[],\"closers\":[],\"extra_fields\":[],\"head_text\":null,\"extra_lines\":[],\"next\":null}}\n"
    );
    let shown = support::ok(&sb, "entry.get", U, &["1999-12-31-t1-completed"], &[]);
    assert!(
        shown.contains("\"what\":\"backlog/t1: DONE (ran the suite)\""),
        "{shown}"
    );
}

#[test]
fn task_reopen_builds_the_reopen_job_and_puts_its_answer_back() {
    let sb = seed("reopen");
    support::ok(&sb, "task.start", U, &["t1"], &[]);
    let ans = support::ok(&sb, "task.reopen", U, &["t1"], &[]);
    assert_eq!(
        ans,
        "{\"unit\":\"wr\",\"task\":{\"slug\":\"t1\",\"status\":\"TODO\",\"objective\":\"one\"}}\n"
    );
    assert_eq!(
        support::ok(&sb, "task.get", U, &["t1"], &[]),
        "{\"unit\":\"wr\",\"task\":{\"slug\":\"t1\",\"ordinal\":1,\"status\":\"TODO\",\"objective\":\"one\",\"refs\":[],\"description\":null,\"criteria\":null,\"details\":null,\"extra_fields\":[],\"head_text\":null,\"extra_lines\":[],\"next\":\"task\"}}\n",
        "task.reopen's landed status reads back through task.get"
    );
}

#[test]
fn task_drop_builds_the_drop_job_and_puts_its_answer_back() {
    let sb = seed("drop");
    let ans = support::ok(
        &sb,
        "task.drop",
        U,
        &["t1"],
        &[("reason", "not needed"), ("date", "1999-12-31")],
    );
    assert_eq!(
        ans,
        "{\"unit\":\"wr\",\"slug\":\"t1\",\"receipt\":{\"kind\":\"entry\",\"slug\":\"1999-12-31-t1-dropped\",\"occurrence\":1,\"seq\":4,\"anchor\":\"A1\",\"what\":\"backlog/t1: DROPPED (not needed)\",\"group\":null,\"rhythm\":null,\"knowledge\":false,\"thread\":\"none\",\"legacy_status\":null,\"refs\":[],\"closers\":[],\"extra_fields\":[],\"head_text\":null,\"extra_lines\":[],\"next\":null}}\n"
    );
    assert_eq!(
        support::ok(&sb, "task.list", U, &["all"], &[]),
        "{\"unit\":\"wr\",\"tasks\":[{\"slug\":\"t2\",\"status\":\"TODO\",\"objective\":\"two\"}]}\n",
        "task.drop's landed removal reads back through task.list"
    );
}

#[test]
fn task_get_builds_the_show_job_and_puts_its_answer_back() {
    let sb = seed("get");
    let ans = support::ok(&sb, "task.get", U, &["t1"], &[]);
    assert_eq!(
        ans,
        "{\"unit\":\"wr\",\"task\":{\"slug\":\"t1\",\"ordinal\":1,\"status\":\"TODO\",\"objective\":\"one\",\"refs\":[],\"description\":null,\"criteria\":null,\"details\":null,\"extra_fields\":[],\"head_text\":null,\"extra_lines\":[],\"next\":\"task\"}}\n"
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
        &HashMap::new(),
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
        &HashMap::new(),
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
        &HashMap::new(),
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
    let f = ctx_record::sessions_door::reopen_call(store, b"", &[], &HashMap::new())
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
fn session_create_builds_the_create_job_and_puts_its_answer_back() {
    let sb = support::root("session-create-answer");
    let ans = support::ok(
        &sb,
        "session.create",
        U,
        &[],
        &[
            ("objective", "a unit that opens"),
            ("attention", "the fixture"),
        ],
    );
    assert_eq!(
        ans,
        "{\"unit\":\"wr\",\"state\":{\"unit\":\"wr\",\"status\":\"ACTIVE\",\"current_anchor\":\"A1\",\"objective\":\"a unit that opens\",\"repos\":[],\"ref_sessions\":null,\"extra_fields\":[],\"extra_lines\":[]}}\n"
    );
    let loaded = support::ok(&sb, "session.load", U, &[], &[]);
    assert!(
        loaded.starts_with(
            "{\"unit\":\"wr\",\"state\":{\"unit\":\"wr\",\"status\":\"ACTIVE\",\
             \"current_anchor\":\"A1\",\"objective\":\"a unit that opens\",\"repos\":[],\
             \"ref_sessions\":null,\"extra_fields\":[],\"extra_lines\":[]},"
        ),
        "{loaded}"
    );
}

#[test]
fn session_stamp_builds_the_stamp_job_and_puts_its_answer_back() {
    let sb = seed("stamp-answer");
    let ans = session_answer(&sb, "session.stamp", &[], &[("date", "1999-12-31")]);
    assert_eq!(
        ans,
        "{\"unit\":\"wr\",\"previous_anchor\":\"A1\",\"current_anchor\":\"A2\",\"receipt\":{\"kind\":\"anchor\",\"seq\":4,\"anchor\":\"A2\",\"date\":\"1999-12-31\",\"continues\":null,\"attention\":null,\"head_text\":null,\"extra_lines\":[],\"next\":null}}\n"
    );
    let loaded = support::ok(&sb, "session.load", U, &[], &[]);
    assert!(
        loaded.contains(
            "\"state\":{\"unit\":\"wr\",\"status\":\"ACTIVE\",\"current_anchor\":\"A2\",\
             \"objective\":\"compliance unit wr\""
        ),
        "{loaded}"
    );
}

#[test]
fn session_objective_builds_the_objective_job_and_puts_its_answer_back() {
    let sb = seed("objective-answer");
    let ans = session_answer(
        &sb,
        "session.objective",
        &[],
        &[("objective", "a clearer objective"), ("date", "1999-12-31")],
    );
    assert_eq!(
        ans,
        "{\"unit\":\"wr\",\"previous_objective\":\"compliance unit wr\",\"objective\":\"a clearer objective\",\"receipt\":{\"kind\":\"entry\",\"slug\":\"1999-12-31-objective\",\"occurrence\":1,\"seq\":4,\"anchor\":\"A1\",\"what\":\"objective reworded from \\\"compliance unit wr\\\" to \\\"a clearer objective\\\"\",\"group\":null,\"rhythm\":null,\"knowledge\":false,\"thread\":\"none\",\"legacy_status\":null,\"refs\":[],\"closers\":[],\"extra_fields\":[],\"head_text\":null,\"extra_lines\":[],\"next\":null}}\n"
    );
    let loaded = support::ok(&sb, "session.load", U, &[], &[]);
    assert!(
        loaded.contains(
            "\"state\":{\"unit\":\"wr\",\"status\":\"ACTIVE\",\"current_anchor\":\"A1\",\
             \"objective\":\"a clearer objective\""
        ),
        "{loaded}"
    );
}

#[test]
fn session_refs_builds_the_refs_job_and_puts_its_answer_back() {
    let sb = seed("refs-answer");
    support::ok(
        &sb,
        "session.create",
        "v",
        &[],
        &[
            ("objective", "a referee unit"),
            ("attention", "the fixture"),
        ],
    );
    let ans = session_answer(&sb, "session.refs", &["v"], &[]);
    assert_eq!(ans, "{\"unit\":\"wr\",\"ref_sessions\":[\"v\"]}\n");
    let loaded = support::ok(&sb, "session.load", U, &[], &[]);
    assert!(loaded.contains("\"ref_sessions\":[\"v\"]"), "{loaded}");
    assert!(loaded.contains("\"unit\":\"v\""), "{loaded}");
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

#[test]
fn entry_get_builds_the_get_job_and_puts_its_answer_back() {
    let sb = seed("entry-get-answer");
    let ans = support::ok(&sb, "entry.get", U, &["2026-09-27-event-1"], &[]);
    assert_eq!(
        ans,
        "{\"unit\":\"wr\",\"entry\":{\"kind\":\"entry\",\"slug\":\"2026-09-27-event-1\",\"occurrence\":1,\"seq\":2,\"anchor\":\"A1\",\"what\":\"a first entry\",\"group\":null,\"rhythm\":null,\"knowledge\":false,\"thread\":\"none\",\"legacy_status\":null,\"refs\":[],\"closers\":[],\"extra_fields\":[],\"head_text\":null,\"extra_lines\":[],\"closed\":false,\"closed_by\":null,\"close_reason\":null,\"next\":\"entry\"}}\n"
    );
    let listed = support::ok(&sb, "entry.list", U, &[], &[]);
    assert_eq!(
        listed,
        "{\"unit\":\"wr\",\"entries\":[{\"slug\":\"2026-09-27-event-1\",\"occurrence\":1,\"anchor\":\"A1\",\"what\":\"a first entry\",\"group\":null,\"rhythm\":null},{\"slug\":\"2026-09-27-event-2\",\"occurrence\":1,\"anchor\":\"A1\",\"what\":\"a second entry\",\"group\":null,\"rhythm\":null}]}\n"
    );
}

#[test]
fn entry_closure_builds_the_closure_job_and_puts_its_answer_back() {
    let sb = seed("entry-closure-answer");
    let recorded = support::ok(
        &sb,
        "entry.record",
        U,
        &[],
        &[
            ("what", "a closer"),
            ("thread", "none"),
            ("slug", "2026-09-27-closer"),
            ("closers.count", "1"),
            ("closers.1.kind", "CLOSES"),
            ("closers.1.targets.count", "1"),
            ("closers.1.targets.1", "2026-09-27-event-1"),
            ("closers.1.verdict", "done"),
            ("closers.1.reason", "resolved"),
        ],
    );
    assert!(
        recorded.contains("\"slug\":\"2026-09-27-closer\""),
        "{recorded}"
    );
    let ans = support::ok(&sb, "entry.closure", U, &["2026-09-27-event-1"], &[]);
    assert_eq!(
        ans,
        "{\"unit\":\"wr\",\"slug\":\"2026-09-27-event-1\",\"occurrence\":1,\"closed\":true,\"closers\":[{\"by\":\"2026-09-27-closer\",\"by_anchor\":\"A1\",\"closer\":{\"kind\":\"CLOSES\",\"targets\":[\"2026-09-27-event-1\"],\"verdict\":\"done\",\"reason\":\"resolved\",\"extra_text\":null}}]}\n"
    );
    let shown = support::ok(&sb, "entry.get", U, &["2026-09-27-event-1"], &[]);
    assert!(
        shown.contains("\"closed\":true,\"closed_by\":\"2026-09-27-closer\",\"close_reason\":\"done: resolved\""),
        "{shown}"
    );
}

#[test]
fn finding_get_builds_the_get_job_and_puts_its_answer_back() {
    let sb = seed("finding-get-answer");
    let ans = support::ok(&sb, "finding.get", U, &["F1"], &[]);
    assert_eq!(
        ans,
        "{\"unit\":\"wr\",\"finding\":{\"name\":\"F1\",\"ordinal\":1,\"supersedes\":null,\"refs\":[],\"summary\":\"a fact\",\"extra_fields\":[],\"head_text\":null,\"extra_lines\":[],\"superseded_by\":null,\"active\":true,\"next\":null}}\n"
    );
}

#[test]
fn finding_list_builds_the_list_job_and_puts_its_answer_back() {
    let sb = seed("finding-list-answer");
    let all = support::ok(&sb, "finding.list", U, &["all"], &[]);
    assert_eq!(
        all,
        "{\"unit\":\"wr\",\"findings\":[{\"name\":\"F1\",\"summary\":\"a fact\",\"refs\":[],\"supersedes\":null,\"active\":true}]}\n"
    );
    assert_eq!(
        support::ok(&sb, "finding.list", U, &["active"], &[]),
        all,
        "the active list answers the one active finding as the all list does"
    );
}

#[test]
fn finding_add_builds_the_add_job_and_puts_its_answer_back() {
    let sb = seed("finding-add-answer");
    let ans = support::ok(
        &sb,
        "finding.add",
        U,
        &["F2"],
        &[("summary", "a second fact")],
    );
    assert_eq!(
        ans,
        "{\"unit\":\"wr\",\"finding\":{\"name\":\"F2\",\"ordinal\":2,\"supersedes\":null,\"refs\":[],\"summary\":\"a second fact\",\"extra_fields\":[],\"head_text\":null,\"extra_lines\":[],\"superseded_by\":null,\"active\":true,\"next\":null}}\n"
    );
    assert_eq!(
        support::ok(&sb, "finding.get", U, &["F2"], &[]),
        ans,
        "finding.add's answer reads back through finding.get"
    );
}

#[test]
fn finding_update_builds_the_update_job_and_puts_its_answer_back() {
    let sb = seed("finding-update-answer");
    let ans = support::ok(
        &sb,
        "finding.update",
        U,
        &["F1"],
        &[
            ("summary", "an updated fact"),
            ("refs.count", "1"),
            ("refs.1", "file#docs/a.md"),
        ],
    );
    assert_eq!(
        ans,
        "{\"unit\":\"wr\",\"finding\":{\"name\":\"F1\",\"ordinal\":1,\"supersedes\":null,\"refs\":[\"file#docs/a.md\"],\"summary\":\"an updated fact\",\"extra_fields\":[],\"head_text\":null,\"extra_lines\":[],\"superseded_by\":null,\"active\":true,\"next\":null}}\n"
    );
    assert_eq!(
        support::ok(&sb, "finding.get", U, &["F1"], &[]),
        ans,
        "finding.update's answer reads back through finding.get"
    );
}

#[test]
fn finding_supersede_builds_the_supersede_job_and_puts_its_answer_back() {
    let sb = seed("finding-supersede-answer");
    let ans = support::ok(
        &sb,
        "finding.supersede",
        U,
        &["F1", "F2"],
        &[("summary", "a successor")],
    );
    assert_eq!(
        ans,
        "{\"unit\":\"wr\",\"superseded\":\"F1\",\"finding\":{\"name\":\"F2\",\"ordinal\":2,\"supersedes\":{\"name\":\"F1\",\"reason\":\"superseded\"},\"refs\":[],\"summary\":\"a successor\",\"extra_fields\":[],\"head_text\":null,\"extra_lines\":[],\"superseded_by\":null,\"active\":true,\"next\":null}}\n"
    );
    let old = support::ok(&sb, "finding.get", U, &["F1"], &[]);
    assert!(
        old.contains("\"superseded_by\":\"F2\",\"active\":false"),
        "{old}"
    );
    assert_eq!(
        support::ok(&sb, "finding.list", U, &["active"], &[]),
        "{\"unit\":\"wr\",\"findings\":[{\"name\":\"F2\",\"summary\":\"a successor\",\"refs\":[],\"supersedes\":\"F1\",\"active\":true}]}\n",
        "the active list leaves the superseded finding out"
    );
}

#[test]
fn finding_drop_builds_the_drop_job_and_puts_its_answer_back() {
    let sb = seed("finding-drop-answer");
    assert_eq!(
        support::ok(&sb, "finding.drop", U, &["F1"], &[]),
        "{\"unit\":\"wr\",\"name\":\"F1\"}\n"
    );
    assert_eq!(
        support::ok(&sb, "finding.list", U, &["all"], &[]),
        "{\"unit\":\"wr\",\"findings\":[]}\n",
        "finding.drop's landed removal reads back through finding.list"
    );
}

#[test]
fn lane_record_builds_the_record_job_and_puts_its_answer_back() {
    let sb = seed("lane-record-answer");
    let created = match support::call(&sb, "lane.create", U, &["lane-1"], &[], b"# recipe\n") {
        Ok(out) => String::from_utf8(out).expect("a utf8 answer"),
        Err(f) => panic!(
            "lane.create refused: {}",
            String::from_utf8_lossy(&f.stderr)
        ),
    };
    assert_eq!(created, "{\"unit\":\"wr\",\"lane\":\"lane-1\"}");
    let ans = support::ok(
        &sb,
        "lane.record",
        U,
        &["lane-1"],
        &[
            ("what", "the event"),
            ("thread", "none"),
            ("slug", "2026-09-27-event-1790000020"),
        ],
    );
    assert_eq!(
        ans,
        "{\"unit\":\"wr\",\"lane\":\"lane-1\",\"entry\":{\"kind\":\"entry\",\"lane\":\"lane-1\",\"slug\":\"2026-09-27-event-1790000020\",\"occurrence\":1,\"seq\":1,\"anchor\":null,\"what\":\"the event\",\"group\":null,\"rhythm\":null,\"knowledge\":false,\"thread\":\"none\",\"legacy_status\":null,\"refs\":[],\"closers\":[],\"extra_fields\":[],\"head_text\":null,\"extra_lines\":[],\"next\":null}}\n"
    );
    assert_eq!(
        support::ok(&sb, "lane.get", U, &["lane-1", "journal"], &[]),
        "{\"unit\":\"wr\",\"lane\":\"lane-1\",\"artifact\":\"journal\",\"preamble\":\"\",\"items\":[{\"kind\":\"entry\",\"lane\":\"lane-1\",\"slug\":\"2026-09-27-event-1790000020\",\"occurrence\":1,\"seq\":1,\"anchor\":null,\"what\":\"the event\",\"group\":null,\"rhythm\":null,\"knowledge\":false,\"thread\":\"none\",\"legacy_status\":null,\"refs\":[],\"closers\":[],\"extra_fields\":[],\"head_text\":null,\"extra_lines\":[],\"next\":null}]}\n",
        "lane.record's answer reads back through lane.get"
    );
}
