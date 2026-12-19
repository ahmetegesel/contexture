//! The command line's own text and exit codes proven by direct calls in process on every
//! platform: the entries and findings verbs, the reading verbs' argument checks, views, refusals,
//! and help tables, read through the capture sink's two texts and the verb's return code. The
//! file holds the whole direct engine set while it stays one test target: the long fixture
//! tables are the recorded bytes each reading verb prints.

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

fn failed(label: &str, got: (Vec<u8>, Vec<u8>, i32), want_err: &str, want_rc: i32) {
    assert_eq!(
        got.2,
        want_rc,
        "{label} rc, stdout: {} stderr: {}",
        String::from_utf8_lossy(&got.0),
        String::from_utf8_lossy(&got.1)
    );
    assert_eq!(String::from_utf8_lossy(&got.0), "", "{label} stdout");
    assert_eq!(String::from_utf8_lossy(&got.1), want_err, "{label} stderr");
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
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

// L55 [the-record-r-l81i1] --json of a lane journal entry answers that entry's object alone
// L56 [the-record-r-l81i1] --json of a section answers that section alone
#[test]
fn get_lane_sections_and_json_forms_answer_their_objects() {
    let _serial = support::serial();
    let case = support::case("get-lane-json");
    case.unit("g-unit");
    case.plant_lane(
        "g-unit",
        "g-lane",
        "journal",
        "@entry 2026-11-14-g-l1\n  WHAT: \"the lane event get prints\"\n  THREAD: none\n",
    );
    let report = [
        "@report g-lane",
        "VERDICT :: done",
        "",
        "COMMITS ::",
        "  one commit",
        "",
        "OPEN ::",
        "  none",
        "",
        "FINDINGS ::",
        "  F1 the get finding",
        "",
    ]
    .join("\n");
    case.plant_lane("g-unit", "g-lane", "report", &report);
    ok(
        "get section text",
        case.get(&["g-unit/lane/g-lane/report/COMMITS"]),
        "COMMITS ::\n  one commit\n\n",
    );
    ok(
        "get section json",
        case.get(&["g-unit/lane/g-lane/report/COMMITS", "--json"]),
        "{\"unit\":\"g-unit\",\"lane\":\"g-lane\",\"artifact\":\"report\",\"section\":\"COMMITS\",\"content\":\"COMMITS ::\\n  one commit\\n\\n\"}\n",
    );
    ok(
        "get lane journal entry json",
        case.get(&["g-unit/lane/g-lane/journal/2026-11-14-g-l1", "--json"]),
        "{\"unit\":\"g-unit\",\"lane\":\"g-lane\",\"artifact\":\"journal\",\"entry\":{\"kind\":\"entry\",\"lane\":\"g-lane\",\"slug\":\"2026-11-14-g-l1\",\"occurrence\":1,\"seq\":1,\"anchor\":null,\"what\":\"the lane event get prints\",\"group\":null,\"rhythm\":null,\"knowledge\":false,\"thread\":\"none\",\"legacy_status\":null,\"refs\":[],\"closers\":[],\"extra_fields\":[],\"head_text\":null,\"extra_lines\":[],\"next\":null}}\n",
    );
    ok(
        "get lane journal entry text",
        case.get(&["g-unit/lane/g-lane/journal/2026-11-14-g-l1"]),
        "@entry 2026-11-14-g-l1\n  WHAT: \"the lane event get prints\"\n  THREAD: none\n",
    );
}

// L63 [the-record-r-l81i1] a missing unit refuses in the verb's own not found line; unknown flag; help forms
// L66 [the-record-r-l81i1] ctx unit resolve is retired into get
// L67-L72 [the-record-r-l81i1] malformed entity paths name the forms
// L96, L97, L99, L101, L104, L105 [the-record-r-l81i1] malformed lane entity paths name the forms
#[test]
fn get_refuses_missing_unknown_and_malformed_paths() {
    let _serial = support::serial();
    let case = support::case("get-bad");
    case.unit("g-unit");
    for path in [
        "nounit/task/g-task",
        "nounit/entry/x",
        "nounit/finding/X",
        "nounit/lane/g-lane/report",
        "nounit/lane/g-lane/journal/x",
    ] {
        let missing = format!("get: error: '{path}' not found (ERR_ENTITY_NOT_FOUND)\n");
        failed(
            &format!("get missing unit {path}"),
            case.get(&[path]),
            &missing,
            1,
        );
        failed(
            &format!("get missing unit {path} json"),
            case.get(&[path, "--json"]),
            &missing,
            1,
        );
    }
    failed(
        "get unknown flag",
        case.get(&["g-unit/task/g-task", "--bogus"]),
        "get: error: unknown option '--bogus' (ERR_INVALID_ARGUMENT)\n",
        1,
    );
    let help = case.cli(&["unit", "get", "--help"]);
    let table = case.cli(&["unit", "help", "get"]);
    assert_eq!(help.2, 0, "get help rc");
    assert_eq!(table.2, 0, "get help table rc");
    assert_eq!(text(&help.1), "", "get help stderr");
    assert_eq!(text(&help.0), text(&table.0), "get help bytes");
    assert!(
        text(&help.0).contains("  ctx unit get <unit>/<kind>/<id> [--json]"),
        "get help usage line: {}",
        text(&help.0)
    );
    let bare = case.get(&[]);
    assert_eq!(bare.2, 1, "get bare rc");
    assert_eq!(text(&bare.0), "", "get bare stdout");
    assert_eq!(
        text(&bare.1),
        "usage: ctx unit get <unit>/<kind>/<id> [--json]\nprints one record entity whole: <unit>/task/<slug>, <unit>/entry/<slug>, <unit>/finding/<NAME>, <unit>/lane/<lane>/<recipe|report>[/<SECTION>], <unit>/lane/<lane>/journal[/<slug>]\noptions:\n  --json      output JSON format\n",
        "get bare stderr"
    );
    let word = case.get(&["help"]);
    assert_eq!(word.2, 1, "get help word rc");
    assert_eq!(text(&word.0), "", "get help word stdout");
    assert!(
        text(&word.1).contains("malformed path 'help'"),
        "get help word stderr: {}",
        text(&word.1)
    );
    let malformed = |path: &str| {
        format!(
            "get: error: malformed path '{path}': <unit>/task/<slug>, <unit>/entry/<slug>, <unit>/finding/<NAME>, <unit>/lane/<lane>/<recipe|report>[/<SECTION>], or <unit>/lane/<lane>/journal[/<slug>] (ERR_INVALID_ARGUMENT)\n"
        )
    };
    for path in [
        "g-unit",
        "g-unit/state",
        "g-unit/task",
        "g-unit/task/a/b",
        "g-unit/lane/g-lane",
        "g-unit/lane/g-lane/notes",
        "x-unit/lane/k-lane/notes",
        "x-unit/lane/k-lane/notes/GOAL",
        "x-unit/lane/k-lane/report.md",
        "x-unit/lane/k-lane/report/GOAL/x",
        "x-unit/lane/k-lane/report/a b",
        "x-unit/lane/k-lane/report/c9#x",
    ] {
        failed(
            &format!("get malformed {path}"),
            case.get(&[path]),
            &malformed(path),
            1,
        );
    }
    failed(
        "resolve retired into get",
        case.cli(&["unit", "resolve", "g-unit", "unit#g-unit/task/g-task"]),
        "ctx unit resolve retired: use get <unit>/<kind>/<id>, the path everything after unit# in an address\n",
        1,
    );
}

// L57-L62, L93-L112 [the-record-r-l81i1] a missing entity in an existing unit refuses rc 1 with the get verb's named not found line
#[test]
fn get_refuses_absent_entities_with_the_named_not_found_line_and_rc_one() {
    let _serial = support::serial();
    let case = support::case("get-absent-entities");
    case.unit("g-unit");
    case.unit("x-unit");
    case.plant_lane(
        "g-unit",
        "g-lane",
        "report",
        "@report g-lane\nVERDICT :: done\nCOMMITS ::\n  one commit\n",
    );
    case.plant_lane(
        "g-unit",
        "g-lane",
        "journal",
        "@entry 2026-11-14-g-l1\n  WHAT: \"the lane event get prints\"\n  THREAD: none\n",
    );
    case.plant_lane(
        "x-unit",
        "k-lane",
        "recipe",
        "@recipe k-lane\nGOAL ::\n  the goal\n",
    );
    case.plant_lane(
        "x-unit",
        "k-lane",
        "report",
        "@report k-lane\nVERDICT :: done\nCOMMITS ::\n  one commit\n",
    );
    case.plant_lane(
        "x-unit",
        "k-lane",
        "journal",
        "@entry 2026-09-27-k-l1\n  WHAT: \"A lane event\"\n  THREAD: none\n",
    );
    case.plant_lane("x-unit", "e-lane", "journal", "");
    case.plant_lane(
        "x-unit",
        "r-lane",
        "report",
        "@report r-lane\nVERDICT: planted\n",
    );
    for path in [
        "g-unit/task/nope",
        "g-unit/entry/nope",
        "g-unit/finding/NOPE",
        "g-unit/lane/e-lane/report",
        "g-unit/lane/g-lane/report/NOSECTION",
        "g-unit/lane/g-lane/journal/nope",
        "x-unit/lane/k-lane/recipe/FINDINGS",
        "x-unit/lane/k-lane/journal/FINDINGS",
        "x-unit/lane/k-lane/journal/2026-09-27-k-l9",
        "x-unit/lane/nosuch-lane/journal/2026-09-27-k-l1",
        "x-unit/lane/nosuch-lane/journal",
        "x-unit/lane/nosuch-lane/recipe/GOAL",
        "x-unit/lane/nosuch-lane/recipe",
        "x-unit/lane/r-lane/recipe/GOAL",
        "x-unit/lane/r-lane/recipe",
        "x-unit/lane/e-lane/report/FINDINGS",
        "x-unit/lane/k-lane/report/NOPE",
        "x-unit/lane/k-lane/report/ABSENT",
        "x-unit/lane/r-lane/report/VERDICT",
        "x-unit/lane/k-lane/report/INNER",
    ] {
        let line = format!("get: error: '{path}' not found (ERR_ENTITY_NOT_FOUND)\n");
        for json in [false, true] {
            let mut args = vec![path];
            if json {
                args.push("--json");
            }
            failed(
                &format!("get absent entity {path} json={json}"),
                case.get(&args),
                &line,
                1,
            );
        }
    }
}

// L82-L85 [the-record-r-l81i1] CRITERIA, FINDINGS, STALE, VERDICT2 sections print their spans
// L87 [the-record-r-l81i1] a recipe section prints the recipe span of its GOAL :: head
// L88, L89 [the-record-r-l81i1] both head forms answer the span of the last head
// L90, L91 [the-record-r-l81i1] @<SECTION> and @claim <SECTION> heads keep their span
#[test]
fn get_section_spans_follow_the_last_head_rule() {
    let _serial = support::serial();
    let case = support::case("get-sections");
    case.unit("x-unit");
    let report = [
        "@report k-lane",
        "VERDICT :: done",
        "VERDICT2 :: inline text",
        "  its continuation",
        "FINDINGS ::",
        "  F0 the first head, shadowed by the later one",
        "STALE :: ",
        "FINDINGS ::",
        "  F1 the finding",
        "  INNER ::",
        "",
        "  F2 after a blank line",
        "",
        "CRITERIA ::  ",
        "  C1 met",
        "@c9",
        "  the at claim body",
        "",
        "@claim c8 extra",
        "  the claim form body",
        "",
    ]
    .join("\n");
    case.plant_lane("x-unit", "k-lane", "report", &report);
    case.plant_lane(
        "x-unit",
        "k-lane",
        "recipe",
        "@recipe k-lane\nGOAL ::\n  the test lane goal\n\nBRANCH ::\n  x\n",
    );
    for (section, want) in [
        (
            "FINDINGS",
            "FINDINGS ::\n  F1 the finding\n  INNER ::\n\n  F2 after a blank line\n\n",
        ),
        ("CRITERIA", "CRITERIA ::  \n  C1 met\n"),
        ("STALE", "STALE :: \n"),
        ("VERDICT2", "VERDICT2 :: inline text\n  its continuation\n"),
        ("c9", "@c9\n  the at claim body\n\n"),
        ("c8", "@claim c8 extra\n  the claim form body\n"),
    ] {
        ok(
            &format!("get section {section}"),
            case.get(&[&format!("x-unit/lane/k-lane/report/{section}")]),
            want,
        );
    }
    ok(
        "get recipe GOAL section",
        case.get(&["x-unit/lane/k-lane/recipe/GOAL"]),
        "GOAL ::\n  the test lane goal\n\n",
    );
    let both_at_then_key = "@report b-one\n@BOTH\n  the at body\nBOTH ::\n  the keyed body\n\nNEXT ::\n  after\n@end\nVERDICT :: done\nFINDINGS :: the both-head case\n";
    case.plant_lane("x-unit", "b-one", "report", both_at_then_key);
    ok(
        "get both head at then key",
        case.get(&["x-unit/lane/b-one/report/BOTH"]),
        "BOTH ::\n  the keyed body\n\n",
    );
    let both_key_then_at = "@report b-two\nBOTH ::\n  the keyed body\n@BOTH\n  the at body\n\nNEXT ::\n  still the at span\n@end\nVERDICT :: done\nFINDINGS :: the both-head case\n";
    case.plant_lane("x-unit", "b-two", "report", both_key_then_at);
    ok(
        "get both head key then at",
        case.get(&["x-unit/lane/b-two/report/BOTH"]),
        "@BOTH\n  the at body\n\nNEXT ::\n  still the at span\n",
    );
}

fn plant_list_fixture(case: &support::Case) {
    case.plant(
        "l-a",
        "state",
        "status: ACTIVE\ncurrent_anchor: A1\nobjective: \"the active unit touching r\"\nrepos: [r, l-other]\n",
    );
    case.plant(
        "l-a",
        "backlog",
        "@task l-a-task\n  STATUS: TODO\n  OBJECTIVE: \"the l-a task\"\n",
    );
    case.plant(
        "l-b",
        "state",
        "status: ACTIVE\ncurrent_anchor: A1\nobjective: \"the active unit elsewhere\"\nrepos: [l-other]\n",
    );
    case.plant("l-b", "backlog", "");
    case.plant(
        "l-c",
        "state",
        "status: CLOSED\ncurrent_anchor: A1\nobjective: \"the closed unit touching r\"\nrepos: [r]\n",
    );
    for artifact in ["knowledge", "journal"] {
        for unit in ["l-a", "l-b", "l-c"] {
            case.plant(unit, artifact, "");
        }
    }
}

// L118, L120 [the-record-r-lst33] list refuses an argument; an empty drawer prints no units yet
// L121 [the-record-r-lst33, the-engine-r4] list --help and -h print its help table
// L122, L123 [the-record-r-lst33, the-engine-r5] retired active and units refuse as unknown verbs
// L125 [the-record-r-lst33] --all prints one line per unit with status and anchor
// L126, L184 [the-record-r-lst33] --repo keeps units touching the repo and counts closed units touching it
// L127 [the-record-r-lst33] a malformed repo refuses naming it
// L128, L185 [the-record-r-lst33] a repo no unit touches refuses naming the known repos
// L129 [the-record-r-lst33] a store not created yet prints no units yet whatever the flags
// L130-L138 [the-record-r-lst33] malformed list arguments print the usage on stderr
// L139 [the-record-r-lst33, the-record-r-4gj4k] a deprecated-root unit warns after a rc 0 answer
#[test]
fn list_prints_the_forms_filters_and_refusals() {
    let _serial = support::serial();
    let case = support::case("list-forms");
    plant_list_fixture(&case);
    let active_all = "l-a\n  current_anchor: A1\n  next: l-a-task (TODO)\n  objective: \"the active unit touching r\"\n\nl-b\n  current_anchor: A1\n  next: none (empty backlog)\n  objective: \"the active unit elsewhere\"\nclosed: 1\n";
    for args in [&[][..], &["--active"][..]] {
        ok(&format!("list {args:?}"), case.list(args), active_all);
    }
    ok(
        "list --all",
        case.list(&["--all"]),
        "l-a [ACTIVE] A1\nl-b [ACTIVE] A1\nl-c [CLOSED] A1\n",
    );
    for args in [&["--all", "--repo=r"][..], &["--repo=r", "--all"][..]] {
        ok(
            &format!("list {args:?}"),
            case.list(args),
            "l-a [ACTIVE] A1\nl-c [CLOSED] A1\n",
        );
    }
    let one = "l-a\n  current_anchor: A1\n  next: l-a-task (TODO)\n  objective: \"the active unit touching r\"\nclosed: 1\n";
    for args in [&["--active", "--repo=r"][..], &["--repo=r"][..]] {
        ok(&format!("list {args:?}"), case.list(args), one);
    }
    ok(
        "list --repo=l-other",
        case.list(&["--repo=l-other"]),
        &active_all.replace("closed: 1", "closed: 0"),
    );
    for args in [
        &["--repo=nosuch"][..],
        &["--active", "--repo=nosuch"][..],
        &["--all", "--repo=nosuch"][..],
    ] {
        failed(
            &format!("list unknown repo {args:?}"),
            case.list(args),
            "ERROR: no unit touches repo: nosuch (known: l-other, r)\n",
            1,
        );
    }
    failed(
        "list malformed repo",
        case.list(&["--repo=a b"]),
        "list: error: malformed repo 'a b' (ERR_INVALID_ARGUMENT)\n",
        1,
    );
    let usage = "Usage: ctx unit list [--active|--all] [--repo=<repo>]\nhelp: ctx unit help\n";
    for args in [
        &["--active", "--all"][..],
        &["--all", "--active"][..],
        &["--all", "--all"][..],
        &["--active", "--active"][..],
        &["--repo=r", "--repo=r"][..],
        &["--repo="][..],
        &["--repo"][..],
        &["--json"][..],
        &["--all", "--json"][..],
        &["--bogus"][..],
        &["extra"][..],
        &["--all", "extra"][..],
        &["help"][..],
    ] {
        failed(&format!("list usage {args:?}"), case.list(args), usage, 1);
    }
    let help = case.cli(&["unit", "list", "--help"]);
    let short = case.cli(&["unit", "list", "-h"]);
    let table = case.cli(&["unit", "help", "list"]);
    assert_eq!(help.2, 0, "list help rc");
    assert_eq!(table.2, 0, "list help table rc");
    assert_eq!(text(&help.1), "", "list help stderr");
    assert_eq!(text(&help.0), text(&table.0), "list help bytes");
    assert_eq!(text(&short.0), text(&table.0), "list -h bytes");
    assert!(
        text(&help.0).contains("  ctx unit list [--active|--all] [--repo=<repo>]"),
        "list help usage line: {}",
        text(&help.0)
    );
    for verb in ["active", "units"] {
        for got in [case.cli(&["unit", verb]), case.cli(&["unit", verb, "r"])] {
            assert_eq!(got.2, 1, "retired {verb} rc");
            assert_eq!(text(&got.0), "", "retired {verb} stdout");
            let err = text(&got.1);
            assert!(
                err.contains(&format!("ctx: unknown verb: {verb}")),
                "retired {verb} stderr: {err}"
            );
            assert!(
                err.contains("ctx unit: the unit module: "),
                "retired {verb} module help missing: {err}"
            );
        }
    }
    let empty = support::case("list-empty");
    std::fs::remove_dir_all(empty.root.join(".contexture/units")).expect("remove units dir");
    for args in [
        &[][..],
        &["--active"][..],
        &["--all"][..],
        &["--repo=r"][..],
        &["--all", "--repo=r"][..],
        &["--active", "--repo=r"][..],
    ] {
        ok(
            &format!("list empty {args:?}"),
            empty.list(args),
            "no units yet\n",
        );
    }
    let warning = "WARNING: the record was read from its deprecated root; each unit moves at its next write, and ctx migrate moves the rest when the human chooses\n";
    let moved = support::case("list-deprecated");
    plant_list_fixture(&moved);
    moved.move_to_fallback("l-b");
    failed(
        "list deprecated refusal prints no warning",
        moved.list(&["--repo=nosuch"]),
        "ERROR: no unit touches repo: nosuch (known: l-other, r)\n",
        1,
    );
    for args in [&[][..], &["--all"][..], &["--all", "--repo=l-other"][..]] {
        let got = moved.list(args);
        assert_eq!(got.2, 0, "list deprecated {args:?} rc");
        assert_eq!(text(&got.1), warning, "list deprecated {args:?} stderr");
        assert!(
            text(&got.0).contains("l-b"),
            "list deprecated {args:?} stdout: {}",
            text(&got.0)
        );
    }
}

fn load_pages(case: &support::Case, form: &[&str]) -> Vec<String> {
    let mut pages = Vec::new();
    for page in 1..=50 {
        let page_text = page.to_string();
        let mut args: Vec<&str> = form.to_vec();
        args.push(&page_text);
        let (out, err, rc) = case.load(&args);
        assert_eq!(
            rc,
            0,
            "load {form:?} page {page} rc, stderr: {}",
            text(&err)
        );
        let s = text(&out);
        let marker = s
            .lines()
            .find(|l| l.starts_with("[load "))
            .unwrap_or_else(|| panic!("load {form:?} page {page} has no header: {s}"));
        let after = marker
            .split("page ")
            .nth(1)
            .unwrap_or_else(|| panic!("header has no page marker: {marker}"));
        let total: usize = after
            .split('/')
            .nth(1)
            .and_then(|rest| rest.split(" |").next())
            .and_then(|n| n.parse().ok())
            .unwrap_or_else(|| panic!("header has no total: {marker}"));
        pages.push(s);
        if page >= total {
            return pages;
        }
    }
    panic!("load {form:?} exceeded fifty pages");
}

fn load_all(case: &support::Case, form: &[&str]) -> String {
    load_pages(case, form).concat()
}

fn page_body(out: &str) -> String {
    let lines: Vec<&str> = out.lines().collect();
    let head = lines
        .iter()
        .position(|l| l.starts_with("[load "))
        .expect("a page header");
    let tail = lines
        .iter()
        .enumerate()
        .skip(head + 1)
        .find(|(_, l)| {
            l.starts_with("keep reading: ctx unit load ")
                || l.starts_with("load complete: pages ")
                || l.starts_with("ref load complete: pages ")
        })
        .map(|(i, _)| i)
        .expect("a page trailer");
    lines[head + 1..tail]
        .iter()
        .map(|l| format!("{l}\n"))
        .collect()
}

const GOLDEN_STATE: &str =
    "status: ACTIVE\ncurrent_anchor: A1\nobjective: \"golden objective\"\nrepos: []\n";
const GOLDEN_BACKLOG: &str = r#"@task first-task
  STATUS: TODO
  OBJECTIVE: "first objective"
  DESCRIPTION ::
    first body
  ACCEPTANCE CRITERIA ::
    first criterion
  IMPLEMENTATION DETAILS ::
    first detail
"#;
const GOLDEN_KNOWLEDGE: &str = r#"@finding FIRST_FINDING
  SUMMARY ::
    a first finding
"#;
const GOLDEN_JOURNAL: &str = "@anchor A1 (\"continues A0\", attention: fixture attention)\n";

const FINISHED_BACKLOG: &str = r#"@task shipped-one
  STATUS: DONE
  OBJECTIVE: "the shipped task objective"
  DESCRIPTION ::
    a body the load drops
  ACCEPTANCE CRITERIA ::
    a criterion the load drops

@task shipped-two
  STATUS: DONE
  OBJECTIVE: "the second shipped objective"

@task legacy-multiline
  STATUS: DONE
  OBJECTIVE ::
    a legacy objective first line
    a legacy objective second line
  DESCRIPTION ::
    the legacy body

@task legacy-head a head note
  STATUS: DONE
  OBJECTIVE: "the head text objective"

@task statusless-task
  OBJECTIVE: "the statusless objective"
  DESCRIPTION ::
    the statusless body

@task open-task
  STATUS: IN_PROGRESS
  OBJECTIVE: "the open task objective"
  DESCRIPTION ::
    the open body
  ACCEPTANCE CRITERIA ::
    the open criterion

"#;

// L145 [the-record-r1] the main load renders a reference unit read-only, path-free, and clearing refs drops it
// L148 [the-record-r1] a second argument names the page form or points at the refs form
// L151 [the-record-r14] a missing reference unit warns naming artifact and unit, never a path
// L153, L154 [the-record-r-agqjp] the footer prints once and the joined pages carry it
// L155 [the-record-r-agqjp] the refs form and ref units carry no finished-task line or footer
// L156, L157 [the-record-r-agqjp] the line task footer and the canonical opaque separator
// L159 [the-record-r-agqjp] the paged form keeps its recorded bytes
// L161 [the-record-r-4gj4k] an old-form pointer warns once naming ctx migrate
// L173 [the-record-r14] no superseded footer prints when nothing was left out
#[test]
fn load_prints_pages_refs_footers_and_warnings() {
    let _serial = support::serial();
    let with_refs = "status: ACTIVE\ncurrent_anchor: A1\nobjective: \"reference reader unit\"\nrepos: []\nref_sessions: [ref-src]\n";
    let plain_state =
        "status: ACTIVE\ncurrent_anchor: A1\nobjective: \"reference reader unit\"\nrepos: []\n";
    let case = support::case("load-forms");
    case.use_noop_hooks();
    case.plant(
        "ref-src",
        "state",
        "status: ACTIVE\ncurrent_anchor: A1\nobjective: \"reference source unit\"\nrepos: []\n",
    );
    case.plant(
        "ref-src",
        "backlog",
        "@task ref-done\n  STATUS: DONE\n  OBJECTIVE: \"a reference done\"\n",
    );
    for artifact in ["knowledge", "journal"] {
        case.plant("ref-src", artifact, "");
    }
    case.plant("ref-unit", "state", with_refs);
    for artifact in ["backlog", "knowledge", "journal"] {
        case.plant("ref-unit", artifact, "");
    }
    let refs_out = load_all(&case, &["refs", "ref-src"]);
    assert!(
        refs_out.contains("REF LOAD COMPLETE"),
        "refs form complete: {refs_out}"
    );
    assert!(
        refs_out.contains("READ-ONLY"),
        "refs form read-only: {refs_out}"
    );
    let out = load_all(&case, &["ref-unit"]);
    assert!(
        out.contains("REF UNIT: ref-src (READ-ONLY)"),
        "load ref missing: {out}"
    );
    assert!(
        out.lines()
            .any(|l| l.starts_with("WRITE SCOPE: unit ref-unit + repos: ")
                && l.ends_with("ref units READ-ONLY")),
        "load write scope: {out}"
    );
    let root = text(&case.root_bytes);
    assert!(
        !out.contains(&format!("WRITE SCOPE: {root}")),
        "load write scope leaked a path: {out}"
    );
    assert!(
        out.contains("# --- ref knowledge ---"),
        "load ref knowledge: {out}"
    );
    assert!(
        !out.contains("# --- ref knowledge.md ---"),
        "load ref knowledge path form: {out}"
    );
    case.plant("ref-unit", "state", plain_state);
    assert!(
        !load_all(&case, &["ref-unit"]).contains("REF UNIT:"),
        "clearing refs dropped the ref unit"
    );
    failed(
        "load negative page",
        case.load(&["ref-unit", "-1"]),
        "unit load: '-1' is not a page; the page is a positive whole number: ctx unit load <unit> [<page>]\n",
        1,
    );
    let hint = case.load(&["ref-unit", "ref-src"]);
    assert_eq!(hint.2, 1, "load ref hint rc");
    assert_eq!(text(&hint.0), "", "load ref hint stdout");
    assert!(
        text(&hint.1).starts_with("to read a reference unit: ctx unit load refs <ref-slug>\nUsage: ctx unit load <unit> [<page>]\n"),
        "load ref hint stderr: {}",
        text(&hint.1)
    );
    failed(
        "load missing refs unit",
        case.load(&["refs", "nosuch"]),
        "ERROR: no such unit: nosuch\n",
        1,
    );
    case.plant("ref-unit", "state", "status: ACTIVE\ncurrent_anchor: A1\nobjective: \"reference reader unit\"\nrepos: []\nref_sessions: [f-ghost]\n");
    let ghost = case.load(&["ref-unit"]);
    assert_eq!(ghost.2, 0, "load ghost rc stderr: {}", text(&ghost.1));
    let ghost_err = text(&ghost.1);
    assert!(
        ghost_err.contains("WARNING: missing knowledge: unit f-ghost"),
        "load ghost knowledge warning: {ghost_err}"
    );
    assert!(
        ghost_err.contains("WARNING: missing journal: unit f-ghost"),
        "load ghost journal warning: {ghost_err}"
    );
    assert!(
        !ghost_err.contains("sessions/"),
        "load ghost path leak: {ghost_err}"
    );
    assert!(
        !ghost_err.contains(".md"),
        "load ghost md leak: {ghost_err}"
    );
    let done = support::case("load-done");
    done.use_noop_hooks();
    done.plant(
        "done-unit",
        "state",
        "status: ACTIVE\ncurrent_anchor: A1\nobjective: \"finished task line unit\"\nrepos: []\n",
    );
    done.plant("done-unit", "backlog", FINISHED_BACKLOG);
    done.plant("done-unit", "knowledge", "");
    done.plant("done-unit", "journal", "");
    let done_out = load_all(&done, &["done-unit"]);
    assert!(
        done_out.contains("    the open criterion\n  read a finished task whole: ctx unit task show done-unit <slug>\n"),
        "load footer: {done_out}"
    );
    assert_eq!(
        done_out
            .matches("  read a finished task whole: ctx unit task show done-unit <slug>")
            .count(),
        1,
        "load footer count"
    );
    let done_joined: String = load_pages(&done, &["done-unit"])
        .iter()
        .map(|p| page_body(p))
        .collect();
    assert!(
        done_joined.contains("  [DONE] shipped-one: the shipped task objective"),
        "joined pages finished line missing"
    );
    assert!(
        done_joined.contains("  read a finished task whole: ctx unit task show done-unit <slug>"),
        "joined pages footer missing"
    );
    let golden = support::case("load-golden");
    golden.use_noop_hooks();
    golden.plant("golden-unit", "state", GOLDEN_STATE);
    golden.plant("golden-unit", "backlog", GOLDEN_BACKLOG);
    golden.plant("golden-unit", "knowledge", GOLDEN_KNOWLEDGE);
    golden.plant("golden-unit", "journal", GOLDEN_JOURNAL);
    let paged_golden = [
        "LOAD COMPLETE: pages 1/1; stamp the new period: ctx unit stamp golden-unit\nunit-load golden-unit: 21 lines, 1 pages\n  state: lines 1-4 | page 1\n  backlog: lines 5-13 | page 1\n  knowledge: lines 14-16 | page 1\n  journal: lines 17-21 | page 1\nWRITE SCOPE: unit golden-unit + repos: []; ref units READ-ONLY\nlegend: ~/ stands for unit#golden-unit/ (ctx unit get prints the full address)\n\n[load golden-unit | state | page 1/1 | from state]\nstatus: ACTIVE\ncurrent_anchor: A1\nobjective: \"golden objective\"\nrepos: []\n@task first-task\n  STATUS: TODO\n  OBJECTIVE: \"first objective\"\n  DESCRIPTION ::\n    first body\n  ACCEPTANCE CRITERIA ::\n    first criterion\n  IMPLEMENTATION DETAILS ::\n    first detail\n@finding FIRST_FINDING\n  SUMMARY ::\n    a first finding\nboard golden-unit: 0 live entries, 1 open task\n\nOPEN TASKS\n  first-task\nthe entries say what happened; these say what remains\nload complete: pages 1/1\n",
    ];
    assert_eq!(
        load_pages(&golden, &["golden-unit"]),
        paged_golden,
        "load golden pages"
    );
    assert!(
        !load_all(&golden, &["golden-unit"]).contains("read a finished task whole"),
        "golden load printed a footer"
    );
    let edges = support::case("load-edges");
    edges.use_noop_hooks();
    edges.plant(
        "last-unit",
        "state",
        "status: ACTIVE\ncurrent_anchor: A1\nobjective: \"line last unit\"\nrepos: []\n",
    );
    edges.plant(
        "last-unit",
        "backlog",
        "@task last-line\n  STATUS: DONE\n  OBJECTIVE: \"the last line objective\"\n",
    );
    edges.plant("last-unit", "knowledge", "");
    edges.plant("last-unit", "journal", "");
    let last_out = load_all(&edges, &["last-unit"]);
    assert!(
        last_out.contains("\n  [DONE] last-line: the last line objective\n  read a finished task whole: ctx unit task show last-unit <slug>\n"),
        "last line footer: {last_out}"
    );
    assert!(
        !last_out.contains("the last line objective\n\n  read"),
        "last line blank: {last_out}"
    );
    assert_eq!(
        last_out.matches("read a finished task whole").count(),
        1,
        "last line footer count"
    );
    edges.plant(
        "anchor-unit",
        "state",
        "status: ACTIVE\ncurrent_anchor: A1\nobjective: \"anchor next unit\"\nrepos: []\n",
    );
    edges.plant(
        "anchor-unit",
        "backlog",
        "@task anchor-line\n  STATUS: DONE\n  OBJECTIVE: \"the anchor line objective\"\n\n@anchor A2 2026-09-27\n",
    );
    edges.plant("anchor-unit", "knowledge", "");
    edges.plant("anchor-unit", "journal", "");
    let anchor_out = load_all(&edges, &["anchor-unit"]);
    assert!(
        anchor_out.contains("\n  [DONE] anchor-line: the anchor line objective\n\n@anchor A2 2026-09-27\n  read a finished task whole: ctx unit task show anchor-unit <slug>\n"),
        "anchor separator: {anchor_out}"
    );
    assert!(
        !anchor_out.contains("the anchor line objective\n\n\n@anchor"),
        "anchor extra blank: {anchor_out}"
    );
    assert_eq!(
        anchor_out.matches("read a finished task whole").count(),
        1,
        "anchor footer count"
    );
    let old = support::case("load-old");
    old.use_noop_hooks();
    old.plant(
        "old-ref-unit",
        "state",
        "status: ACTIVE\ncurrent_anchor: A1\nobjective: \"old pointer unit\"\nrepos: []\n",
    );
    old.plant(
        "old-ref-unit",
        "backlog",
        "@task old-ref-task\n  STATUS: TODO\n  OBJECTIVE: \"the old ref task\"\n  REFS: [journal#x]\n",
    );
    old.plant("old-ref-unit", "knowledge", "");
    old.plant("old-ref-unit", "journal", "");
    let old_got = old.load(&["old-ref-unit"]);
    assert_eq!(old_got.2, 0, "old ref load rc stderr: {}", text(&old_got.1));
    assert_eq!(
        text(&old_got.1),
        "WARNING: unit old-ref-unit holds 1 refs in an old form; ctx migrate rewrites them\n",
        "old ref load warning"
    );
    let plain = support::case("load-plain");
    plain.use_noop_hooks();
    plain.plant(
        "plain-unit",
        "state",
        "status: ACTIVE\ncurrent_anchor: A1\nobjective: \"plain knowledge unit\"\nrepos: []\n",
    );
    plain.plant("plain-unit", "backlog", "");
    plain.plant(
        "plain-unit",
        "knowledge",
        "@finding PLAIN_FINDING\n  SUMMARY ::\n    a plain decision\n",
    );
    plain.plant("plain-unit", "journal", "");
    let plain_body = load_all(&plain, &["plain-unit"]);
    assert!(
        plain_body.contains("@finding PLAIN_FINDING"),
        "plain finding missing: {plain_body}"
    );
    assert!(
        !plain_body.contains("read a superseded finding whole"),
        "plain load printed a superseded footer"
    );
    // refs form and ref units carry no finished-task line or footer (L155, T6)
    case.plant("ref-unit", "state", with_refs);
    let refs_out = load_all(&case, &["refs", "ref-src"]);
    let main_ref_out = load_all(&case, &["ref-unit"]);
    assert!(
        refs_out.contains("REF LOAD COMPLETE"),
        "refs form complete: {refs_out}"
    );
    assert!(
        main_ref_out.contains("REF UNIT: ref-src"),
        "ref unit main missing"
    );
    for out in [&refs_out, &main_ref_out] {
        assert!(
            !out.contains("[DONE]"),
            "finished line in refs output: {out}"
        );
        assert!(
            !out.contains("ref-done"),
            "finished task in refs output: {out}"
        );
        assert!(
            !out.contains("read a finished task whole"),
            "footer in refs output: {out}"
        );
    }
}

// L162, L166, L170-L178 [the-record-r8, the-record-r14] the superseded and older-receipt footers render once
#[test]
fn load_renders_superseded_and_older_receipt_footers() {
    let _serial = support::serial();
    let sup = support::case("load-superseded-footer");
    sup.use_noop_hooks();
    sup.plant(
        "sup-unit",
        "state",
        "status: ACTIVE\ncurrent_anchor: A1\nobjective: \"superseded footer unit\"\nrepos: []\n",
    );
    sup.plant("sup-unit", "backlog", "");
    sup.plant(
        "sup-unit",
        "knowledge",
        "@finding OLD_FINDING\n  SUMMARY ::\n    the old decision\n\n@finding NEW_FINDING\n  SUPERSEDES: OLD_FINDING (replaced)\n  SUMMARY ::\n    the new decision\n",
    );
    sup.plant("sup-unit", "journal", "");
    let out = load_all(&sup, &["sup-unit"]);
    assert!(
        out.contains("  read a superseded finding whole: ctx unit finding show sup-unit <NAME>\n"),
        "superseded footer: {out}"
    );
    assert_eq!(
        out.matches("read a superseded finding whole").count(),
        1,
        "superseded footer count"
    );
    assert!(out.contains("the new decision"), "successor missing: {out}");
    assert!(
        !out.contains("the old decision"),
        "superseded stayed: {out}"
    );

    let rec = support::case("load-receipt-footer");
    rec.use_noop_hooks();
    rec.plant(
        "receipt-unit",
        "state",
        "status: ACTIVE\ncurrent_anchor: A1\nobjective: \"receipt footer unit\"\nrepos: []\n",
    );
    rec.plant(
        "receipt-unit",
        "backlog",
        "@task task-one\n  STATUS: DONE\n  OBJECTIVE: \"one\"\n\n@task task-two\n  STATUS: DONE\n  OBJECTIVE: \"two\"\n\n@task task-three\n  STATUS: DONE\n  OBJECTIVE: \"three\"\n\n@task task-four\n  STATUS: DONE\n  OBJECTIVE: \"four\"\n\n@task task-five\n  STATUS: DONE\n  OBJECTIVE: \"five\"\n",
    );
    rec.plant("receipt-unit", "knowledge", "");
    rec.plant(
        "receipt-unit",
        "journal",
        "@entry 2026-09-27-task-one-completed\n  ANCHOR: A1\n  WHAT: \"backlog/task-one: DONE (evidence one)\"\n  THREAD: none\n\n@entry 2026-09-27-task-two-completed\n  ANCHOR: A1\n  WHAT: \"backlog/task-two: DONE (evidence two)\"\n  THREAD: none\n\n@entry 2026-09-27-task-three-completed\n  ANCHOR: A1\n  WHAT: \"backlog/task-three: DONE (evidence three)\"\n  THREAD: none\n\n@entry 2026-09-27-task-four-completed\n  ANCHOR: A1\n  WHAT: \"backlog/task-four: DONE (evidence four)\"\n  THREAD: none\n\n@entry 2026-09-27-task-five-completed\n  ANCHOR: A1\n  WHAT: \"backlog/task-five: DONE (evidence five)\"\n  THREAD: none\n",
    );
    let receipts = load_all(&rec, &["receipt-unit"]);
    assert!(
        receipts.contains(
            "  read an older completion receipt whole: ctx unit entry show receipt-unit <slug>\n"
        ),
        "older receipt footer: {receipts}"
    );
    assert_eq!(
        receipts
            .matches("read an older completion receipt whole")
            .count(),
        1,
        "older receipt footer count"
    );
    assert!(
        receipts.contains("WHAT: \"backlog/task-five: DONE (evidence five)\""),
        "newest receipt missing: {receipts}"
    );
    assert!(
        receipts.matches("  [A1] ").count() >= 2,
        "older receipts did not compact: {receipts}"
    );
}

// L35, L36, L37 [the-record-r20] the compressed views: the board legend and full foreign addresses,
// the item reads stay full, and the load legend sits before the page header with every page compressed
#[test]
fn load_and_board_compress_their_views_with_the_legend() {
    let _serial = support::serial();
    let case = support::case("compress-views");
    case.use_noop_hooks();
    let legend = "legend: ~/ stands for unit#cv-unit/ (ctx unit get prints the full address)";
    case.plant(
        "cv-unit",
        "state",
        "status: ACTIVE\ncurrent_anchor: A1\nobjective: \"the compressed views unit\"\nrepos: []\n",
    );
    case.plant(
        "cv-unit",
        "backlog",
        "@task t1\n  STATUS: TODO\n  OBJECTIVE: \"a task naming the target\"\n  REFS: [unit#cv-unit/entry/2026-11-14-a1, file#.contexture/config]\n",
    );
    case.plant("cv-unit", "knowledge", "");
    case.plant(
        "cv-unit",
        "journal",
        "@entry 2026-11-14-a1\n  ANCHOR: A1\n  WHAT: \"the target\"\n  THREAD: none\n\n@entry 2026-11-14-a2\n  ANCHOR: A1\n  WHAT: \"names unit#cv-unit/entry/2026-11-14-a1 in its text\"\n  THREAD: the human\n  REF: \"unit#cv-unit/task/t1\"\n",
    );
    case.plant(
        "cv-other",
        "state",
        "status: ACTIVE\ncurrent_anchor: A1\nobjective: \"another unit\"\nrepos: []\n",
    );
    case.plant("cv-other", "backlog", "");
    case.plant("cv-other", "knowledge", "");
    case.plant(
        "cv-other",
        "journal",
        "@entry 2026-11-14-o1\n  ANCHOR: A1\n  WHAT: \"a foreign ref\"\n  THREAD: none\n  REF: \"unit#cv-unit/entry/2026-11-14-a1\"\n",
    );
    let board = case.board(&["cv-unit"]);
    assert_eq!(board.2, 0, "board rc stderr: {}", text(&board.1));
    let board_text = text(&board.0);
    let lines: Vec<&str> = board_text.split('\n').collect();
    assert_eq!(lines[1], legend, "board legend line: {board_text}");
    assert!(
        lines.contains(&"  WHAT: \"names ~/entry/2026-11-14-a1 in its text\""),
        "board compressed what: {board_text}"
    );
    assert!(
        lines.contains(&"  REF: \"~/task/t1\""),
        "board compressed ref: {board_text}"
    );
    assert!(
        lines
            .iter()
            .filter(|l| **l != legend)
            .all(|l| !l.contains("unit#cv-unit/")),
        "board leaked the full prefix: {board_text}"
    );
    let other = case.board(&["cv-other"]);
    assert_eq!(other.2, 0, "board other rc");
    let other_text = text(&other.0);
    assert!(
        other_text.contains("  REF: \"unit#cv-unit/entry/2026-11-14-a1\""),
        "board other ref: {other_text}"
    );
    assert!(
        other_text.contains("legend: ~/ stands for unit#cv-other/"),
        "board other legend: {other_text}"
    );
    let pages = load_pages(&case, &["cv-unit"]);
    let first: Vec<&str> = pages[0].split('\n').collect();
    let at = first
        .iter()
        .position(|l| *l == legend)
        .unwrap_or_else(|| panic!("load legend missing: {}", pages[0]));
    assert!(at > 0, "load legend at start");
    assert!(
        first[at - 1].starts_with("WRITE SCOPE: "),
        "load legend after write scope: {}",
        pages[0]
    );
    assert!(
        first[at + 2].starts_with("[load cv-unit | "),
        "load page header after legend: {}",
        pages[0]
    );
    let joined = pages.concat();
    assert!(joined.contains(legend), "load pages legend missing");
    assert!(
        joined.contains("  REFS: [~/entry/2026-11-14-a1, file#.contexture/config]"),
        "load compressed refs: {joined}"
    );
    assert!(
        joined.contains("  REF: \"~/task/t1\""),
        "load compressed ref: {joined}"
    );
    assert!(
        !joined.replace(legend, "").contains("unit#cv-unit/"),
        "load leaked the full prefix: {joined}"
    );
    let show = case.task(&["show", "cv-unit", "t1"]);
    assert_eq!(show.2, 0, "task show rc");
    let show_text = text(&show.0);
    assert!(
        show_text.contains("a task naming the target") && !show_text.contains("~/"),
        "task show compressed: {show_text}"
    );
    let entry_show = case.entry(&["show", "cv-unit", "2026-11-14-a2"]);
    assert_eq!(entry_show.2, 0, "entry show rc");
    assert!(
        text(&entry_show.0).contains("  REF: \"unit#cv-unit/task/t1\""),
        "entry show ref: {}",
        text(&entry_show.0)
    );
    let got_task = case.get(&["cv-unit/task/t1"]);
    assert_eq!(got_task.2, 0, "get task rc");
    assert!(
        text(&got_task.0)
            .contains("  REFS: [unit#cv-unit/entry/2026-11-14-a1, file#.contexture/config]"),
        "get task refs: {}",
        text(&got_task.0)
    );
    let got_entry = case.get(&["cv-unit/entry/2026-11-14-a2"]);
    assert_eq!(got_entry.2, 0, "get entry rc");
    assert!(
        text(&got_entry.0)
            .contains("  WHAT: \"names unit#cv-unit/entry/2026-11-14-a1 in its text\""),
        "get entry what: {}",
        text(&got_entry.0)
    );
}

// L30 audit help names the findings that go to the human
// L32, L33 board and load help name the legend, the full item reads, and a literal ~/
// L48 --diagnose -h and --help print the diagnose help bytes and -h takes no further argument
// L192 refs-to help names the default scope, the widening, and the cost per unit
// L208 search help names the shared syntax, no driver mode, and matches help search
#[test]
fn reading_help_tables_carry_their_rules_and_flags() {
    let _serial = support::serial();
    let case = support::case("reading-help");
    let audit = case.cli(&["unit", "help", "audit"]);
    assert_eq!(audit.2, 0, "audit help rc");
    let audit_text = text(&audit.0);
    let human: Vec<&str> = audit_text
        .split('\n')
        .filter(|l| l.contains("goes to the human"))
        .collect();
    assert_eq!(human.len(), 1, "audit human line count: {audit_text}");
    assert!(
        human[0].contains("a finding no verb can repair (a bracketed field line, an inline marker, a dateless slug, a missing THREAD, a slugless or dangling closer)"),
        "audit human finding list: {}",
        human[0]
    );
    assert!(
        human[0]
            .contains("never to a hand edit of the record or to an entry minted only to quiet it"),
        "audit human hand-edit clause: {}",
        human[0]
    );
    for verb in ["board", "load"] {
        let help = case.cli(&["unit", "help", verb]);
        assert_eq!(help.2, 0, "{verb} help rc");
        let help_text = text(&help.0);
        for line in [
            "legend: ~/ stands for unit#<unit>/ (ctx unit get prints the full address)",
            "the item reads (task show, entry show, finding show, get, lane show) and stored data stay full",
            "a literal ~/ in stored prose (a home path) prints the same, never escaped",
        ] {
            assert!(
                help_text.contains(line),
                "{verb} help missing {line:?}: {help_text}"
            );
        }
    }
    let diag = case.cli(&["unit", "help", "diagnose"]);
    assert_eq!(diag.2, 0, "diagnose help rc");
    assert_eq!(text(&diag.1), "", "diagnose help stderr");
    for flag in ["-h", "--help"] {
        let got = case.cli(&["unit", "--diagnose", flag]);
        assert_eq!(got.2, 0, "diagnose {flag} rc");
        assert_eq!(text(&got.1), "", "diagnose {flag} stderr");
        assert_eq!(text(&got.0), text(&diag.0), "diagnose {flag} bytes");
    }
    failed(
        "diagnose -h extra",
        case.cli(&["unit", "--diagnose", "-h", "x"]),
        "ctx: unit diagnose: -h takes no further argument; help is ctx unit diagnose -h alone\n",
        1,
    );
    let refs_help = case.cli(&["unit", "help", "refs-to"]);
    assert_eq!(refs_help.2, 0, "refs-to help rc");
    let refs_text = text(&refs_help.0);
    for line in [
        "reads the active units by default; --all widens to every unit",
        "about 0.2 s per unit",
        "file#<path> its symbols file#<path>#<symbol>",
    ] {
        assert!(
            refs_text.contains(line),
            "refs-to help missing {line:?}: {refs_text}"
        );
    }
    let search_help = case.cli(&["unit", "search", "--help"]);
    let search_table = case.cli(&["unit", "help", "search"]);
    assert_eq!(search_help.2, 0, "search help rc");
    assert_eq!(text(&search_help.1), "", "search help stderr");
    assert_eq!(
        text(&search_help.0),
        text(&search_table.0),
        "search help bytes"
    );
    let search_text = text(&search_help.0);
    assert!(
        search_text.contains(
            "  ctx unit search \"<query>\" [--unit=<unit>] [--all] [--type=<type>] [--mode=<mode>] [--limit=N] [--json]"
        ),
        "search help usage line: {search_text}"
    );
    assert!(
        !search_text.contains("hybrid") && !search_text.contains("trigram"),
        "search help names a driver mode: {search_text}"
    );
    let diagnosed = case.diagnose(&[]);
    assert_eq!(diagnosed.2, 0, "diagnose search modes rc");
    assert!(
        text(&diagnosed.0)
            .lines()
            .any(|l| l == "  search modes:    exact"),
        "diagnose search modes line: {}",
        text(&diagnosed.0)
    );
}

// L45 [the-engine-r24] a refused driver prints its one-line error inside the status parenthesis
// L46 [the-engine-r24] legacy session.storage.driver fallback and ignored storage.driver subkeys
// L47 [the-engine-r24] quoted and inline-commented storage.driver first-match wins, source config
// L52 [the-engine-r24] malformed quoted storage.driver is graceful and the workspace root resolves
#[test]
fn diagnose_prints_the_config_driver_and_health_lines() {
    let _serial = support::serial();
    let case = support::case("diagnose-lines");
    let nosuch = "storage.driver: nosuch\n";
    case.set_config(nosuch);
    let refused = case.diagnose_config(nosuch, &[]);
    assert_eq!(refused.2, 0, "diagnose nosuch rc");
    assert_eq!(text(&refused.1), "", "diagnose nosuch stderr");
    let refused_text = text(&refused.0);
    let lines: Vec<&str> = refused_text.split('\n').collect();
    let at = lines
        .iter()
        .position(|l| l.starts_with("  driver status:"))
        .unwrap_or_else(|| panic!("no driver status line: {}", text(&refused.0)));
    assert_eq!(
        lines[at],
        "  driver status:   error (driver-resolver: ERROR: storage driver 'nosuch' is neither the core posix driver nor an installed driver package (ERR_DRIVER_NOT_FOUND))",
        "diagnose nosuch driver line"
    );
    assert_eq!(
        lines.get(at + 1).copied(),
        Some("  storage health:  error (the storage driver did not report its health)"),
        "diagnose nosuch health line"
    );
    let subkeys = "storage.driver.foo: bogus\n";
    case.set_config(subkeys);
    let first = case.diagnose_config(subkeys, &["--json"]);
    assert_eq!(first.2, 0, "diagnose subkeys rc");
    assert_eq!(text(&first.1), "", "diagnose subkeys stderr");
    assert!(
        text(&first.0).contains("\"config\":{\"status\":\"present\",\"driver\":\"none\"},\"driver\":{\"name\":\"posix\",\"source\":\"default (posix)\",\"status\":\"ok\""),
        "diagnose subkeys json: {}",
        text(&first.0)
    );
    let legacy = "session.storage.driver: 'posix' # legacy\n";
    case.set_config(legacy);
    let second = case.diagnose_config(legacy, &["--json"]);
    assert_eq!(second.2, 0, "diagnose legacy rc");
    assert_eq!(text(&second.1), "", "diagnose legacy stderr");
    assert!(
        text(&second.0).contains("\"config\":{\"status\":\"present\",\"driver\":\"posix\"},\"driver\":{\"name\":\"posix\",\"source\":\"config\",\"status\":\"ok\""),
        "diagnose legacy json: {}",
        text(&second.0)
    );
    let quoted = "storage.driver.foo: bogus\nstorage.driver: \"\"\nstorage.driver = \"posix\" # primary\nstorage.driver: bogus\n";
    case.set_config(quoted);
    let text_form = case.diagnose_config(quoted, &[]);
    assert_eq!(text_form.2, 0, "diagnose quoted rc");
    assert_eq!(text(&text_form.1), "", "diagnose quoted stderr");
    let quoted_text = text(&text_form.0);
    assert!(
        quoted_text.contains("configuration:   present (storage.driver = posix)"),
        "diagnose quoted config line: {quoted_text}"
    );
    assert!(
        quoted_text.contains("storage driver:  posix (source: config)"),
        "diagnose quoted driver line: {quoted_text}"
    );
    assert!(
        !quoted_text.contains(".contexture/config"),
        "diagnose quoted leaked config path: {quoted_text}"
    );
    let quoted_json = case.diagnose_config(quoted, &["--json"]);
    assert_eq!(quoted_json.2, 0, "diagnose quoted json rc");
    assert_eq!(text(&quoted_json.1), "", "diagnose quoted json stderr");
    let quoted_json_text = text(&quoted_json.0);
    assert!(
        quoted_json_text.contains("\"config\":{\"status\":\"present\",\"driver\":\"posix\"},\"driver\":{\"name\":\"posix\",\"source\":\"config\",\"status\":\"ok\""),
        "diagnose quoted json: {quoted_json_text}"
    );
    let malformed = "storage.driver: \"unclosed\n";
    case.set_config(malformed);
    let bad = case.diagnose_config(malformed, &["--json"]);
    assert_eq!(bad.2, 0, "diagnose malformed rc");
    assert_eq!(text(&bad.1), "", "diagnose malformed stderr");
    let bad_text = text(&bad.0);
    assert!(
        bad_text.contains("\"config\":{\"status\":\"present\",\"driver\":\"none\"},\"driver\":{\"name\":\"posix\",\"source\":\"default (posix)\",\"status\":\"ok\""),
        "diagnose malformed json: {bad_text}"
    );
    assert!(
        !bad_text.contains(".contexture/config"),
        "diagnose malformed leaked config path"
    );
    let sub = case.root.join("sub/folder");
    std::fs::create_dir_all(&sub).expect("the nested folder");
    let found = ctx_storage::drawer::find(&ctx_storage::sys::os_bytes(sub.as_os_str()))
        .expect("the nested drawer lookup");
    assert_eq!(
        ctx_storage::drawer::workspace_root(&found),
        case.root_bytes,
        "nested folder resolves to the workspace root"
    );
    let posix_config = "storage.driver: posix\n";
    case.set_config(posix_config);
    let nested = case.diagnose_config(posix_config, &["--json"]);
    assert_eq!(nested.2, 0, "diagnose nested rc");
    assert_eq!(text(&nested.1), "", "diagnose nested stderr");
    let nested_text = text(&nested.0);
    assert!(
        nested_text.contains(&format!(
            "\"workspace_root\":\"{}\"",
            text(&case.root_bytes)
        )),
        "diagnose nested workspace root: {nested_text}"
    );
    assert!(
        nested_text.contains("\"config\":{\"status\":\"present\",\"driver\":\"posix\"},\"driver\":{\"name\":\"posix\",\"source\":\"config\",\"status\":\"ok\""),
        "diagnose nested config: {nested_text}"
    );
}

// L39-L44, L49-L51 [the-engine-r24, the-engine-r-lf7vr] diagnose prints the active count, health,
// driver status and leftovers lines in the text and --json forms
#[test]
fn diagnose_prints_active_count_health_driver_and_leftovers_lines() {
    let _serial = support::serial();
    let case = support::case("diagnose-count-leftovers");
    case.unit("d-one");
    case.unit("d-two");
    case.unit("d-closed");
    case.plant(
        "d-closed",
        "state",
        "status: CLOSED\ncurrent_anchor: A1\nobjective: \"the closed unit\"\nrepos: []\n",
    );
    let text_out = case.diagnose(&[]);
    assert_eq!(text_out.2, 0, "diagnose rc stderr: {}", text(&text_out.1));
    assert_eq!(text(&text_out.1), "", "diagnose stderr");
    let body = text(&text_out.0);
    assert!(
        body.contains("  driver status:   ok\n"),
        "diagnose driver ok line: {body}"
    );
    assert!(
        body.contains("  storage health:  ok ("),
        "diagnose health ok line: {body}"
    );
    assert!(
        body.contains("  active units:    2\n"),
        "diagnose active count line: {body}"
    );
    assert!(
        !body.contains("  leftovers:"),
        "diagnose without --leftovers printed leftovers: {body}"
    );
    let json_out = case.diagnose(&["--json"]);
    assert_eq!(
        json_out.2,
        0,
        "diagnose json rc stderr: {}",
        text(&json_out.1)
    );
    assert_eq!(text(&json_out.1), "", "diagnose json stderr");
    let json = text(&json_out.0);
    assert!(
        json.contains("\"health\":\"ok\",\"detail\":"),
        "diagnose health ok json: {json}"
    );
    assert!(
        json.contains("\"active_units\":2"),
        "diagnose active count json: {json}"
    );
    assert!(
        !json.contains("\"leftovers\""),
        "diagnose json without leftovers key: {json}"
    );

    let closed = support::case("diagnose-zero-active");
    closed.unit("only-closed");
    closed.plant(
        "only-closed",
        "state",
        "status: CLOSED\ncurrent_anchor: A1\nobjective: \"the only closed unit\"\nrepos: []\n",
    );
    let zero = closed.diagnose(&[]);
    assert_eq!(zero.2, 0, "diagnose zero rc stderr: {}", text(&zero.1));
    assert!(
        text(&zero.0).contains("  active units:    0\n"),
        "diagnose zero active line: {}",
        text(&zero.0)
    );
    let zero_json = closed.diagnose(&["--json"]);
    assert!(
        text(&zero_json.0).contains("\"active_units\":0"),
        "diagnose zero active json: {}",
        text(&zero_json.0)
    );

    std::fs::write(case.root.join(".contexture/units/notes.txt"), b"five!")
        .expect("the stray file");
    std::fs::create_dir_all(case.root.join(".contexture/sessions/old"))
        .expect("the fallback folder");
    std::fs::write(case.root.join(".contexture/sessions/old/x.txt"), b"abc")
        .expect("the fallback stray");
    let left = case.diagnose(&["--leftovers"]);
    assert_eq!(left.2, 0, "diagnose leftovers rc stderr: {}", text(&left.1));
    assert_eq!(text(&left.1), "", "diagnose leftovers stderr");
    let left_body = text(&left.0);
    assert!(
        left_body.contains("  active units:    2\n  leftovers:\n"),
        "diagnose leftovers header: {left_body}"
    );
    assert!(
        left_body.contains("    root: ") && left_body.contains("stray files 1 (5 bytes)"),
        "diagnose leftovers root line: {left_body}"
    );
    assert!(
        left_body.contains("    fallback root: ")
            && left_body.contains("folders outside the key shape 1 (3 bytes)"),
        "diagnose leftovers fallback line: {left_body}"
    );
    assert!(
        !left_body.contains(".contexture/units/notes.txt"),
        "diagnose leftovers leaked a path: {left_body}"
    );
    let left_json = case.diagnose(&["--leftovers", "--json"]);
    assert_eq!(left_json.2, 0, "diagnose leftovers json rc");
    assert_eq!(text(&left_json.1), "", "diagnose leftovers json stderr");
    let lj = text(&left_json.0);
    assert!(
        lj.contains("\"active_units\":2,\"leftovers\":{"),
        "diagnose leftovers json: {lj}"
    );
    assert!(
        lj.contains("\"stray_files\":{\"count\":1,\"bytes\":5}"),
        "diagnose leftovers json stray kind: {lj}"
    );
}

// L186, L190 [the-record-r14, the-record-r-lst33] refs-to lists referrers and refuses bad targets and flags
#[test]
fn refs_to_prints_referrers_and_refuses_bad_targets() {
    let _serial = support::serial();
    let case = support::case("refs-to");
    case.plant("n-unit", "state", "status: ACTIVE\ncurrent_anchor: A1\nobjective: \"new verbs unit\"\nrepos: [n-repo, n-other]\n");
    case.plant("n-unit", "backlog", "");
    case.plant("n-unit", "knowledge", "");
    case.plant("n-unit", "journal", "");
    case.plant("n-ref", "state", "status: ACTIVE\ncurrent_anchor: A1\nobjective: \"new verbs referrer\"\nrepos: []\nref_sessions: [n-unit]\n");
    case.plant("n-ref", "backlog", "");
    case.plant("n-ref", "knowledge", "");
    case.plant("n-ref", "journal", "");
    ok(
        "refs-to referrer",
        case.refs_to(&["n-unit"]),
        "refs-to n-unit: 1 referrer\n\n  n-ref session n-ref ref_sessions\n",
    );
    failed(
        "refs-to unreferenced",
        case.refs_to(&["n-ref"]),
        "ERROR: no unit references n-ref\n",
        1,
    );
    failed(
        "refs-to malformed target",
        case.refs_to(&["a b#c"]),
        "refs-to: error: malformed ref 'a b#c': a reference is <owner>#<path>, one token without blanks, control characters, or double quotes (ERR_INVALID_ARGUMENT)\n",
        1,
    );
    failed(
        "refs-to unknown flag",
        case.refs_to(&["n-unit", "--bogus"]),
        "refs-to: error: unknown option '--bogus' (ERR_INVALID_ARGUMENT)\n",
        1,
    );
}

fn search_fixture(case: &support::Case) {
    case.plant(
        "x-unit",
        "state",
        "status: ACTIVE\ncurrent_anchor: A1\nobjective: \"defect regression unit\"\nrepos: []\n",
    );
    case.plant(
        "x-unit",
        "backlog",
        "@task x-todo\n  STATUS: TODO\n  OBJECTIVE: \"Open task\"\n\n@task x-prog\n  STATUS: IN_PROGRESS\n  OBJECTIVE: \"Running task\"\n\n@task x-shared\n  STATUS: TODO\n  OBJECTIVE: \"zzshared term in a task\"\n",
    );
    case.plant(
        "x-unit",
        "knowledge",
        "@finding X_SHARED\n  SUMMARY ::\n    zzshared term in a finding\n\n@finding ARCH_DECISION\n  SUMMARY ::\n    Architecture decision 1\n\n@finding ARCH_V2\n  SUPERSEDES: ARCH_DECISION (superseded)\n  SUMMARY ::\n    Architecture decision version 2\n",
    );
    case.plant("x-unit", "journal", "");
    for lane in ["x-lane", "cr-lane"] {
        case.plant_lane(
            "x-unit",
            lane,
            "recipe",
            &format!("@recipe {lane}\nGOAL ::\n  test\n"),
        );
    }
    case.plant_lane(
        "x-unit",
        "x-lane",
        "journal",
        "@entry 2026-11-14-x-l1\n  WHAT: \"a zzshared lane event\"\n  THREAD: none\n",
    );
    case.plant_lane(
        "x-unit",
        "x-lane",
        "report",
        "@report x-lane\nVERDICT :: zzshared done\nFINDINGS :: the lane findings\n",
    );
    case.plant_lane(
        "x-unit",
        "cr-lane",
        "report",
        "@report cr-lane\nVERDICT :: alpha\rbeta zzcr needle\nFINDINGS :: the carriage return case\n",
    );
    case.plant(
        "y-unit",
        "state",
        "status: ACTIVE\ncurrent_anchor: A1\nobjective: \"payload fidelity unit\"\nrepos: []\n",
    );
    case.plant(
        "y-unit",
        "backlog",
        "@task y-keep\n  STATUS: TODO\n  OBJECTIVE: \"Kept task\"\n\n@task y-shared\n  STATUS: TODO\n  OBJECTIVE: \"zzshared term in the second unit\"\n\n@task y-help\n  STATUS: TODO\n  OBJECTIVE: \"Ask for help early\"\n",
    );
    case.plant("y-unit", "knowledge", "");
    case.plant("y-unit", "journal", "@anchor A1\n");
    case.plant(
        "z-closed",
        "state",
        "status: CLOSED\ncurrent_anchor: A1\nobjective: \"the closed unit\"\nrepos: []\n",
    );
    case.plant(
        "z-closed",
        "backlog",
        "@task z-shared\n  STATUS: TODO\n  OBJECTIVE: \"zzshared term in a closed unit\"\n",
    );
    case.plant("z-closed", "knowledge", "");
    case.plant("z-closed", "journal", "");
}

// L203-L206, L216 [the-record-r13] a mode other than exact refuses naming exact; exact answers zero hits
// L209, L210, L213, L214, L219, L221, L224 [the-record-r13] search flag refusals
// L218 [the-record-r13] a unit no store holds refuses rc 1
// L217 [the-record-r13] a snippet with an embedded carriage return prints it as \r
// L222 [the-record-r13] every row carries the shared keys, and its read prints the entity
// L226 [the-record-r13] the word help is the query
// L227 [the-record-r13] the fan-out marker answers entities only, unknown type zero hits, unknown mode falls back exact
// L228 [the-record-r13] zero hits is an answer, rc 0; the text view names the type, address, and read hint
// L229 [the-record-r13] an exact snippet carries no edge padding
// L223, L211, L212, L215, L225 [the-record-r13] scope forms, merged-row limit, entity narrowing, case twin refusal, state never a row
#[test]
fn search_prints_its_rows_and_refuses_flag_errors() {
    let _serial = support::serial();
    let empty = support::case("search-empty");
    let mode_line = |mode: &str| {
        format!("search.query: error: mode '{mode}' is not supported; answerable modes: exact (ERR_CAPABILITY_UNSUPPORTED)\n")
    };
    for scope in [&[][..], &["--all"][..], &["--json"][..]] {
        let mut args: Vec<&str> = vec!["gw", "--mode=hybrid"];
        args.extend_from_slice(scope);
        failed(
            &format!("search mode hybrid {scope:?}"),
            empty.search(&args),
            &mode_line("hybrid"),
            1,
        );
    }
    ok(
        "search exact zero hits on empty",
        empty.search(&["gw", "--json"]),
        "{\"query\":\"gw\",\"mode\":\"exact\",\"total\":0,\"rows\":[]}\n",
    );
    let case = support::case("search-rows");
    search_fixture(&case);
    failed(
        "search mode trigram",
        case.search(&["gw", "--mode=trigram"]),
        &mode_line("trigram"),
        1,
    );
    let refusal = |message: &str| format!("search: error: {message} (ERR_INVALID_ARGUMENT)\n");
    let retired_positional =
        refusal("the unit is a flag now: ctx unit search \"<query>\" --unit=<unit>");
    failed(
        "search retired positional unit",
        case.search(&["x-unit", "task"]),
        &retired_positional,
        1,
    );
    failed(
        "search entity retired",
        case.search(&["task", "--entity=task"]),
        &refusal(
            "--entity is retired: use --type=<type> (ctx unit search \"<query>\" --type=<type>)",
        ),
        1,
    );
    failed(
        "search short limit retired",
        case.search(&["task", "-l", "5"]),
        &refusal("-l is retired: use --limit=N"),
        1,
    );
    failed(
        "search bare value form",
        case.search(&["task", "--limit", "5"]),
        &refusal("unknown option '--limit' (the --flag=value forms: --unit=, --all, --type=, --mode=, --limit=, and --json)"),
        1,
    );
    failed(
        "search all beside unit",
        case.search(&["task", "--all", "--unit=x-unit"]),
        &refusal("--all and --unit=<unit> contradict each other"),
        1,
    );
    failed(
        "search zero limit",
        case.search(&["task", "--limit=0"]),
        &refusal("--limit takes a positive whole number: '0'"),
        1,
    );
    failed(
        "search unknown type",
        case.search(&["task", "--type=doc"]),
        &refusal("unknown type 'doc' (task, entry, finding, lane, lane_entry, session, all)"),
        1,
    );
    failed(
        "search empty query",
        case.search(&[""]),
        "search.query: error: empty query (ERR_INVALID_ARGUMENT)\n",
        1,
    );
    failed(
        "search mode hybrid on posix",
        case.search(&["task", "--mode=hybrid"]),
        &mode_line("hybrid"),
        1,
    );
    failed(
        "search missing unit",
        case.search(&["task", "--unit=no-unit"]),
        "search.query: error: unit 'no-unit' not found (ERR_ENTITY_NOT_FOUND)\n",
        1,
    );
    failed(
        "search case twin unit",
        case.search(&["task", "--unit=X-Unit"]),
        "search.query: error: unit 'X-Unit' not found (ERR_ENTITY_NOT_FOUND)\n",
        1,
    );
    ok(
        "search zero hits text",
        case.search(&["zz-no-such-needle"]),
        "search \"zz-no-such-needle\": 0 matches\n",
    );
    ok(
        "search positive text",
        case.search(&["Open task"]),
        "search \"Open task\": 1 match, 1 shown\n  task unit#x-unit/task/x-todo: Open task\nread one: ctx unit get <path> (the address after unit#)\n",
    );
    ok(
        "search one row json exact",
        case.search(&["Kept task", "--json"]),
        "{\"query\":\"Kept task\",\"mode\":\"exact\",\"total\":1,\"rows\":[{\"module\":\"unit\",\"container\":\"y-unit/backlog\",\"type\":\"task\",\"id\":\"y-keep\",\"address\":\"unit#y-unit/task/y-keep\",\"snippet\":\"Kept task\",\"read\":\"ctx unit get y-unit/task/y-keep\"}]}\n",
    );
    let read = case.get(&["y-unit/task/y-keep"]);
    assert_eq!(read.2, 0, "search read entity rc");
    assert!(
        text(&read.0).starts_with("@task y-keep\n"),
        "search read entity: {}",
        text(&read.0)
    );
    ok(
        "search scope default active",
        case.search(&["zzshared", "--type=task", "--json"]),
        "{\"query\":\"zzshared\",\"mode\":\"exact\",\"total\":2,\"rows\":[{\"module\":\"unit\",\"container\":\"x-unit/backlog\",\"type\":\"task\",\"id\":\"x-shared\",\"address\":\"unit#x-unit/task/x-shared\",\"snippet\":\"zzshared term in a task\",\"read\":\"ctx unit get x-unit/task/x-shared\"},{\"module\":\"unit\",\"container\":\"y-unit/backlog\",\"type\":\"task\",\"id\":\"y-shared\",\"address\":\"unit#y-unit/task/y-shared\",\"snippet\":\"zzshared term in the second unit\",\"read\":\"ctx unit get y-unit/task/y-shared\"}]}\n",
    );
    let all = case.search(&["zzshared", "--type=task", "--all", "--json"]);
    assert_eq!(all.2, 0, "search --all rc stderr: {}", text(&all.1));
    let all_text = text(&all.0);
    assert!(
        all_text.contains("{\"module\":\"unit\",\"container\":\"z-closed/backlog\",\"type\":\"task\",\"id\":\"z-shared\",\"address\":\"unit#z-closed/task/z-shared\",\"snippet\":\"zzshared term in a closed unit\",\"read\":\"ctx unit get z-closed/task/z-shared\",\"label\":\"closed\"}"),
        "search --all closed row: {all_text}"
    );
    assert_eq!(
        all_text.matches("\"label\":\"closed\"").count(),
        1,
        "search --all closed label count"
    );
    ok(
        "search unit closed only",
        case.search(&["zzshared", "--unit=z-closed", "--json"]),
        "{\"query\":\"zzshared\",\"mode\":\"exact\",\"total\":1,\"rows\":[{\"module\":\"unit\",\"container\":\"z-closed/backlog\",\"type\":\"task\",\"id\":\"z-shared\",\"address\":\"unit#z-closed/task/z-shared\",\"snippet\":\"zzshared term in a closed unit\",\"read\":\"ctx unit get z-closed/task/z-shared\",\"label\":\"closed\"}]}\n",
    );
    let findings = case.search(&["zzshared", "--type=finding", "--json"]);
    assert_eq!(findings.2, 0, "search type finding rc");
    let findings_text = text(&findings.0);
    assert!(
        findings_text.contains(
            "\"type\":\"finding\",\"id\":\"X_SHARED\",\"address\":\"unit#x-unit/finding/X_SHARED\""
        ),
        "search finding row: {findings_text}"
    );
    assert!(
        !findings_text.contains("\"type\":\"task\""),
        "search type filter leaked a task: {findings_text}"
    );
    let lanes = case.search(&["zzshared", "--unit=x-unit", "--json"]);
    assert_eq!(lanes.2, 0, "search lanes rc stderr: {}", text(&lanes.1));
    let lanes_text = text(&lanes.0);
    assert!(
        lanes_text.contains("\"type\":\"lane\",\"id\":\"x-lane/report\",\"address\":\"unit#x-unit/lane/x-lane/report\""),
        "search lane report row: {lanes_text}"
    );
    assert!(
        lanes_text.contains("\"type\":\"lane_entry\",\"id\":\"x-lane/journal/2026-11-14-x-l1\"")
            || lanes_text.contains("\"id\":\"x-lane/journal/2026-11-14-x-l1\",\"address\":\"unit#x-unit/lane/x-lane/journal/2026-11-14-x-l1\""),
        "search lane journal row: {lanes_text}"
    );
    let state_search = case.search(&["payload fidelity", "--unit=y-unit", "--json"]);
    assert_eq!(state_search.2, 0, "search state-never-a-row rc");
    assert!(
        !text(&state_search.0).contains("/state"),
        "search searched the unit state: {}",
        text(&state_search.0)
    );
    let anchor = case.search(&["A1", "--unit=y-unit", "--json"]);
    assert_eq!(anchor.2, 0, "search anchor row rc");
    let anchor_text = text(&anchor.0);
    assert!(
        anchor_text.contains("\"type\":\"session\",\"id\":\"y-unit\"")
            && anchor_text.contains("\"read\":\"ctx unit load y-unit\"")
            && !anchor_text.contains("\"address\""),
        "search anchor row carries no address: {anchor_text}"
    );
    let cr = case.search(&["zzcr", "--unit=x-unit", "--json"]);
    assert_eq!(cr.2, 0, "search carriage return rc stderr: {}", text(&cr.1));
    let cr_text = text(&cr.0);
    assert!(
        cr_text.contains("alpha\\rbeta zzcr needle"),
        "search carriage return escaping: {cr_text}"
    );
    assert!(
        !cr_text.contains("\\u000d"),
        "search carriage return unicode escaped: {cr_text}"
    );
    let help_query = case.search(&["help"]);
    assert_eq!(
        help_query.2,
        0,
        "search help query rc stderr: {}",
        text(&help_query.1)
    );
    let help_text = text(&help_query.0);
    assert!(
        help_text.starts_with("search \"help\": "),
        "search help query header: {help_text}"
    );
    assert!(
        help_text.contains("y-unit/task/y-help"),
        "search help query row: {help_text}"
    );
    let help_json = case.search(&["help", "--type=task", "--json"]);
    assert_eq!(help_json.2, 0, "search help json rc");
    let help_json_text = text(&help_json.0);
    assert!(
        help_json_text.contains("\"query\":\"help\"")
            && help_json_text.contains("unit#y-unit/task/y-help"),
        "search help json: {help_json_text}"
    );
    let full = case.search(&["zzshared", "--all", "--limit=50", "--json"]);
    assert_eq!(full.2, 0, "search full limit rc");
    let full_text = text(&full.0);
    let total_at = full_text.find("\"total\":").expect("total field");
    let rest = &full_text[total_at + "\"total\":".len()..];
    let total_end = rest.find(',').expect("total end");
    let total = &rest[..total_end];
    let rows_total = full_text.matches("\"read\":\"").count();
    assert_eq!(
        total,
        rows_total.to_string(),
        "search total counts merged rows: {full_text}"
    );
    let two = case.search(&["zzshared", "--all", "--limit=2", "--json"]);
    assert_eq!(two.2, 0, "search limit two rc");
    let two_text = text(&two.0);
    assert!(
        two_text.contains(&format!("\"total\":{total},")),
        "search limit keeps total: {two_text}"
    );
    assert_eq!(
        two_text.matches("\"read\":\"").count(),
        2,
        "search limit rows: {two_text}"
    );
    {
        let _fanout = support::set_env("CTX_SEARCH_FANOUT", "1");
        let fan = case.search(&["zzshared", "--all", "--limit=50", "--json"]);
        assert_eq!(fan.2, 0, "search fanout rc stderr: {}", text(&fan.1));
        let fan_text = text(&fan.0);
        assert!(
            fan_text.contains("\"type\":\"task\"")
                && fan_text.contains("\"type\":\"finding\"")
                && fan_text.contains("\"type\":\"lane\"")
                && fan_text.contains("\"id\":\"x-lane/report\"")
                && fan_text.contains("\"address\":\"unit#x-unit/lane/x-lane/report\""),
            "search fanout entities: {fan_text}"
        );
        assert!(
            !fan_text.contains("\"type\":\"lane_entry\"")
                && !fan_text.contains("\"type\":\"session\""),
            "search fanout answered a non-entity: {fan_text}"
        );
        ok(
            "search fanout unknown type",
            case.search(&["zzshared", "--type=doc", "--json"]),
            "{\"query\":\"zzshared\",\"mode\":\"exact\",\"total\":0,\"rows\":[]}\n",
        );
        let mode = case.search(&["zzshared", "--mode=fuzzy", "--json"]);
        assert_eq!(mode.2, 0, "search fanout mode rc stderr: {}", text(&mode.1));
        assert!(
            text(&mode.0).contains("\"mode\":\"exact\""),
            "search fanout mode fallback: {}",
            text(&mode.0)
        );
    }
}

// L231-L239 [modules-r2] the reading verbs with no argument answer their exit codes
#[test]
fn reading_verbs_with_no_argument_answer_their_exit_code() {
    let _serial = support::serial();
    let case = support::case("no-arg");
    for (verb, want) in [
        ("audit", 1),
        ("board", 1),
        ("diagnose", 0),
        ("get", 1),
        ("list", 0),
        ("load", 1),
        ("refresh", 1),
        ("refs-to", 1),
        ("search", 1),
    ] {
        let got = match verb {
            "audit" => case.audit(&[]),
            "board" => case.board(&[]),
            "diagnose" => case.diagnose(&[]),
            "get" => case.get(&[]),
            "list" => case.list(&[]),
            "load" => case.load(&[]),
            "refresh" => case.refresh(&[]),
            "refs-to" => case.refs_to(&[]),
            "search" => case.search(&[]),
            other => panic!("unknown reading verb {other}"),
        };
        assert_eq!(
            got.2,
            want,
            "{verb} no argument rc, stdout: {} stderr: {}",
            text(&got.0),
            text(&got.1)
        );
    }
}

// L183 [the-engine-r13, modules-r5] a dirty audit keeps refresh rc 1 and the repair brings it back to rc 0
#[test]
fn dirty_audit_keeps_its_code_until_the_repair() {
    let _serial = support::serial();
    let case = support::case("dirty-audit");
    case.use_noop_hooks();
    case.unit("hole-unit");
    ok(
        "seed unharvested knowledge entry",
        case.record(&[
            "hole-unit",
            "--what=sandbox unharvested entry",
            "--knowledge",
            "--slug=2026-09-22-broken",
        ]),
        "recorded entry: 2026-09-22-broken\n",
    );
    let dirty = case.audit(&["hole-unit"]);
    assert_eq!(dirty.2, 1, "dirty audit rc");
    let refresh_dirty = case.refresh(&["hole-unit"]);
    assert_eq!(
        refresh_dirty.2,
        1,
        "dirty refresh rc stdout: {} stderr: {}",
        text(&refresh_dirty.0),
        text(&refresh_dirty.1)
    );
    ok(
        "close the knowledge entry discarded",
        case.record(&[
            "hole-unit",
            "--what=sandbox discard",
            "--closes=2026-09-22-broken (discarded: nothing to land)",
        ]),
        "recorded entry: 2026-09-27-event-1790467200\n",
    );
    let clean = case.audit(&["hole-unit"]);
    assert_eq!(clean.2, 0, "clean audit rc stderr: {}", text(&clean.1));
    let refresh_clean = case.refresh(&["hole-unit"]);
    assert_eq!(
        refresh_clean.2,
        0,
        "clean refresh rc stdout: {} stderr: {}",
        text(&refresh_clean.0),
        text(&refresh_clean.1)
    );
}

const TRANSFER_USAGE: &str = "ctx unit transfer <source> <target> [--task=<slug>]... [--finding=<NAME>]... [--entry=<slug>]... [--group=<token>]... [--dry-run]";
const TRANSFER_POINTER: &str = "2026-09-27-event-1790467200";

fn transfer_fixture(case: &support::Case) {
    case.plant(
        "va",
        "state",
        "status: ACTIVE\ncurrent_anchor: A1\nobjective: \"the verb source\"\nrepos: []\n",
    );
    case.plant(
        "va",
        "backlog",
        "@task ta1\n  STATUS: TODO\n  OBJECTIVE: \"the moving task\"\n\n@task ta2\n  STATUS: TODO\n  OBJECTIVE: \"the task nobody names\"\n",
    );
    case.plant(
        "va",
        "knowledge",
        "@finding FA\n  SUMMARY ::\n    the moving finding\n",
    );
    case.plant(
        "va",
        "journal",
        "@entry 2026-09-27-va-e1\n  ANCHOR: A1\n  WHAT: \"the first group entry\"\n  GROUP: gv\n  THREAD: none\n  REF: \"unit#va/task/ta1\"\n\n@entry 2026-09-27-va-e2\n  ANCHOR: A1\n  WHAT: \"the second group entry\"\n  GROUP: gv\n  THREAD: none\n",
    );
    case.plant(
        "vb",
        "state",
        "status: ACTIVE\ncurrent_anchor: A1\nobjective: \"the verb target\"\nrepos: []\n",
    );
    for artifact in ["backlog", "knowledge", "journal"] {
        case.plant("vb", artifact, "");
    }
    case.plant(
        "vc",
        "state",
        "status: ACTIVE\ncurrent_anchor: A1\nobjective: \"the outside referrer\"\nrepos: []\n",
    );
    case.plant(
        "vc",
        "backlog",
        "@task tc1\n  STATUS: TODO\n  OBJECTIVE: \"the outside task\"\n  REFS: [unit#va/finding/FA]\n",
    );
    case.plant("vc", "knowledge", "");
    case.plant(
        "vc",
        "journal",
        "@entry 2026-09-27-vc-e1\n  ANCHOR: A1\n  WHAT: \"free text naming unit#va/task/ta1\"\n  THREAD: none\n  REF: \"unit#va/task/ta1\"\n",
    );
    case.plant_lane(
        "vc",
        "lc",
        "recipe",
        "@recipe lc\n  UNIT: vc\n  LANE: lc\n  BRANCH: test\n  TASKS: unit#va/task/ta1\n\nGOAL ::\n  the lane goal\n",
    );
    case.plant(
        "vz",
        "state",
        "status: CLOSED\ncurrent_anchor: A1\nobjective: \"the closed referrer\"\nrepos: []\n",
    );
    for artifact in ["backlog", "knowledge"] {
        case.plant("vz", artifact, "");
    }
    case.plant(
        "vz",
        "journal",
        "@entry 2026-09-27-vz-e1\n  ANCHOR: A1\n  WHAT: \"the closed referrer\"\n  THREAD: none\n  REF: \"unit#va/task/ta1\"\n",
    );
}

// Rows 76, 77, 79-84, 87-90, 92 [the-record-r-xfer1] transfer CLI shape refusals and the leading
// underscore finding NAME passing the shape check into the core's not-found refusal
#[test]
fn transfer_cli_refuses_shapes_and_usage_with_one_line() {
    let _serial = support::serial();
    let case = support::case("transfer-cli");
    transfer_fixture(&case);
    let before = case.snapshot_files(".contexture/units");
    let usage = format!("Usage: {TRANSFER_USAGE}\nhelp: ctx unit help transfer\n");
    for args in [&[][..], &["va"][..]] {
        let got = case.transfer(args);
        assert_eq!(got.2, 1, "transfer usage {args:?} rc");
        assert!(got.0.is_empty(), "transfer usage {args:?} stdout");
        assert_eq!(text(&got.1), usage, "transfer usage {args:?} stderr");
    }
    let no_selector = format!(
        "no selector: name at least one --task, --finding, --entry, or --group; usage: {TRANSFER_USAGE}"
    );
    let shapes: [(&[&str], &str); 11] = [
        (&["va", "vb"], &no_selector),
        (
            &["va", "va", "--task=ta1"],
            "the source and the target are the same unit 'va'",
        ),
        (&["v a", "vb", "--task=ta1"], "malformed unit 'v a'"),
        (&["va", "v/b", "--task=ta1"], "malformed unit 'v/b'"),
        (
            &["nounit1", "nounit2", "--task=bad slug"],
            "malformed task slug 'bad slug'",
        ),
        (&["va", "vb", "--task="], "malformed task slug ''"),
        (&["va", "vb", "--entry=-x"], "malformed entry slug '-x'"),
        (&["va", "vb", "--group=g.x"], "malformed group 'g.x'"),
        (
            &["va", "vb", "--finding=F.1"],
            "malformed finding NAME 'F.1'",
        ),
        (
            &["va", "vb", "--task=ta1", "--nope"],
            "unknown option '--nope'",
        ),
        (
            &["va", "vb", "extra", "--task=ta1"],
            "unexpected argument 'extra'",
        ),
    ];
    for (args, message) in shapes {
        let got = case.transfer(args);
        assert_eq!(got.2, 1, "transfer shape {args:?} rc");
        assert!(got.0.is_empty(), "transfer shape {args:?} stdout");
        assert_eq!(
            text(&got.1),
            format!("transfer: error: {message} (ERR_INVALID_ARGUMENT)\n"),
            "transfer shape {args:?} stderr"
        );
    }
    let leading = case.transfer(&["va", "vb", "--finding=_F"]);
    assert_eq!(leading.2, 1, "transfer leading underscore rc");
    assert!(leading.0.is_empty(), "transfer leading underscore stdout");
    assert_eq!(
        text(&leading.1),
        "unit.transfer: error: finding '_F' not found in unit 'va' (ERR_ENTITY_NOT_FOUND)\n",
        "transfer leading underscore stderr"
    );
    assert_eq!(
        case.snapshot_files(".contexture/units"),
        before,
        "transfer shape refusals wrote a unit file"
    );
}

// Row 75 [the-record-r-xfer1] transfer --dry-run prints the plan, pointer, forwarded count, outside
// rows, and dry run line, and writes nothing
#[test]
fn transfer_dry_run_prints_plan_rows_and_dry_run_line_without_writing() {
    let _serial = support::serial();
    let case = support::case("transfer-dry");
    transfer_fixture(&case);
    let before = case.snapshot_files(".contexture/units");
    let got = case.transfer(&["va", "vb", "--task=ta1", "--dry-run"]);
    assert_eq!(got.2, 0, "transfer dry run rc stderr: {}", text(&got.1));
    assert_eq!(text(&got.1), "", "transfer dry run stderr");
    assert_eq!(
        text(&got.0),
        format!(
            "transfer plan: from va to vb\n  task ta1 to unit#vb/task/ta1\n  pointer unit#va/entry/{TRANSFER_POINTER}\n  refs forwarded in place: 1\noutside referrers, listed and never rewritten: 2\n  vc entry 2026-09-27-vc-e1 unit#va/task/ta1\n  vc lane_recipe lc unit#va/task/ta1\ndry run: would transfer 1 tasks, 0 findings, 0 entries from va to vb; nothing written\n"
        ),
        "transfer dry run stdout"
    );
    assert_eq!(
        case.snapshot_files(".contexture/units"),
        before,
        "transfer dry run wrote a unit file"
    );
}

// Row 78 [the-record-r-xfer1] an empty group refusal prints the data function line and rc one
#[test]
fn transfer_empty_group_refusal_prints_the_data_function_line() {
    let _serial = support::serial();
    let case = support::case("transfer-empty-group");
    transfer_fixture(&case);
    let before = case.snapshot_files(".contexture/units");
    let got = case.transfer(&["va", "vb", "--group=nosuch"]);
    assert_eq!(got.2, 1, "transfer empty group rc");
    assert!(got.0.is_empty(), "transfer empty group stdout");
    assert_eq!(
        text(&got.1),
        "unit.transfer: error: group 'nosuch' selects no open entry in unit 'va' (ERR_ENTITY_NOT_FOUND)\n",
        "transfer empty group stderr"
    );
    assert_eq!(
        case.snapshot_files(".contexture/units"),
        before,
        "empty group refusal wrote a unit file"
    );
}

// Row 85 [the-record-r-xfer1] a move no outside unit names prints the none line
#[test]
fn transfer_with_no_outside_referrers_prints_the_none_line() {
    let _serial = support::serial();
    let case = support::case("transfer-no-outside");
    transfer_fixture(&case);
    let got = case.transfer(&["va", "vb", "--task=ta2"]);
    assert_eq!(got.2, 0, "transfer no outside rc stderr: {}", text(&got.1));
    assert_eq!(text(&got.1), "", "transfer no outside stderr");
    assert_eq!(
        text(&got.0),
        format!(
            "transfer plan: from va to vb\n  task ta2 to unit#vb/task/ta2\n  pointer unit#va/entry/{TRANSFER_POINTER}\n  refs forwarded in place: 0\ntransferred: 1 tasks, 0 findings, 0 entries from va to vb\noutside referrers: none\n"
        ),
        "transfer no outside stdout"
    );
}

// Row 91 [the-record-r-xfer1] transfer lists outside referrers of active units, never rewrites
// them, and does not read a closed unit
#[test]
fn transfer_lists_outside_referrers_and_never_rewrites_them() {
    let _serial = support::serial();
    let case = support::case("transfer-outside");
    transfer_fixture(&case);
    let vc_before = case.snapshot_files(".contexture/units/vc");
    let vz_before = case.snapshot_files(".contexture/units/vz");
    let got = case.transfer(&["va", "vb", "--task=ta1"]);
    assert_eq!(got.2, 0, "transfer outside rc stderr: {}", text(&got.1));
    assert_eq!(text(&got.1), "", "transfer outside stderr");
    let stdout = text(&got.0);
    assert_eq!(
        stdout,
        format!(
            "transfer plan: from va to vb\n  task ta1 to unit#vb/task/ta1\n  pointer unit#va/entry/{TRANSFER_POINTER}\n  refs forwarded in place: 1\ntransferred: 1 tasks, 0 findings, 0 entries from va to vb\noutside referrers, listed and never rewritten: 2\n  vc entry 2026-09-27-vc-e1 unit#va/task/ta1\n  vc lane_recipe lc unit#va/task/ta1\n"
        ),
        "transfer outside stdout"
    );
    assert!(
        !stdout.contains("vz"),
        "transfer output named the closed unit: {stdout}"
    );
    assert_eq!(
        case.snapshot_files(".contexture/units/vc"),
        vc_before,
        "transfer rewrote the active outside referrer"
    );
    assert_eq!(
        case.snapshot_files(".contexture/units/vz"),
        vz_before,
        "transfer touched the closed referrer"
    );
}

fn store_clean_fixture(case: &support::Case) {
    let store = case.root.join(".contexture/store");
    std::fs::create_dir_all(store.join("containers")).expect("the store containers folder");
    std::fs::create_dir_all(store.join("items")).expect("the store items folder");
    std::fs::write(
        store.join("containers/items"),
        b"description: the items container\nminting: given\nfields: what: required line\n",
    )
    .expect("the items declaration");
    std::fs::write(store.join("items/a"), b"what: a\n").expect("the first record");
    std::fs::write(store.join("items/b"), b"what: b\n").expect("the second record");
}

fn plant_store_leftovers(case: &support::Case) {
    let store = case.root.join(".contexture/store");
    std::fs::write(store.join("stray.txt"), b"five!").expect("the stray file");
    std::fs::create_dir_all(store.join("items/x/y")).expect("the nonkey folder");
    std::fs::write(store.join("items/x/y/deep"), b"abc").expect("the deep file");
    std::fs::create_dir_all(store.join("dropped")).expect("the empty dropped folder");
}

const STORE_LEFT_SWEEP_USAGE: &str = "usage: ctx store check <container> [--declaration=<file>] | --leftovers [--sweep [--dry-run] [--delete]]";
const STORE_KIND_LINES: &str = "root: stray files: 1 (5 bytes)\nroot: folders outside the key shape: 1 (3 bytes)\nroot: empty folders: 1 (0 bytes)\n";

// Row 2 [store-r6, store-r8, the-engine-r-lf7vr, the-engine-r-ov2vq] check --leftovers names an
// empty folder an older release left by kind, rc one, no path, nothing removed
#[test]
fn store_check_leftovers_names_an_empty_folder_and_removes_nothing() {
    let _serial = support::serial();
    let case = support::case("store-check-empty-folder");
    store_clean_fixture(&case);
    let before = case.snapshot_files(".contexture/store");
    ok(
        "check leftovers clean store",
        case.store_check(&["--leftovers"]),
        "",
    );
    std::fs::create_dir_all(case.root.join(".contexture/store/older"))
        .expect("the older empty folder");
    let listed = case.snapshot_files(".contexture/store");
    assert_eq!(listed.len(), before.len(), "fixture added a file");
    let got = case.store_check(&["--leftovers"]);
    assert_eq!(got.2, 1, "check leftovers empty folder rc");
    assert_eq!(
        text(&got.0),
        "root: empty folders: 1 (0 bytes)\n",
        "check leftovers empty folder stdout"
    );
    assert_eq!(text(&got.1), "", "check leftovers empty folder stderr");
    assert!(
        !text(&got.0).contains(".contexture") && !text(&got.0).contains(&text(&case.root_bytes)),
        "check leftovers printed a path: {}",
        text(&got.0)
    );
    assert!(
        case.root.join(".contexture/store/older").is_dir(),
        "check leftovers removed the empty folder"
    );
    assert_eq!(
        case.snapshot_files(".contexture/store"),
        listed,
        "check leftovers changed a store file"
    );
}

// Row 3 [store-r6, the-engine-r-lf7vr] check --leftovers prints nothing and exits zero for a
// store holding only records and declarations and for a store not made yet
#[test]
fn store_check_leftovers_prints_nothing_for_a_clean_or_unmade_store() {
    let _serial = support::serial();
    let clean = support::case("store-check-clean");
    store_clean_fixture(&clean);
    ok(
        "check leftovers record-only store",
        clean.store_check(&["--leftovers"]),
        "",
    );
    let unmade = support::case("store-check-unmade");
    let store = unmade.root.join(".contexture/store");
    assert!(!store.exists(), "unmade fixture has a store folder");
    ok(
        "check leftovers unmade store",
        unmade.store_check(&["--leftovers"]),
        "",
    );
    assert!(
        !store.exists(),
        "check leftovers made the store folder on a read"
    );
}

// Row 4 [store-r6, the-engine-r-lf7vr] check --leftovers prints one line per kind in fixed order
// with its count and bytes
#[test]
fn store_check_leftovers_prints_one_line_per_kind_in_fixed_order() {
    let _serial = support::serial();
    let case = support::case("store-check-kinds");
    store_clean_fixture(&case);
    let store = case.root.join(".contexture/store");
    std::fs::write(store.join("stray.txt"), b"five!").expect("the stray file");
    std::fs::create_dir_all(store.join("items/x/y")).expect("the nonkey folder");
    std::fs::write(store.join("items/x/y/deep"), b"abc").expect("the deep file");
    std::fs::write(store.join("old.lock"), b"pid").expect("the remnant file");
    let got = case.store_check(&["--leftovers"]);
    assert_eq!(got.2, 1, "check leftovers kinds rc");
    assert_eq!(text(&got.1), "", "check leftovers kinds stderr");
    assert_eq!(
        text(&got.0),
        "root: stray files: 1 (5 bytes)\nroot: folders outside the key shape: 1 (3 bytes)\nroot: lock or write remnants: 1 (3 bytes)\n",
        "check leftovers kinds stdout"
    );
}

// Row 5 [store-r6, the-engine-r-swp01] check --leftovers --sweep --delete removes the leftovers
// with no backup kept and prints the deleted closing line
#[test]
fn store_check_sweep_delete_removes_leftovers_with_no_backup_kept() {
    let _serial = support::serial();
    let case = support::case("store-check-delete");
    store_clean_fixture(&case);
    plant_store_leftovers(&case);
    let got = case.store_check(&["--leftovers", "--sweep", "--delete"]);
    assert_eq!(got.2, 0, "check sweep delete rc stderr: {}", text(&got.1));
    assert_eq!(text(&got.1), "", "check sweep delete stderr");
    assert_eq!(
        text(&got.0),
        format!(
            "{STORE_KIND_LINES}swept: deleted 3 items (8 bytes) with no backup kept and emptied 0 folders\n"
        ),
        "check sweep delete stdout"
    );
    assert!(
        !case.root.join(".contexture/backups").exists(),
        "check sweep delete kept a backup folder"
    );
    ok(
        "check leftovers after delete sweep",
        case.store_check(&["--leftovers"]),
        "",
    );
}

// Row 9 [store-r6, the-engine-r-lf7vr, the-engine-r-swp01] a newline name is its own kind and the
// sweep refuses rc two, dry run or run, moving nothing; a failed upkeep prints today's store check
// refusal frame
#[test]
fn store_check_leftovers_newline_name_sweep_refuses_and_failed_upkeep_frame() {
    let _serial = support::serial();
    let case = support::case("store-check-newline");
    store_clean_fixture(&case);
    let store = case.root.join(".contexture/store");
    std::fs::write(store.join("bad\nname"), b"abc").expect("the newline-named file");
    std::fs::write(store.join("stray.txt"), b"five!").expect("the stray file");
    let before = case.snapshot_files(".contexture/store");
    let probe = case.store_check(&["--leftovers"]);
    assert_eq!(probe.2, 1, "check newline probe rc");
    assert_eq!(
        text(&probe.0),
        "root: stray files: 1 (5 bytes)\nroot: names holding a newline: 1 (3 bytes)\n",
        "check newline probe stdout"
    );
    assert_eq!(text(&probe.1), "", "check newline probe stderr");
    let refuse = "store check: error: 1 entry whose name holds a newline lies in the sweep's reach, and the sweep never parses such a name, so it swept nothing (rename or remove each one first) (ERR_STORAGE_READ)\n";
    for args in [
        &["--leftovers", "--sweep", "--dry-run"][..],
        &["--leftovers", "--sweep"][..],
        &["--leftovers", "--sweep", "--delete"][..],
    ] {
        let got = case.store_check(args);
        assert_eq!(got.2, 2, "check newline sweep {args:?} rc");
        assert!(got.0.is_empty(), "check newline sweep {args:?} stdout");
        assert_eq!(text(&got.1), refuse, "check newline sweep {args:?} stderr");
        assert_eq!(
            case.snapshot_files(".contexture/store"),
            before,
            "check newline sweep {args:?} moved a file"
        );
    }
    let failed = support::case("store-check-failed-upkeep");
    store_clean_fixture(&failed);
    {
        let _wrapped = support::wrapper_fail(
            "storage.leftovers",
            "storage.leftovers: error: the driver is gone (ERR_STORAGE_READ)",
            2,
        );
        let got = failed.store_check(&["--leftovers"]);
        assert_eq!(got.2, 2, "check failed upkeep rc");
        assert!(got.0.is_empty(), "check failed upkeep stdout");
        assert_eq!(
            text(&got.1),
            "store check: error: the driver is gone (ERR_STORAGE_READ)\n",
            "check failed upkeep stderr"
        );
    }
    {
        let _wrapped = support::wrapper_fail(
            "storage.sweep",
            "storage.sweep: error: 1 entry whose name holds a newline lies in the sweep's reach (ERR_STORAGE_READ)",
            2,
        );
        let got = failed.store_check(&["--leftovers", "--sweep", "--delete"]);
        assert_eq!(got.2, 2, "check failed sweep rc");
        assert!(got.0.is_empty(), "check failed sweep stdout");
        assert_eq!(
            text(&got.1),
            "store check: error: 1 entry whose name holds a newline lies in the sweep's reach (ERR_STORAGE_READ)\n",
            "check failed sweep stderr"
        );
    }
}

// Rows 7, 8 [store-r6, the-engine-r-swp01] store check help states the hardened sweep
// with no path and no dash, and the argument refusals print today's usage lines
#[test]
fn store_check_help_and_argument_refusals_print_todays_lines() {
    let _serial = support::serial();
    let case = support::case("store-check-cli");
    let help = case.cli(&["store", "help", "check"]);
    assert_eq!(help.2, 0, "store check help rc stderr: {}", text(&help.1));
    assert_eq!(text(&help.1), "", "store check help stderr");
    let help_text = text(&help.0);
    assert_eq!(
        help_text,
        concat!(
            "ctx store check: name every record that breaks its container's current declaration, or a named declaration file it would break, or with --leftovers what the store's storage holds beyond its keys, and with --sweep clear it\n",
            "\n",
            "usage:\n",
            "  ctx store check <container> [--declaration=<file>] | --leftovers [--sweep [--dry-run] [--delete]]\n",
            "\n",
            "help:\n",
            "  prints one line per record and field, <container>/<id>: <field>: <reason>, for a required field absent, a value outside its one-of set, a shape other than the declared one, or a leftover field the declaration no longer names; declarations change forward only, so a record breaking a later declaration is fixed by its next write (set, or --unset=<field> for a leftover)\n",
            "  --declaration=<file> reads a declaration from a file through the same validator an install reads, without a live declaration needed, and names the records that file would break: the check before an update applies a changed declaration, its file named as the extension folder gives it, rc 1 when any record would break, nothing written\n",
            "  --leftovers reads the store's own storage instead, a whole read only walk through the storage layer's probe: one line per kind found beyond the records' keys, root: <kind>: <count> (<bytes> bytes), the kinds stray files, folders outside the key shape, empty folders (one an older release left after a container drop; a drop now removes its folder with its last record), symbolic links, special files, unreadable folders, lock or write remnants, keys the key rule refuses (a file named as a record whose name the key rule refuses), and names holding a newline (counted with their bytes, never parsed); it names no path and removes nothing; a driver that keeps no file tree refuses rc 2 (ERR_CAPABILITY_UNSUPPORTED)\n",
            "  --leftovers --sweep clears it through the storage layer's sweep: every kind beyond the records' keys moved into a backup stamped for the run, or with --delete removed outright with no backup kept, a folder holding no record below it moved or removed whole as one item and counted as emptied, a record or declaration never touched; a folder it cannot read or enter is never moved or removed, in either form, nor any folder above it, but left untouched and named; a name holding a newline in its reach refuses the sweep rc 2, the dry run too, since the sweep never parses such a name; it prints one line per kind swept, root: <kind>: <count> (<bytes> bytes), root: folders emptied: <n> and root: unreadable folders left: <n> when any, then one closing line: swept: moved <n> items (<bytes> bytes) into the backup stamped <stamp> and emptied <e> folders, swept: deleted ... with no backup kept, or swept: nothing beyond the documents; nothing moved, a line ending , leaving <n> unreadable folders untouched (their rights need fixing) when the sweep left any (swept: nothing moved, leaving ... when only those remain); a second run moves nothing\n",
            "  --sweep --dry-run takes no lock, writes nothing, and prints the same lines, its closing line saying what the run would do (dry run: would move ...); the human's word comes before a sweep, the dry run first\n",
            "  exit codes: 0 every record conforms, nothing lies beyond the keys (nothing printed), or the sweep or its dry run completed; 1 a record does not, something lies beyond the keys, or a usage error (--dry-run or --delete without --sweep among them); an undeclared or dropped container rc 1 (ERR_ENTITY_NOT_FOUND); 2 a storage failure (a name holding a newline in the sweep's reach, or an item the sweep cannot move or remove, which stops it, its line naming the kind and the items swept before it, which stay swept)\n",
            "  example: ctx store check notes\n",
            "  example: ctx store check notes --declaration=catalog/notes/containers/notes\n",
            "  example: ctx store check --leftovers --sweep --dry-run\n",
        ),
        "store check help exact bytes"
    );
    for part in [
        "lock or write remnants, keys the key rule refuses (a file named as a record whose name the key rule refuses), and names holding a newline (counted with their bytes, never parsed)",
        "a folder holding no record below it moved or removed whole as one item and counted as emptied",
        "a folder it cannot read or enter is never moved or removed, in either form, nor any folder above it, but left untouched and named",
        "a name holding a newline in its reach refuses the sweep rc 2, the dry run too",
        "root: folders emptied: <n> and root: unreadable folders left: <n> when any",
        ", leaving <n> unreadable folders untouched (their rights need fixing) when the sweep left any",
        "2 a storage failure (a name holding a newline in the sweep's reach, or an item the sweep cannot move or remove",
    ] {
        assert!(
            help_text.contains(part),
            "store check help missing part {part:?}: {help_text}"
        );
    }
    assert!(
        !help_text.contains("the folders it empties removed"),
        "store check help kept the old sweep sentence"
    );
    assert!(
        !help_text.contains(" - ")
            && !help_text.contains('\u{2014}')
            && !help_text.contains('\u{2013}'),
        "store check help holds a dash: {help_text}"
    );
    for leak in [".contexture", ".md", "storage/", "lanes/", "config.lock"] {
        assert!(
            !help_text.contains(leak),
            "store check help leaked {leak:?}: {help_text}"
        );
    }
    assert!(
        !help_text.contains(&text(&case.root_bytes)),
        "store check help named the drawer path"
    );
    let usage = format!("store check: error: {STORE_LEFT_SWEEP_USAGE} (ERR_INVALID_ARGUMENT)\n");
    let belongs =
        "store check: error: --dry-run and --delete belong to --sweep, so they take it (ERR_INVALID_ARGUMENT)\n";
    for args in [
        &[][..],
        &["--leftovers", "items"][..],
        &["--json"][..],
        &["items", "--sweep"][..],
        &["--leftovers", "--sweep", "--sweep"][..],
    ] {
        let got = case.store_check(args);
        assert_eq!(got.2, 1, "store check usage {args:?} rc");
        assert!(got.0.is_empty(), "store check usage {args:?} stdout");
        assert_eq!(text(&got.1), usage, "store check usage {args:?} stderr");
    }
    for args in [
        &["--leftovers", "--dry-run"][..],
        &["--leftovers", "--delete"][..],
    ] {
        let got = case.store_check(args);
        assert_eq!(got.2, 1, "store check belong {args:?} rc");
        assert!(got.0.is_empty(), "store check belong {args:?} stdout");
        assert_eq!(text(&got.1), belongs, "store check belong {args:?} stderr");
    }
}

fn write_under(case: &support::Case, relative: &str, bytes: &[u8]) {
    let path = case.root.join(relative);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("the fixture folder");
    }
    std::fs::write(path, bytes).expect("the fixture file");
}

