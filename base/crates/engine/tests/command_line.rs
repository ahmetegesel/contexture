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

// X-j [the-engine-r16]
#[test]
fn finding_add_refuses_missing_name_and_lands_typed_flags() {
    let _serial = support::serial();
    let case = support::case("xj");
    case.unit("f-unit");
    let (out, err, rc) = case.finding(&["add", "f-unit"]);
    assert_eq!(rc, 1, "finding add missing name rc");
    assert!(
        out.is_empty(),
        "finding add missing name stdout: {}",
        String::from_utf8_lossy(&out)
    );
    assert_eq!(
        String::from_utf8_lossy(&err),
        "finding add: error: missing finding name\n",
        "finding add missing name stderr"
    );
    ok(
        "finding add typed flags",
        case.finding(&[
            "add",
            "f-unit",
            "X_RAW",
            "--summary=a landing summary",
            "--ref=file#.contexture/config",
        ]),
        "finding added: X_RAW\n",
    );
    ok(
        "finding show reads the summary and ref",
        case.finding(&["show", "f-unit", "X_RAW"]),
        "@finding X_RAW\n  REF: \"file#.contexture/config\"\n  SUMMARY ::\n    a landing summary\n",
    );
}

// E-10 [the-engine-r16]
#[test]
fn record_refuses_missing_what_and_lands_the_typed_flags() {
    let _serial = support::serial();
    let case = support::case("e10");
    case.unit("x-unit");
    let before = case.entry(&["list", "x-unit"]);
    let (out, err, rc) = case.record(&["x-unit"]);
    assert_eq!(rc, 1, "record missing what rc");
    assert!(
        out.is_empty(),
        "record missing what stdout: {}",
        String::from_utf8_lossy(&out)
    );
    assert_eq!(
        String::from_utf8_lossy(&err),
        "record: error: missing required --what parameter (ERR_INVALID_ARGUMENT)\n",
        "record missing what stderr"
    );
    assert_eq!(
        case.entry(&["list", "x-unit"]),
        before,
        "record missing what wrote an entry"
    );
    ok(
        "record typed flags",
        case.record(&[
            "x-unit",
            "--what=piped event content",
            "--slug=2026-09-27-piped-event",
        ]),
        "recorded entry: 2026-09-27-piped-event\n",
    );
    ok(
        "entry show reads the recorded entry",
        case.entry(&["show", "x-unit", "2026-09-27-piped-event"]),
        "@entry 2026-09-27-piped-event\n  ANCHOR: A1\n  WHAT: \"piped event content\"\n  THREAD: none\n",
    );
}

// C-E3-5 [the-record-r5, the-record-r-9rk9q]
#[test]
fn record_help_lists_the_six_verdicts_and_both_closer_rules() {
    let _serial = support::serial();
    help_flags_print_the_table(
        "record",
        r#"ctx unit record <unit> --what="..." [--group=...] [--thread=...] [--rhythm="<name> <N> <GATE>"] [--ref=...]... [--closes=...]... [--supersedes=...]... [--knowledge] [--slug=...]"#,
        &[
            r#"--closes="<slug> (<verdict>: <reason>)"   closes journal entry targets (one or more slugs before the parenthesis); the verdict done, superseded, dropped, folded, harvested, or discarded; repeatable, one CLOSES line each"#,
            "a closer naming a target whose live (unclosed) occurrence carries KNOWLEDGE: true takes only the verdict harvested or discarded: any other verdict refuses rc 1 (ERR_INVALID_ARGUMENT) naming the target, nothing written; an occurrence already closed takes any verdict",
            "a harvested closer needs a --ref naming the finding it landed, unit#<unit>/finding/<NAME> (any unit): without one it refuses rc 1 (ERR_INVALID_ARGUMENT), nothing written",
        ],
    );
}

// C-E3-5-NO-VERDICT [the-record-r5]
// C-E3-5-EMPTY-REASON [the-record-r5]
// C-E3-5-UNCLOSED-REASON [the-record-r5]
// C-E3-5-UNKNOWN-VERDICT [the-record-r5]
// C-E3-5-BARE-OR-PAREN [the-record-r5]
#[test]
fn record_closer_forms_refuse_with_the_fixed_line_and_rc_one() {
    let _serial = support::serial();
    let case = support::case("closer-forms");
    case.unit("cl-unit");
    ok(
        "seed the closer target",
        case.record(&["cl-unit", "--what=closer target", "--slug=2026-09-27-cl-c"]),
        "recorded entry: 2026-09-27-cl-c\n",
    );
    let before = case.entry(&["list", "cl-unit"]);
    let forms = [
        (
            "closes",
            "2026-09-27-cl-c",
            "no (<verdict>: <reason>) given",
        ),
        (
            "supersedes",
            "2026-09-27-cl-c",
            "no (<verdict>: <reason>) given",
        ),
        (
            "closes",
            "2026-09-27-cl-c (a reason without a verdict)",
            "no verdict before the reason",
        ),
        ("closes", "2026-09-27-cl-c (done: )", "an empty reason"),
        (
            "closes",
            "2026-09-27-cl-c (done: open",
            "an unclosed reason",
        ),
        (
            "closes",
            "2026-09-27-cl-c (finished: an unknown verdict)",
            "unknown verdict 'finished'",
        ),
        (
            "closes",
            "2026-09-27-cl-c (done: a (nested) reason)",
            "a closer reason holds no parenthesis",
        ),
    ];
    for (kind, value, why) in forms {
        let flag = format!("--{kind}={value}");
        let (out, err, rc) = case.record(&["cl-unit", "--what=bad closer", &flag]);
        assert_eq!(rc, 1, "{kind} {value:?} rc");
        assert!(
            out.is_empty(),
            "{kind} {value:?} stdout: {}",
            String::from_utf8_lossy(&out)
        );
        assert_eq!(
            String::from_utf8_lossy(&err),
            format!(
                "record: error: --{kind} takes <slug> (<verdict>: <reason>) with a verdict of done, superseded, dropped, folded, harvested, or discarded and a non-empty reason; {why}: '{value}' (ERR_INVALID_ARGUMENT)\n"
            ),
            "{kind} {value:?} stderr"
        );
        assert_eq!(
            case.entry(&["list", "cl-unit"]),
            before,
            "{kind} {value:?} wrote an entry"
        );
    }
}

