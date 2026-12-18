//! The command line's own text and exit codes proven by direct calls in process on every
//! platform: the task verbs' status vocabulary and refs split, and the engine's help tables,
//! read through the capture sink's two texts and the verb's return code.

#![cfg(test)]

mod support;

fn ok(label: &str, got: (Vec<u8>, Vec<u8>, i32), want: &str) {
    assert_eq!(
        got.2,
        0,
        "{label} rc, stderr: {}",
        String::from_utf8_lossy(&got.1)
    );
    assert_eq!(String::from_utf8_lossy(&got.1), "", "{label} stderr");
    assert_eq!(String::from_utf8_lossy(&got.0), want, "{label} stdout");
}

fn json_line(body: &str) -> String {
    format!("{body}\n")
}

// R-i [the-record-r-task1]
#[test]
fn task_list_refuses_a_bogus_status_with_the_fixed_line_and_rc_one() {
    let _serial = support::serial();
    let case = support::case("ri");
    case.unit("x-unit");
    let (out, err, rc) = case.task(&["list", "x-unit", "--status=bogus"]);
    assert_eq!(rc, 1, "task list bogus status rc");
    assert!(
        out.is_empty(),
        "task list bogus status stdout: {}",
        String::from_utf8_lossy(&out)
    );
    assert_eq!(
        String::from_utf8_lossy(&err),
        "task list: error: unknown status 'bogus' (todo, progress, done, all) (ERR_INVALID_ARGUMENT)\n",
        "task list bogus status stderr"
    );
}

// X-a [the-record-r-task1]
#[test]
fn task_list_maps_todo_done_all_and_progress_to_the_status_words() {
    let _serial = support::serial();
    let case = support::case("xa");
    case.unit("x-unit");
    ok(
        "task add t-todo",
        case.task(&["add", "x-unit", "t-todo", "--objective=todo task"]),
        "task added: t-todo (TODO)\n",
    );
    ok(
        "task add t-progress",
        case.task(&["add", "x-unit", "t-progress", "--objective=progress task"]),
        "task added: t-progress (TODO)\n",
    );
    ok(
        "task start t-progress",
        case.task(&["start", "x-unit", "t-progress"]),
        "task started: t-progress (IN_PROGRESS)\n",
    );
    ok(
        "task add t-done",
        case.task(&["add", "x-unit", "t-done", "--objective=done task"]),
        "task added: t-done (TODO)\n",
    );
    ok(
        "task complete t-done",
        case.task(&["complete", "x-unit", "t-done", "--evidence=ran the suite"]),
        "task completed: t-done (DONE)\n",
    );
    for (word, want) in [
        ("todo", "  [TODO] t-todo: todo task\n"),
        ("progress", "  [IN_PROGRESS] t-progress: progress task\n"),
        ("done", "  [DONE] t-done: done task\n"),
        (
            "all",
            "  [TODO] t-todo: todo task\n  [IN_PROGRESS] t-progress: progress task\n  [DONE] t-done: done task\n",
        ),
    ] {
        let flag = format!("--status={word}");
        ok(
            &format!("task list --status={word}"),
            case.task(&["list", "x-unit", &flag]),
            want,
        );
    }
}

// X-b2 [the-record-r14]
#[test]
fn refs_list_splits_with_blanks_round_its_brackets() {
    let _serial = support::serial();
    let case = support::case("xb2");
    case.unit("x-unit");
    ok(
        "task add refs with blanks and brackets",
        case.task(&[
            "add",
            "x-unit",
            "x-refs-space",
            "--objective=Refs with blanks",
            "--refs= [file#.contexture/config] ",
        ]),
        "task added: x-refs-space (TODO)\n",
    );
    ok(
        "task show one ref",
        case.task(&["show", "x-unit", "x-refs-space", "--json"]),
        &json_line(
            r#"{"unit":"x-unit","task":{"slug":"x-refs-space","ordinal":1,"status":"TODO","objective":"Refs with blanks","refs":["file#.contexture/config"],"description":null,"criteria":null,"details":null,"extra_fields":[],"head_text":null,"extra_lines":[],"next":null}}"#,
        ),
    );
    ok(
        "task update refs with blanks and brackets",
        case.task(&[
            "update",
            "x-unit",
            "x-refs-space",
            "--refs= [file#.contexture/config, file#.contexture/modules] ",
        ]),
        "task updated: x-refs-space\n",
    );
    ok(
        "task show two refs",
        case.task(&["show", "x-unit", "x-refs-space", "--json"]),
        &json_line(
            r#"{"unit":"x-unit","task":{"slug":"x-refs-space","ordinal":1,"status":"TODO","objective":"Refs with blanks","refs":["file#.contexture/config","file#.contexture/modules"],"description":null,"criteria":null,"details":null,"extra_fields":[],"head_text":null,"extra_lines":[],"next":null}}"#,
        ),
    );
}