fn plant_unit_docs_at(case: &support::Case, base: &str, unit: &str, status: &str, objective: &str) {
    let state =
        format!("status: {status}\ncurrent_anchor: A1\nobjective: \"{objective}\"\nrepos: [r]\n");
    write_under(case, &format!("{base}/{unit}/state.md"), state.as_bytes());
    for artifact in ["backlog", "knowledge", "journal"] {
        write_under(case, &format!("{base}/{unit}/{artifact}.md"), b"");
    }
}

fn plant_unit_docs(case: &support::Case, unit: &str, status: &str) {
    plant_unit_docs_at(
        case,
        ".contexture/units",
        unit,
        status,
        &format!("the {unit} unit"),
    );
}

fn plant_sweep_named_units(case: &support::Case) {
    plant_unit_docs(case, "sw-a", "ACTIVE");
    plant_unit_docs(case, "sw-b", "ACTIVE");
    plant_unit_docs(case, "sw-c", "CLOSED");
}

fn plant_migrate_units(case: &support::Case) {
    plant_unit_docs(case, "g-a", "ACTIVE");
    plant_unit_docs(case, "g-b", "ACTIVE");
    plant_unit_docs(case, "g-c", "ACTIVE");
}

fn plant_nudge_fixture(case: &support::Case) {
    plant_unit_docs_at(
        case,
        ".contexture/units",
        "ln-a",
        "ACTIVE",
        "the nudge unit",
    );
    plant_unit_docs_at(
        case,
        ".contexture/units",
        "ln-b",
        "ACTIVE",
        "the clean unit",
    );
}