// S1-f [the-record-r2]
#[test]
fn record_accepts_short_flags_as_the_long_ones() {
    let _serial = support::serial();
    let case = support::case("s1f");
    case.unit("x-unit");
    ok(
        "record short flags",
        case.record(&[
            "x-unit",
            "-w",
            "the entry the short flags write",
            "-g",
            "grp",
            "-t",
            "none",
            "-r",
            "file#.contexture/config",
            "-k",
            "--slug=2026-09-27-sf",
        ]),
        "recorded entry: 2026-09-27-sf\n",
    );
    ok(
        "entry show reads the short-flag fields",
        case.entry(&["show", "x-unit", "2026-09-27-sf"]),
        "@entry 2026-09-27-sf\n  ANCHOR: A1\n  WHAT: \"the entry the short flags write\"\n  GROUP: grp\n  THREAD: none\n  REF: \"file#.contexture/config\"\n  KNOWLEDGE: true\n",
    );
}

// X-n [the-record-r11]
#[test]
fn entry_list_reads_empty_anchor_and_group_as_no_filter() {
    let _serial = support::serial();
    let case = support::case("xn");
    case.unit("x-unit");
    ok(
        "seed entry for the list",
        case.record(&["x-unit", "--what=the first entry", "--slug=2026-09-27-one"]),
        "recorded entry: 2026-09-27-one\n",
    );
    let want = "  [A1] 2026-09-27-one: the first entry\n";
    ok(
        "entry list unfiltered",
        case.entry(&["list", "x-unit"]),
        want,
    );
    ok(
        "entry list empty anchor",
        case.entry(&["list", "x-unit", "--anchor="]),
        want,
    );
    ok(
        "entry list empty group",
        case.entry(&["list", "x-unit", "--group="]),
        want,
    );
}

// THREAD-EMPTY [the-record-r7]
// THREAD-TRUE [the-record-r7]
// THREAD-FALSE [the-record-r7]
#[test]
fn record_refuses_empty_true_and_false_thread_before_any_write() {
    let _serial = support::serial();
    let case = support::case("thread");
    case.unit("x-unit");
    ok(
        "seed entry before the thread refusals",
        case.record(&["x-unit", "--what=seed entry", "--slug=2026-09-27-seed"]),
        "recorded entry: 2026-09-27-seed\n",
    );
    let before = case.entry(&["list", "x-unit"]);
    for thread in ["", "true", "false"] {
        let flag = format!("--thread={thread}");
        let (out, err, rc) = case.record(&["x-unit", "--what=bad thread", &flag]);
        assert_eq!(rc, 1, "record thread {thread:?} rc");
        assert!(
            out.is_empty(),
            "record thread {thread:?} stdout: {}",
            String::from_utf8_lossy(&out)
        );
        assert_eq!(
            String::from_utf8_lossy(&err),
            format!("ERROR: THREAD malformed: [{thread}] (what the unit awaits, or none)\n"),
            "record thread {thread:?} stderr"
        );
        assert_eq!(
            case.entry(&["list", "x-unit"]),
            before,
            "record thread {thread:?} wrote an entry"
        );
    }
}

// STORAGE-FAULT-REFUSAL-LINE [the-engine-r21]
// STORAGE-FAULT-BATCH-NOTHING [the-engine-r21]
// STORAGE-FAULT-BATCH-FOREIGN [the-engine-r21]
#[test]
fn record_landing_refusal_relays_the_store_batch_refusal_line_and_rc() {
    let _serial = support::serial();
    let case = support::case("relay");
    case.unit("r-unit");
    let before = case.entry(&["list", "r-unit"]);
    let journal = std::fs::read(case.root.join(".contexture/units/r-unit/journal.md"))
        .expect("the unit journal");
    let cases: [(&str, Option<&str>, &str); 3] = [
        (
            "silent",
            None,
            "entry.record: error: the storage layer batch failed (ERR_STORAGE_WRITE)\n",
        ),
        (
            "foreign",
            None,
            "entry.record: error: the storage layer batch failed (ERR_STORAGE_WRITE)\n",
        ),
        (
            "own",
            Some(
                "store.batch: error: the storage layer's namespace 'unit' is locked (60 s timeout) (ERR_STORAGE_LOCKED)",
            ),
            "entry.record: error: the storage layer's namespace 'unit' is locked (60 s timeout) (ERR_STORAGE_LOCKED)\n",
        ),
    ];
    for (mode, line, want) in cases {
        let _wrapped = support::wrapper_mode(mode, line, &case.root);
        let (out, err, rc) = case.record(&["r-unit", "--what=never lands"]);
        assert!(
            out.is_empty(),
            "{mode} stdout: {}",
            String::from_utf8_lossy(&out)
        );
        assert_eq!(String::from_utf8_lossy(&err), want, "{mode} stderr");
        assert_eq!(rc, 2, "{mode} rc");
        assert_eq!(
            case.entry(&["list", "r-unit"]),
            before,
            "{mode} listed an entry"
        );
        assert_eq!(
            std::fs::read(case.root.join(".contexture/units/r-unit/journal.md"))
                .expect("the unit journal"),
            journal,
            "{mode} wrote the journal"
        );
    }
}