fn help_flags_print_the_table(verb: &str, usage: &str, details: &[&str]) {
    let case = support::case(&format!("h-{verb}"));
    let flag = case.cli(&["unit", verb, "--help"]);
    let short = case.cli(&["unit", verb, "-h"]);
    let table = case.cli(&["unit", "help", verb]);
    for (form, got) in [("--help", &flag), ("-h", &short), ("help", &table)] {
        assert_eq!(
            got.2,
            0,
            "{verb} {form} rc, stderr: {}",
            String::from_utf8_lossy(&got.1)
        );
        assert_eq!(String::from_utf8_lossy(&got.1), "", "{verb} {form} stderr");
        assert!(!got.0.is_empty(), "{verb} {form} printed no table");
        let text = String::from_utf8_lossy(&got.0);
        let head = format!("ctx unit {verb}:");
        assert!(text.starts_with(&head), "{verb} {form} table head: {text}");
        let block = format!("\nusage:\n  {usage}\n\nhelp:\n");
        assert!(
            text.contains(&block),
            "{verb} {form} table usage block missing: {text}"
        );
        for detail in details {
            let line = format!("  {detail}\n");
            assert!(
                text.contains(&line),
                "{verb} {form} table line missing {detail:?}: {text}"
            );
        }
    }
    assert_eq!(flag.0, short.0, "{verb} --help and -h bytes differ");
    assert_eq!(flag.0, table.0, "{verb} --help and help bytes differ");
}

// H1 [the-engine-r7]
#[test]
fn record_and_reopen_help_flags_print_the_help_tables() {
    let _serial = support::serial();
    help_flags_print_the_table(
        "record",
        r#"ctx unit record <unit> --what="..." [--group=...] [--thread=...] [--rhythm="<name> <N> <GATE>"] [--ref=...]... [--closes=...]... [--supersedes=...]... [--knowledge] [--slug=...]"#,
        &[
            "options:",
            "a harvested closer needs a --ref naming the finding it landed, unit#<unit>/finding/<NAME> (any unit): without one it refuses rc 1 (ERR_INVALID_ARGUMENT), nothing written",
            "every flag value is one line: an embedded newline or carriage return refuses before any write",
        ],
    );
    help_flags_print_the_table(
        "reopen",
        "ctx unit reopen <slug>",
        &[
            "the unit module reopens the unit (session.reopen); the unit lifecycle resumes; use when closed work needs another pass (a fix to verify, a finding to test)",
            "exit codes: 0 unit marked ACTIVE; 1 unit not found, not CLOSED, or bad slug",
            "example: ctx unit reopen my-unit",
        ],
    );
}

// H2 [the-engine-r7]
#[test]
fn refresh_help_flags_print_the_help_table() {
    let _serial = support::serial();
    help_flags_print_the_table(
        "refresh",
        "ctx unit refresh <slug>",
        &[
            "runs the live board, then the audit (its rc is the verb's rc), then the refresh hooks; a failing block hook fails the verb when the audit was clean",
            "exit codes: 0 board and audit clean; 1 audit failure or failing block hook",
            "example: ctx unit refresh my-unit",
        ],
    );
}

// H3 [the-record-r-xfer1, the-engine-r7]
#[test]
fn transfer_help_flags_print_the_help_table() {
    let _serial = support::serial();
    help_flags_print_the_table(
        "transfer",
        "ctx unit transfer <source> <target> [--task=<slug>]... [--finding=<NAME>]... [--entry=<slug>]... [--group=<token>]... [--dry-run]",
        &[
            "a split is ctx unit bootstrap <new unit> \"<objective>\" then ctx unit transfer <unit> <new unit> with the selection",
            "exit codes: 0 transferred, or the dry run printed; 1 a refusal; 2 a storage failure, a target anchor that is not A<N>, or a unit lock held past its 60 s wait",
            "example: ctx unit transfer my-unit my-split --group=topic --task=topic-task --dry-run",
        ],
    );
}