fn plant_ln_leftovers(case: &support::Case) {
    write_under(case, ".contexture/units/ln-a/notes.txt", b"12345");
    write_under(
        case,
        ".contexture/units/ln-a/lanes/old/scratch/run.md",
        b"run\n",
    );
    std::fs::create_dir_all(case.root.join(".contexture/sessions/.lock"))
        .expect("the fallback lock remnant");
}

fn nudge_line(items: &str, bytes: u32) -> String {
    format!(
        "NUDGE: the record's storage holds {items} ({bytes} bytes) beyond its documents; the human's word comes first: tell them, show them the dry run ctx unit migrate --sweep --dry-run --all, and sweep only on their word, moving the leftovers into a backup or deleting them (--delete)\n"
    )
}

fn stamp_path(case: &support::Case) -> std::path::PathBuf {
    case.root.join(".contexture/tmp/unit-leftovers.stamp")
}

fn read_document(path: &std::path::Path) -> String {
    String::from_utf8_lossy(&std::fs::read(path).expect("the fixture read")).into_owned()
}

fn read_calls(log: &std::path::Path) -> Vec<String> {
    std::fs::read_to_string(log)
        .unwrap_or_default()
        .lines()
        .map(String::from)
        .collect()
}

fn probes(calls: &[String]) -> usize {
    calls
        .iter()
        .filter(|c| c.as_str() == "storage.leftovers")
        .count()
}

