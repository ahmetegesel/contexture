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

/// One reading door the support harness does not route, called in process over the case's
/// drawer with its one newline, as support::ok answers a routed function.
fn session_read(sb: &std::path::Path, verb: &str, unit: &str, args: &[&str]) -> String {
    let root = sb.to_string_lossy().into_owned().into_bytes();
    let store = ctx_record::store::Store::open(&root, b"unit");
    let args: Vec<Vec<u8>> = args.iter().map(|a| a.as_bytes().to_vec()).collect();
    let answered = match verb {
        "session.list" => ctx_record::sessions_door::list_call(store, unit.as_bytes(), &args),
        "session.active" => ctx_record::sessions_door::active_call(store, unit.as_bytes(), &args),
        other => panic!("not a reading door this harness calls directly: {other}"),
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

/// A lane artifact's stored path under the case's drawer.
fn lane_path(sb: &std::path::Path, lane: &str, artifact: &str) -> PathBuf {
    sb.join(".contexture/units")
        .join(U)
        .join("lanes")
        .join(lane)
        .join(format!("{artifact}.md"))
}

/// Plant one lane artifact's exact bytes, creating its folder.
fn plant_lane(sb: &std::path::Path, lane: &str, artifact: &str, bytes: &[u8]) {
    let path = lane_path(sb, lane, artifact);
    std::fs::create_dir_all(path.parent().expect("the lane folder")).expect("the lane folder");
    std::fs::write(&path, bytes).expect("the planted lane artifact");
}

/// One lane door call that must answer, its raw bytes with no newline added.
fn lane_answer(sb: &std::path::Path, verb: &str, args: &[&str], doc: &[u8]) -> String {
    match support::call(sb, verb, U, args, &[], doc) {
        Ok(out) => String::from_utf8(out).expect("a utf8 answer"),
        Err(f) => panic!("{verb} refused: {}", String::from_utf8_lossy(&f.stderr)),
    }
}

/// One lane door call that must refuse with the exact stderr line and rc 1, its document given.
fn lane_refused(
    sb: &std::path::Path,
    verb: &str,
    args: &[&str],
    doc: &[u8],
    code: &str,
    message: &str,
) {
    let f = match support::call(sb, verb, U, args, &[], doc) {
        Ok(_) => panic!("{verb} answered where it must refuse"),
        Err(f) => f,
    };
    let want = format!("{verb}: error: {message} ({code})\n");
    assert_eq!(String::from_utf8_lossy(&f.stderr), want, "{verb} stderr");
    assert_eq!(f.rc, 1, "{verb} rc");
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
    let full = support::ok(&sb, "search.query", U, &[], &q);
    assert_eq!(
        full,
        "{\"unit\":\"wr\",\"query\":\"entry\",\"mode\":\"exact\",\"total_matches\":2,\"results\":[{\"entity_type\":\"entry\",\"entity_id\":\"2026-09-27-event-1\",\"section\":\"journal\",\"snippet\":\"@entry 2026-09-27-event-1\",\"score\":0},{\"entity_type\":\"entry\",\"entity_id\":\"2026-09-27-event-2\",\"section\":\"journal\",\"snippet\":\"@entry 2026-09-27-event-2\",\"score\":0}]}\n"
    );
    let limited = support::ok(&sb, "search.query", U, &["--limit=1"], &q);
    assert_eq!(
        limited,
        "{\"unit\":\"wr\",\"query\":\"entry\",\"mode\":\"exact\",\"total_matches\":2,\"results\":[{\"entity_type\":\"entry\",\"entity_id\":\"2026-09-27-event-1\",\"section\":\"journal\",\"snippet\":\"@entry 2026-09-27-event-1\",\"score\":0}]}\n"
    );
    assert_eq!(
        support::ok(&sb, "search.query", U, &["--limit=0"], &q),
        full,
        "limit zero reads every result back as the unfiltered query does"
    );
    let second = support::ok(
        &sb,
        "search.query",
        U,
        &["--entity=entry"],
        &[("query", "second")],
    );
    assert_eq!(
        second,
        "{\"unit\":\"wr\",\"query\":\"second\",\"mode\":\"exact\",\"total_matches\":1,\"results\":[{\"entity_type\":\"entry\",\"entity_id\":\"2026-09-27-event-2\",\"section\":\"journal\",\"snippet\":\"a second entry\",\"score\":0}]}\n"
    );
    let matched = support::ok(&sb, "entry.get", U, &["2026-09-27-event-2"], &[]);
    assert!(
        matched.contains("\"what\":\"a second entry\""),
        "the search hit's entry reads back through entry.get: {matched}"
    );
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
    assert_eq!(
        all, "{\"unit\":\"wr\",\"referrers\":[],\"rows\":[]}\n",
        "session.refs_to answers the seeded unit's exact empty referrers and rows"
    );
    assert_eq!(
        support::ok(&sb, "session.refs_to", U, &[], &[]),
        all,
        "session.refs_to reads back the same answer without the all word"
    );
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

#[test]
fn lane_create_builds_the_create_job_and_puts_its_answer_back() {
    let sb = seed("lane-create-answer");
    let recipe = "# recipe grammar\nMISSION\n  GOAL: \"a stored recipe\"\n";
    assert_eq!(
        lane_answer(&sb, "lane.create", &["lane-1"], recipe.as_bytes()),
        "{\"unit\":\"wr\",\"lane\":\"lane-1\"}"
    );
    assert_eq!(
        support::ok(&sb, "lane.get", U, &["lane-1", "recipe"], &[]),
        "{\"unit\":\"wr\",\"lane\":\"lane-1\",\"artifact\":\"recipe\",\"content\":\"# recipe grammar\\nMISSION\\n  GOAL: \\\"a stored recipe\\\"\\n\"}\n"
    );
    assert_eq!(stored(&sb, U, "lane/lane-1/recipe"), recipe);
    assert_eq!(
        support::ok(&sb, "lane.get", U, &["lane-1", "journal"], &[]),
        "{\"unit\":\"wr\",\"lane\":\"lane-1\",\"artifact\":\"journal\",\"preamble\":\"\",\"items\":[]}\n"
    );
    assert!(
        stored(&sb, U, "lane/lane-1/journal").is_empty(),
        "the created lane's journal is an empty document"
    );
    assert_eq!(
        support::ok(&sb, "lane.get", U, &["lane-1", "report"], &[]),
        "{\"unit\":\"wr\",\"lane\":\"lane-1\",\"artifact\":\"report\",\"content\":null}\n"
    );

    // a recipe holding a carriage return lands byte for byte in lane.get and the stored file
    let crlf = "# recipe grammar\r\nMISSION\n  GOAL: \"a CRLF recipe\"\n";
    assert_eq!(
        lane_answer(&sb, "lane.create", &["up-cr"], crlf.as_bytes()),
        "{\"unit\":\"wr\",\"lane\":\"up-cr\"}"
    );
    assert_eq!(
        support::ok(&sb, "lane.get", U, &["up-cr", "recipe"], &[]),
        "{\"unit\":\"wr\",\"lane\":\"up-cr\",\"artifact\":\"recipe\",\"content\":\"# recipe grammar\\r\\nMISSION\\n  GOAL: \\\"a CRLF recipe\\\"\\n\"}\n"
    );
    assert_eq!(
        std::fs::read(lane_path(&sb, "up-cr", "recipe")).expect("the stored recipe"),
        crlf.as_bytes()
    );

    // an existing lane refuses and its recipe stays unchanged
    support::refused(
        &sb,
        "lane.create",
        U,
        &["lane-1"],
        &[],
        "ERR_ENTITY_EXISTS",
        "lane 'lane-1' already exists in unit 'wr'",
    );
    assert_eq!(stored(&sb, U, "lane/lane-1/recipe"), recipe);

    // replace over an unstarted lane answers as create, rewriting the recipe alone
    assert_eq!(
        lane_answer(&sb, "lane.write_report", &["lane-1"], b"the kept report\n"),
        "{\"unit\":\"wr\",\"lane\":\"lane-1\",\"bytes\":16}"
    );
    let new = "# the replaced recipe\nMISSION\n  GOAL: \"the second brief\"\n";
    assert_eq!(
        lane_answer(&sb, "lane.create", &["lane-1", "replace"], new.as_bytes()),
        "{\"unit\":\"wr\",\"lane\":\"lane-1\"}"
    );
    assert_eq!(stored(&sb, U, "lane/lane-1/recipe"), new);
    assert_eq!(stored(&sb, U, "lane/lane-1/report"), "the kept report\n");
    assert_eq!(
        support::ok(&sb, "lane.get", U, &["lane-1", "journal"], &[]),
        "{\"unit\":\"wr\",\"lane\":\"lane-1\",\"artifact\":\"journal\",\"preamble\":\"\",\"items\":[]}\n"
    );

    // replace over a lane with no journal document stores the recipe and leaves the journal absent
    plant_lane(&sb, "doc-lane", "recipe", b"# a recipe with no journal\n");
    assert_eq!(
        lane_answer(&sb, "lane.create", &["doc-lane", "replace"], new.as_bytes()),
        "{\"unit\":\"wr\",\"lane\":\"doc-lane\"}"
    );
    assert_eq!(stored(&sb, U, "lane/doc-lane/recipe"), new);
    assert!(
        !lane_path(&sb, "doc-lane", "journal").exists(),
        "replace over an absent journal leaves it absent"
    );
    assert_eq!(
        support::ok(&sb, "lane.get", U, &["doc-lane", "journal"], &[]),
        "{\"unit\":\"wr\",\"lane\":\"doc-lane\",\"artifact\":\"journal\",\"preamble\":null,\"items\":[]}\n"
    );

    // replace on a lane that does not exist refuses and creates nothing
    support::refused(
        &sb,
        "lane.create",
        U,
        &["no-lane", "replace"],
        &[],
        "ERR_ENTITY_NOT_FOUND",
        "lane 'no-lane' not found in unit 'wr'",
    );
    assert!(!lane_path(&sb, "no-lane", "recipe").exists());

    // replace over a started lane refuses: an entry journal, an anchor alone, and a preamble
    support::ok(
        &sb,
        "lane.record",
        U,
        &["lane-1"],
        &[
            ("what", "the first event"),
            ("thread", "none"),
            ("slug", "2026-09-27-event-1790000030"),
        ],
    );
    let journal_before = stored(&sb, U, "lane/lane-1/journal");
    support::refused(
        &sb,
        "lane.create",
        U,
        &["lane-1", "replace"],
        &[],
        "ERR_INVALID_TRANSITION",
        "lane 'lane-1' is started; lane.create replace moves only from an unstarted lane; a started lane takes a new lane",
    );
    assert_eq!(stored(&sb, U, "lane/lane-1/recipe"), new);
    assert_eq!(stored(&sb, U, "lane/lane-1/journal"), journal_before);
    assert_eq!(stored(&sb, U, "lane/lane-1/report"), "the kept report\n");
    for (lane, journal) in [
        ("anchor-lane", "@anchor A1\n"),
        ("preamble-lane", "a legacy prose preamble, no item\n"),
    ] {
        assert_eq!(
            lane_answer(&sb, "lane.create", &[lane], recipe.as_bytes()),
            format!("{{\"unit\":\"wr\",\"lane\":\"{lane}\"}}")
        );
        plant_lane(&sb, lane, "journal", journal.as_bytes());
        support::refused(
            &sb,
            "lane.create",
            U,
            &[lane, "replace"],
            &[],
            "ERR_INVALID_TRANSITION",
            &format!(
                "lane '{lane}' is started; lane.create replace moves only from an unstarted lane; a started lane takes a new lane"
            ),
        );
        assert_eq!(stored(&sb, U, &format!("lane/{lane}/recipe")), recipe);
        assert_eq!(
            std::fs::read_to_string(lane_path(&sb, lane, "journal")).expect("the planted journal"),
            journal
        );
    }

    // the optional third argument takes replace alone; anything else refuses and writes nothing
    support::refused(
        &sb,
        "lane.create",
        U,
        &["fresh-lane", "bogus"],
        &[],
        "ERR_INVALID_ARGUMENT",
        "lane.create takes the mode replace: 'bogus'",
    );
    support::refused(
        &sb,
        "lane.create",
        U,
        &["fresh-lane", ""],
        &[],
        "ERR_INVALID_ARGUMENT",
        "lane.create takes the mode replace: ''",
    );
    support::refused(
        &sb,
        "lane.create",
        U,
        &["fresh-lane", "replace", "x"],
        &[],
        "ERR_INVALID_ARGUMENT",
        "unexpected argument 'x'",
    );
    assert!(!lane_path(&sb, "fresh-lane", "recipe").exists());

    // a lane folder without an artifact is no lane: get and record refuse it, create lands beside it
    let ghost = lane_path(&sb, "ghost", "recipe");
    std::fs::create_dir_all(ghost.parent().expect("the ghost folder")).expect("the ghost folder");
    std::fs::write(
        ghost.parent().expect("the ghost folder").join("notes.txt"),
        "a stray file, no lane artifact\n",
    )
    .expect("the stray notes");
    support::refused(
        &sb,
        "lane.get",
        U,
        &["ghost", "recipe"],
        &[],
        "ERR_ENTITY_NOT_FOUND",
        "lane 'ghost' not found in unit 'wr'",
    );
    support::refused(
        &sb,
        "lane.record",
        U,
        &["ghost"],
        &[],
        "ERR_ENTITY_NOT_FOUND",
        "lane 'ghost' not found in unit 'wr'",
    );
    assert_eq!(
        lane_answer(&sb, "lane.create", &["ghost"], b"# the ghost recipe\n"),
        "{\"unit\":\"wr\",\"lane\":\"ghost\"}"
    );
    assert_eq!(
        support::ok(&sb, "lane.get", U, &["ghost", "recipe"], &[]),
        "{\"unit\":\"wr\",\"lane\":\"ghost\",\"artifact\":\"recipe\",\"content\":\"# the ghost recipe\\n\"}\n"
    );
    assert_eq!(
        support::ok(&sb, "lane.get", U, &["ghost", "journal"], &[]),
        "{\"unit\":\"wr\",\"lane\":\"ghost\",\"artifact\":\"journal\",\"preamble\":\"\",\"items\":[]}\n"
    );
    assert_eq!(
        std::fs::read_to_string(ghost.parent().expect("the ghost folder").join("notes.txt"))
            .expect("the stray notes"),
        "a stray file, no lane artifact\n"
    );
}

#[test]
fn lane_write_report_builds_the_report_job_and_puts_its_answer_back() {
    let sb = seed("lane-write-report-answer");
    let recipe = "# recipe grammar\nMISSION\n  GOAL: \"a stored recipe\"\n";
    assert_eq!(
        lane_answer(&sb, "lane.create", &["lane-1"], recipe.as_bytes()),
        "{\"unit\":\"wr\",\"lane\":\"lane-1\"}"
    );
    let body = "the report\n";
    assert_eq!(
        lane_answer(&sb, "lane.write_report", &["lane-1"], body.as_bytes()),
        format!(
            "{{\"unit\":\"wr\",\"lane\":\"lane-1\",\"bytes\":{}}}",
            body.len()
        )
    );
    assert_eq!(
        support::ok(&sb, "lane.get", U, &["lane-1", "report"], &[]),
        "{\"unit\":\"wr\",\"lane\":\"lane-1\",\"artifact\":\"report\",\"content\":\"the report\\n\"}\n"
    );
    assert_eq!(stored(&sb, U, "lane/lane-1/report"), body);

    // a 2 MB report lands whole and reads back byte for byte
    assert_eq!(
        lane_answer(&sb, "lane.create", &["big-lane"], recipe.as_bytes()),
        "{\"unit\":\"wr\",\"lane\":\"big-lane\"}"
    );
    let big = "a".repeat(2 * 1024 * 1024);
    assert_eq!(
        lane_answer(&sb, "lane.write_report", &["big-lane"], big.as_bytes()),
        format!(
            "{{\"unit\":\"wr\",\"lane\":\"big-lane\",\"bytes\":{}}}",
            big.len()
        )
    );
    assert_eq!(
        support::ok(&sb, "lane.get", U, &["big-lane", "report"], &[]),
        format!("{{\"unit\":\"wr\",\"lane\":\"big-lane\",\"artifact\":\"report\",\"content\":\"{big}\"}}\n")
    );
    assert_eq!(
        std::fs::read(lane_path(&sb, "big-lane", "report")).expect("the stored big report"),
        big.as_bytes()
    );

    // section rules: missing, empty, both lists, family, complaints in the recipe order, nothing written
    const STRICT: &str = "# recipe grammar\nMISSION\n  GOAL: \"a strict lane\"\n\nREPORT (ctx lane report wr strict-lane, the body on stdin) ::\n  VERDICT :: one line\n  FINDINGS :: what it carries\n";
    assert_eq!(
        lane_answer(&sb, "lane.create", &["strict-lane"], STRICT.as_bytes()),
        "{\"unit\":\"wr\",\"lane\":\"strict-lane\"}"
    );
    let valid = "VERDICT :: done\nFINDINGS :: stored\n";
    assert_eq!(
        lane_answer(&sb, "lane.write_report", &["strict-lane"], valid.as_bytes()),
        format!(
            "{{\"unit\":\"wr\",\"lane\":\"strict-lane\",\"bytes\":{}}}",
            valid.len()
        )
    );
    lane_refused(
        &sb,
        "lane.write_report",
        &["strict-lane"],
        b"VERDICT :: done\n",
        "ERR_INVALID_ARGUMENT",
        "the report of lane strict-lane lacks the sections FINDINGS, as its recipe names them; each opens at column 0 as NAME :: with its content",
    );
    lane_refused(
        &sb,
        "lane.write_report",
        &["strict-lane"],
        b"VERDICT :: done\nFINDINGS ::\n",
        "ERR_INVALID_ARGUMENT",
        "the report of lane strict-lane leaves the sections FINDINGS empty, as its recipe names them; each opens at column 0 as NAME :: with its content",
    );
    for empty in [&b""[..], &b" \n\t\n"[..]] {
        lane_refused(
            &sb,
            "lane.write_report",
            &["strict-lane"],
            empty,
            "ERR_INVALID_ARGUMENT",
            "the report of lane strict-lane is empty; a report is never empty, and it carries the sections its recipe names",
        );
    }
    assert_eq!(stored(&sb, U, "lane/strict-lane/report"), valid);

    const NAMES: &str = "# recipe grammar\nMISSION\n  GOAL: \"a names lane\"\n\nREPORT (ctx lane report wr names-lane, the body on stdin) ::\n  VERDICT :: one line\n  the-change :: what changed\n  lower :: the rest\n";
    assert_eq!(
        lane_answer(&sb, "lane.create", &["names-lane"], NAMES.as_bytes()),
        "{\"unit\":\"wr\",\"lane\":\"names-lane\"}"
    );
    lane_refused(
        &sb,
        "lane.write_report",
        &["names-lane"],
        b"VERDICT :: done\nlower ::\n",
        "ERR_INVALID_ARGUMENT",
        "the report of lane names-lane lacks the sections the-change and leaves lower empty, as its recipe names them; each opens at column 0 as NAME :: with its content",
    );
    assert_eq!(
        support::ok(&sb, "lane.get", U, &["names-lane", "report"], &[]),
        "{\"unit\":\"wr\",\"lane\":\"names-lane\",\"artifact\":\"report\",\"content\":null}\n",
        "a refused report leaves the stored report absent"
    );
    let names = "VERDICT :: done\nthe-change :: the core\nlower :: the rest\n";
    assert_eq!(
        lane_answer(&sb, "lane.write_report", &["names-lane"], names.as_bytes()),
        format!(
            "{{\"unit\":\"wr\",\"lane\":\"names-lane\",\"bytes\":{}}}",
            names.len()
        )
    );
    assert_eq!(
        support::ok(&sb, "lane.get", U, &["names-lane", "report"], &[]),
        "{\"unit\":\"wr\",\"lane\":\"names-lane\",\"artifact\":\"report\",\"content\":\"VERDICT :: done\\nthe-change :: the core\\nlower :: the rest\\n\"}\n"
    );

    const FAMILY: &str = "# recipe grammar\nMISSION\n  GOAL: \"a family lane\"\n\nREPORT (ctx lane report wr family-lane, the body on stdin) ::\n  VERDICT :: one line\n  SCENARIO_N :: one scene\n";
    assert_eq!(
        lane_answer(&sb, "lane.create", &["family-lane"], FAMILY.as_bytes()),
        "{\"unit\":\"wr\",\"lane\":\"family-lane\"}"
    );
    lane_refused(
        &sb,
        "lane.write_report",
        &["family-lane"],
        b"VERDICT :: done\n",
        "ERR_INVALID_ARGUMENT",
        "the report of lane family-lane lacks the sections SCENARIO_N, as its recipe names them; each opens at column 0 as NAME :: with its content",
    );
    let family = "VERDICT :: done\nSCENARIO_2 :: the second scene passed\n";
    assert_eq!(
        lane_answer(
            &sb,
            "lane.write_report",
            &["family-lane"],
            family.as_bytes()
        ),
        format!(
            "{{\"unit\":\"wr\",\"lane\":\"family-lane\",\"bytes\":{}}}",
            family.len()
        )
    );
    assert_eq!(
        support::ok(&sb, "lane.get", U, &["family-lane", "report"], &[]),
        "{\"unit\":\"wr\",\"lane\":\"family-lane\",\"artifact\":\"report\",\"content\":\"VERDICT :: done\\nSCENARIO_2 :: the second scene passed\\n\"}\n"
    );

    // the door's own argument and missing-lane refusals
    support::refused(
        &sb,
        "lane.write_report",
        U,
        &["lane-1", "replace"],
        &[],
        "ERR_INVALID_ARGUMENT",
        "unexpected argument 'replace'",
    );
    support::refused(
        &sb,
        "lane.write_report",
        U,
        &["no-such-lane"],
        &[],
        "ERR_ENTITY_NOT_FOUND",
        "lane 'no-such-lane' not found in unit 'wr'",
    );
}

#[test]
fn session_list_builds_the_list_job_and_puts_its_answer_back() {
    let empty = support::root("session-list-empty");
    assert_eq!(
        session_read(&empty, "session.list", "", &[]),
        "{\"store\":\"absent\",\"units\":[]}\n",
        "a fresh store answers the listing absent and no unit"
    );
    let sb = seed("list-answer");
    assert_eq!(
        session_read(&sb, "session.list", "", &[]),
        "{\"store\":\"present\",\"units\":[{\"unit\":\"wr\",\"status\":\"ACTIVE\",\"current_anchor\":\"A1\",\"objective\":\"compliance unit wr\",\"repos\":[],\"ref_sessions\":null,\"extra_fields\":[],\"extra_lines\":[],\"last_event\":\"2026-09-27\"}]}\n"
    );
    support::ok(
        &sb,
        "entry.record",
        U,
        &[],
        &[
            ("what", "a third entry"),
            ("thread", "none"),
            ("date", "1999-12-31"),
            ("epoch", "3"),
        ],
    );
    assert_eq!(
        session_read(&sb, "session.list", "", &[]),
        "{\"store\":\"present\",\"units\":[{\"unit\":\"wr\",\"status\":\"ACTIVE\",\"current_anchor\":\"A1\",\"objective\":\"compliance unit wr\",\"repos\":[],\"ref_sessions\":null,\"extra_fields\":[],\"extra_lines\":[],\"last_event\":\"1999-12-31\"}]}\n",
        "the listing reads back the landed entry's date as last_event"
    );
}

#[test]
fn session_active_builds_the_active_job_and_puts_its_answer_back() {
    let sb = seed("active-answer");
    let want = "{\"store\":\"present\",\"units\":[{\"unit\":\"wr\",\"status\":\"ACTIVE\",\"current_anchor\":\"A1\",\"objective\":\"compliance unit wr\",\"repos\":[],\"ref_sessions\":null,\"extra_fields\":[],\"extra_lines\":[],\"next_task\":{\"slug\":\"t1\",\"status\":\"TODO\"},\"task_count\":2,\"backlog_present\":true}]}\n";
    assert_eq!(session_read(&sb, "session.active", "", &[]), want);
    assert_eq!(
        session_read(&sb, "session.active", U, &[]),
        want,
        "the named active form answers the same single entry bytes"
    );
    assert_eq!(
        session_read(&sb, "session.active", "nope", &[]),
        "{\"store\":\"absent\",\"units\":[]}\n",
        "a unit the store lacks lists as an absent store"
    );
    support::ok(&sb, "task.start", U, &["t2"], &[]);
    let started = "{\"store\":\"present\",\"units\":[{\"unit\":\"wr\",\"status\":\"ACTIVE\",\"current_anchor\":\"A1\",\"objective\":\"compliance unit wr\",\"repos\":[],\"ref_sessions\":null,\"extra_fields\":[],\"extra_lines\":[],\"next_task\":{\"slug\":\"t2\",\"status\":\"IN_PROGRESS\"},\"task_count\":2,\"backlog_present\":true}]}\n";
    assert_eq!(
        session_read(&sb, "session.active", "", &[]),
        started,
        "the in-progress task is the next move before the earlier TODO task"
    );
    assert_eq!(
        session_read(&sb, "session.active", U, &[]),
        started,
        "the named form reads back the landed next move"
    );
}

#[test]
fn session_board_builds_the_board_job_and_puts_its_answer_back() {
    let sb = seed("board-answer");
    let board = support::ok(&sb, "session.board", U, &[], &[]);
    assert_eq!(
        board,
        "{\"unit\":\"wr\",\"backlog_present\":true,\"live\":[{\"kind\":\"entry\",\"slug\":\"2026-09-27-event-1\",\"occurrence\":1,\"seq\":2,\"anchor\":\"A1\",\"what\":\"a first entry\",\"group\":null,\"rhythm\":null,\"knowledge\":false,\"thread\":\"none\",\"legacy_status\":null,\"refs\":[],\"closers\":[],\"extra_fields\":[],\"head_text\":null,\"extra_lines\":[],\"next\":\"entry\"},{\"kind\":\"entry\",\"slug\":\"2026-09-27-event-2\",\"occurrence\":1,\"seq\":3,\"anchor\":\"A1\",\"what\":\"a second entry\",\"group\":null,\"rhythm\":null,\"knowledge\":false,\"thread\":\"waiting\",\"legacy_status\":null,\"refs\":[],\"closers\":[],\"extra_fields\":[],\"head_text\":null,\"extra_lines\":[],\"next\":null}],\"open_tasks\":[\"t1\",\"t2\"],\"open_threads\":[{\"slug\":\"2026-09-27-event-2\",\"anchor\":\"A1\",\"thread\":\"waiting\"}],\"rhythm\":null}\n"
    );
    let base = board
        .trim_end()
        .strip_suffix(",\"rhythm\":null}")
        .expect("the board's trailing rhythm field");
    let loaded = support::ok(&sb, "session.load", U, &[], &[]);
    assert!(
        loaded.contains(&format!("\"board\":{base}}}")),
        "the board's live entries, tasks and threads read back through session.load: {loaded}"
    );
}

#[test]
fn session_refload_builds_the_refload_job_and_puts_its_answer_back() {
    const WR_REF: &str = "{\"unit\":\"wr\",\"present\":true,\"knowledge\":{\"preamble\":\"\",\"findings\":[{\"name\":\"F1\",\"ordinal\":1,\"supersedes\":null,\"refs\":[],\"summary\":\"a fact\",\"extra_fields\":[],\"head_text\":null,\"extra_lines\":[],\"superseded_by\":null,\"active\":true,\"next\":null}]},\"board\":{\"unit\":\"wr\",\"backlog_present\":true,\"live\":[{\"kind\":\"entry\",\"slug\":\"2026-09-27-event-1\",\"occurrence\":1,\"seq\":2,\"anchor\":\"A1\",\"what\":\"a first entry\",\"group\":null,\"rhythm\":null,\"knowledge\":false,\"thread\":\"none\",\"legacy_status\":null,\"refs\":[],\"closers\":[],\"extra_fields\":[],\"head_text\":null,\"extra_lines\":[],\"next\":\"entry\"},{\"kind\":\"entry\",\"slug\":\"2026-09-27-event-2\",\"occurrence\":1,\"seq\":3,\"anchor\":\"A1\",\"what\":\"a second entry\",\"group\":null,\"rhythm\":null,\"knowledge\":false,\"thread\":\"waiting\",\"legacy_status\":null,\"refs\":[],\"closers\":[],\"extra_fields\":[],\"head_text\":null,\"extra_lines\":[],\"next\":null}],\"open_tasks\":[\"t1\",\"t2\"],\"open_threads\":[{\"slug\":\"2026-09-27-event-2\",\"anchor\":\"A1\",\"thread\":\"waiting\"}]}}";
    const V_REF: &str = "{\"unit\":\"v\",\"present\":true,\"knowledge\":{\"preamble\":\"\",\"findings\":[]},\"board\":{\"unit\":\"v\",\"backlog_present\":true,\"live\":[],\"open_tasks\":[],\"open_threads\":[]}}";
    let sb = seed("refload-answer");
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
    assert_eq!(
        session_answer(&sb, "session.refs", &["v"], &[]),
        "{\"unit\":\"wr\",\"ref_sessions\":[\"v\"]}\n"
    );
    assert_eq!(
        support::ok(&sb, "session.refload", U, &["v"], &[]),
        format!("{{\"refs\":[{WR_REF},{V_REF}]}}\n"),
        "both asked units answer in the asked order"
    );
    assert_eq!(
        support::ok(&sb, "session.refload", U, &[], &[]),
        format!("{{\"refs\":[{WR_REF}]}}\n"),
        "the unit alone reads back the same reference object"
    );
    let loaded = support::ok(&sb, "session.load", U, &[], &[]);
    assert!(
        loaded.contains(&format!("\"refs\":[{V_REF}]")),
        "the referenced unit reads back through session.load: {loaded}"
    );
    let wr_tail = WR_REF
        .split_once("\"knowledge\":")
        .map(|(_, rest)| format!("\"knowledge\":{}", rest.trim_end_matches('}')))
        .expect("the reference unit's knowledge and board");
    assert!(
        loaded.contains(&wr_tail),
        "the unit's knowledge and board read back through session.load: {loaded}"
    );
}

#[test]
fn session_units_builds_the_units_job_and_puts_its_answer_back() {
    let sb = seed("units-answer");
    support::ok(
        &sb,
        "session.create",
        "ua",
        &[],
        &[
            ("objective", "an alpha unit"),
            ("attention", "the fixture"),
            ("repos.count", "2"),
            ("repos.1", "beta"),
            ("repos.2", "alpha"),
        ],
    );
    let state = "{\"unit\":\"ua\",\"status\":\"ACTIVE\",\"current_anchor\":\"A1\",\"objective\":\"an alpha unit\",\"repos\":[\"beta\",\"alpha\"],\"ref_sessions\":null,\"extra_fields\":[],\"extra_lines\":[]}";
    assert_eq!(
        support::ok(&sb, "session.units", "alpha", &[], &[]),
        format!(
            "{{\"repo\":\"alpha\",\"units\":[{state}],\"known_repos\":[\"alpha\",\"beta\"]}}\n"
        )
    );
    assert_eq!(
        support::ok(&sb, "session.units", "beta", &[], &[]),
        format!("{{\"repo\":\"beta\",\"units\":[{state}],\"known_repos\":[\"alpha\",\"beta\"]}}\n"),
        "the other repo reads back the same unit and known repos"
    );
    assert_eq!(
        support::ok(&sb, "session.units", "gamma", &[], &[]),
        "{\"repo\":\"gamma\",\"units\":[],\"known_repos\":[\"alpha\",\"beta\"]}\n",
        "an unknown repo answers no unit and every known repo"
    );
    let loaded = support::ok(&sb, "session.load", "ua", &[], &[]);
    assert!(
        loaded.contains(&format!("\"state\":{state}")),
        "the unit's state reads back through session.load: {loaded}"
    );
}

#[test]
fn lane_get_builds_the_get_job_and_puts_its_answer_back() {
    let sb = seed("lane-get-answer");
    let created = support::call(&sb, "lane.create", U, &["lane-1"], &[], b"# recipe\n").unwrap();
    assert_eq!(
        String::from_utf8(created).expect("a utf8 answer"),
        "{\"unit\":\"wr\",\"lane\":\"lane-1\"}"
    );
    assert_eq!(
        support::ok(&sb, "lane.get", U, &["lane-1", "recipe"], &[]),
        "{\"unit\":\"wr\",\"lane\":\"lane-1\",\"artifact\":\"recipe\",\"content\":\"# recipe\\n\"}\n"
    );
    assert_eq!(
        support::ok(&sb, "lane.get", U, &["lane-1", "journal"], &[]),
        "{\"unit\":\"wr\",\"lane\":\"lane-1\",\"artifact\":\"journal\",\"preamble\":\"\",\"items\":[]}\n"
    );
    let written = support::call(
        &sb,
        "lane.write_report",
        U,
        &["lane-1"],
        &[],
        b"the report\n",
    )
    .unwrap();
    assert_eq!(
        String::from_utf8(written).expect("a utf8 answer"),
        "{\"unit\":\"wr\",\"lane\":\"lane-1\",\"bytes\":11}"
    );
    assert_eq!(
        support::ok(&sb, "lane.get", U, &["lane-1", "report"], &[]),
        "{\"unit\":\"wr\",\"lane\":\"lane-1\",\"artifact\":\"report\",\"content\":\"the report\\n\"}\n",
        "the written report reads back byte for byte"
    );
    support::ok(
        &sb,
        "lane.record",
        U,
        &["lane-1"],
        &[
            ("what", "the event"),
            ("thread", "none"),
            ("slug", "2026-09-27-event-1790000021"),
        ],
    );
    assert_eq!(
        support::ok(&sb, "lane.get", U, &["lane-1", "journal"], &[]),
        "{\"unit\":\"wr\",\"lane\":\"lane-1\",\"artifact\":\"journal\",\"preamble\":\"\",\"items\":[{\"kind\":\"entry\",\"lane\":\"lane-1\",\"slug\":\"2026-09-27-event-1790000021\",\"occurrence\":1,\"seq\":1,\"anchor\":null,\"what\":\"the event\",\"group\":null,\"rhythm\":null,\"knowledge\":false,\"thread\":\"none\",\"legacy_status\":null,\"refs\":[],\"closers\":[],\"extra_fields\":[],\"head_text\":null,\"extra_lines\":[],\"next\":null}]}\n",
        "the recorded journal entry reads back through lane.get"
    );
}

#[test]
fn session_refs_to_builds_the_refs_to_job_and_puts_its_answer_back() {
    let sb = seed("refs-to-answer");
    support::ok(
        &sb,
        "task.add",
        U,
        &["t3"],
        &[
            ("objective", "three"),
            ("refs.count", "1"),
            ("refs.1", "file#docs/a.md"),
        ],
    );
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
    let root = sb.to_string_lossy().into_owned().into_bytes();
    let store = ctx_record::store::Store::open(&root, b"unit");
    let set = ctx_record::sessions_door::refs_call(
        store,
        b"v",
        &[U.as_bytes().to_vec()],
        &HashMap::new(),
    )
    .expect("v names wr");
    assert_eq!(
        String::from_utf8_lossy(&set.out),
        "{\"unit\":\"v\",\"ref_sessions\":[\"wr\"]}"
    );
    let file_target = support::ok(&sb, "session.refs_to", "file#docs/a.md", &[], &[]);
    assert_eq!(
        file_target,
        "{\"unit\":\"file#docs/a.md\",\"referrers\":[],\"rows\":[{\"unit\":\"wr\",\"kind\":\"task\",\"id\":\"t3\",\"ref\":\"file#docs/a.md\"}]}\n"
    );
    assert_eq!(
        support::ok(&sb, "session.refs_to", "file#docs/a.md", &[], &[]),
        file_target,
        "the file target reads back the same row"
    );
    let unit_target = support::ok(&sb, "session.refs_to", U, &["all"], &[]);
    assert_eq!(
        unit_target,
        "{\"unit\":\"wr\",\"referrers\":[\"v\"],\"rows\":[]}\n"
    );
    assert_eq!(
        support::ok(&sb, "session.refs_to", U, &[], &[]),
        unit_target,
        "the active referrer reads back under the default form"
    );
}

/// A stored unit artifact's exact bytes: ordinary artifacts are `<name>.md`, a lane's live
/// under `lanes/<lane>/<artifact>.md`.
fn stored(sb: &std::path::Path, unit: &str, artifact: &str) -> String {
    let rel = match artifact.strip_prefix("lane/") {
        Some(rest) => format!("lanes/{rest}.md"),
        None => format!("{artifact}.md"),
    };
    std::fs::read_to_string(sb.join(".contexture/units").join(unit).join(rel))
        .unwrap_or_else(|e| panic!("stored {unit}/{artifact}: {e}"))
}

#[test]
fn unit_transfer_builds_the_transfer_job_and_puts_its_answer_back() {
    const SRC: &str = "sa";
    const TGT: &str = "tb";
    const OUT: &str = "oc";
    const E1: &str = "2026-09-27-event-1790000101";
    const E_OUT: &str = "2026-09-27-event-1790000102";
    const PTR: &str = "2026-09-27-event-1790000200";
    const RECIPE: &str = "@recipe l1 for unit#sa/task/t1\n  UNIT: sa\n  TASKS: unit#sa/task/t1\n\nREFS ::\n  unit#sa/task/t1 the first task\n";
    let sb = support::root("wire-unit-transfer");
    for (unit, objective) in [
        (SRC, "the source unit"),
        (TGT, "the target unit"),
        (OUT, "the outside unit"),
    ] {
        support::ok(
            &sb,
            "session.create",
            unit,
            &[],
            &[("objective", objective), ("attention", "the fixture")],
        );
    }
    support::ok(
        &sb,
        "task.add",
        SRC,
        &["t1"],
        &[("objective", "the first task")],
    );
    support::ok(
        &sb,
        "task.add",
        SRC,
        &["t2"],
        &[("objective", "the second task")],
    );
    support::ok(
        &sb,
        "finding.add",
        SRC,
        &["F1"],
        &[
            ("summary", "a fact"),
            ("refs.count", "1"),
            ("refs.1", "unit#sa/task/t1"),
        ],
    );
    support::ok(
        &sb,
        "entry.record",
        SRC,
        &[],
        &[
            ("what", "the moving entry"),
            ("thread", "none"),
            ("refs.count", "1"),
            ("refs.1", "unit#sa/task/t1"),
            ("date", "2026-09-27"),
            ("epoch", "1790000101"),
        ],
    );
    let created = support::call(&sb, "lane.create", SRC, &["l1"], &[], RECIPE.as_bytes())
        .expect("lane.create answers");
    assert_eq!(
        String::from_utf8(created).expect("a utf8 answer"),
        "{\"unit\":\"sa\",\"lane\":\"l1\"}"
    );
    support::ok(
        &sb,
        "entry.record",
        OUT,
        &[],
        &[
            ("what", "free text naming unit#sa/task/t1"),
            ("thread", "none"),
            ("refs.count", "1"),
            ("refs.1", "unit#sa/task/t1"),
            ("date", "2026-09-27"),
            ("epoch", "1790000102"),
        ],
    );
    support::ok(
        &sb,
        "task.add",
        OUT,
        &["tc1"],
        &[
            ("objective", "the outside task"),
            ("refs.count", "1"),
            ("refs.1", "unit#sa/finding/F1"),
        ],
    );
    let payload: &[(&str, &str)] = &[
        ("tasks.count", "2"),
        ("tasks.1", "t2"),
        ("tasks.2", "t1"),
        ("findings.count", "1"),
        ("findings.1", "F1"),
        ("entries.count", "1"),
        ("entries.1", E1),
        ("date", "2026-09-27"),
        ("epoch", "1790000200"),
    ];
    let outside = format!(
        "[{{\"unit\":\"{OUT}\",\"kind\":\"task\",\"id\":\"tc1\",\"ref\":\"unit#sa/finding/F1\"}},{{\"unit\":\"{OUT}\",\"kind\":\"entry\",\"id\":\"{E_OUT}\",\"ref\":\"unit#sa/task/t1\"}}]"
    );
    let dry_answer = format!(
        "{{\"source\":\"{SRC}\",\"target\":\"{TGT}\",\"dry_run\":true,\"tasks\":[\"t1\",\"t2\"],\"findings\":[\"F1\"],\"entries\":[\"{E1}\"],\"pointer\":\"{PTR}\",\"forwarded\":5,\"outside\":{outside}}}\n"
    );
    let real_answer = dry_answer.replace("\"dry_run\":true", "\"dry_run\":false");
    let watched: &[(&str, &str)] = &[
        (SRC, "state"),
        (SRC, "backlog"),
        (SRC, "knowledge"),
        (SRC, "journal"),
        (SRC, "lane/l1/recipe"),
        (TGT, "state"),
        (TGT, "backlog"),
        (TGT, "knowledge"),
        (TGT, "journal"),
        (OUT, "state"),
        (OUT, "backlog"),
        (OUT, "knowledge"),
        (OUT, "journal"),
    ];
    let before: Vec<(&str, &str, String)> = watched
        .iter()
        .map(|&(unit, art)| (unit, art, stored(&sb, unit, art)))
        .collect();
    assert_eq!(
        support::ok(&sb, "unit.transfer", "--dry-run", &[SRC, TGT], payload),
        dry_answer,
        "the dry run answers the same plan, pointer, forwarded count, and outside rows"
    );
    for &(unit, art, ref was) in &before {
        assert_eq!(
            stored(&sb, unit, art),
            was.as_str(),
            "the dry run writes nothing: {unit}/{art}"
        );
    }
    assert_eq!(
        support::ok(&sb, "unit.transfer", SRC, &[TGT], payload),
        real_answer,
        "the move's exact answer bytes"
    );
    assert_eq!(
        stored(&sb, SRC, "backlog"),
        "",
        "the moved tasks leave the source backlog empty"
    );
    assert_eq!(
        stored(&sb, TGT, "backlog"),
        "@task t1\n  STATUS: TODO\n  OBJECTIVE: \"the first task\"\n\n@task t2\n  STATUS: TODO\n  OBJECTIVE: \"the second task\"\n",
        "both open tasks land in the target in source order"
    );
    assert_eq!(
        stored(&sb, SRC, "knowledge"),
        "",
        "the moved finding leaves the source knowledge"
    );
    assert_eq!(
        stored(&sb, TGT, "knowledge"),
        "@finding F1\n  REF: \"unit#tb/task/t1\"\n  SUMMARY ::\n    a fact\n",
        "the finding lands whole in the target with its moved ref rewritten"
    );
    assert_eq!(
        stored(&sb, SRC, "journal"),
        format!(
            "@anchor A1 (\"continues A0\", attention: the fixture)\n\n@entry {E1}\n  ANCHOR: A1\n  WHAT: \"the moving entry\"\n  THREAD: none\n  REF: \"unit#tb/task/t1\"\n\n@entry {PTR}\n  ANCHOR: A1\n  WHAT: \"moved to unit tb: tasks t1, t2; findings F1; entries {E1}\"\n  THREAD: none\n  REF: \"unit#tb/entry/{E1}\"\n  REF: \"unit#tb/task/t1\"\n  REF: \"unit#tb/task/t2\"\n  REF: \"unit#tb/finding/F1\"\n  CLOSES: {E1} (superseded: moved to unit tb)\n"
        ),
        "the source original is forwarded and the pointer closes it superseded"
    );
    assert_eq!(
        stored(&sb, TGT, "journal"),
        format!(
            "@anchor A1 (\"continues A0\", attention: the fixture)\n\n@entry {E1}\n  ANCHOR: A1\n  WHAT: \"the moving entry\"\n  THREAD: none\n  REF: \"unit#tb/task/t1\"\n  REF: \"unit#sa/entry/{E1}\"\n"
        ),
        "the moved entry lands in the target as a copy with its provenance ref"
    );
    assert_eq!(
        stored(&sb, SRC, "lane/l1/recipe"),
        "@recipe l1 for unit#sa/task/t1\n  UNIT: sa\n  TASKS: unit#tb/task/t1\n\nREFS ::\n  unit#tb/task/t1 the first task\n",
        "the lane recipe's body refs are forwarded while its head stays"
    );
    assert_eq!(
        support::ok(&sb, "task.list", SRC, &["all"], &[]),
        "{\"unit\":\"sa\",\"tasks\":[]}\n",
        "the source lists no task after the move"
    );
    assert_eq!(
        support::ok(&sb, "task.get", TGT, &["t1"], &[]),
        "{\"unit\":\"tb\",\"task\":{\"slug\":\"t1\",\"ordinal\":1,\"status\":\"TODO\",\"objective\":\"the first task\",\"refs\":[],\"description\":null,\"criteria\":null,\"details\":null,\"extra_fields\":[],\"head_text\":null,\"extra_lines\":[],\"next\":\"task\"}}\n",
        "the moved task reads back through task.get"
    );
    assert_eq!(
        support::ok(&sb, "finding.get", TGT, &["F1"], &[]),
        "{\"unit\":\"tb\",\"finding\":{\"name\":\"F1\",\"ordinal\":1,\"supersedes\":null,\"refs\":[\"unit#tb/task/t1\"],\"summary\":\"a fact\",\"extra_fields\":[],\"head_text\":null,\"extra_lines\":[],\"superseded_by\":null,\"active\":true,\"next\":null}}\n",
        "the moved finding reads back through finding.get"
    );
    assert_eq!(
        stored(&sb, OUT, "journal"),
        format!(
            "@anchor A1 (\"continues A0\", attention: the fixture)\n\n@entry {E_OUT}\n  ANCHOR: A1\n  WHAT: \"free text naming unit#sa/task/t1\"\n  THREAD: none\n  REF: \"unit#sa/task/t1\"\n"
        ),
        "the outside referrer is listed and never rewritten"
    );
}