fn clear_calls(log: &std::path::Path) {
    std::fs::write(log, b"").expect("the call log cleared");
}

fn remove_mark(case: &support::Case) {
    let _ = std::fs::remove_file(stamp_path(case));
}

fn setup_clean_listing(case: &support::Case) -> String {
    let got = case.list(&[]);
    assert_eq!(got.2, 0, "clean listing rc: {}", text(&got.1));
    assert_eq!(text(&got.1), "", "clean listing stderr");
    remove_mark(case);
    text(&got.0)
}

// Row 57 [the-record-r-4gj4k] the native verb refuses every non sweep form naming ctx migrate,
// and every --forward form refuses as its script did before any read or write
#[test]
fn migrate_cli_refuses_non_sweep_and_malformed_forward_forms_without_writing() {
    let _serial = support::serial();
    let case = support::case("migrate-forward");
    plant_migrate_units(&case);
    let unported = "migrate: error: the root move and the pointer rewrite are ctx migrate's steps; ctx unit migrate keeps --sweep (ERR_INVALID_ARGUMENT)\n";
    for args in [
        &["--all"][..],
        &["--dry-run", "--all"][..],
        &["sw-a"][..],
        &["--dry-run", "sw-a"][..],
    ] {
        failed(
            &format!("migrate non-sweep {args:?}"),
            case.migrate(args),
            unported,
            1,
        );
    }
    let malformed = |value: &str, why: &str| {
        format!("migrate: error: malformed forward '{value}': {why} (ERR_INVALID_ARGUMENT)\n")
    };
    let form = "the form is --forward=<old prefix>=<new prefix>, each prefix an owner, a hash, and an optional path prefix, one token without blanks, control characters, or double quotes";
    for (args, line) in [
        (&["--forward"][..], malformed("", form)),
        (
            &["--forward=store#memos=store#notes"][..],
            malformed(
                "store#memos=store#notes",
                "the prefix 'store#memos' ends in neither a slash nor a hash, so it cuts inside a name",
            ),
        ),
        (
            &["--forward=journal#x=store#notes/"][..],
            malformed(
                "journal#x=store#notes/",
                "the prefix 'journal#x' is a retired short form, never a full address",
            ),
        ),
        (
            &["--forward=store#memos/<id>=store#notes/"][..],
            malformed(
                "store#memos/<id>=store#notes/",
                "the prefix 'store#memos/<id>' holds a placeholder character (an angle bracket, a star, or three dots), which the rewrite never forwards",
            ),
        ),
        (
            &["--forward=store#a/=store#a/"][..],
            malformed(
                "store#a/=store#a/",
                "one prefix starts with the other, so a second run would forward again",
            ),
        ),
        (
            &["--forward=store#a/=store#a/b/"][..],
            malformed(
                "store#a/=store#a/b/",
                "one prefix starts with the other, so a second run would forward again",
            ),
        ),
        (&["--forward=a/b/=c/d/"][..], malformed("a/b/=c/d/", form)),
        (
            &["--forward=store#a/=file#/nowhere/"][..],
            malformed(
                "store#a/=file#/nowhere/",
                "the new prefix 'file#/nowhere/' names a path outside the workspace, where no forwarded target is checked",
            ),
        ),
        (
            &[
                "--forward=store#a/=store#b/",
                "--forward=store#c/=store#d/",
            ][..],
            "migrate: error: --forward is given once per run (ERR_INVALID_ARGUMENT)\n".to_string(),
        ),
        (&["--forward=store#a/=store#b/", "--all"][..], unported.to_string()),
    ] {
        failed(
            &format!("migrate forward {args:?}"),
            case.migrate(args),
            &line,
            1,
        );
    }
    assert!(
        !case.root.join(".contexture/backups").exists(),
        "a refusing migrate form kept a backup"
    );
}

// Rows 60, 61 [the-record-r-swp02] the sweep refuses delete without sweep, sweep beside forward,
// an unknown unit, a bare sweep, and a repeated flag, each with one line and no backup
#[test]
fn migrate_cli_refuses_delete_forward_bad_sweep_and_unknown_unit_forms() {
    let _serial = support::serial();
    let case = support::case("migrate-flags");
    plant_migrate_units(&case);
    for (args, line) in [
        (
            &["--delete", "--all"][..],
            "migrate: error: --delete removes what the sweep finds, so it takes --sweep (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["--sweep", "--forward=store#a/=store#b/", "--all"][..],
            "migrate: error: --sweep runs no other migration, so it takes no --forward (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["--sweep", "nope"][..],
            "unit.sweep: error: unit 'nope' not found (ERR_ENTITY_NOT_FOUND)\n",
        ),
        (
            &["--sweep"][..],
            "Usage: ctx unit migrate --sweep [--dry-run] [--delete] (<unit> [<unit>...] | --all)\nhelp: ctx unit help migrate\n",
        ),
        (
            &["--sweep", "--sweep", "--all"][..],
            "migrate: error: unknown option '--sweep' (ERR_INVALID_ARGUMENT)\n",
        ),
    ] {
        failed(
            &format!("migrate flags {args:?}"),
            case.migrate(args),
            line,
            1,
        );
    }
    assert!(
        !case.root.join(".contexture/backups").exists(),
        "a refusing migrate sweep form kept a backup"
    );
}

// Rows 66, 67 [the-record-r-swp02] the migrate help tables print the same exact bytes in every
// form, naming labels, guards, midway lines, stop, and exit codes with no path and no dash
#[test]
fn migrate_help_flags_print_the_help_table() {
    let _serial = support::serial();
    let case = support::case("migrate-help");
    let expected = concat!(
        "ctx unit migrate: the record's sweep: move what the record's storage holds beyond its documents into a backup, or delete it; the root move and the pointer rewrite are ctx migrate's steps\n",
        "\n",
        "usage:\n",
        "  ctx unit migrate --sweep [--dry-run] [--delete] <unit> [<unit>...]\n",
        "  ctx unit migrate --sweep [--dry-run] [--delete] --all\n",
        "\n",
        "help:\n",
        "  --sweep runs the sweep alone: what the record's storage holds beyond its documents (the keys the unit verbs read: each unit's state, backlog, knowledge, journal, and its lanes' recipes, journals, and reports) is moved into a backup stamped for the run, or with --delete removed outright with no backup kept; it takes every kind the storage diagnostic names (ctx unit diagnose --leftovers): stray files, folders outside the key shape, empty folders, symbolic links (moved as links, never followed), special files, lock or write remnants, keys the root shadows, keys outside the document rules, such as old lane scratch under a unit, and keys the key rule refuses, a key folder holding no document below it moved or removed whole as one item and counted as emptied; a folder it cannot read or enter is never moved or removed, in either form, nor any folder above it: the sweep leaves it untouched and names it, its lines ending leaving <n> unreadable folders untouched (their rights need fixing); a name holding a newline, which the diagnostic counts, refuses the run rc 2, the dry run too, since the sweep never parses such a name\n",
        "  --sweep sweeps each named unit (one the storage layer holds), or with --all every first key segment of the storage layer's root and deprecated root, each under its unit lock, CLOSED units included, then with --all what lies at the top of the roots outside every unit folder; it prints one line per unit, unit <unit>: ..., a first key segment holding no unit state labelled outside the units, key segment <segment>: ..., and one line for the top of the roots, outside the units: ..., each with every kind swept, its count and bytes, and the folders emptied, then one closing line: the items and bytes moved and the backup's stamp, or deleted with no backup kept; a second run moves nothing\n",
        "  --sweep --dry-run computes the same sweep, takes no lock, writes nothing, and prints the same lines, its closing line saying what the run would do; the human's word comes before a sweep, the dry run first\n",
        "  the sweep refuses rc 1 before any walk when the installed unit declaration does not declare the state unsearched, and rc 1 before anything of it is swept, the dry run alike, for a unit or key prefix whose keys the storage layer holds in both roots\n",
        "  a refusal midway first prints the line of every unit swept before it and one line with the run total swept before the stop and the backup's stamp when one was made (stopped: swept <n> items before the stop, moved into the backup stamped <stamp>, stopped: swept <n> items before the stop, deleted with no backup kept, or stopped: nothing swept before the stop, the dry run's close saying would stop after n items; nothing written), then the refusal, the units swept before it staying swept; a hangup, an interrupt, or a termination stops the sweep: the verb sends its children a termination, waits for them, names the stop on one line, and exits 129, 130, or 143\n",
        "  the root move (a unit still in the storage layer's deprecated root moves whole to its current root) and the pointer rewrite (every REF and REFS value in an old form becomes its full address) are ctx migrate's steps now; this verb keeps the sweep\n",
        "  a sweep run (never a dry run) holds back the leftovers nudge of ctx unit list while it sweeps, so no listing measures during the sweep, its mark carrying the verb's pid so a mark whose verb is gone holds nothing back, and lets the next listing measure again once it ends or is stopped by a signal\n",
        "  exit codes: 0 swept or nothing to do; 1 a bare call, a bad argument, an unknown unit, or a unit or key prefix whose keys the storage layer holds in both roots or a unit declaration that does not declare the state unsearched; 2 a storage failure (a name holding a newline in the sweep's reach, or an item the sweep cannot move or remove, which stops it, its line naming the kind and the items swept before it, which stay swept; a storage layer without the sweep refuses); 129, 130, or 143 a sweep stopped by a signal\n",
        "  example: ctx unit migrate --sweep --dry-run --all\n",
    );
    let flag = case.cli(&["unit", "migrate", "--help"]);
    let short = case.cli(&["unit", "migrate", "-h"]);
    let table = case.cli(&["unit", "help", "migrate"]);
    for (form, got) in [("--help", &flag), ("-h", &short), ("help", &table)] {
        assert_eq!(got.2, 0, "migrate {form} rc, stderr: {}", text(&got.1));
        assert_eq!(text(&got.1), "", "migrate {form} stderr");
        assert_eq!(text(&got.0), expected, "migrate {form} exact bytes");
    }
    for part in [
        "a key folder holding no document below it moved or removed whole as one item and counted as emptied",
        "a folder it cannot read or enter is never moved or removed, in either form, nor any folder above it: the sweep leaves it untouched and names it",
        "a name holding a newline, which the diagnostic counts, refuses the run rc 2, the dry run too",
        "a first key segment holding no unit state labelled outside the units, key segment <segment>: ...",
        "the sweep refuses rc 1 before any walk when the installed unit declaration does not declare the state unsearched",
        "a unit or key prefix whose keys the storage layer holds in both roots",
        "stopped: swept <n> items before the stop, moved into the backup stamped <stamp>",
        "a hangup, an interrupt, or a termination stops the sweep",
        "the root move (a unit still in the storage layer's deprecated root moves whole to its current root) and the pointer rewrite (every REF and REFS value in an old form becomes its full address) are ctx migrate's steps now",
    ] {
        assert!(
            expected.contains(part),
            "migrate help missing part {part:?}"
        );
    }
    assert!(
        !expected.contains(" - ")
            && !expected.contains('\u{2014}')
            && !expected.contains('\u{2013}'),
        "migrate help holds a dash"
    );
    for leak in [".contexture", ".md", "storage/", "lanes/", "config.lock"] {
        assert!(!expected.contains(leak), "migrate help leaked {leak:?}");
    }
    assert!(
        !expected.contains(&text(&case.root_bytes)),
        "migrate help named the drawer path"
    );
}

// Row 72 [the-record-r-swp02] a drawer that lost the unit module data script refuses rc 2 naming
// it before the declaration read or any walk
#[test]
fn migrate_refuses_missing_unit_module_data_script_before_the_declaration_read() {
    let _serial = support::serial();
    let case = support::case("migrate-missing-data");
    plant_migrate_units(&case);
    let data_name = if cfg!(windows) { "data.exe" } else { "data" };
    std::fs::remove_file(
        case.root
            .join(".contexture/modules/unit/scripts")
            .join(data_name),
    )
    .expect("the data script removed");
    // a declaration the reader cannot read proves the script check precedes the declaration read
    write_under(
        &case,
        ".contexture/modules/unit/data",
        b"not a declaration\n",
    );
    let log = case.root.join("resolver-calls.log");
    std::fs::write(&log, b"").expect("the empty call log");
    let before = case.snapshot_files(".contexture/units");
    let _wrapped = support::wrapper_log(&log);
    let got = case.migrate(&["--sweep", "--all"]);
    failed(
        "migrate missing data script",
        got,
        "migrate: error: the unit module data script is not installed (ERR_DRIVER_NOT_FOUND)\n",
        2,
    );
    assert_eq!(
        case.snapshot_files(".contexture/units"),
        before,
        "the missing data script refusal changed the record"
    );
    assert!(
        !case.root.join(".contexture/backups").exists(),
        "the missing data script refusal kept a backup"
    );
    assert!(
        read_calls(&log).is_empty(),
        "the missing data script refusal started a storage call: {:?}",
        read_calls(&log)
    );
}

// Row 58 [the-record-r-swp02] --delete removes the leftovers with no backup kept and its dry run
// names what the run would delete, leaving the documents untouched
#[test]
fn migrate_sweep_delete_removes_leftovers_with_no_backup_kept() {
    let _serial = support::serial();
    let case = support::case("migrate-sweep-delete");
    plant_sweep_named_units(&case);
    write_under(&case, ".contexture/units/sw-a/notes.txt", b"12345");
    write_under(&case, ".contexture/units/sw-c/old.md", b"old\n");
    write_under(&case, ".contexture/units/stray.txt", b"top");
    let before = case.snapshot_files(".contexture/units");
    let dry = case.migrate(&["--sweep", "--delete", "--dry-run", "--all"]);
    assert_eq!(dry.2, 0, "sweep delete dry rc stderr: {}", text(&dry.1));
    assert_eq!(text(&dry.1), "", "sweep delete dry stderr");
    assert_eq!(
        text(&dry.0),
        concat!(
            "unit sw-a: stray files 1 (5 bytes); 0 folders emptied\n",
            "unit sw-b: nothing beyond the documents\n",
            "unit sw-c: keys outside the document rules 1 (4 bytes); 0 folders emptied\n",
            "outside the units: stray files 1 (3 bytes); 0 folders emptied\n",
            "dry run: would delete 3 items (12 bytes) and empty 0 folders; nothing written\n",
        ),
        "sweep delete dry stdout"
    );
    assert_eq!(
        case.snapshot_files(".contexture/units"),
        before,
        "the delete dry run wrote the record"
    );
    assert!(
        !case.root.join(".contexture/backups").exists(),
        "the delete dry run kept a backup"
    );
    let got = case.migrate(&["--sweep", "--delete", "--all"]);
    assert_eq!(got.2, 0, "sweep delete rc stderr: {}", text(&got.1));
    assert_eq!(text(&got.1), "", "sweep delete stderr");
    assert_eq!(
        text(&got.0),
        concat!(
            "unit sw-a: stray files 1 (5 bytes); 0 folders emptied\n",
            "unit sw-b: nothing beyond the documents\n",
            "unit sw-c: keys outside the document rules 1 (4 bytes); 0 folders emptied\n",
            "outside the units: stray files 1 (3 bytes); 0 folders emptied\n",
            "swept: deleted 3 items (12 bytes) with no backup kept and emptied 0 folders\n",
        ),
        "sweep delete stdout"
    );
    assert!(
        !case.root.join(".contexture/backups").exists(),
        "the delete sweep kept a backup"
    );
    for gone in [
        ".contexture/units/sw-a/notes.txt",
        ".contexture/units/sw-c/old.md",
        ".contexture/units/stray.txt",
    ] {
        assert!(!case.root.join(gone).exists(), "delete left {gone}");
    }
    for kept in [
        ".contexture/units/sw-a/state.md",
        ".contexture/units/sw-c/state.md",
        ".contexture/units/sw-c/journal.md",
    ] {
        assert!(
            case.root.join(kept).exists(),
            "delete removed document {kept}"
        );
    }
}

// Row 59 [the-record-r-swp02] a named CLOSED unit is swept alone under its lock, nothing beside
// it or outside the units touched
#[test]
fn migrate_sweep_names_one_closed_unit_and_leaves_others_and_outside_alone() {
    let _serial = support::serial();
    let case = support::case("migrate-sweep-named");
    plant_sweep_named_units(&case);
    write_under(&case, ".contexture/units/sw-a/notes.txt", b"12345");
    write_under(&case, ".contexture/units/stray.txt", b"top");
    write_under(&case, ".contexture/units/sw-c/old.md", b"old\n");
    write_under(&case, ".contexture/units/sw-c/tmp/file", b"abc");
    let got = case.migrate(&["--sweep", "sw-c"]);
    assert_eq!(got.2, 0, "named sweep rc stderr: {}", text(&got.1));
    assert_eq!(text(&got.1), "", "named sweep stderr");
    assert_eq!(
        text(&got.0),
        concat!(
            "unit sw-c: folders outside the key shape 1 (3 bytes), keys outside the document rules 1 (4 bytes); 0 folders emptied\n",
            "swept: moved 2 items (7 bytes) into the backup stamped 20260927-000000-4242 and emptied 0 folders\n",
        ),
        "named sweep stdout"
    );
    assert!(
        !text(&got.0).contains("outside the units"),
        "named sweep printed the outside line"
    );
    let backup = case
        .root
        .join(".contexture/backups/sweep-20260927-000000-4242/unit/root");
    assert_eq!(
        read_document(&backup.join("sw-c/old.md")),
        "old\n",
        "the CLOSED unit's leftover did not reach the backup"
    );
    assert_eq!(
        read_document(&backup.join("sw-c/tmp/file")),
        "abc",
        "the CLOSED unit's nonkey file did not reach the backup"
    );
    assert!(!case.root.join(".contexture/units/sw-c/old.md").exists());
    assert!(
        case.root.join(".contexture/units/sw-c/state.md").exists(),
        "the named sweep moved a document"
    );
    assert!(
        case.root.join(".contexture/units/sw-a/notes.txt").exists(),
        "the named sweep touched another unit"
    );
    assert!(
        case.root.join(".contexture/units/stray.txt").exists(),
        "the named sweep touched the top of the root"
    );
    assert!(
        !stamp_path(&case).exists(),
        "the named sweep left the day's mark behind"
    );
}

// Row 63 [the-record-r-swp02] --all labels a first key segment holding no unit state apart from
// the units, the dry run and the run alike
#[test]
fn migrate_sweep_labels_a_non_unit_key_segment_apart_from_the_units() {
    let _serial = support::serial();
    let case = support::case("migrate-sweep-labels");
    plant_migrate_units(&case);
    write_under(&case, ".contexture/units/g-a/notes.txt", b"12345");
    write_under(&case, ".contexture/units/nounit/old.md", b"old\n");
    let lines = [
        "unit g-a: stray files 1 (5 bytes); 0 folders emptied",
        "unit g-b: nothing beyond the documents",
        "unit g-c: nothing beyond the documents",
        "outside the units, key segment nounit: keys outside the document rules 1 (4 bytes); 1 folder emptied",
        "outside the units: nothing beyond the documents",
    ];
    let dry = case.migrate(&["--sweep", "--dry-run", "--all"]);
    assert_eq!(dry.2, 0, "sweep labels dry rc stderr: {}", text(&dry.1));
    assert_eq!(text(&dry.1), "", "sweep labels dry stderr");
    let dry_expected = format!(
        "{}\ndry run: would move 2 items (9 bytes) and empty 1 folder; nothing written\n",
        lines.join("\n")
    );
    assert_eq!(text(&dry.0), dry_expected, "sweep labels dry stdout");
    assert!(
        case.root.join(".contexture/units/nounit/old.md").exists(),
        "the dry run removed the non-unit leftover"
    );
    let got = case.migrate(&["--sweep", "--all"]);
    assert_eq!(got.2, 0, "sweep labels rc stderr: {}", text(&got.1));
    assert_eq!(text(&got.1), "", "sweep labels stderr");
    let out = text(&got.0);
    let got_lines: Vec<&str> = out.lines().collect();
    assert_eq!(&got_lines[..5], &lines, "sweep labels lines");
    assert_eq!(
        got_lines[5],
        "swept: moved 2 items (9 bytes) into the backup stamped 20260927-000000-4242 and emptied 1 folder",
        "sweep labels closing line"
    );
    assert_eq!(got_lines.len(), 6, "sweep labels extra lines: {out}");
    assert!(!out.contains("unit nounit:"), "nounit labelled as a unit");
    assert!(
        !case.root.join(".contexture/units/nounit").exists(),
        "the non-unit folder was not swept"
    );
}

// Row 64 [the-record-r-swp02] a declaration the reader cannot read refuses rc 2 with the sweep
// line, sweeping nothing
#[test]
fn migrate_sweep_unreadable_declaration_refuses_with_the_sweep_line() {
    let _serial = support::serial();
    let case = support::case("migrate-sweep-unreadable");
    plant_migrate_units(&case);
    write_under(&case, ".contexture/units/g-a/notes.txt", b"12345");
    write_under(
        &case,
        ".contexture/modules/unit/data",
        b"not a declaration\n",
    );
    let before = case.snapshot_files(".contexture/units");
    let got = case.migrate(&["--sweep", "--all"]);
    failed(
        "migrate unreadable declaration",
        got,
        "unit.sweep: error: the installed unit declaration cannot be read, so the sweep cannot rule out taking the states; it swept nothing (ERR_STORAGE_READ)\n",
        2,
    );
    assert_eq!(
        case.snapshot_files(".contexture/units"),
        before,
        "the unreadable declaration refusal changed the record"
    );
    assert!(
        !case.root.join(".contexture/backups").exists(),
        "the unreadable declaration refusal kept a backup"
    );
    assert!(
        !stamp_path(&case).exists(),
        "the unreadable declaration refusal left the day's mark behind"
    );
}

// Row 65 [the-record-r-swp02] a unit whose keys the store holds in both roots refuses rc 1
// before anything of it is swept, dry run, run, and delete alike; under --all the units before
// it are swept and named first
#[test]
fn migrate_sweep_refuses_a_unit_held_in_both_roots_before_sweeping_it() {
    let _serial = support::serial();
    let case = support::case("migrate-sweep-both-roots");
    plant_migrate_units(&case);
    plant_unit_docs_at(
        &case,
        ".contexture/sessions",
        "g-b",
        "ACTIVE",
        "the second unit, with a lane",
    );
    write_under(&case, ".contexture/units/g-a/notes.txt", b"12345");
    write_under(&case, ".contexture/units/g-b/notes.txt", b"bb");
    let fallback_before = case.snapshot_files(".contexture/sessions");
    let line = "unit.sweep: error: unit 'g-b': key prefix 'g-b/' is held in both roots of namespace 'unit', so the sweep would take the deprecated root's copy of 4 keys the root holds too; it swept nothing of it (ctx unit migrate refuses it too) (ERR_ENTITY_EXISTS)\n";
    for (flags, closing) in [
        (
            &["--dry-run"][..],
            "dry run: would stop before sweeping anything; nothing written\n",
        ),
        (&[][..], "stopped: nothing swept before the stop\n"),
        (
            &["--delete"][..],
            "stopped: nothing swept before the stop\n",
        ),
    ] {
        let mut args = vec!["--sweep"];
        args.extend_from_slice(flags);
        args.push("g-b");
        let got = case.migrate(&args);
        assert_eq!(
            got.2,
            1,
            "both roots {flags:?} rc, stdout: {} stderr: {}",
            text(&got.0),
            text(&got.1)
        );
        assert_eq!(text(&got.0), closing, "both roots {flags:?} stdout");
        assert_eq!(text(&got.1), line, "both roots {flags:?} stderr");
        assert_eq!(
            case.snapshot_files(".contexture/sessions"),
            fallback_before,
            "both roots {flags:?} touched the deprecated root"
        );
        assert!(
            case.root.join(".contexture/units/g-b/notes.txt").exists(),
            "both roots {flags:?} swept part of the unit"
        );
    }
    assert!(
        !case.root.join(".contexture/backups").exists(),
        "the named both-roots guard kept a backup"
    );
    let all = case.migrate(&["--sweep", "--all"]);
    assert_eq!(all.2, 1, "both roots --all rc: {}", text(&all.1));
    assert_eq!(
        text(&all.0),
        "unit g-a: stray files 1 (5 bytes); 0 folders emptied\nstopped: swept 1 item before the stop, moved into the backup stamped 20260927-000000-4242\n",
        "both roots --all stdout"
    );
    assert_eq!(text(&all.1), line, "both roots --all stderr");
    let backup = case
        .root
        .join(".contexture/backups/sweep-20260927-000000-4242/unit/root");
    assert_eq!(
        read_document(&backup.join("g-a/notes.txt")),
        "12345",
        "the unit before the refusal was not moved into the backup"
    );
    assert!(
        !case.root.join(".contexture/units/g-a/notes.txt").exists(),
        "the unit before the refusal stayed in the root"
    );
    assert_eq!(
        case.snapshot_files(".contexture/sessions"),
        fallback_before,
        "both roots --all touched the deprecated root"
    );
    assert!(
        case.root.join(".contexture/units/g-b/notes.txt").exists(),
        "both roots --all swept part of g-b"
    );
}

// Row 68 [the-record-r-swp02] a refusal midway first prints the line of every unit swept before
// it and one line with the run total swept before the stop and the backup stamp, then the
// refusal; the units swept before it stay swept
#[test]
fn migrate_sweep_refusal_midway_prints_stopped_lines_total_stamp_and_keeps_earlier_swept() {
    let _serial = support::serial();
    let case = support::case("migrate-sweep-midway");
    plant_migrate_units(&case);
    write_under(&case, ".contexture/units/g-a/notes.txt", b"12345");
    write_under(&case, ".contexture/units/g-b/notes.txt", b"bb");
    write_under(&case, ".contexture/units/g-c/notes.txt", b"c");
    let line = "storage.sweep: error: the sweep could not move one of the stray files (3 items swept before it) (ERR_STORAGE_WRITE)";
    let got = {
        let _wrapped = support::wrapper_fail_on("storage.sweep", "--prefix=g-b/", line, 2);
        case.migrate(&["--sweep", "--all"])
    };
    assert_eq!(got.2, 2, "midway refusal rc, stdout: {}", text(&got.0));
    assert_eq!(
        text(&got.0),
        "unit g-a: stray files 1 (5 bytes); 0 folders emptied\nstopped: swept 4 items before the stop, moved into the backup stamped 20260927-000000-4242\n",
        "midway refusal stdout"
    );
    assert_eq!(
        text(&got.1),
        "unit.sweep: error: unit 'g-b': the sweep could not move one of the stray files (3 items swept before it) (ERR_STORAGE_WRITE)\n",
        "midway refusal stderr"
    );
    let backup = case
        .root
        .join(".contexture/backups/sweep-20260927-000000-4242/unit/root");
    assert_eq!(
        read_document(&backup.join("g-a/notes.txt")),
        "12345",
        "the unit swept before the refusal did not reach the backup"
    );
    assert!(
        !case.root.join(".contexture/units/g-a/notes.txt").exists(),
        "the unit swept before the refusal stayed in the root"
    );
    assert!(
        case.root.join(".contexture/units/g-b/notes.txt").exists(),
        "the refused unit lost its file"
    );
    assert!(
        case.root.join(".contexture/units/g-c/notes.txt").exists(),
        "the unit after the refusal was touched"
    );
    assert!(
        !stamp_path(&case).exists(),
        "the midway refusal left the day's mark behind"
    );
}

// Row 71 [the-record-r-swp02] a declaration that does not declare the state unsearched refuses
// rc 1 naming the cause before any walk or write and in every form
#[test]
fn migrate_sweep_undeclared_state_precheck_refuses_every_form_before_any_walk() {
    let _serial = support::serial();
    let case = support::case("migrate-sweep-undeclared");
    plant_migrate_units(&case);
    write_under(&case, ".contexture/units/g-a/notes.txt", b"12345");
    let data_path = case.root.join(".contexture/modules/unit/data");
    let declared = read_document(&data_path);
    assert!(
        declared.lines().any(|l| l == "unsearched: <unit>/state"),
        "the fixture declaration lacks the state unsearched line"
    );
    let undeclared = declared
        .lines()
        .filter(|l| !l.starts_with("unsearched: "))
        .map(|l| format!("{l}\n"))
        .collect::<String>();
    std::fs::write(&data_path, undeclared.as_bytes()).expect("the undeclared unit data");
    let log = case.root.join("resolver-calls.log");
    std::fs::write(&log, b"").expect("the empty call log");
    let before = case.snapshot_files(".contexture/units");
    let line = "unit.sweep: error: the installed unit declaration does not declare the state unsearched, so the sweep would take every unit's state for a key outside the document rules; it swept nothing (install the whole unit module first) (ERR_INVALID_ARGUMENT)\n";
    {
        let _wrapped = support::wrapper_log(&log);
        for args in [
            &["--sweep", "--dry-run", "--all"][..],
            &["--sweep", "--all"][..],
            &["--sweep", "--delete", "--all"][..],
            &["--sweep", "--dry-run", "g-a"][..],
            &["--sweep", "g-a"][..],
        ] {
            failed(
                &format!("undeclared state {args:?}"),
                case.migrate(args),
                line,
                1,
            );
            assert!(
                read_calls(&log).is_empty(),
                "undeclared state {args:?} made a storage call: {:?}",
                read_calls(&log)
            );
            assert_eq!(
                case.snapshot_files(".contexture/units"),
                before,
                "undeclared state {args:?} changed the record"
            );
        }
        assert!(
            !case.root.join(".contexture/backups").exists(),
            "the undeclared state refusal kept a backup"
        );
        std::fs::write(&data_path, declared.as_bytes()).expect("the restored unit data");
        let restored = case.migrate(&["--sweep", "--dry-run", "g-a"]);
        ok(
            "undeclared state restored",
            restored,
            "unit g-a: stray files 1 (5 bytes); 0 folders emptied\ndry run: would move 1 item (5 bytes) and empty 0 folders; nothing written\n",
        );
        assert!(
            read_calls(&log).iter().any(|c| c == "storage.sweep"),
            "the restored declaration did not reach the walk: {:?}",
            read_calls(&log)
        );
    }
}

// Row 73 [the-record-r-swp02] the run total adds the items the refused call swept before it to
// the units before it in the delete form too; a dry run refused midway names what the run would
// have swept
#[test]
fn migrate_sweep_run_total_adds_items_swept_before_in_delete_and_dry_forms() {
    let _serial = support::serial();
    let case = support::case("migrate-sweep-total");
    plant_migrate_units(&case);
    write_under(&case, ".contexture/units/g-a/notes.txt", b"12345");
    write_under(&case, ".contexture/units/g-b/notes.txt", b"bb");
    write_under(&case, ".contexture/units/g-c/notes.txt", b"c");
    let line = "storage.sweep: error: the sweep could not move one of the stray files (3 items swept before it) (ERR_STORAGE_WRITE)";
    let got = {
        let _wrapped = support::wrapper_fail_on("storage.sweep", "--prefix=g-b/", line, 2);
        case.migrate(&["--sweep", "--delete", "--all"])
    };
    assert_eq!(got.2, 2, "delete midway rc, stdout: {}", text(&got.0));
    assert_eq!(
        text(&got.0),
        "unit g-a: stray files 1 (5 bytes); 0 folders emptied\nstopped: swept 4 items before the stop, deleted with no backup kept\n",
        "delete midway stdout"
    );
    assert_eq!(
        text(&got.1),
        "unit.sweep: error: unit 'g-b': the sweep could not move one of the stray files (3 items swept before it) (ERR_STORAGE_WRITE)\n",
        "delete midway stderr"
    );
    assert!(
        !case.root.join(".contexture/backups").exists(),
        "the delete midway refusal kept a backup"
    );
    assert!(
        !case.root.join(".contexture/units/g-a/notes.txt").exists(),
        "the unit swept before the delete refusal stayed in the root"
    );
    assert!(
        case.root.join(".contexture/units/g-b/notes.txt").exists(),
        "the refused unit lost its file"
    );
    assert!(
        case.root.join(".contexture/units/g-c/notes.txt").exists(),
        "the unit after the refusal was touched"
    );
    let dry_case = support::case("migrate-sweep-dry-midway");
    plant_migrate_units(&dry_case);
    write_under(&dry_case, ".contexture/units/g-a/notes.txt", b"12345");
    write_under(&dry_case, ".contexture/units/g-b/bad\nname", b"x");
    let dry = dry_case.migrate(&["--sweep", "--dry-run", "--all"]);
    assert_eq!(dry.2, 2, "dry midway rc, stdout: {}", text(&dry.0));
    assert_eq!(
        text(&dry.0),
        "unit g-a: stray files 1 (5 bytes); 0 folders emptied\ndry run: would stop after sweeping 1 item; nothing written\n",
        "dry midway stdout"
    );
    assert_eq!(
        text(&dry.1),
        "unit.sweep: error: unit 'g-b': 1 entry whose name holds a newline lies in the sweep's reach, and the sweep never parses such a name, so it swept nothing (rename or remove each one first) (ERR_STORAGE_READ)\n",
        "dry midway stderr"
    );
    assert!(
        !dry_case.root.join(".contexture/backups").exists(),
        "the dry midway refusal kept a backup"
    );
    assert!(
        dry_case
            .root
            .join(".contexture/units/g-a/notes.txt")
            .exists(),
        "the dry midway refusal wrote the record"
    );
}

// Row 48 [the-record-r-nudge] a render warning and the nudge keep the shell order: the view
// warning first, then the nudge
#[test]
fn list_nudge_prints_the_render_warning_before_the_nudge() {
    let _serial = support::serial();
    let case = support::case("list-nudge-warning");
    plant_nudge_fixture(&case);
    plant_ln_leftovers(&case);
    std::fs::remove_file(case.root.join(".contexture/units/ln-b/backlog.md"))
        .expect("the missing backlog");
    let got = case.list(&[]);
    assert_eq!(got.2, 0, "warning nudge rc: {}", text(&got.1));
    assert_eq!(
        text(&got.1),
        format!(
            "WARNING: missing backlog: unit ln-b\n{}",
            nudge_line("3 items", 9)
        ),
        "warning nudge stderr order"
    );
    assert_eq!(
        read_document(&stamp_path(&case)),
        "2026-09-27 3 9\n",
        "warning nudge mark"
    );
}

// Row 49 [the-record-r-nudge] the first listing of the day over a record holding leftovers keeps
// its answer and prints the nudge once after it, its counts the dry run's closing counts, naming
// no path; a clean record prints none, every answering form measures, and a refusing listing
// neither nudges nor measures
#[test]
fn list_nudge_first_listing_measures_prints_nudge_and_marks_the_day() {
    let _serial = support::serial();
    let case = support::case("list-nudge-first");
    plant_nudge_fixture(&case);
    let clean = setup_clean_listing(&case);
    plant_ln_leftovers(&case);
    let got = case.list(&[]);
    assert_eq!(got.2, 0, "first listing nudge rc: {}", text(&got.1));
    assert_eq!(text(&got.0), clean, "first listing answer");
    assert_eq!(
        text(&got.1),
        nudge_line("3 items", 9),
        "first listing nudge"
    );
    assert_eq!(
        read_document(&stamp_path(&case)),
        "2026-09-27 3 9\n",
        "first listing mark"
    );
    let err = text(&got.1);
    assert!(
        !err.contains(&text(&case.root_bytes)) && !err.contains(".contexture"),
        "the nudge named a storage path: {err}"
    );
    assert!(
        !err.contains(" - ") && !err.contains('\u{2014}') && !err.contains('\u{2013}'),
        "the nudge held a dash: {err}"
    );
    let dry = case.migrate(&["--sweep", "--dry-run", "--all"]);
    assert_eq!(dry.2, 0, "nudge dry run rc: {}", text(&dry.1));
    assert_eq!(text(&dry.1), "", "nudge dry run stderr");
    let dry_out = text(&dry.0);
    assert!(
        dry_out.contains("dry run: would move 3 items (9 bytes)")
            && dry_out.contains("; nothing written\n"),
        "nudge counts against dry run closing counts: {dry_out}"
    );
    let clean_case = support::case("list-nudge-clean");
    plant_nudge_fixture(&clean_case);
    let quiet = clean_case.list(&[]);
    assert_eq!(quiet.2, 0, "clean listing rc: {}", text(&quiet.1));
    assert_eq!(text(&quiet.0), clean, "clean listing stdout");
    assert_eq!(text(&quiet.1), "", "clean listing stderr");
    assert_eq!(
        read_document(&stamp_path(&clean_case)),
        "2026-09-27 0 0\n",
        "clean record was not measured"
    );
    let all_case = support::case("list-nudge-all");
    plant_nudge_fixture(&all_case);
    plant_ln_leftovers(&all_case);
    let all = all_case.list(&["--all"]);
    assert_eq!(all.2, 0, "list --all nudge rc: {}", text(&all.1));
    assert_eq!(text(&all.1), nudge_line("3 items", 9), "list --all nudge");
    assert_eq!(
        read_document(&stamp_path(&all_case)),
        "2026-09-27 3 9\n",
        "list --all mark"
    );
    let refused_case = support::case("list-nudge-refused-listing");
    plant_nudge_fixture(&refused_case);
    plant_ln_leftovers(&refused_case);
    let refused = refused_case.list(&["--repo=none-such"]);
    assert_eq!(refused.2, 1, "refusing listing rc");
    assert!(refused.0.is_empty(), "refusing listing stdout");
    let err = text(&refused.1);
    assert!(
        err.starts_with("ERROR: no unit touches repo: none-such (known: r)\n"),
        "refusing listing stderr: {err}"
    );
    assert!(!err.contains("NUDGE"), "refusing listing nudged: {err}");
    assert!(
        !stamp_path(&refused_case).exists(),
        "a refusing listing marked the day"
    );
}

// Row 50 [the-record-r-nudge] a refusing probe prints nothing and still marks the day, so the
// next listing pays no probe; a drawer that cannot keep the mark probes nothing at all
#[test]
fn list_nudge_refusing_probe_prints_nothing_marks_day_and_unmarkable_drawer_probes_nothing() {
    let _serial = support::serial();
    let case = support::case("list-nudge-refused-probe");
    plant_nudge_fixture(&case);
    let clean = setup_clean_listing(&case);
    plant_ln_leftovers(&case);
    let log = case.root.join("resolver-calls.log");
    clear_calls(&log);
    let line = "storage.leftovers: error: the probe refused for the test (ERR_STORAGE_READ)";
    let _wrapped = support::wrapper_fail_log("storage.leftovers", line, 2, &log);
    let got = case.list(&[]);
    assert_eq!(got.2, 0, "refusing probe rc: {}", text(&got.1));
    assert_eq!(text(&got.0), clean, "refusing probe stdout");
    assert_eq!(text(&got.1), "", "refusing probe stderr");
    assert_eq!(
        probes(&read_calls(&log)),
        1,
        "the refusing probe was not called once"
    );
    assert_eq!(
        read_document(&stamp_path(&case)),
        "2026-09-27 unknown\n",
        "refusing probe mark"
    );
    clear_calls(&log);
    let again = case.list(&[]);
    assert_eq!(again.2, 0, "throttled after refusal rc");
    assert_eq!(text(&again.0), clean, "throttled after refusal stdout");
    assert_eq!(text(&again.1), "", "throttled after refusal stderr");
    let calls = read_calls(&log);
    assert!(
        !calls.is_empty(),
        "the second listing reached no storage layer call"
    );
    assert_eq!(
        probes(&calls),
        0,
        "a refused probe still holds the throttle"
    );
    assert_eq!(
        read_document(&stamp_path(&case)),
        "2026-09-27 unknown\n",
        "throttled listing changed the mark"
    );
    drop(_wrapped);
    let blocked = support::case("list-nudge-unmarkable");
    plant_nudge_fixture(&blocked);
    plant_ln_leftovers(&blocked);
    std::fs::create_dir_all(stamp_path(&blocked)).expect("the blocked mark folder");
    let blocked_log = blocked.root.join("resolver-calls.log");
    clear_calls(&blocked_log);
    let _blocked_wrapped = support::wrapper_log(&blocked_log);
    let got = blocked.list(&[]);
    assert_eq!(got.2, 0, "unmarkable drawer rc: {}", text(&got.1));
    assert_eq!(text(&got.0), clean, "unmarkable drawer stdout");
    assert_eq!(text(&got.1), "", "unmarkable drawer stderr");
    assert_eq!(
        probes(&read_calls(&blocked_log)),
        0,
        "a drawer that cannot keep the mark still probed"
    );
    assert!(
        stamp_path(&blocked).is_dir(),
        "the blocked mark folder was replaced"
    );
}

// Row 54 [the-record-r-nudge] the counts change by a sweep run: it removes the day's mark, so the
// next listing measures again and nudges the remainder, the one after it stays silent, and once
// nothing is left the listing prints nothing; the calls go through list::run and migrate::run
#[test]
fn list_nudge_sweep_run_removes_mark_and_next_listing_nudges_remainder() {
    let _serial = support::serial();
    let case = support::case("list-nudge-sweep");
    plant_nudge_fixture(&case);
    let clean = setup_clean_listing(&case);
    plant_ln_leftovers(&case);
    let first = case.list(&[]);
    assert_eq!(first.2, 0, "first listing rc: {}", text(&first.1));
    assert_eq!(text(&first.1), nudge_line("3 items", 9), "first nudge");
    assert_eq!(
        read_document(&stamp_path(&case)),
        "2026-09-27 3 9\n",
        "first mark"
    );
    let swept = case.migrate(&["--sweep", "ln-a"]);
    assert_eq!(swept.2, 0, "named sweep rc: {}", text(&swept.1));
    assert_eq!(text(&swept.1), "", "named sweep stderr");
    assert!(
        !stamp_path(&case).exists(),
        "the sweep run did not remove the day's mark"
    );
    let rest = case.list(&[]);
    assert_eq!(rest.2, 0, "remainder listing rc: {}", text(&rest.1));
    assert_eq!(text(&rest.0), clean, "remainder listing stdout");
    assert_eq!(
        text(&rest.1),
        nudge_line("1 item", 0),
        "remainder listing nudge"
    );
    assert_eq!(
        read_document(&stamp_path(&case)),
        "2026-09-27 1 0\n",
        "remainder listing mark"
    );
    let silent = case.list(&[]);
    assert_eq!(silent.2, 0, "silent listing rc");
    assert_eq!(text(&silent.0), clean, "silent listing stdout");
    assert_eq!(text(&silent.1), "", "silent listing stderr");
    let deleted = case.migrate(&["--sweep", "--delete", "--all"]);
    assert_eq!(deleted.2, 0, "delete all rc: {}", text(&deleted.1));
    assert_eq!(text(&deleted.1), "", "delete all stderr");
    let after = case.list(&[]);
    assert_eq!(after.2, 0, "emptied listing rc: {}", text(&after.1));
    assert_eq!(text(&after.0), clean, "emptied listing stdout");
    assert_eq!(text(&after.1), "", "emptied listing stderr");
    assert_eq!(
        read_document(&stamp_path(&case)),
        "2026-09-27 0 0\n",
        "emptied listing mark"
    );
}

// Row 55 [the-record-r-nudge] the measure lands only over the listing's own claim: a sweep's
// mark and clear made during the probe stand, and so does another listing's claim, the racing
// listing printing nothing
#[test]
fn list_nudge_measure_lands_only_over_listings_own_claim() {
    let _serial = support::serial();
    let swept = support::case("list-nudge-race-sweep");
    plant_nudge_fixture(&swept);
    let clean = setup_clean_listing(&swept);
    let notes = swept.root.join(".contexture/units/ln-a/notes.txt");
    write_under(&swept, ".contexture/units/ln-a/notes.txt", b"12345");
    {
        let _wrapped = support::wrapper_mutate_leftovers(
            &stamp_path(&swept),
            "sweep_clear",
            "2026-09-27",
            Some(&notes),
        );
        let got = swept.list(&[]);
        assert_eq!(got.2, 0, "sweep race rc: {}", text(&got.1));
        assert_eq!(text(&got.0), clean, "sweep race stdout");
        assert_eq!(
            text(&got.1),
            "",
            "the stale pre sweep count was written or printed"
        );
        assert!(
            !stamp_path(&swept).exists(),
            "the sweep's clear did not stand"
        );
        assert!(!notes.exists(), "the sweep's removed notes came back");
    }
    let after = swept.list(&[]);
    assert_eq!(after.2, 0, "after sweep race rc: {}", text(&after.1));
    assert_eq!(text(&after.0), clean, "after sweep race stdout");
    assert_eq!(text(&after.1), "", "after sweep race stderr");
    assert_eq!(
        read_document(&stamp_path(&swept)),
        "2026-09-27 0 0\n",
        "the next listing did not measure again"
    );
    let claimed = support::case("list-nudge-race-claim");
    plant_nudge_fixture(&claimed);
    plant_ln_leftovers(&claimed);
    let other = "2026-09-27 probing 1";
    {
        let _wrapped =
            support::wrapper_mutate_leftovers(&stamp_path(&claimed), "claim", other, None);
        let got = claimed.list(&[]);
        assert_eq!(got.2, 0, "claim race rc: {}", text(&got.1));
        assert_eq!(text(&got.0), clean, "claim race stdout");
        assert_eq!(
            text(&got.1),
            "",
            "another listing's claim was overwritten or nudged"
        );
        assert_eq!(
            read_document(&stamp_path(&claimed)),
            format!("{other}\n"),
            "another listing's claim did not stand"
        );
    }
}

// Row 56 [the-record-r-nudge] the throttle: the first listing of the day calls the probe once,
// the later listings that day call it never and print nothing, and a mark of an earlier day
// probes again and repeats the nudge with the same counts
#[test]
fn list_nudge_throttles_same_day_and_repeats_on_an_earlier_day() {
    let _serial = support::serial();
    let case = support::case("list-nudge-throttle");
    plant_nudge_fixture(&case);
    let clean = setup_clean_listing(&case);
    plant_ln_leftovers(&case);
    let log = case.root.join("resolver-calls.log");
    clear_calls(&log);
    let _wrapped = support::wrapper_log(&log);
    let first = case.list(&[]);
    assert_eq!(first.2, 0, "throttle first rc: {}", text(&first.1));
    assert_eq!(text(&first.0), clean, "throttle first stdout");
    assert_eq!(
        text(&first.1),
        nudge_line("3 items", 9),
        "throttle first nudge"
    );
    assert_eq!(
        probes(&read_calls(&log)),
        1,
        "the instrument sees the probe when it runs"
    );
    assert_eq!(
        read_document(&stamp_path(&case)),
        "2026-09-27 3 9\n",
        "throttle first mark"
    );
    clear_calls(&log);
    for run in 0..2 {
        let later = case.list(&[]);
        assert_eq!(later.2, 0, "throttle later {run} rc");
        assert_eq!(text(&later.0), clean, "throttle later {run} stdout");
        assert_eq!(text(&later.1), "", "throttle later {run} stderr");
        let calls = read_calls(&log);
        assert!(
            !calls.is_empty(),
            "throttle later {run} reached no storage layer call"
        );
        assert_eq!(
            probes(&calls),
            0,
            "throttle later {run} probed again on the same day"
        );
        clear_calls(&log);
    }
    write_under(
        &case,
        ".contexture/tmp/unit-leftovers.stamp",
        b"2000-01-01 3 9\n",
    );
    let next = case.list(&[]);
    assert_eq!(next.2, 0, "earlier day rc: {}", text(&next.1));
    assert_eq!(text(&next.0), clean, "earlier day stdout");
    assert_eq!(
        text(&next.1),
        nudge_line("3 items", 9),
        "the earlier day mark did not repeat the nudge"
    );
    assert_eq!(
        probes(&read_calls(&log)),
        1,
        "the earlier day mark did not probe again"
    );
    assert_eq!(
        read_document(&stamp_path(&case)),
        "2026-09-27 3 9\n",
        "the earlier day mark was not replaced with today's measure"
    );
}
