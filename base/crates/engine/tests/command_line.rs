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
        r#"ctx unit record <unit> --what="..." [--group=...] [--thread=...] [--rhythm="<name> <N> <GATE>"] [--ref=...]... [--closes="<slug> (<verdict>: <reason>)"]... [--supersedes="<slug> (<verdict>: <reason>)"]... [--knowledge] [--slug=...]"#,
        &[
            "records a note about no scope: answers as ctx unit note add <unit> --what=\"...\" --about=none, printing the note add answer; --ref passes through as note add's --ref, and --rhythm passes through as the unit's stamp on the note add act, checked against the rhythm copy in effect, the answer printing the next gate",
            "the old flags that are another act refuse in one shape naming the new act: --thread with a value other than none names ctx unit wait on; --closes names ctx unit note let-go or ctx unit finding settle --digests; --knowledge names ctx unit finding settle; --supersedes names ctx unit finding replace",
            "--thread=none, --group, and --slug are accepted and not carried, the answer saying so in one line accepted and not carried: <flags>",
            "every flag value is one line: an embedded newline or carriage return refuses before any write; a closed unit refuses rc 1",
            "example: ctx unit record signup-city --what='The form posts city'",
        ],
    );
    help_flags_print_the_table(
        "reopen",
        "ctx unit reopen <unit> [--changed=\"<why>\" | --wrong=\"<why>\"] [--rhythm=\"<name> <N> <GATE>\"]",
        &[
            "requires a closed unit; at most one of --changed or --wrong with why, optional and recorded as not said when absent; the old outcome stays stored; --rhythm stamps the unit's rhythm_stamp field checked against the rhythm copy in effect and the answer prints the next gate",
            "exit codes: 0 unit reopened; 1 both reasons, an empty reason, a unit naming nothing, a unit not closed, or a bad stamp",
            "example: ctx unit reopen garden-sensors --changed='the human: spring, the solar panel now'",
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
            "no new verb replaces it: no refresh sweep exists; a conclusion's answer is the last look and the plan is tidied before a context ends; the call answers rc 0 with one line naming ctx unit load <unit>, and writes nothing",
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
            "transfer is retired: nothing in a unit is removed, so a thing in the wrong unit is written in the right one first, then let go, withdrawn, or dropped in the wrong one, in two writes, or left where it is",
            "the refusal names the acts in that order: first write it in the right unit (ctx unit note add, ctx unit scope begin, ctx unit wait on, ctx unit finding settle), then let go, withdraw, or drop the thing in the wrong unit (ctx unit note let-go, ctx unit wait let-go, ctx unit finding withdraw, ctx unit scope drop); two writes, each its own command; no joined form is parsed",
            "exit codes: 1 the retired refusal (ERR_INVALID_ARGUMENT); nothing written",
            "example: ctx unit transfer signup-city onboarding-week --task=find-the-drop",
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
        r#"ctx unit record <unit> --what="..." [--group=...] [--thread=...] [--rhythm="<name> <N> <GATE>"] [--ref=...]... [--closes="<slug> (<verdict>: <reason>)"]... [--supersedes="<slug> (<verdict>: <reason>)"]... [--knowledge] [--slug=...]"#,
        &[
            "records a note about no scope: answers as ctx unit note add <unit> --what=\"...\" --about=none, printing the note add answer; --ref passes through as note add's --ref, and --rhythm passes through as the unit's stamp on the note add act, checked against the rhythm copy in effect, the answer printing the next gate",
            "the old flags that are another act refuse in one shape naming the new act: --thread with a value other than none names ctx unit wait on; --closes names ctx unit note let-go or ctx unit finding settle --digests; --knowledge names ctx unit finding settle; --supersedes names ctx unit finding replace",
            "--thread=none, --group, and --slug are accepted and not carried, the answer saying so in one line accepted and not carried: <flags>",
            "every flag value is one line: an embedded newline or carriage return refuses before any write; a closed unit refuses rc 1",
            "example: ctx unit record signup-city --what='The form posts city'",
        ],
    );
}

// H4 [the-engine-r4]
#[test]
fn module_help_usage_prints_only_usage_lines_in_argv_and_table_order() {
    let _serial = support::serial();
    let case = support::case("h-usage");
    let got = case.cli(&["unit", "help", "--usage", "stamp", "record"]);
    assert_eq!(
        got.2,
        0,
        "usage named verbs rc: {}",
        String::from_utf8_lossy(&got.1)
    );
    assert_eq!(
        String::from_utf8_lossy(&got.1),
        "",
        "usage named verbs stderr"
    );
    assert_eq!(
        String::from_utf8_lossy(&got.0),
        "usage:\n  ctx unit stamp: gone (the stamp is the --rhythm flag on an act that writes into the unit; ctx rhythm current <unit>)\n  ctx unit note add <unit> --what=\"...\" [--said-by=human|<name>] [--about=<scope>[,<scope>...]|none] [--puts-right=<unit#<unit>/note/<note>>] [--ref=<address>]... [--rhythm=\"<name> <N> <GATE>\"]\n",
        "usage named aliases stdout"
    );
    let task = case.cli(&["unit", "help", "--usage", "task"]);
    assert_eq!(
        task.2,
        0,
        "usage task rc: {}",
        String::from_utf8_lossy(&task.1)
    );
    assert_eq!(String::from_utf8_lossy(&task.1), "", "usage task stderr");
    assert_eq!(
        String::from_utf8_lossy(&task.0),
        "usage:\n  ctx unit scope begin <unit> <scope> --objective=\"...\" [--criteria=\"...\"] [--description=\"...\"] [--details=\"...\"] [--plan=\"...\"]... [--later] [--part-of=this|none|<unit#<unit>/scope/<scope>>] [--ref=<address>]... [--rhythm=\"<name> <N> <GATE>\"]\n  ctx unit scope update <unit> [<scope>] --part=<part> [--line=<N>] (--replace=<old> --with=<new> | --add=<text> | --set=<value>) (--changed=\"<why>\" | --wrong=\"<why>\") (set-only parts take --set alone: part_of) [--rhythm=\"<name> <N> <GATE>\"]\n  ctx unit scope turn-to <unit> <scope> [--rhythm=\"<name> <N> <GATE>\"]\n  ctx unit scope conclude <unit> [<scope>] --outcome=\"...\" [--met=\"...\"] [--digests=<address>...] [--rhythm=\"<name> <N> <GATE>\"]\n  ctx unit scope park <unit> [<scope>] [--rhythm=\"<name> <N> <GATE>\"]\n  ctx unit scope reopen <unit> [<scope>] (--changed=\"<why>\" | --wrong=\"<why>\") [--rhythm=\"<name> <N> <GATE>\"]\n  ctx unit scope drop <unit> [<scope>] --why=\"...\" [--rhythm=\"<name> <N> <GATE>\"]\n  ctx unit load <unit> [<page>] [--lane=<lane>] [--json]\n  ctx unit load refs <ref_1> ... <ref_N> [<page>]\n  ctx unit get <address>... [--json]\n",
        "usage task stdout"
    );
    let new_only = case.cli(&["unit", "help", "--usage", "scope", "finding", "plan"]);
    assert_eq!(
        new_only.2,
        0,
        "usage new verbs rc: {}",
        String::from_utf8_lossy(&new_only.1)
    );
    let new_only_text = String::from_utf8_lossy(&new_only.0);
    assert!(
        new_only_text.contains("  ctx unit scope begin <unit> <scope>"),
        "{new_only_text}"
    );
    assert!(
        new_only_text.contains("  ctx unit finding settle <unit> <NAME>"),
        "{new_only_text}"
    );
    assert!(
        new_only_text.contains("  ctx unit plan tick <unit>"),
        "{new_only_text}"
    );
    assert!(
        !new_only_text.contains("ctx unit finding add"),
        "{new_only_text}"
    );
    assert!(!new_only_text.contains("ctx unit task"), "{new_only_text}");
    let all = case.cli(&["unit", "help", "--usage"]);
    assert_eq!(
        all.2,
        0,
        "usage table order rc: {}",
        String::from_utf8_lossy(&all.1)
    );
    assert_eq!(
        String::from_utf8_lossy(&all.1),
        "",
        "usage table order stderr"
    );
    let all_text = String::from_utf8_lossy(&all.0);
    let lines: Vec<&str> = all_text.lines().collect();
    assert_eq!(lines.len(), 47, "usage table order line count: {all_text}");
    assert_eq!(lines[0], "usage:");
    assert_eq!(lines[1], "  ctx unit begin <unit> --objective=\"...\" [--note=\"...\"] [--part-of=<unit#<unit>/scope/<scope>>] [--rhythm=\"<name> <N> <GATE>\"]");
    assert_eq!(lines[2], "  ctx unit check <unit> [<container>]");
    assert_eq!(lines[11], "  ctx unit get <address>... [--json]");
    assert_eq!(
        lines[13],
        "  ctx unit lane <subcommand> <unit> <lane> [args...]"
    );
    assert_eq!(lines[22], "  ctx unit note <subcommand> <unit> [args...]");
    assert_eq!(lines[31], "  ctx unit scope <subcommand> <unit> [args...]");
    assert_eq!(lines[40], "  ctx unit update <unit> --part=<part> (--replace=<old> --with=<new> | --add=<text> | --set=<value>) (--changed=\"<why>\" | --wrong=\"<why>\") (set-only parts take --set alone: repos, part_of, ref_units) [--rhythm=\"<name> <N> <GATE>\"]");
    assert_eq!(lines[46], "  ctx unit wait update <unit> <wait> --part=<part> (--replace=<old> --with=<new> | --add=<text> | --set=<value>) (--changed=\"<why>\" | --wrong=\"<why>\") (set-only parts take --set alone: on, about, read_at, finding) [--rhythm=\"<name> <N> <GATE>\"]");
    for line in &lines[1..] {
        assert!(line.starts_with("  ctx unit "), "usage line shape: {line}");
    }
    for alias in [
        "audit",
        "board",
        "bootstrap",
        "entry",
        "objective",
        "record",
        "refresh",
        "refs",
        "refs-to",
        "stamp",
        "task",
        "transfer",
        "finding add",
        "finding show",
        "finding supersede",
        "finding drop",
        "finding list",
    ] {
        assert!(
            !all_text
                .lines()
                .any(|l| l.starts_with(&format!("  ctx unit {alias} "))),
            "usage table lists old alias {alias}: {all_text}"
        );
    }
    let unknown = case.cli(&["unit", "help", "--usage", "nosuch"]);
    assert_eq!(unknown.2, 1, "usage unknown verb rc");
    assert!(unknown.0.is_empty(), "usage unknown verb stdout");
    let unknown_err = String::from_utf8_lossy(&unknown.1);
    assert!(
        unknown_err.starts_with("ctx: unknown verb: nosuch\nctx unit: "),
        "usage unknown verb stderr: {unknown_err}"
    );
    assert!(
        unknown_err.contains("\nverbs:\n"),
        "usage unknown verb module table: {unknown_err}"
    );
    let retired = case.cli(&["unit", "help", "--usage", "append"]);
    assert_eq!(retired.2, 1, "usage retired verb rc");
    assert!(
        String::from_utf8_lossy(&retired.1)
            .starts_with("ctx unit append retired: use record, task add, finding add\n"),
        "usage retired verb stderr"
    );
}

// [the-engine-r4, the-engine-r7] the family four lane commands' help usage lines and their
// no-argument, missing-required-flag, and undeclared-option refusals answer in process with the
// exact lines the builtin heads declare
#[test]
fn family_four_lane_commands_help_usage_and_direct_refusals() {
    let _serial = support::serial();
    let case = support::case("record-family-four-usage");
    let usage = case.cli(&["unit", "help", "--usage", "lane"]);
    assert_eq!(usage.2, 0, "usage rc stderr: {}", text(&usage.1));
    assert_eq!(text(&usage.1), "", "usage stderr");
    assert_eq!(
        text(&usage.0),
        "usage:\n  ctx unit lane <subcommand> <unit> <lane> [args...]\n  ctx unit lane delegate <unit> <lane> --goal=\"...\" --branch=\"...\" --writes=\"...\" --scope=\"...\"... --report=\"...\"... [--part-of=<scope>] [--ref=<address>]... [--task=<unit#<unit>/scope/<slug>>]... [--decision=<address>]... [--rhythm=\"<name> <N> <GATE>\"] [--fact=\"...\"]... [--substrate=\"...\"] [--replace]\n  ctx unit lane record <unit> <lane> --what=\"...\" [--slug=<slug>] [--thread=\"<what it awaits>\"] [--ref=<address>]...\n  ctx unit lane report <unit> <lane> < report.txt\n",
        "usage lane stdout"
    );
    let lane = case.cli(&["unit", "lane"]);
    assert_eq!(
        (lane.2, text(&lane.0), text(&lane.1)),
        (
            1,
            String::new(),
            "usage: ctx unit lane <subcommand> <unit> <lane> [args...]\nsubcommands: delegate, record, report\n".to_string()
        ),
        "lane no-subcommand usage"
    );
    let report = case.cli(&["unit", "lane", "report"]);
    assert_eq!(
        (report.2, text(&report.0), text(&report.1)),
        (
            1,
            String::new(),
            "Usage: ctx unit lane report <unit> <lane> < report.txt\nhelp: ctx unit help\n"
                .to_string()
        ),
        "lane report no-operand usage"
    );
    let delegate = case.cli(&[
        "unit",
        "lane",
        "delegate",
        "u",
        "l",
        "--branch=b",
        "--writes=w",
        "--scope=s",
        "--report=R :: r",
    ]);
    assert_eq!(
        (delegate.2, text(&delegate.0), text(&delegate.1)),
        (
            1,
            String::new(),
            "refused: lane delegate: --goal is required; give the deliverable or decision the lane feeds, and where it stops\n".to_string()
        ),
        "lane delegate missing goal"
    );
    let record = case.cli(&["unit", "lane", "record", "u", "l"]);
    assert_eq!(
        (record.2, text(&record.0), text(&record.1)),
        (
            1,
            String::new(),
            "refused: lane record: what was done or seen is required (--what=\"...\")\n"
                .to_string()
        ),
        "lane record missing what"
    );
    for (args, act) in [
        (
            vec!["unit", "lane", "delegate", "u", "l", "--gate=now"],
            "lane delegate",
        ),
        (
            vec!["unit", "lane", "record", "u", "l", "--what=x", "--piece=x"],
            "lane record",
        ),
        (
            vec!["unit", "lane", "report", "u", "l", "--lane=x"],
            "lane report",
        ),
    ] {
        let got = case.cli(&args);
        let want = format!(
            "refused: {act}: unknown option '{}'; check the flags (ctx unit help lane)\n",
            args.iter()
                .rev()
                .find(|a| a.starts_with("--gate")
                    || a.starts_with("--piece")
                    || a.starts_with("--lane"))
                .unwrap_or(&"")
        );
        assert_eq!(
            (got.2, text(&got.0), text(&got.1)),
            (1, String::new(), want),
            "undeclared flag on {act}"
        );
    }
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
        let _wrapped = support::wrapper_mode(&case.root, mode, line, &case.root);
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
        text(&help.0).contains("  ctx unit get <address>... [--json]"),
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
        "LOAD COMPLETE: pages 1/1\nunit-load golden-unit: 21 lines, 1 pages\n  state: lines 1-4 | page 1\n  backlog: lines 5-13 | page 1\n  knowledge: lines 14-16 | page 1\n  journal: lines 17-21 | page 1\nWRITE SCOPE: unit golden-unit + repos: []; ref units READ-ONLY\nlegend: ~/ stands for unit#golden-unit/ (ctx unit get prints the full address)\n\n[load golden-unit | state | page 1/1 | from state]\nstatus: ACTIVE\ncurrent_anchor: A1\nobjective: \"golden objective\"\nrepos: []\n@task first-task\n  STATUS: TODO\n  OBJECTIVE: \"first objective\"\n  DESCRIPTION ::\n    first body\n  ACCEPTANCE CRITERIA ::\n    first criterion\n  IMPLEMENTATION DETAILS ::\n    first detail\n@finding FIRST_FINDING\n  SUMMARY ::\n    a first finding\nboard golden-unit: 0 live entries, 1 open task\n\nOPEN TASKS\n  first-task\nthe entries say what happened; these say what remains\nload complete: pages 1/1\n",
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
    for line in [
        "ctx unit audit: gone: the old unit audit; prints one line naming ctx unit check",
        "  no new verb replaces it: checks live at the command that can put a thing right, and the unit audit is no more; the call answers rc 0 with one line naming ctx unit check <unit>, and writes nothing",
        "  example: ctx unit audit my-unit",
    ] {
        assert!(
            audit_text.contains(line),
            "audit help missing {line:?}: {audit_text}"
        );
    }
    let board_help = case.cli(&["unit", "help", "board"]);
    assert_eq!(board_help.2, 0, "board help rc");
    let board_text = text(&board_help.0);
    for line in [
        "ctx unit board: quiet old alias of ctx unit load: the live view; answers as ctx unit load page 1",
        "  answers as the load (same content as ctx unit load <unit> page 1, continuing in its pages): the unit's objective and status, next, what arrived from outside, scopes in hand and waiting, open waits, notes about no scope, findings, concluded or dropped scopes, old entries apart, and the rhythm line",
        "  the compressed view prints every unit#<unit>/ of the unit as ~/, named once by the legend line, exactly as ctx unit load does; the item reads and stored data stay full, and a ~/ token copied into a write refuses naming its full address",
    ] {
        assert!(
            board_text.contains(line),
            "board help missing {line:?}: {board_text}"
        );
    }
    let load_help = case.cli(&["unit", "help", "load"]);
    assert_eq!(load_help.2, 0, "load help rc");
    let load_text = text(&load_help.0);
    for line in [
        "  sections in order: the unit's objective and status (active or closed); next: the innermost scope in hand's chain, else the first waiting scope's chain, else no open scope; NEW FROM OUTSIDE (shown until you act there) for what arrived on a wait; REFERENCED <unit> (read only) for a referenced unit, its scope lines and the first line of each standing finding with full addresses and no references, appending ; details: present after the statement when the finding carries details; IN HAND each scope in full with objective, criteria, plan lines with ticks, the notes about it, and one refs: line of its references after the notes when it carries any; WAITING (one line each: its objective, then next: <its first unticked plan line> when one stands unticked, then 1 note or N notes when notes in front are about it); OPEN WAITS each open wait once, naming each scope it is about by its id and the lane it waits on from its child as on lane <lane>; ABOUT NO SCOPE notes; FINDINGS all and whole, one refs: line of its references after its said by line when it carries any and never what a finding digested, and one short mark, details: present, on a standing finding that carries details, never the details text; CONCLUDED OR DROPPED (one line each); FROM BEFORE THE CHANGE old entries shown apart with a footer naming how many and the read of one whole; and the rhythm line labeled rhythm:, the one line ctx rhythm current prints",
        "  the view compresses: every unit#<unit>/ of the loaded unit prints as ~/, named once per page by the legend line that ends the map block, legend: ~/ stands for unit#<unit>/ (ctx unit get prints the full address); the ref units keep their addresses full; the item reads (ctx unit get, lane show) and stored data stay full, and a ~/ token copied into a write refuses naming its full address; a literal ~/ in stored prose (a home path) prints the same, never escaped",
    ] {
        assert!(
            load_text.contains(line),
            "load help missing {line:?}: {load_text}"
        );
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
        "ctx unit refs-to: quiet old alias of ctx unit refers: the referrers of a unit or a full address",
        "  answers as ctx unit refers <address>: a unit slug target becomes its unit#<unit> address, a full address is read as given; --all reads every unit, closed ones included, and --json prints the rows as JSON",
        "  exit codes: 0 referrers listed; 1 no referrer, or a bad argument; 2 a storage failure",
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
    std::fs::write(store.join("items/a"), b"what: \"a\"\n").expect("the first record");
    std::fs::write(store.join("items/b"), b"what: \"b\"\n").expect("the second record");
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
    if cfg!(unix) {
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
    }
    let failed = support::case("store-check-failed-upkeep");
    store_clean_fixture(&failed);
    {
        let _wrapped = support::wrapper_fail(
            &failed.root,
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
            &failed.root,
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
            "ctx store check: name every record that breaks its container's current declaration, or a named declaration file it would break, or with --leftovers what the store's storage holds beyond its records' keys, and with --sweep clear it\n",
            "\n",
            "usage:\n",
            "  ctx store check <container> [--declaration=<file>] | --leftovers [--sweep [--dry-run] [--delete]]\n",
            "\n",
            "help:\n",
            "  prints one line per record and field, <container>/<id>: <field>: <reason>, for a required field absent, a value outside its one-of set, a shape other than the declared one, or a leftover field the declaration no longer names; declarations change forward only, so a record breaking a later declaration is fixed by its next write (set, or --unset=<field> for a leftover)\n",
            "  --declaration=<file> reads a declaration from a file through the same validator an install reads, without a live declaration needed, and names the records that file would break: the check before an update applies a changed declaration, its file named as the extension folder gives it, rc 1 when any record would break, nothing written\n",
            "  a file under a declared container that is no record is named by its key, <container>/<id>: not a record: <reason>, after the good records and never as a refusal that names nothing; a container's check prints it and exits rc 1, and list prints it and exits rc 0, its --json records holding the good records alone and a strays array naming each key and reason\n",
            "  --leftovers reads the store's own storage instead, a whole read only probe and the records of the declared containers: one line per kind found beyond the records' keys, root: <kind>: <count> (<bytes> bytes), the kinds stray files, folders outside the key shape, empty folders (one an older release left after a container drop; a drop now removes its folder with its last record), symbolic links, special files, unreadable folders, lock or write remnants, keys the key rule refuses (a file named as a record whose name the key rule refuses), names holding a newline (counted with their bytes, never parsed), records of no declared container (a record under a container no declaration names), and stray files under a declared container (a file under a declared container that is no record), the declaration container and the reserved declaration and trace areas never counted; it names no path and removes nothing; a driver that keeps no file tree refuses rc 2 (ERR_CAPABILITY_UNSUPPORTED)\n",
            "  --leftovers --sweep clears it: every kind beyond the records' keys moved into a backup stamped for the run, or with --delete removed outright with no backup kept, records of no declared container and stray files under a declared container moved into the same stamped backup tree or deleted with --delete, a folder holding no record below it moved or removed whole as one item and counted as emptied, a declared record, a declaration, a trace, or a removal record never touched; a folder it cannot read or enter is never moved or removed, in either form, nor any folder above it, but left untouched and named; a name holding a newline in its reach refuses the sweep rc 2, the dry run too, since the sweep never parses such a name; it prints one line per kind swept, root: <kind>: <count> (<bytes> bytes), root: folders emptied: <n> and root: unreadable folders left: <n> when any, then one closing line: swept: moved <n> items (<bytes> bytes) into the backup stamped <stamp> and emptied <e> folders, swept: deleted ... with no backup kept, or swept: nothing beyond the records; nothing moved, a line ending , leaving <n> unreadable folders untouched (their rights need fixing) when the sweep left any (swept: nothing moved, leaving ... when only those remain); a second run moves nothing\n",
            "  --sweep --dry-run takes no lock, writes nothing, and prints the same lines, its closing line saying what the run would do (dry run: would move ...); the human's word comes before a sweep, the dry run first\n",
            "  exit codes: 0 every record conforms, nothing lies beyond the keys (nothing printed), or the sweep or its dry run completed; 1 a record does not, something lies beyond the keys, or a usage error (--dry-run or --delete without --sweep among them); an undeclared or dropped container rc 1 (ERR_ENTITY_NOT_FOUND); 2 a storage failure (a name holding a newline in the sweep's reach, or an item the sweep cannot move or remove, which stops it, its line naming the kind and the items swept before it, which stay swept)\n",
            "  example: ctx store check notes\n",
            "  example: ctx store check notes --declaration=catalog/notes/containers/notes\n",
            "  example: ctx store check --leftovers --sweep --dry-run\n",
        ),
        "store check help exact bytes"
    );
    for part in [
        "lock or write remnants, keys the key rule refuses (a file named as a record whose name the key rule refuses), names holding a newline (counted with their bytes, never parsed), records of no declared container (a record under a container no declaration names), and stray files under a declared container (a file under a declared container that is no record)",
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
        "NUDGE: the record's storage holds {items} ({bytes} bytes) beyond its records; the human's word comes first: tell them, show them the dry run ctx unit migrate --sweep --dry-run --all, and sweep only on their word, moving the leftovers into a backup or deleting them (--delete)\n"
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
        "ctx unit migrate: the record's sweep: move what the record's storage holds beyond its records into a backup, or delete it; the whole workspace migration is ctx migrate's steps\n",
        "\n",
        "usage:\n",
        "  ctx unit migrate --sweep [--dry-run] [--delete] <unit> [<unit>...]\n",
        "  ctx unit migrate --sweep [--dry-run] [--delete] --all\n",
        "\n",
        "help:\n",
        "  --sweep runs the sweep alone: what the record's storage holds beyond its records (the keys the unit verbs read: its unit record, its scopes, notes, waits, findings, entries, lanes, and lane journal entries) is moved into a backup stamped for the run, or with --delete removed outright with no backup kept; it takes every kind the storage diagnostic names (ctx unit diagnose --leftovers): stray files, folders outside the key shape, empty folders, symbolic links (moved as links, never followed), special files, lock or write remnants, keys the root shadows, keys outside the record rules, such as old lane scratch under a unit, and keys the key rule refuses, a key folder holding no record below it moved or removed whole as one item and counted as emptied; at record format 2 the sweep also names and sweeps records of no declared container, the key-shaped records the unit verbs do not read, into the same backup or out of existence with --delete, and says records where a document drawer says documents; the reserved declaration and trace areas are never leftovers; a folder it cannot read or enter is never moved or removed, in either form, nor any folder above it: the sweep leaves it untouched and names it, its lines ending leaving <n> unreadable folders untouched (their rights need fixing); a name holding a newline, which the diagnostic counts, refuses the run rc 2, the dry run too, since the sweep never parses such a name\n",
        "  --sweep sweeps each named unit (one the storage layer holds), or with --all every first key segment of the storage layer's root and deprecated root, each under its unit lock, closed units included, then with --all what lies at the top of the roots outside every unit folder; it prints one line per unit, unit <unit>: ..., a first key segment holding no unit record labelled outside the units, key segment <segment>: ..., and one line for the top of the roots, outside the units: ..., each with every kind swept, its count and bytes, and the folders emptied, then one closing line: the items and bytes moved and the backup's stamp, or deleted with no backup kept; a second run moves nothing\n",
        "  --sweep --dry-run computes the same sweep, takes no lock, writes nothing, and prints the same lines, its closing line saying what the run would do; the human's word comes before a sweep, the dry run first\n",
        "  on a document drawer the sweep refuses rc 1 before any walk when the installed unit declaration does not declare the state unsearched (at record format 2 the unit declaration record _decl/unit admits it), and rc 1 before anything of it is swept, the dry run alike, for a unit or key prefix whose keys the storage layer holds in both roots\n",
        "  a refusal midway first prints the line of every unit swept before it and one line with the run total swept before the stop and the backup's stamp when one was made (stopped: swept <n> items before the stop, moved into the backup stamped <stamp>, stopped: swept <n> items before the stop, deleted with no backup kept, or stopped: nothing swept before the stop, the dry run's close saying would stop after n items; nothing written), then the refusal, the units swept before it staying swept; a hangup, an interrupt, or a termination stops the sweep: the verb sends its children a termination, waits for them, names the stop on one line, and exits 129, 130, or 143\n",
        "  a unit named twice is swept once; a symbolic link at a document's key path stops only its own unit's sweep, the refusal naming the path, other units still sweep under --all, and the run exits rc 2 after reporting it; a folder is counted emptied only when removal actually empties it, so a folder that stays is not counted\n",
        "  the whole workspace migration (converting records and old files to format 2) is ctx migrate; this verb keeps the sweep\n",
        "  a sweep run (never a dry run) holds back the leftovers nudge of ctx unit list while it sweeps, so no listing measures during the sweep, its mark carrying the verb's pid so a mark whose verb is gone holds nothing back, and lets the next listing measure again once it ends or is stopped by a signal\n",
        "  exit codes: 0 swept or nothing to do; 1 a bare call, a bad argument, an unknown unit, or a unit or key prefix whose keys the storage layer holds in both roots or, on a document drawer, a unit declaration that does not declare the state unsearched; 2 a storage failure (a name holding a newline in the sweep's reach, or an item the sweep cannot move or remove, which stops it, its line naming the kind and the items swept before it, which stay swept; a storage layer without the sweep refuses); 129, 130, or 143 a sweep stopped by a signal\n",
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
        "a key folder holding no record below it moved or removed whole as one item and counted as emptied",
        "a folder it cannot read or enter is never moved or removed, in either form, nor any folder above it: the sweep leaves it untouched and names it",
        "a name holding a newline, which the diagnostic counts, refuses the run rc 2, the dry run too",
        "a first key segment holding no unit record labelled outside the units, key segment <segment>: ...",
        "on a document drawer the sweep refuses rc 1 before any walk when the installed unit declaration does not declare the state unsearched",
        "a unit or key prefix whose keys the storage layer holds in both roots",
        "stopped: swept <n> items before the stop, moved into the backup stamped <stamp>",
        "a hangup, an interrupt, or a termination stops the sweep",
        "the whole workspace migration (converting records and old files to format 2) is ctx migrate; this verb keeps the sweep",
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
    let _wrapped = support::wrapper_log(&case.root, &log);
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
        let _wrapped =
            support::wrapper_fail_on(&case.root, "storage.sweep", "--prefix=g-b/", line, 2);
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
        let _wrapped = support::wrapper_log(&case.root, &log);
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
        let _wrapped =
            support::wrapper_fail_on(&case.root, "storage.sweep", "--prefix=g-b/", line, 2);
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
    if cfg!(unix) {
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
    let _wrapped = support::wrapper_fail_log(&case.root, "storage.leftovers", line, 2, &log);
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
    let _blocked_wrapped = support::wrapper_log(&blocked.root, &blocked_log);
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
            &swept.root,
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
        let _wrapped = support::wrapper_mutate_leftovers(
            &claimed.root,
            &stamp_path(&claimed),
            "claim",
            other,
            None,
        );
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
    let _wrapped = support::wrapper_log(&case.root, &log);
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

// ---------------------------------------------------------------------------
// The lanes and rhythms family's direct engine tests: the command line's own
// retiring rows and the app and view layers of the retired logic rows.

const LR_SELECT: &str = "select: match the request against each use when; a propose match is proposed and waits for the human's confirm, an auto match applies and says so; no match runs the design loop (@rhythms default); read a rhythm with ctx rhythm show <name>";
const LR_AUTHORING_LINE: &str = "authoring | builtin | use when: a human wants a new extension or wants to change one, from a declarations-only idea to a program that ships | activation: propose";

fn lr_purpose(name: &str) -> &'static str {
    match name {
        "goal" => "--goal (the deliverable or decision the lane feeds, and where it stops)",
        "branch" => "--branch (the checkout or worktree and its branch, at a commit)",
        "writes" => "--writes (read only, or the roots it edits and how it commits)",
        "scope" => "--scope (a step or question with its exit condition)",
        "report" => "--report (a section the report owes: its name and what it carries)",
        other => panic!("no purpose for {other}"),
    }
}

fn lr_missing(flags: &[&str]) -> String {
    let parts: Vec<&str> = flags.iter().map(|f| lr_purpose(f)).collect();
    format!(
        "lane create: error: missing {}; the brief comes only as flags, stdin is never read: ctx lane help create (ERR_INVALID_ARGUMENT)\n",
        parts.join(", ")
    )
}

fn lr_lane_defaults() -> Vec<(&'static str, &'static str)> {
    vec![
        ("goal", "the test lane goal; it stops at its report"),
        ("branch", "the sandbox checkout on its current branch"),
        ("writes", "read only"),
        (
            "scope",
            "answer the test question; stop when it is answered",
        ),
        ("report", "FINDINGS :: each answer with its grounding"),
    ]
}

fn lr_lane_flags(extra: &[&str]) -> Vec<String> {
    let mut given: Vec<&str> = Vec::new();
    for e in extra {
        if let Some(rest) = e.strip_prefix("--") {
            let name = rest.split(['=', ' ']).next().unwrap_or("");
            if !name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase()) {
                given.push(name);
            }
        }
    }
    let mut out: Vec<String> = Vec::new();
    for (name, value) in lr_lane_defaults() {
        if !given.contains(&name) {
            out.push(format!("--{name}={value}"));
        }
    }
    out.extend(extra.iter().map(|s| (*s).to_string()));
    out
}

fn lr_lane_args(unit: &str, lane: &str, flags: &[String]) -> Vec<String> {
    let mut args = vec![unit.to_string(), lane.to_string()];
    args.extend(flags.iter().cloned());
    args
}

fn lr_lane_run(case: &support::Case, verb: &str, args: &[String]) -> (Vec<u8>, Vec<u8>, i32) {
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    case.lane(verb, &refs)
}

fn lr_prompt(unit: &str, lane: &str) -> String {
    format!(
        "You are a dispatched subagent working lane {lane} of unit {unit}. Your full brief is the lane recipe: read it first and follow it exactly: ctx lane show {unit} {lane} recipe\nHard rules: never use /tmp or any path outside the workspace; scratch only under .contexture/tmp/{unit}/{lane}/; a harness permission prompt for a path outside the workspace is the signal to stop and report, never an ask to reach. Every raw shell command runs through ctx run <cmd>, or piped through it, and ctx verbs run directly; never leave a background process running when you finish; a command that hangs is stopped, never abandoned. The record only through ctx: your record writes are your lane journal and your report, plus only what the recipe's write scope adds.\nReturn a short summary only; the report carries the substance.\n"
    )
}

fn lr_created_output(unit: &str, lane: &str, replaced: bool) -> String {
    let act = if replaced { "replaced" } else { "created" };
    format!(
        "lane {act}: {lane} in {unit}\n\ndispatch prompt (the subagent's launch message; never stored):\n{}",
        lr_prompt(unit, lane)
    )
}

fn lr_recipe_path(unit: &str, lane: &str) -> String {
    format!(".contexture/units/{unit}/lanes/{lane}/recipe.md")
}

fn lr_read_recipe(case: &support::Case, unit: &str, lane: &str) -> String {
    let path = case.root.join(lr_recipe_path(unit, lane));
    text(&std::fs::read(path).expect("the stored recipe"))
}

fn lr_minimal_recipe(
    unit: &str,
    lane: &str,
    goal: &str,
    branch: &str,
    writes: &str,
    scope: &str,
    report: &str,
) -> String {
    format!(
        "@recipe {lane}\n  UNIT: {unit}\n  LANE: {lane}\n  BRANCH: {branch}\n\nGOAL ::\n  {goal}\n\nSCOPE ::\n  1. {scope}\n\nBOUNDARY (hard rules) ::\n  1. never use /tmp or any path outside the workspace; scratch only under .contexture/tmp/{unit}/{lane}/; a harness permission prompt for a path outside the workspace is the signal to stop and report, never an ask to reach\n  2. every raw shell command runs through ctx run <cmd>, or piped through it, and ctx verbs run directly; never leave a background process running when you finish; a command that hangs is stopped, never abandoned\n  3. the record only through ctx: your record writes are your lane journal (ctx lane record {unit} {lane}) and your report (ctx lane report {unit} {lane}), plus only what the write scope adds\n  4. write scope: {writes}\n  5. a decision within this recipe is yours: decide it and journal it; a wall or a decision beyond it is drift: stop and report, never improvise past it\n\nBOOT (read only, before any work) ::\n  the loader's law layer and both overlays (AGENTS.md, AGENTS.workspace.md, AGENTS.local.md); ctx unit load {unit} until a page reads complete; this recipe (ctx lane show {unit} {lane} recipe); every REF it names, and each TASKS and DECISIONS item whole (ctx unit get <path>, the path everything after unit# in the address), since the load carries only the live journal and the open tasks whole. Your first lane journal entry is the load receipt: the refs loaded ride as --ref lines on that entry, never one per line inside the WHAT; an unresolved REF is a brief defect: stop and report it.\n\nJOURNAL ::\n  ctx lane record {unit} {lane} at action granularity as things happen: every command whose result is not obvious, every claim, decision point, and drift notice; each WHAT carries the action, its result, and why the next step follows; an entry awaiting an act outside the lane carries --thread.\n\nREPORT (ctx lane report {unit} {lane}, the body on stdin; self-sufficient: the dispatcher reads only the report) ::\n  @report {lane}\n  VERDICT :: done, partial, or drifted, with one line why\n  each section opens at column 0 as <NAME> ::, its text on that line or its body indented two spaces below, so unit#{unit}/lane/{lane}/report/<NAME> resolves it (ctx unit get {unit}/lane/{lane}/report/<NAME>)\n  {report}\n  The report and the journal land no matter the outcome; return a short summary only.\n"
    )
}

fn lr_full_recipe(lane: &str) -> String {
    format!(
        "@recipe {lane}\n  UNIT: sem-unit\n  LANE: {lane}\n  BRANCH: the sandbox checkout on its current branch\n  RHYTHM: probe 1 OPEN\n\nGOAL ::\n  the test lane goal; it stops at its report\n\nSCOPE ::\n  1. answer the test question; stop when it is answered\n\nFACTS ::\n  a fact one\n  a fact two\n\nSUBSTRATE ::\n  the sandbox holds the shipped base alone\n\nBOUNDARY (hard rules) ::\n  1. never use /tmp or any path outside the workspace; scratch only under .contexture/tmp/sem-unit/{lane}/; a harness permission prompt for a path outside the workspace is the signal to stop and report, never an ask to reach\n  2. every raw shell command runs through ctx run <cmd>, or piped through it, and ctx verbs run directly; never leave a background process running when you finish; a command that hangs is stopped, never abandoned\n  3. the record only through ctx: your record writes are your lane journal (ctx lane record sem-unit {lane}) and your report (ctx lane report sem-unit {lane}), plus only what the write scope adds\n  4. write scope: read only\n  5. a decision within this recipe is yours: decide it and journal it; a wall or a decision beyond it is drift: stop and report, never improvise past it\n\nBOOT (read only, before any work) ::\n  the loader's law layer and both overlays (AGENTS.md, AGENTS.workspace.md, AGENTS.local.md); ctx unit load sem-unit until a page reads complete; this recipe (ctx lane show sem-unit {lane} recipe); every REF it names, and each TASKS and DECISIONS item whole (ctx unit get <path>, the path everything after unit# in the address), since the load carries only the live journal and the open tasks whole. Your first lane journal entry is the load receipt: the refs loaded ride as --ref lines on that entry, never one per line inside the WHAT; an unresolved REF is a brief defect: stop and report it.\n\nJOURNAL ::\n  ctx lane record sem-unit {lane} at action granularity as things happen: every command whose result is not obvious, every claim, decision point, and drift notice; each WHAT carries the action, its result, and why the next step follows; an entry awaiting an act outside the lane carries --thread.\n\nREPORT (ctx lane report sem-unit {lane}, the body on stdin; self-sufficient: the dispatcher reads only the report) ::\n  @report {lane}\n  VERDICT :: done, partial, or drifted, with one line why\n  each section opens at column 0 as <NAME> ::, its text on that line or its body indented two spaces below, so unit#sem-unit/lane/{lane}/report/<NAME> resolves it (ctx unit get sem-unit/lane/{lane}/report/<NAME>)\n  FINDINGS :: each answer with its grounding\n  The report and the journal land no matter the outcome; return a short summary only.\n"
    )
}

fn lr_rhythm_file(name: &str, use_when: &str, activation: &str, gates: &[(&str, &str)]) -> String {
    let mut out = format!("@rhythm {name}\n  use when: {use_when}\n  activation: {activation}\n");
    for (i, (gate, outcome)) in gates.iter().enumerate() {
        out.push_str(&format!("  {}. {gate}: {outcome}\n", i + 1));
    }
    out
}

fn lr_probe_two() -> String {
    lr_rhythm_file(
        "probe",
        "the suite needs an index line",
        "propose",
        &[
            ("OPEN", "the workspace probe gate"),
            ("CLOSE", "the workspace probe close gate"),
        ],
    )
}

fn lr_lane_writes_nothing(case: &support::Case, unit: &str, lane: &str, label: &str) {
    for (art, bytes) in case.lane_files(unit, lane) {
        assert!(bytes.is_none(), "{label} wrote {art}");
    }
}

#[test]
fn lane_create_refusals_print_todays_lines_and_write_nothing() {
    let _serial = support::serial();
    let case = support::case("lr-create-refusals");
    case.unit("sem-unit");
    case.unit("x-unit");
    case.plant_rhythm_module();
    case.write(
        ".contexture/rhythms/probe.md",
        record_rhythm_probe_three().as_bytes(),
    );
    let args = |unit: &str, lane: &str, flags: &[String]| lr_lane_args(unit, lane, flags);
    let mut cases: Vec<(&str, Vec<String>, String)> = Vec::new();
    cases.push((
        "no flags",
        args("sem-unit", "r-lane", &[]),
        lr_missing(&["goal", "branch", "writes", "scope", "report"]),
    ));
    let two = vec![
        "--goal=g".to_string(),
        "--branch=b".to_string(),
        "--writes=w".to_string(),
    ];
    cases.push((
        "missing two flags",
        lr_lane_args("sem-unit", "r-lane", &two),
        lr_missing(&["scope", "report"]),
    ));
    cases.push((
        "empty value",
        args("sem-unit", "r-lane", &lr_lane_flags(&["--goal="])),
        lr_missing(&["goal"]),
    ));
    let mut twice = lr_lane_flags(&[]);
    twice.push("--writes=again".to_string());
    cases.push((
        "single flag twice",
        args("sem-unit", "r-lane", &twice),
        "lane create: error: --writes given twice; it takes one value (ERR_INVALID_ARGUMENT)\n"
            .to_string(),
    ));
    let mut no_value = lr_lane_flags(&[]);
    no_value.push("--fact".to_string());
    cases.push((
        "ending in a flag with no value",
        args("sem-unit", "r-lane", &no_value),
        "lane create: error: --fact needs a value (ERR_INVALID_ARGUMENT)\n".to_string(),
    ));
    let mut unknown = lr_lane_flags(&[]);
    unknown.push("--bogus=1".to_string());
    cases.push((
        "unknown flag",
        args("sem-unit", "r-lane", &unknown),
        "lane create: error: unknown option '--bogus=1' (ERR_INVALID_ARGUMENT)\n".to_string(),
    ));
    let mut extra = vec!["extra".to_string()];
    extra.extend(lr_lane_flags(&[]));
    cases.push((
        "extra argument",
        args("sem-unit", "r-lane", &extra),
        "lane create: error: unexpected argument 'extra' (ERR_INVALID_ARGUMENT)\n".to_string(),
    ));
    cases.push((
        "malformed unit",
        args("bad.unit", "r-lane", &lr_lane_flags(&[])),
        "lane create: error: malformed unit 'bad.unit' (ERR_INVALID_ARGUMENT)\n".to_string(),
    ));
    cases.push((
        "malformed lane",
        args("sem-unit", "bad.lane", &lr_lane_flags(&[])),
        "lane create: error: malformed lane 'bad.lane' (ERR_INVALID_ARGUMENT)\n".to_string(),
    ));
    cases.push((
        "malformed task",
        args("sem-unit", "r-lane", &lr_lane_flags(&["--task=probe-task"])),
        "lane create: error: malformed task 'probe-task': a task is unit#<unit>/task/<slug> (ERR_INVALID_ARGUMENT)\n".to_string(),
    ));
    cases.push((
        "empty task",
        args("sem-unit", "r-lane", &lr_lane_flags(&["--task="])),
        "lane create: error: malformed task '': a task is unit#<unit>/task/<slug> (ERR_INVALID_ARGUMENT)\n".to_string(),
    ));
    cases.push((
        "malformed decision",
        args("sem-unit", "r-lane", &lr_lane_flags(&["--decision=unit#x-unit/entry/bad slug"])),
        "lane create: error: malformed decision 'unit#x-unit/entry/bad slug': a decision is unit#<unit>/entry/<slug> (ERR_INVALID_ARGUMENT)\n".to_string(),
    ));
    cases.push((
        "empty decision",
        args("sem-unit", "r-lane", &lr_lane_flags(&["--decision="])),
        "lane create: error: malformed decision '': a decision is unit#<unit>/entry/<slug> (ERR_INVALID_ARGUMENT)\n".to_string(),
    ));
    cases.push((
        "malformed rhythm",
        args(
            "sem-unit",
            "r-lane",
            &lr_lane_flags(&["--rhythm=probe one OPEN"]),
        ),
        "ERROR: RHYTHM step malformed: one\n".to_string(),
    ));
    cases.push((
        "rhythm gate its step does not read",
        args(
            "sem-unit",
            "r-lane",
            &lr_lane_flags(&["--rhythm=probe 1 WRONG"]),
        ),
        "ERROR: RHYTHM step 1 of probe reads OPEN, not WRONG\n".to_string(),
    ));
    cases.push((
        "carriage return in value",
        args("sem-unit", "r-lane", &lr_lane_flags(&["--goal=a carriage\rreturn"])),
        "lane create: error: --goal holds a carriage return; the dialect is LF (ERR_INVALID_ARGUMENT)\n".to_string(),
    ));
    cases.push((
        "newline in value",
        args("sem-unit", "r-lane", &lr_lane_flags(&["--scope=first line\nsecond line"])),
        "lane create: error: --scope holds a newline; each value is one line (ERR_INVALID_ARGUMENT)\n".to_string(),
    ));
    for (label, words, want) in &cases {
        failed(label, lr_lane_run(&case, "create", words), want, 1);
        lr_lane_writes_nothing(&case, "sem-unit", "r-lane", label);
    }
}

#[test]
fn lane_create_replace_refusals_keep_artifacts_byte_equal() {
    let _serial = support::serial();
    let case = support::case("lr-create-replace");
    case.unit("sem-unit");
    case.unit("x-unit");
    case.plant_rhythm_module();
    case.write(
        ".contexture/rhythms/probe.md",
        record_rhythm_probe_three().as_bytes(),
    );
    let created = lr_lane_run(
        &case,
        "create",
        &lr_lane_args("sem-unit", "sub-lane", &lr_lane_flags(&[])),
    );
    ok(
        "seed sub-lane",
        created,
        &lr_created_output("sem-unit", "sub-lane", false),
    );
    let body = "VERDICT :: done\nFINDINGS :: the stored findings";
    let report_arg = format!("--body={body}");
    ok(
        "seed report",
        lr_lane_run(
            &case,
            "report",
            &["sem-unit".into(), "sub-lane".into(), report_arg],
        ),
        &format!(
            "lane report written: sub-lane in sem-unit ({} bytes)\n",
            body.len() + 1
        ),
    );
    let before = case.lane_files("sem-unit", "sub-lane");
    let repl = |extra: &[&str]| -> Vec<String> {
        let mut a = vec![
            "sem-unit".to_string(),
            "sub-lane".to_string(),
            "--replace".to_string(),
        ];
        a.extend(lr_lane_flags(extra));
        a
    };
    let refusal = |msg: &str| format!("lane create: error: {msg} (ERR_INVALID_ARGUMENT)\n");
    let miss = |flags: &[&str]| lr_missing(flags);
    let mut variants: Vec<(&str, Vec<String>, String)> = Vec::new();
    let mut end_no_value = repl(&[]);
    end_no_value.push("--fact".to_string());
    variants.push((
        "37 ending in flag with no value",
        end_no_value,
        refusal("--fact needs a value"),
    ));
    let mut rep_twice = repl(&[]);
    rep_twice.push("--replace".to_string());
    variants.push((
        "38 replace twice",
        rep_twice,
        refusal("--replace given twice"),
    ));
    let mut single_twice = repl(&[]);
    single_twice.push("--writes=again".to_string());
    variants.push((
        "39 single flag twice",
        single_twice,
        refusal("--writes given twice; it takes one value"),
    ));
    variants.push((
        "40 missing two flags",
        vec![
            "sem-unit".into(),
            "sub-lane".into(),
            "--replace".into(),
            "--goal=g".into(),
            "--branch=b".into(),
            "--writes=w".into(),
        ],
        miss(&["scope", "report"]),
    ));
    let mut replace_value = repl(&[]);
    replace_value.push("--replace=x".to_string());
    variants.push((
        "41 replace given a value",
        replace_value,
        refusal("unknown option '--replace=x'"),
    ));
    variants.push((
        "42 carriage return in value",
        repl(&["--goal=a carriage\rreturn"]),
        refusal("--goal holds a carriage return; the dialect is LF"),
    ));
    variants.push((
        "43 decision no journal holds",
        repl(&["--decision=unit#x-unit/entry/2026-09-27-no-d"]),
        "lane create: error: ref 'unit#x-unit/entry/2026-09-27-no-d': target not found (ERR_ENTITY_NOT_FOUND)\n".to_string(),
    ));
    variants.push((
        "44 malformed decision",
        repl(&["--decision=unit#x-unit/entry/bad slug"]),
        refusal("malformed decision 'unit#x-unit/entry/bad slug': a decision is unit#<unit>/entry/<slug>"),
    ));
    let mut malformed_lane = vec![
        "sem-unit".to_string(),
        "bad.lane".to_string(),
        "--replace".to_string(),
    ];
    malformed_lane.extend(lr_lane_flags(&[]));
    variants.push((
        "45 malformed lane",
        malformed_lane,
        refusal("malformed lane 'bad.lane'"),
    ));
    variants.push((
        "46 malformed rhythm",
        repl(&["--rhythm=probe one OPEN"]),
        "ERROR: RHYTHM step malformed: one\n".to_string(),
    ));
    variants.push((
        "47 malformed task",
        repl(&["--task=probe-task"]),
        refusal("malformed task 'probe-task': a task is unit#<unit>/task/<slug>"),
    ));
    let mut malformed_unit = vec![
        "bad.unit".to_string(),
        "sub-lane".to_string(),
        "--replace".to_string(),
    ];
    malformed_unit.extend(lr_lane_flags(&[]));
    variants.push((
        "48 malformed unit",
        malformed_unit,
        refusal("malformed unit 'bad.unit'"),
    ));
    variants.push((
        "49 newline in value",
        repl(&["--scope=first line\nsecond line"]),
        refusal("--scope holds a newline; each value is one line"),
    ));
    variants.push((
        "50 ref no owner holds",
        repl(&["--ref=unit#x-unit/entry/2026-09-27-nope"]),
        "lane create: error: ref 'unit#x-unit/entry/2026-09-27-nope': target not found (ERR_ENTITY_NOT_FOUND)\n".to_string(),
    ));
    variants.push((
        "51 rhythm gate step does not read",
        repl(&["--rhythm=probe 1 WRONG"]),
        "ERROR: RHYTHM step 1 of probe reads OPEN, not WRONG\n".to_string(),
    ));
    variants.push((
        "52 task no backlog holds",
        repl(&["--task=unit#x-unit/task/no-task"]),
        "lane create: error: ref 'unit#x-unit/task/no-task': target not found (ERR_ENTITY_NOT_FOUND)\n".to_string(),
    ));
    variants.push((
        "53 empty decision",
        repl(&["--decision="]),
        refusal("malformed decision '': a decision is unit#<unit>/entry/<slug>"),
    ));
    variants.push((
        "54 empty task",
        repl(&["--task="]),
        refusal("malformed task '': a task is unit#<unit>/task/<slug>"),
    ));
    variants.push(("55 empty value", repl(&["--goal="]), miss(&["goal"])));
    let mut extra = repl(&[]);
    extra.push("extra".to_string());
    variants.push((
        "56 extra argument",
        extra,
        refusal("unexpected argument 'extra'"),
    ));
    let mut unknown = repl(&[]);
    unknown.push("--bogus=1".to_string());
    variants.push((
        "57 unknown flag",
        unknown,
        refusal("unknown option '--bogus=1'"),
    ));
    variants.push((
        "58 no flag and recipe on stdin",
        vec!["sem-unit".into(), "sub-lane".into(), "--replace".into()],
        miss(&["goal", "branch", "writes", "scope", "report"]),
    ));
    for (label, words, want) in &variants {
        failed(label, lr_lane_run(&case, "create", words), want, 1);
        assert_eq!(
            case.lane_files("sem-unit", "sub-lane"),
            before,
            "{label} changed an artifact"
        );
    }
    // row 59: a value that is not UTF-8 names its flag and keeps the recipe byte equal
    let mut raw: Vec<Vec<u8>> = vec![
        b"sem-unit".to_vec(),
        b"sub-lane".to_vec(),
        b"--replace".to_vec(),
    ];
    for flag in lr_lane_flags(&[]) {
        if !flag.starts_with("--goal=") {
            raw.push(flag.into_bytes());
        }
    }
    let mut bad_goal = b"--goal=".to_vec();
    bad_goal.push(0xff);
    raw.push(bad_goal);
    failed(
        "59 value not UTF-8",
        case.lane_raw("create", &raw),
        "lane create: error: goal is not valid UTF-8 (ERR_INVALID_ARGUMENT)\n",
        1,
    );
    assert_eq!(
        case.lane_files("sem-unit", "sub-lane"),
        before,
        "59 changed an artifact"
    );
    // row 60: replace in a CLOSED unit refuses and leaves every artifact byte equal
    case.unit("cl-unit");
    let closed_created = lr_lane_run(
        &case,
        "create",
        &lr_lane_args("cl-unit", "cl-lane", &lr_lane_flags(&[])),
    );
    ok(
        "seed closed lane",
        closed_created,
        &lr_created_output("cl-unit", "cl-lane", false),
    );
    case.plant(
        "cl-unit",
        "state",
        "status: CLOSED\ncurrent_anchor: A1\nobjective: \"the closed unit\"\nrepos: []\n",
    );
    let closed_before = case.lane_files("cl-unit", "cl-lane");
    failed(
        "60 closed unit replace",
        lr_lane_run(&case, "create", &lr_lane_args("cl-unit", "cl-lane", &lr_lane_flags(&["--replace", "--goal=changed"]))),
        "lane.create: error: unit 'cl-unit' is CLOSED; a closed unit takes no writes (ERR_UNIT_CLOSED)\n",
        1,
    );
    assert_eq!(
        case.lane_files("cl-unit", "cl-lane"),
        closed_before,
        "60 changed an artifact"
    );
}

#[test]
fn lane_create_report_sections_refuse_unaddressable_and_name_alone_forms() {
    let _serial = support::serial();
    let case = support::case("lr-create-sections");
    case.unit("sem-unit");
    let unaddressable = |name: &str, fix: &str| {
        format!(
            "lane create: error: report section '{name}' is not an addressable name: a letter or digit, then letters, digits, underscore, dash; write '{fix} :: <what it carries>' (ERR_INVALID_ARGUMENT)\n"
        )
    };
    let alone = |name: &str| {
        format!(
            "lane create: error: report section '{name}' is a name alone: a --report value is the section's name, ' :: ', and what it carries; write '{name} :: <what it carries>' (ERR_INVALID_ARGUMENT)\n"
        )
    };
    for (label, value, want) in [
        (
            "spaces",
            "CALLERS AND MORE :: what it carries",
            unaddressable("CALLERS AND MORE", "CALLERS-AND-MORE"),
        ),
        (
            "leading dash",
            "-LEADING :: what it carries",
            unaddressable("-LEADING", "SECTION--LEADING"),
        ),
        (
            "dotted",
            "DOTTED.NAME :: what it carries",
            unaddressable("DOTTED.NAME", "DOTTED-NAME"),
        ),
        (
            "empty name",
            " :: what it carries",
            unaddressable("", "SECTION-"),
        ),
        ("glued space", "A ::B", unaddressable("A ::B", "A---B")),
        ("glued colons", "A :::", unaddressable("A :::", "A----")),
        (
            "glued twice",
            "A ::B ::C",
            unaddressable("A ::B ::C", "A---B---C"),
        ),
        ("name alone", "FINDINGS", alone("FINDINGS")),
        ("lowercase alone", "findings", alone("findings")),
        ("dashed alone", "the-rest", alone("the-rest")),
    ] {
        let flag = format!("--report={value}");
        failed(
            label,
            lr_lane_run(
                &case,
                "create",
                &lr_lane_args("sem-unit", "section-lane", &lr_lane_flags(&[&flag])),
            ),
            &want,
            1,
        );
        lr_lane_writes_nothing(&case, "sem-unit", "section-lane", label);
    }
    // an addressable name with the separator passes and stores the line
    let flag = "--report=CALLERS_2 :: what it carries";
    ok(
        "addressable name",
        lr_lane_run(
            &case,
            "create",
            &lr_lane_args("sem-unit", "section-ok", &lr_lane_flags(&[flag])),
        ),
        &lr_created_output("sem-unit", "section-ok", false),
    );
    assert!(
        lr_read_recipe(&case, "sem-unit", "section-ok")
            .contains("  CALLERS_2 :: what it carries\n"),
        "the recipe did not hold the named section"
    );
    ok(
        "name alone with separator at end",
        lr_lane_run(
            &case,
            "create",
            &lr_lane_args(
                "sem-unit",
                "bare-ok",
                &lr_lane_flags(&["--report=FINDINGS ::"]),
            ),
        ),
        &lr_created_output("sem-unit", "bare-ok", false),
    );
    assert!(
        lr_read_recipe(&case, "sem-unit", "bare-ok").contains("  FINDINGS ::\n"),
        "the recipe did not hold the bare section head"
    );
}

#[test]
fn lane_create_prints_created_and_replaced_blocks_and_prompt_without_storing_prompt() {
    let _serial = support::serial();
    let case = support::case("lr-create-print");
    case.unit("sem-unit");
    case.plant_rhythm_module();
    case.write(
        ".contexture/rhythms/probe.md",
        record_rhythm_probe_three().as_bytes(),
    );
    let minimal_flags = vec![
        "--goal=g".to_string(),
        "--branch=b".to_string(),
        "--writes=w".to_string(),
        "--scope=s".to_string(),
        "--report=FINDINGS :: f".to_string(),
    ];
    ok(
        "create minimal",
        lr_lane_run(
            &case,
            "create",
            &lr_lane_args("sem-unit", "min-lane", &minimal_flags),
        ),
        &lr_created_output("sem-unit", "min-lane", false),
    );
    let recipe = lr_read_recipe(&case, "sem-unit", "min-lane");
    assert_eq!(
        recipe,
        lr_minimal_recipe("sem-unit", "min-lane", "g", "b", "w", "s", "FINDINGS :: f"),
        "minimal recipe bytes"
    );
    assert!(
        !recipe.contains("dispatch prompt") && !recipe.contains("You are a dispatched subagent"),
        "the stored recipe carried the prompt"
    );
    let body = "VERDICT :: done\nFINDINGS :: the stored findings";
    let report_arg = format!("--body={body}");
    ok(
        "write minimal report",
        lr_lane_run(
            &case,
            "report",
            &["sem-unit".into(), "min-lane".into(), report_arg],
        ),
        &format!(
            "lane report written: min-lane in sem-unit ({} bytes)\n",
            body.len() + 1
        ),
    );
    let report_before = case.lane_files("sem-unit", "min-lane");
    let mut replace_flags = minimal_flags.clone();
    replace_flags[0] = "--goal=the second brief".to_string();
    replace_flags.push("--replace".to_string());
    ok(
        "replace minimal",
        lr_lane_run(
            &case,
            "create",
            &lr_lane_args("sem-unit", "min-lane", &replace_flags),
        ),
        &lr_created_output("sem-unit", "min-lane", true),
    );
    let replaced = lr_read_recipe(&case, "sem-unit", "min-lane");
    assert_eq!(
        replaced,
        lr_minimal_recipe(
            "sem-unit",
            "min-lane",
            "the second brief",
            "b",
            "w",
            "s",
            "FINDINGS :: f"
        ),
        "replaced recipe bytes"
    );
    let after = case.lane_files("sem-unit", "min-lane");
    assert_eq!(
        after
            .iter()
            .filter(|(a, _)| *a != "recipe")
            .cloned()
            .collect::<Vec<_>>(),
        report_before
            .iter()
            .filter(|(a, _)| *a != "recipe")
            .cloned()
            .collect::<Vec<_>>(),
        "replace changed the journal or report"
    );
    failed(
        "existing lane without replace",
        lr_lane_run(&case, "create", &lr_lane_args("sem-unit", "min-lane", &minimal_flags)),
        "lane.create: error: lane 'min-lane' already exists in unit 'sem-unit' (ERR_ENTITY_EXISTS)\n",
        1,
    );
    assert_eq!(
        lr_read_recipe(&case, "sem-unit", "min-lane"),
        replaced,
        "existing refusal changed the recipe"
    );
    // --replace in the leading position rewrites whole and keeps the journal and report byte equal
    let mut leading = vec!["--replace".to_string()];
    leading.extend(minimal_flags.iter().cloned());
    leading[1] = "--goal=the third brief".to_string();
    ok(
        "replace leading",
        lr_lane_run(
            &case,
            "create",
            &lr_lane_args("sem-unit", "min-lane", &leading),
        ),
        &lr_created_output("sem-unit", "min-lane", true),
    );
    let third = lr_read_recipe(&case, "sem-unit", "min-lane");
    assert_eq!(
        third,
        lr_minimal_recipe(
            "sem-unit",
            "min-lane",
            "the third brief",
            "b",
            "w",
            "s",
            "FINDINGS :: f"
        ),
        "leading replace recipe bytes"
    );
    let after_leading = case.lane_files("sem-unit", "min-lane");
    assert_eq!(
        after_leading
            .iter()
            .filter(|(a, _)| *a != "recipe")
            .cloned()
            .collect::<Vec<_>>(),
        report_before
            .iter()
            .filter(|(a, _)| *a != "recipe")
            .cloned()
            .collect::<Vec<_>>(),
        "leading replace changed the journal or report"
    );
}

#[test]
fn lane_create_accepts_flag_forms_minimal_and_odd_values_verbatim() {
    let _serial = support::serial();
    let case = support::case("lr-create-forms");
    case.unit("sem-unit");
    case.plant_rhythm_module();
    case.write(
        ".contexture/rhythms/probe.md",
        record_rhythm_probe_three().as_bytes(),
    );
    let equal_form = vec![
        "--goal=the test lane goal; it stops at its report",
        "--branch=the sandbox checkout on its current branch",
        "--writes=read only",
        "--scope=answer the test question; stop when it is answered",
        "--report=FINDINGS :: each answer with its grounding",
        "--rhythm=probe 1 OPEN",
        "--fact=a fact one",
        "--fact=a fact two",
        "--substrate=the sandbox holds the shipped base alone",
    ];
    let spaced_form = vec![
        "--goal",
        "the test lane goal; it stops at its report",
        "--branch",
        "the sandbox checkout on its current branch",
        "--writes",
        "read only",
        "--scope",
        "answer the test question; stop when it is answered",
        "--report",
        "FINDINGS :: each answer with its grounding",
        "--rhythm",
        "probe 1 OPEN",
        "--fact",
        "a fact one",
        "--fact",
        "a fact two",
        "--substrate",
        "the sandbox holds the shipped base alone",
    ];
    let full_args = |flags: &[&str]| -> Vec<String> {
        let mut a = vec!["sem-unit".to_string(), "full-lane".to_string()];
        a.extend(flags.iter().map(|s| (*s).to_string()));
        a
    };
    let want_full = lr_full_recipe("full-lane");
    ok(
        "full equal forms",
        lr_lane_run(&case, "create", &full_args(&equal_form)),
        &lr_created_output("sem-unit", "full-lane", false),
    );
    assert_eq!(
        lr_read_recipe(&case, "sem-unit", "full-lane"),
        want_full,
        "full recipe bytes"
    );
    let recipe = lr_read_recipe(&case, "sem-unit", "full-lane");
    assert_eq!(
        recipe
            .split('\n')
            .filter(|l| l.starts_with("  RHYTHM:"))
            .collect::<Vec<_>>(),
        vec!["  RHYTHM: probe 1 OPEN"],
        "RHYTHM line"
    );
    assert_eq!(
        recipe.lines().filter(|l| !l.is_empty() && !l.starts_with(' ')).collect::<Vec<_>>(),
        vec![
            "@recipe full-lane",
            "GOAL ::",
            "SCOPE ::",
            "FACTS ::",
            "SUBSTRATE ::",
            "BOUNDARY (hard rules) ::",
            "BOOT (read only, before any work) ::",
            "JOURNAL ::",
            "REPORT (ctx lane report sem-unit full-lane, the body on stdin; self-sufficient: the dispatcher reads only the report) ::",
        ],
        "full recipe blocks"
    );
    case.remove_dir(".contexture/units/sem-unit/lanes/full-lane");
    ok(
        "full spaced forms",
        lr_lane_run(&case, "create", &full_args(&spaced_form)),
        &lr_created_output("sem-unit", "full-lane", false),
    );
    assert_eq!(
        lr_read_recipe(&case, "sem-unit", "full-lane"),
        want_full,
        "spaced and equal flag forms composed different bytes"
    );
    // rows 69 and 75: a minimal flag set, the boundary sentence and background rule, no storage location
    let minimal = vec![
        "--goal=g".to_string(),
        "--branch=b".to_string(),
        "--writes=w".to_string(),
        "--scope=s".to_string(),
        "--report=FINDINGS :: f".to_string(),
    ];
    ok(
        "minimal create",
        lr_lane_run(
            &case,
            "create",
            &lr_lane_args("sem-unit", "min-lane", &minimal),
        ),
        &lr_created_output("sem-unit", "min-lane", false),
    );
    let recipe = lr_read_recipe(&case, "sem-unit", "min-lane");
    assert_eq!(
        recipe.lines().filter(|l| !l.is_empty() && !l.starts_with(' ')).collect::<Vec<_>>(),
        vec![
            "@recipe min-lane",
            "GOAL ::",
            "SCOPE ::",
            "BOUNDARY (hard rules) ::",
            "BOOT (read only, before any work) ::",
            "JOURNAL ::",
            "REPORT (ctx lane report sem-unit min-lane, the body on stdin; self-sufficient: the dispatcher reads only the report) ::",
        ],
        "minimal recipe block order"
    );
    for (present, label) in [
        ("  RHYTHM:", "rhythm"),
        ("\nFACTS ::", "facts"),
        ("\nSUBSTRATE ::", "substrate"),
        ("\nREFS ::", "refs"),
        ("\nTASKS:", "tasks"),
        ("\nDECISIONS:", "decisions"),
    ] {
        assert!(
            !recipe.contains(present),
            "minimal recipe carried {label}: {recipe}"
        );
    }
    assert!(
        recipe.contains("never use /tmp or any path outside the workspace") && recipe.contains("a harness permission prompt for a path outside the workspace is the signal to stop and report, never an ask to reach"),
        "minimal recipe lacks the boundary sentence"
    );
    assert_eq!(
        recipe.lines().filter(|l| l.contains("never leave a background process running when you finish; a command that hangs is stopped, never abandoned")).collect::<Vec<_>>().len(),
        1,
        "minimal recipe background rule count"
    );
    for leak in [
        ".contexture/units/",
        "/lanes/",
        ".contexture/config",
        "config.lock",
        ".contexture/modules",
        "state.md",
        "backlog.md",
        "journal.md",
        "knowledge.md",
        "report.md",
        "recipe.md",
    ] {
        assert!(
            !recipe.contains(leak),
            "minimal recipe leaked {leak}: {recipe}"
        );
    }
    let planted = "--fact=the record sits in .contexture/units/x";
    ok(
        "planted fact lane",
        lr_lane_run(
            &case,
            "create",
            &lr_lane_args("sem-unit", "leak-lane", &lr_lane_flags(&[planted])),
        ),
        &lr_created_output("sem-unit", "leak-lane", false),
    );
    assert!(
        lr_read_recipe(&case, "sem-unit", "leak-lane")
            .contains("  the record sits in .contexture/units/x\n"),
        "the planted fact did not land as given"
    );
    // row 70: %s, a backslash, and a double quote read back verbatim
    let odd = r#"a %s format, a \ backslash, a "double quote", and a \n kept literal"#;
    let odd_goal = format!("--goal={odd}");
    let odd_fact = format!("--fact={odd}");
    let odd_report = format!("--report=SECTION :: {odd}");
    ok(
        "odd values create",
        lr_lane_run(
            &case,
            "create",
            &lr_lane_args(
                "sem-unit",
                "odd-lane",
                &lr_lane_flags(&[&odd_goal, &odd_fact, &odd_report]),
            ),
        ),
        &lr_created_output("sem-unit", "odd-lane", false),
    );
    let odd_recipe = lr_read_recipe(&case, "sem-unit", "odd-lane");
    assert!(
        odd_recipe.contains(&format!("\nGOAL ::\n  {odd}\n")),
        "odd goal: {odd_recipe}"
    );
    assert!(
        odd_recipe.contains(&format!("\nFACTS ::\n  {odd}\n")),
        "odd fact: {odd_recipe}"
    );
    assert!(
        odd_recipe.contains(&format!("report/<NAME>)\n  SECTION :: {odd}\n")),
        "odd report: {odd_recipe}"
    );
}

#[test]
fn lane_create_help_forms_print_the_table_and_refuse_misplaced_flags() {
    let _serial = support::serial();
    let case = support::case("lr-create-help");
    case.plant_lane_module();
    let table = case.cli(&["lane", "help", "create"]);
    assert_eq!(table.2, 0, "lane create help rc");
    assert_eq!(text(&table.1), "", "lane create help stderr");
    let table_text = text(&table.0);
    assert!(
        table_text.starts_with("ctx lane create: quiet old alias of ctx unit lane delegate: create a subagent lane from its brief parameters\n\nusage:\n  ctx lane create <unit> <lane-slug> --goal=\"...\" --branch=\"...\" --writes=\"...\" --scope=\"...\"... --report=\"...\"... [--ref=...]... [--task=unit#<unit>/scope/<slug>]... [--decision=unit#<unit>/entry/<slug>]... [--rhythm=\"<name> <N> <GATE>\"] [--fact=\"...\"]... [--substrate=\"...\"] [--replace]\n\nhelp:\n"),
        "lane create help header and usage: {table_text}"
    );
    for line in [
        "  the dispatcher's act: answers as ctx unit lane delegate <unit> <lane>: composes the lane's brief from the brief parameters, stores the lane record inside its unit with an empty journal, and prints the dispatch prompt; each flag takes --name=value or --name value",
        "  options:",
        "  --goal=\"...\"         required: the deliverable or decision the lane feeds, and where it stops; the one aim every step serves",
        "  --branch=\"...\"       required: the checkout or worktree and its branch, at a commit; where the subagent reads, edits, and commits",
        "  --writes=\"...\"       required: read only, or the roots it edits and how it commits; the write scope, so an edit outside it is drift",
        "  --scope=\"...\"        required, repeatable: a step or question with its exit condition, in order; the verb numbers the steps, so a value carries no number",
        "  --report=\"...\"       required, repeatable: a section the report owes, its name and what it carries, written NAME :: what it carries; the dispatcher reads only the report; a value that is a name alone with no \" ::\", or whose name is not a letter or digit then letters, digits, underscore, dash, refuses rc 1 (ERR_INVALID_ARGUMENT) naming the fix, nothing written",
        "  --ref=...            repeatable: a pointer the subagent reads at boot, a full address <owner>#<path> its owner's get answers (a short or legacy form refuses naming its full address); the brief slices context, never dumps it",
        "  --task=unit#<unit>/scope/<slug>   repeatable: a scope the lane works, checked to exist; its objective stands in the scope, and the old unit#<unit>/task/<slug> address still answers",
        "  --decision=unit#<unit>/entry/<slug>   repeatable: an old entry holding a decision the lane honors, checked to exist",
        "  --rhythm=\"<name> <N> <GATE>\"   the process in force, checked against the rhythm copy in effect; delegate stores it in the unit's rhythm_stamp field and the brief's rhythm line, and the answer prints the next gate",
        "  --fact=\"...\"         repeatable: one isolated constraint from the dispatcher's context, kept one per line",
        "  --substrate=\"...\"    where code, tests, and commits land, and what stays untouched (a worktree lane)",
        "  --replace            rewrite an unstarted lane's brief whole from the flags, every check rerun, its journal and report kept; it takes no value; a started lane (its journal holding an entry or a report) refuses rc 1 (ERR_INVALID_TRANSITION), a started lane taking a new lane; a lane that does not exist refuses rc 1 (ERR_ENTITY_NOT_FOUND); given twice refuses",
        "  stdin is never read: the brief comes only as flags, and the verb writes the fixed blocks itself (the boundary, the boot, the journal, and the report), so no dispatcher forgets them",
        "  every value is one line of valid UTF-8 (a newline, a carriage return, or another byte refuses naming the flag); an empty value counts as missing, while an empty --ref, --task, or --decision refuses as malformed, as every REF write does; a flag that is not repeatable given twice refuses; a missing required flag refuses naming each with its purpose; a refusal writes nothing",
        "  an existing lane refuses rc 1 (ERR_ENTITY_EXISTS) with its brief unchanged unless --replace is given for an unstarted lane; a CLOSED unit refuses rc 1; every ref, task, and decision is looked up through its owner's get before the write, a missing one refusing rc 1 (ERR_ENTITY_NOT_FOUND)",
        "  example: ctx lane create my-unit gather-cache --goal=\"map the cache callers for the cache task; stop at the report\" --branch=\"the workspace checkout on main at abc1234\" --writes=\"read only\" --scope=\"list every caller of the cache; done when each names its file and symbol\" --report=\"CALLERS :: each caller with its file and symbol\"",
        "  the dispatch prompt it prints, its three lines quoted (a re-dispatch fills <unit> and <lane>): \"You are a dispatched subagent working lane <lane> of unit <unit>. Your full brief is the lane's brief: read it first and follow it exactly: ctx unit load <unit> --lane=<lane> (brief: unit#<unit>/lane/<lane>/brief)\" \"Hard rules: never use /tmp or any path outside the workspace; scratch only under .contexture/tmp/<unit>/<lane>/; a harness permission prompt for a path outside the workspace is the signal to stop and report, never an ask to reach. Every raw shell command runs through ctx run <cmd>, or piped through it, and ctx verbs run directly; never leave a background process running when you finish; a command that hangs is stopped, never abandoned. The record only through ctx: your record writes are your lane journal and your report, plus only what the brief's write scope adds.\" \"Return a short summary only; the report carries the substance.\"",
    ] {
        assert!(table_text.contains(line), "lane create help missing {line:?}: {table_text}");
    }
    for flag in ["--help", "-h"] {
        let got = case.cli(&["lane", "create", flag]);
        assert_eq!(got.2, 0, "lane create {flag} rc");
        assert_eq!(text(&got.1), "", "lane create {flag} stderr");
        assert_eq!(text(&got.0), table_text, "lane create {flag} bytes");
    }
    let usage = "usage: ctx lane create <unit> <lane-slug> --goal=... --branch=... --writes=... --scope=... --report=... [optional flags] (ctx lane help create)\n";
    for args in [
        vec!["lane", "create"],
        vec!["lane", "create", "--hospital"],
        vec!["lane", "create", "sem-unit"],
    ] {
        failed(&format!("lane create {args:?}"), case.cli(&args), usage, 1);
    }
    failed(
        "lane create help after unit",
        case.cli(&["lane", "create", "sem-unit", "--help"]),
        "lane create: error: unknown option '--help' (ERR_INVALID_ARGUMENT)\n",
        1,
    );
    failed(
        "lane create --help after lane",
        case.cli(&["lane", "create", "sem-unit", "h-lane", "--help"]),
        "lane create: error: unknown option '--help' (ERR_INVALID_ARGUMENT)\n",
        1,
    );
    failed(
        "lane create -h after lane",
        case.cli(&["lane", "create", "sem-unit", "h-lane", "-h"]),
        "lane create: error: unknown option '-h' (ERR_INVALID_ARGUMENT)\n",
        1,
    );
    failed(
        "lane create help word after lane",
        case.cli(&["lane", "create", "sem-unit", "h-lane", "help"]),
        "lane create: error: unexpected argument 'help' (ERR_INVALID_ARGUMENT)\n",
        1,
    );
    lr_lane_writes_nothing(&case, "sem-unit", "h-lane", "lane create help refusals");
}

#[test]
fn lane_record_thread_and_newline_checks_refuse_with_todays_lines() {
    let _serial = support::serial();
    let case = support::case("lr-record-refusals");
    case.unit("x-unit");
    ok(
        "seed x-lane",
        lr_lane_run(
            &case,
            "create",
            &lr_lane_args("x-unit", "x-lane", &lr_lane_flags(&[])),
        ),
        &lr_created_output("x-unit", "x-lane", false),
    );
    let before = case.lane_files("x-unit", "x-lane");
    for thread in ["", "false", "true"] {
        let flag = format!("--thread={thread}");
        failed(
            &format!("thread {thread:?}"),
            case.lane(
                "record",
                &["x-unit", "x-lane", "--what=E5-T bad thread", &flag],
            ),
            &format!("ERROR: THREAD malformed: [{thread}] (what the lane awaits, or none)\n"),
            1,
        );
        assert_eq!(
            case.lane_files("x-unit", "x-lane"),
            before,
            "thread {thread:?} changed an artifact"
        );
    }
    for (label, args, want) in [
        (
            "newline --what",
            vec!["x-unit", "x-lane", "--what=one\ntwo"],
            "ERROR: embedded newline in --what (one line)\n",
        ),
        (
            "newline --thread",
            vec!["x-unit", "x-lane", "--what=ok", "--thread=a\nb"],
            "ERROR: embedded newline in --thread (one line)\n",
        ),
        (
            "newline --slug",
            vec!["x-unit", "x-lane", "--what=ok", "--slug=a\nb"],
            "ERROR: embedded newline in --slug (one line)\n",
        ),
        (
            "spaced --what unknown",
            vec!["x-unit", "x-lane", "--what", "x"],
            "lane record: error: unknown option '--what' (ERR_INVALID_ARGUMENT)\n",
        ),
    ] {
        failed(label, case.lane("record", &args), want, 1);
        assert_eq!(
            case.lane_files("x-unit", "x-lane"),
            before,
            "{label} changed an artifact"
        );
    }
    ok(
        "record lands in the lane journal",
        case.lane(
            "record",
            &[
                "x-unit",
                "x-lane",
                "--what=First lane event",
                "--slug=2026-09-27-l1",
            ],
        ),
        "lane entry recorded: 2026-09-27-l1 in x-unit/x-lane\n",
    );
    let shown = case.lane("show", &["x-unit", "x-lane", "journal"]);
    assert_eq!(shown.2, 0, "lane show journal rc");
    assert_eq!(text(&shown.1), "", "lane show journal stderr");
    assert!(
        text(&shown.0).contains("First lane event"),
        "lane journal missed the event: {}",
        text(&shown.0)
    );
    assert_eq!(
        text(&case.entry(&["list", "x-unit"]).0),
        "",
        "lane record wrote the unit journal"
    );
}

#[test]
fn lane_report_body_and_empty_forms_print_todays_lines() {
    let _serial = support::serial();
    let case = support::case("lr-report-body");
    case.unit("r-unit");
    ok(
        "seed r-lane",
        lr_lane_run(
            &case,
            "create",
            &lr_lane_args("r-unit", "r-lane", &lr_lane_flags(&[])),
        ),
        &lr_created_output("r-unit", "r-lane", false),
    );
    let body = "VERDICT :: done by the body\nFINDINGS :: the body findings";
    let arg = format!("--body={body}");
    ok(
        "report --body lands",
        case.lane("report", &["r-unit", "r-lane", &arg]),
        &format!(
            "lane report written: r-lane in r-unit ({} bytes)\n",
            body.len() + 1
        ),
    );
    let shown = case.lane("show", &["r-unit", "r-lane", "report"]);
    assert_eq!(shown.2, 0, "show report rc");
    assert_eq!(text(&shown.1), "", "show report stderr");
    assert_eq!(text(&shown.0), format!("{body}\n"), "report read-back");
    let body2 = "VERDICT :: echo\nFINDINGS :: f\n";
    let arg2 = format!("--body={body2}");
    ok(
        "report --json echo",
        case.lane("report", &["r-unit", "r-lane", "--json", &arg2]),
        &format!(
            "{{\"unit\":\"r-unit\",\"lane\":\"r-lane\",\"bytes\":{}}}\n",
            body2.len()
        ),
    );
    assert!(
        case.lane("show", &["r-unit", "r-lane", "report"]).0 == body2.as_bytes(),
        "json write read-back"
    );
    let body3 = "VERDICT :: done\nFINDINGS :: stored\n\n@claim x1\n  VERDICT: \"from body\"\n";
    let arg3 = format!("--body={body3}");
    let echo = case.lane("report", &["r-unit", "r-lane", &arg3]);
    ok(
        "report body with claim echo",
        echo,
        &format!(
            "lane report written: r-lane in r-unit ({} bytes)\n",
            body3.len()
        ),
    );
    let echo_out = text(&case.lane("report", &["r-unit", "r-lane", &arg3]).0);
    assert!(
        !echo_out.contains("\"}"),
        "echo carried a JSON tail: {echo_out}"
    );
    assert_eq!(
        text(&case.lane("show", &["r-unit", "r-lane", "report"]).0),
        body3,
        "claim write read-back"
    );
    failed(
        "spaced --body",
        case.lane("report", &["r-unit", "r-lane", "--body", "VERDICT :: x"]),
        "lane report: error: unknown option '--body' (ERR_INVALID_ARGUMENT)\n",
        1,
    );
    let stored = case.lane_files("r-unit", "r-lane");
    let empty_line = "lane report: error: the report of lane r-lane is empty; a report is never empty, and it carries the sections its recipe names (ERR_INVALID_ARGUMENT)\n";
    for (label, arg) in [
        ("empty --body", "--body=".to_string()),
        ("newline body", "--body=\n\n".to_string()),
        ("spaces body", "--body=  \n\t\n".to_string()),
    ] {
        failed(
            label,
            case.lane("report", &["r-unit", "r-lane", &arg]),
            empty_line,
            1,
        );
        assert_eq!(
            case.lane_files("r-unit", "r-lane"),
            stored,
            "{label} changed an artifact"
        );
    }
    failed(
        "NUL body",
        case.lane(
            "report",
            &["r-unit", "r-lane", "--body=VERDICT :: done\u{0}"],
        ),
        "lane report: error: the report holds a NUL byte (ERR_INVALID_ARGUMENT)\n",
        1,
    );
    let mut raw: Vec<Vec<u8>> = vec![b"r-unit".to_vec(), b"r-lane".to_vec(), b"--body=".to_vec()];
    raw.last_mut().expect("the body flag").push(0xff);
    failed(
        "invalid UTF-8 body",
        case.lane_raw("report", &raw),
        "lane report: error: the report is not valid UTF-8 (ERR_INVALID_ARGUMENT)\n",
        1,
    );
    assert_eq!(
        case.lane_files("r-unit", "r-lane"),
        stored,
        "refused bodies changed an artifact"
    );
    failed(
        "report usage",
        case.lane("report", &[]),
        "usage: ctx lane report <unit> <lane-slug> [--body=\"...\" | stdin] [--json]\n",
        1,
    );
    failed(
        "report malformed unit",
        case.lane("report", &["bad.unit", "r-lane"]),
        "lane report: error: malformed unit 'bad.unit' (ERR_INVALID_ARGUMENT)\n",
        1,
    );
    failed(
        "report malformed lane",
        case.lane("report", &["r-unit", "bad.lane"]),
        "lane report: error: malformed lane 'bad.lane' (ERR_INVALID_ARGUMENT)\n",
        1,
    );
}

#[test]
fn lane_report_resolves_sections_by_name_and_holds_head_and_name_rules() {
    let _serial = support::serial();
    let case = support::case("lr-report-sections");
    case.unit("r-unit");
    let create = |lane: &str, flags: Vec<String>| {
        ok(
            &format!("create {lane}"),
            lr_lane_run(&case, "create", &lr_lane_args("r-unit", lane, &flags)),
            &lr_created_output("r-unit", lane, false),
        );
    };
    let write = |lane: &str, body: &str| -> (Vec<u8>, Vec<u8>, i32) {
        let arg = format!("--body={body}");
        case.lane("report", &["r-unit", lane, &arg])
    };
    // row 62: the template's REPORT block names VERDICT and CALLERS; a report resolves each by name
    let tpl_flags = lr_lane_flags(&["--report=CALLERS :: each caller with its file and symbol"]);
    create("tpl-lane", tpl_flags);
    let tpl_body = "@report tpl-lane\nVERDICT :: done, every caller mapped\nCALLERS :: c1 in a.ts#f\n  c2 in b.ts#g\n";
    ok(
        "template report",
        write("tpl-lane", tpl_body),
        &format!(
            "lane report written: tpl-lane in r-unit ({} bytes)\n",
            tpl_body.len()
        ),
    );
    assert_eq!(
        text(&case.lane("show", &["r-unit", "tpl-lane", "report"]).0),
        tpl_body,
        "template stored report"
    );
    let verdict = case.get(&["r-unit/lane/tpl-lane/report/VERDICT"]);
    assert_eq!(verdict.2, 0, "get VERDICT rc");
    assert_eq!(text(&verdict.1), "", "get VERDICT stderr");
    assert_eq!(
        text(&verdict.0),
        "VERDICT :: done, every caller mapped\n",
        "get VERDICT bytes"
    );
    let callers = case.get(&["r-unit/lane/tpl-lane/report/CALLERS"]);
    assert_eq!(callers.2, 0, "get CALLERS rc");
    assert_eq!(text(&callers.1), "", "get CALLERS stderr");
    assert_eq!(
        text(&callers.0),
        "CALLERS :: c1 in a.ts#f\n  c2 in b.ts#g\n",
        "get CALLERS bytes"
    );
    // row 76: heads read as the section's address reads them; last head rules and names resolve
    create("heads-lane", lr_lane_flags(&["--report=lower :: the rest"]));
    let stored = "VERDICT :: done\nlower :: the stored rest\n";
    ok(
        "heads seed",
        write("heads-lane", stored),
        &format!(
            "lane report written: heads-lane in r-unit ({} bytes)\n",
            stored.len()
        ),
    );
    let before = case.lane_files("r-unit", "heads-lane");
    let tail = "as its recipe names them; each opens at column 0 as NAME :: with its content (ERR_INVALID_ARGUMENT)\n";
    for (label, body, want) in [
        (
            "glued colons",
            "VERDICT ::done\nlower ::the rest\n",
            format!("lane report: error: the report of lane heads-lane lacks the sections VERDICT, lower, {tail}"),
        ),
        (
            "tabbed after colons",
            "VERDICT :: done\nlower ::\tthe rest\n",
            format!("lane report: error: the report of lane heads-lane lacks the sections lower, {tail}"),
        ),
        (
            "last head empty",
            "VERDICT :: done\nlower :: the rest\nlower ::\n",
            format!("lane report: error: the report of lane heads-lane leaves the sections lower empty, {tail}"),
        ),
    ] {
        failed(label, write("heads-lane", body), &want, 1);
        assert_eq!(case.lane_files("r-unit", "heads-lane"), before, "{label} changed an artifact");
    }
    let met = "VERDICT :: done\nlower ::\nlower :: \t\n  the rest\n";
    ok(
        "heads met",
        write("heads-lane", met),
        &format!(
            "lane report written: heads-lane in r-unit ({} bytes)\n",
            met.len()
        ),
    );
    assert_eq!(
        text(&case.lane("show", &["r-unit", "heads-lane", "report"]).0),
        met,
        "heads stored report"
    );
    let got_lower = case.get(&["r-unit/lane/heads-lane/report/lower"]);
    assert_eq!(got_lower.2, 0, "get lower rc");
    assert_eq!(text(&got_lower.1), "", "get lower stderr");
    assert_eq!(
        text(&got_lower.0),
        "lower :: \t\n  the rest\n",
        "get lower bytes"
    );
    let got_verdict = case.get(&["r-unit/lane/heads-lane/report/VERDICT"]);
    assert_eq!(got_verdict.2, 0, "get VERDICT 2 rc");
    assert_eq!(text(&got_verdict.1), "", "get VERDICT 2 stderr");
    assert_eq!(
        text(&got_verdict.0),
        "VERDICT :: done\n",
        "get VERDICT 2 bytes"
    );
    // row 77: every section name lane create admits is held, dashed and lowercase included
    create(
        "names-lane",
        lr_lane_flags(&[
            "--report=the-change :: what changed",
            "--report=lower :: the rest",
            "--report=CAPS :: the capital one",
        ]),
    );
    let seed =
        "VERDICT :: done\nthe-change :: the stored change\nlower :: the stored rest\nCAPS :: c\n";
    ok(
        "names seed",
        write("names-lane", seed),
        &format!(
            "lane report written: names-lane in r-unit ({} bytes)\n",
            seed.len()
        ),
    );
    let before = case.lane_files("r-unit", "names-lane");
    for (label, body, want) in [
        (
            "names missing and empty",
            "VERDICT :: done\nlower ::\nCAPS :: c\n",
            format!("lane report: error: the report of lane names-lane lacks the sections the-change and leaves lower empty, {tail}"),
        ),
        (
            "names lower missing and dashed empty",
            "VERDICT :: done\nthe-change ::\nCAPS :: c\n",
            format!("lane report: error: the report of lane names-lane lacks the sections lower and leaves the-change empty, {tail}"),
        ),
        (
            "names capital missing",
            "VERDICT :: done\nthe-change :: x\nlower :: y\n",
            format!("lane report: error: the report of lane names-lane lacks the sections CAPS, {tail}"),
        ),
    ] {
        failed(label, write("names-lane", body), &want, 1);
        assert_eq!(case.lane_files("r-unit", "names-lane"), before, "{label} changed an artifact");
    }
    let met_names = "VERDICT :: done\nthe-change ::\n  the core\nlower :: the rest\nCAPS :: c\n";
    ok(
        "names met",
        write("names-lane", met_names),
        &format!(
            "lane report written: names-lane in r-unit ({} bytes)\n",
            met_names.len()
        ),
    );
    assert_eq!(
        text(&case.lane("show", &["r-unit", "names-lane", "report"]).0),
        met_names,
        "names stored report"
    );
    let got_change = case.get(&["r-unit/lane/names-lane/report/the-change"]);
    assert_eq!(got_change.2, 0, "get the-change rc");
    assert_eq!(text(&got_change.1), "", "get the-change stderr");
    assert_eq!(
        text(&got_change.0),
        "the-change ::\n  the core\n",
        "get the-change bytes"
    );
    let got_name_lower = case.get(&["r-unit/lane/names-lane/report/lower"]);
    assert_eq!(got_name_lower.2, 0, "get lower names rc");
    assert_eq!(text(&got_name_lower.1), "", "get lower names stderr");
    assert_eq!(
        text(&got_name_lower.0),
        "lower :: the rest\n",
        "get lower names bytes"
    );
}

#[test]
fn lane_report_family_no_section_and_stopped_forms_print_todays_lines() {
    let _serial = support::serial();
    let case = support::case("lr-report-rules");
    case.unit("r-unit");
    let create = |lane: &str, flags: Vec<String>| {
        ok(
            &format!("create {lane}"),
            lr_lane_run(&case, "create", &lr_lane_args("r-unit", lane, &flags)),
            &lr_created_output("r-unit", lane, false),
        );
    };
    let write = |lane: &str, body: &str| -> (Vec<u8>, Vec<u8>, i32) {
        let arg = format!("--body={body}");
        case.lane("report", &["r-unit", lane, &arg])
    };
    let tail = "as its recipe names them; each opens at column 0 as NAME :: with its content (ERR_INVALID_ARGUMENT)\n";
    // row 78: both lists in recipe order, and each one-list form
    create(
        "rule-lane",
        lr_lane_flags(&[
            "--report=FINDINGS :: each answer with its grounding",
            "--report=OPEN :: anything the lane could not settle",
        ]),
    );
    let stored = "VERDICT :: done\nFINDINGS :: the stored findings\nOPEN :: nothing\n";
    ok(
        "rule seed",
        write("rule-lane", stored),
        &format!(
            "lane report written: rule-lane in r-unit ({} bytes)\n",
            stored.len()
        ),
    );
    let before = case.lane_files("r-unit", "rule-lane");
    for (label, body, want) in [
        (
            "both lists",
            "VERDICT :: done\nFINDINGS ::\n",
            format!("lane report: error: the report of lane rule-lane lacks the sections OPEN and leaves FINDINGS empty, {tail}"),
        ),
        (
            "missing only",
            "VERDICT :: done\n",
            format!("lane report: error: the report of lane rule-lane lacks the sections FINDINGS, OPEN, {tail}"),
        ),
        (
            "empty only",
            "VERDICT :: done\nFINDINGS :: f\nOPEN ::\n",
            format!("lane report: error: the report of lane rule-lane leaves the sections OPEN empty, {tail}"),
        ),
    ] {
        failed(label, write("rule-lane", body), &want, 1);
        assert_eq!(case.lane_files("r-unit", "rule-lane"), before, "{label} changed an artifact");
    }
    // row 80: a family section meets one numbered scene; an unmet family refuses as missing, never empty
    create(
        "fam-lane",
        lr_lane_flags(&["--report=SCENARIO_N :: one scene with its outcome"]),
    );
    let fam_line = format!(
        "lane report: error: the report of lane fam-lane lacks the sections SCENARIO_N, {tail}"
    );
    for (label, body) in [
        ("unmet family missing", "VERDICT :: done\nFINDINGS :: f\n"),
        (
            "unmet family empty",
            "VERDICT :: done\nFINDINGS :: f\nSCENARIO_1 ::\n",
        ),
    ] {
        failed(label, write("fam-lane", body), &fam_line, 1);
        assert!(
            case.lane_files("r-unit", "fam-lane")
                .iter()
                .all(|(art, bytes)| *art != "report" || bytes.is_none()),
            "{label} wrote a report"
        );
    }
    let met = "VERDICT :: done\nFINDINGS :: f\nSCENARIO_1 :: the first scene passed\n";
    ok(
        "family met",
        write("fam-lane", met),
        &format!(
            "lane report written: fam-lane in r-unit ({} bytes)\n",
            met.len()
        ),
    );
    assert_eq!(
        text(&case.lane("show", &["r-unit", "fam-lane", "report"]).0),
        met,
        "family stored report"
    );
    // row 81: a recipe naming no section gets the empty check alone: prose lands, an empty body refuses
    create("plain-lane", lr_lane_flags(&[]));
    case.write(
        ".contexture/units/r-unit/lanes/plain-lane/recipe.md",
        b"# a recipe with no report block\nMISSION\n  GOAL: \"no sections here\"\n",
    );
    let prose = "plain prose, with no section head at all\n";
    ok(
        "plain prose",
        write("plain-lane", prose),
        &format!(
            "lane report written: plain-lane in r-unit ({} bytes)\n",
            prose.len()
        ),
    );
    assert_eq!(
        text(&case.lane("show", &["r-unit", "plain-lane", "report"]).0),
        prose,
        "plain stored report"
    );
    failed(
        "plain empty body",
        write("plain-lane", "\n\n"),
        "lane report: error: the report of lane plain-lane is empty; a report is never empty, and it carries the sections its recipe names (ERR_INVALID_ARGUMENT)\n",
        1,
    );
    assert_eq!(
        text(&case.lane("show", &["r-unit", "plain-lane", "report"]).0),
        prose,
        "plain empty changed the report"
    );
    // row 79: a compliant report lands byte for byte, and a stopped lane's report with what was not reached is content
    create("body-lane", lr_lane_flags(&[]));
    let stopped = "@report stopped\nVERDICT :: partial, stopped after the first scope item\nFINDINGS :: the first item answered with its grounding\nNOT_REACHED :: the second scope item: the host was loaded, so the run stopped\n";
    ok(
        "stopped report",
        write("body-lane", stopped),
        &format!(
            "lane report written: body-lane in r-unit ({} bytes)\n",
            stopped.len()
        ),
    );
    assert_eq!(
        text(&case.lane("show", &["r-unit", "body-lane", "report"]).0),
        stopped,
        "stopped stored report"
    );
    let plain_compliant = "VERDICT :: done\nFINDINGS :: the findings\n";
    ok(
        "compliant report",
        write("body-lane", plain_compliant),
        &format!(
            "lane report written: body-lane in r-unit ({} bytes)\n",
            plain_compliant.len()
        ),
    );
    assert_eq!(
        text(&case.lane("show", &["r-unit", "body-lane", "report"]).0),
        plain_compliant,
        "compliant stored report"
    );
}

#[test]
fn lane_help_report_states_family_and_head_rule() {
    let _serial = support::serial();
    let case = support::case("lr-help-report");
    case.plant_lane_module();
    let table = case.cli(&["lane", "help", "report"]);
    assert_eq!(table.2, 0, "lane help report rc");
    assert_eq!(text(&table.1), "", "lane help report stderr");
    let help = text(&table.0);
    assert!(
        help.starts_with("ctx lane report: view or write the lane's report: quiet old alias of ctx unit get and ctx unit lane report\n\nusage:\n  ctx lane report <unit> <lane-slug> [--body=\"...\" | stdin] [--json]\n\nhelp:\n"),
        "lane help report header and usage: {help}"
    );
    for line in [
        "  view (no --body, terminal stdin, or --json): answers as ctx unit get <unit#<unit>/lane/<lane>/report> [--json], its sections as labelled parts; write (--body or stdin): answers as the whole report act ctx unit lane report <unit> <lane>, --body mapping its value as the whole body text written through that act",
        "  options:",
        "  --body=\"...\"         report content to write; a body that is empty or holds only whitespace and newlines refuses rc 1 (ERR_INVALID_ARGUMENT), never written and never read in its place",
        "  --json               output JSON format",
        "  a write prints one line with the stored size; a write into a CLOSED unit refuses rc 1; a body holding a NUL byte or bytes that are not valid UTF-8 refuses rc 1 (ERR_INVALID_ARGUMENT) before any write",
        "  the report must hold the sections its lane's brief names in its REPORT block, every name ctx unit lane delegate admits (a letter or digit, then letters, digits, underscore, dash, in either case), a name ending in _N naming a family met by one or more sections named by the stem and digits (SCENARIO_1 for SCENARIO_N; a name ending in _n or -N is a plain name): each opens at column 0 as NAME :: with the two colons ending the line or followed by a blank, as the section's address reads it, and with text after them or indented two spaces below; a name given twice is judged by its last head, the one its address reads; a named section missing or left empty refuses rc 1 (ERR_INVALID_ARGUMENT), one line naming every one in the brief's order, nothing written",
        "  a stopped lane still lands a compliant report: a section saying what was not reached and why is content",
        "  sections beyond the brief's REPORT block are kept as written; text before the first section head is kept under REPORT (BODY when a section is named REPORT), and a body with no section head at all is kept whole under REPORT; the report's landing closes the parent's wait on the lane as arrived; a later report written replaces the previous one with a trace",
        "  scripted reads: ctx lane show <unit> <lane-slug> report never reads stdin; with no --body, report reads stdin whenever stdin is not a terminal, so under an open pipe it waits for the writer to close, and a stdin of no bytes at all with no --body keeps the read",
    ] {
        assert!(help.contains(line), "lane help report missing {line:?}: {help}");
    }
    for flag in ["--help", "-h"] {
        let got = case.cli(&["lane", "report", flag]);
        assert_eq!(got.2, 0, "lane report {flag} rc");
        assert_eq!(text(&got.1), "", "lane report {flag} stderr");
        assert_eq!(text(&got.0), help, "lane report {flag} bytes");
    }
    let misplaced = case.cli(&["lane", "help", "report", "--help"]);
    assert_eq!(misplaced.2, 1, "lane help report --help rc");
    assert_eq!(text(&misplaced.0), "", "lane help report --help stdout");
    assert!(
        text(&misplaced.1)
            .starts_with("ctx: lane report: unknown subcommand: --help\nctx lane report: "),
        "lane help report --help stderr: {}",
        text(&misplaced.1)
    );
}

const LR_FORCE_JOURNAL: &str = "@entry 2026-09-27-force-1\n  ANCHOR: A1\n  WHAT: \"opens the probe\"\n  RHYTHM: probe 1 OPEN\n  THREAD: none\n\n@entry 2026-09-27-force-2\n  ANCHOR: A1\n  WHAT: \"closes it, rhythm: probe 9 X\"\n  RHYTHM: probe 2 CLOSE\n  THREAD: none\n\n@entry 2026-09-27-force-3\n  ANCHOR: A1\n  WHAT: \"an unstamped entry after the stamp\"\n  THREAD: none\n";
const LR_DONE_JOURNAL: &str = "@entry 2026-09-27-done-1\n  ANCHOR: A1\n  WHAT: \"gate OPEN\"\n  RHYTHM: probe 1 OPEN\n  THREAD: none\n\n@entry 2026-09-27-done-2\n  ANCHOR: A1\n  WHAT: \"gate CLOSE\"\n  RHYTHM: probe 2 CLOSE\n  THREAD: none\n\n@entry 2026-09-27-done-3\n  ANCHOR: A1\n  WHAT: \"gate LAND\"\n  RHYTHM: probe 3 LAND\n  THREAD: none\n";
const LR_FORCE_LINE: &str = "rhythm in force: probe at 2 CLOSE (entry 2026-09-27-force-2); next gate: 3 LAND: the workspace probe land gate";
const LR_DONE_LINE: &str =
    "rhythm completed: probe at its last gate 3 LAND (entry 2026-09-27-done-3)";
const LR_NONE_LINE: &str = "rhythm none in force in none-u: the design loop runs until the human confirms a rhythm (ctx rhythm list)";

const LR_FORCE_BOARD: &str = "board force-u: 3 live entries, 0 open tasks\nlegend: ~/ stands for unit#force-u/ (ctx unit get prints the full address)\n\n@entry 2026-09-27-force-1\n  ANCHOR: A1\n  WHAT: \"opens the probe\"\n  RHYTHM: probe 1 OPEN\n  THREAD: none\n\n@entry 2026-09-27-force-2\n  ANCHOR: A1\n  WHAT: \"closes it, rhythm: probe 9 X\"\n  RHYTHM: probe 2 CLOSE\n  THREAD: none\n\n@entry 2026-09-27-force-3\n  ANCHOR: A1\n  WHAT: \"an unstamped entry after the stamp\"\n  THREAD: none\nrhythm in force: probe at 2 CLOSE (entry 2026-09-27-force-2); next gate: 3 LAND: the workspace probe land gate\n";
const LR_DONE_BOARD: &str = "board done-u: 3 live entries, 0 open tasks\nlegend: ~/ stands for unit#done-u/ (ctx unit get prints the full address)\n\n@entry 2026-09-27-done-1\n  ANCHOR: A1\n  WHAT: \"gate OPEN\"\n  RHYTHM: probe 1 OPEN\n  THREAD: none\n\n@entry 2026-09-27-done-2\n  ANCHOR: A1\n  WHAT: \"gate CLOSE\"\n  RHYTHM: probe 2 CLOSE\n  THREAD: none\n\n@entry 2026-09-27-done-3\n  ANCHOR: A1\n  WHAT: \"gate LAND\"\n  RHYTHM: probe 3 LAND\n  THREAD: none\nrhythm completed: probe at its last gate 3 LAND (entry 2026-09-27-done-3)\n";
const LR_NONE_BOARD: &str = "board none-u: 0 live entries, 0 open tasks\nlegend: ~/ stands for unit#none-u/ (ctx unit get prints the full address)\nrhythm none in force in none-u: the design loop runs until the human confirms a rhythm (ctx rhythm list)\n";

fn lr_rhythm_fixture(case: &support::Case) {
    case.plant_rhythm_module();
    case.write(
        ".contexture/rhythms/probe.md",
        record_rhythm_probe_three().as_bytes(),
    );
    for unit in ["force-u", "done-u", "none-u"] {
        case.unit(unit);
    }
    case.plant("force-u", "journal", LR_FORCE_JOURNAL);
    case.plant("done-u", "journal", LR_DONE_JOURNAL);
    case.plant("none-u", "journal", "");
    case.plant(
        "none-u",
        "state",
        "status: ACTIVE\ncurrent_anchor: A1\nobjective: \"none-u test unit\"\nrepos: []\n",
    );
}

#[test]
fn unit_record_prints_next_and_last_gate_and_plain_one_line() {
    let _serial = support::serial();
    let case = support::case("lr-record-gate");
    case.unit("rec-u");
    case.plant_rhythm_module();
    case.write(
        ".contexture/rhythms/probe.md",
        record_rhythm_probe_three().as_bytes(),
    );
    ok(
        "first stamp",
        case.record(&["rec-u", "--what=opens", "--rhythm=probe 1 OPEN", "--slug=2026-09-27-rec-1"]),
        "recorded entry: 2026-09-27-rec-1\nrhythm: probe at 1 OPEN; next gate: 2 CLOSE: the workspace probe close gate\n",
    );
    ok(
        "second stamp",
        case.record(&["rec-u", "--what=closes", "--rhythm=probe 2 CLOSE", "--slug=2026-09-27-rec-2"]),
        "recorded entry: 2026-09-27-rec-2\nrhythm: probe at 2 CLOSE; next gate: 3 LAND: the workspace probe land gate\n",
    );
    ok(
        "last gate",
        case.record(&[
            "rec-u",
            "--what=lasts",
            "--rhythm=probe 3 LAND",
            "--slug=2026-09-27-rec-3",
        ]),
        "recorded entry: 2026-09-27-rec-3\nrhythm: probe at 3 LAND, its last gate\n",
    );
    ok(
        "plain one line",
        case.record(&["rec-u", "--what=plain", "--slug=2026-09-27-rec-4"]),
        "recorded entry: 2026-09-27-rec-4\n",
    );
}

#[test]
fn entry_list_json_carries_each_rhythm_after_its_group_and_null_when_unstamped() {
    let _serial = support::serial();
    let case = support::case("lr-entry-rhythm");
    lr_rhythm_fixture(&case);
    ok(
        "entry list json rhythm",
        case.entry(&["list", "force-u", "--json"]),
        "{\"unit\":\"force-u\",\"entries\":[{\"slug\":\"2026-09-27-force-1\",\"occurrence\":1,\"anchor\":\"A1\",\"what\":\"opens the probe\",\"group\":null,\"rhythm\":\"probe 1 OPEN\"},{\"slug\":\"2026-09-27-force-2\",\"occurrence\":1,\"anchor\":\"A1\",\"what\":\"closes it, rhythm: probe 9 X\",\"group\":null,\"rhythm\":\"probe 2 CLOSE\"},{\"slug\":\"2026-09-27-force-3\",\"occurrence\":1,\"anchor\":\"A1\",\"what\":\"an unstamped entry after the stamp\",\"group\":null,\"rhythm\":null}]}\n",
    );
}

#[test]
fn board_and_refresh_carry_the_rhythm_line_while_load_never_does() {
    let _serial = support::serial();
    let case = support::case("lr-board-lines");
    lr_rhythm_fixture(&case);
    case.use_noop_hooks();
    for (unit, want_board, line) in [
        ("force-u", LR_FORCE_BOARD, LR_FORCE_LINE),
        ("done-u", LR_DONE_BOARD, LR_DONE_LINE),
        ("none-u", LR_NONE_BOARD, LR_NONE_LINE),
    ] {
        ok(&format!("{unit} board"), case.board(&[unit]), want_board);
        let board_lines: Vec<&str> = want_board.lines().collect();
        assert_eq!(
            board_lines.last().copied(),
            Some(line),
            "{unit} board last line"
        );
        let refresh = case.refresh(&[unit]);
        ok(
            &format!("{unit} refresh"),
            refresh,
            &format!("{want_board}open threads: none\n"),
        );
        let loaded = load_all(&case, &[unit]);
        assert!(
            !loaded
                .lines()
                .any(|l| l.starts_with("rhythm ") || l == line),
            "{unit} load carried the rhythm line: {loaded}"
        );
        let pages = load_pages(&case, &[unit]);
        assert!(!pages.is_empty(), "{unit} load printed no page");
    }
    ok(
        "load none-u exact page",
        case.load(&["none-u", "1"]),
        "LOAD COMPLETE: pages 1/1\nunit-load none-u: 7 lines, 1 pages\n  state: lines 1-4 | page 1\n  backlog: lines 5-5 | page 1\n  knowledge: lines 6-6 | page 1\n  journal: lines 7-7 | page 1\nWRITE SCOPE: unit none-u + repos: []; ref units READ-ONLY\nlegend: ~/ stands for unit#none-u/ (ctx unit get prints the full address)\n\n[load none-u | state | page 1/1 | from state]\nstatus: ACTIVE\ncurrent_anchor: A1\nobjective: \"none-u test unit\"\nrepos: []\n(empty backlog)\n(empty knowledge)\nboard none-u: 0 live entries, 0 open tasks\nload complete: pages 1/1\n",
    );
}

#[test]
fn board_without_rhythm_module_prints_view_alone() {
    let _serial = support::serial();
    let case = support::case("lr-board-nomod");
    lr_rhythm_fixture(&case);
    ok("with module", case.board(&["force-u"]), LR_FORCE_BOARD);
    case.remove_rhythm_module();
    let alone = LR_FORCE_BOARD
        .strip_suffix(&format!("{LR_FORCE_LINE}\n"))
        .expect("the board's rhythm line");
    ok("without module", case.board(&["force-u"]), alone);
    let got = case.board(&["force-u"]);
    assert!(
        !text(&got.0).lines().any(|l| l.starts_with("rhythm ")),
        "board without module printed a rhythm line: {}",
        text(&got.0)
    );
}

#[test]
fn rhythm_list_argument_and_usage_refusals() {
    let _serial = support::serial();
    let case = support::case("lr-list-args");
    let usage = "Usage: ctx rhythm list\nhelp: ctx rhythm help\n";
    failed("one extra arg", case.rhythm("list", &["extra"]), usage, 1);
    failed(
        "two extra args",
        case.rhythm("list", &["extra", "more"]),
        usage,
        1,
    );
}

#[test]
fn no_rhythm_line_names_a_rhythm_folder_with_planted_control() {
    let _serial = support::serial();
    let case = support::case("lr-no-folder");
    case.plant_rhythm_module();
    case.unit("rec-u");
    case.write(".contexture/rhythms/probe.md", lr_probe_two().as_bytes());
    case.write(
        ".contexture/rhythms/nouse.md",
        b"@rhythm nouse\n  1. GO: the gate\n",
    );
    let mut said: Vec<String> = Vec::new();
    let mut take = |got: (Vec<u8>, Vec<u8>, i32)| {
        for line in text(&got.0).lines().chain(text(&got.1).lines()) {
            said.push(line.to_string());
        }
    };
    take(case.rhythm("list", &[]));
    take(case.rhythm("show", &["probe"]));
    take(case.rhythm("current", &["rec-u"]));
    take(case.board(&["rec-u"]));
    take(case.record(&[
        "rec-u",
        "--what=stamped",
        "--rhythm=probe 1 OPEN",
        "--slug=2026-09-27-b1",
    ]));
    for stamp in ["b 1 X", "nosuch 1 OPEN", "probe 7 OPEN", "probe 1 WRONG"] {
        let flag = format!("--rhythm={stamp}");
        take(case.record(&["rec-u", "--what=refused", &flag]));
    }
    take(case.rhythm("current", &["rec-u"]));
    take(case.board(&["rec-u"]));
    take(case.cli(&["rhythm", "help"]));
    for verb in ["list", "show", "current"] {
        take(case.cli(&["rhythm", "help", verb]));
    }
    take(case.cli(&["unit", "help", "record"]));
    assert!(said.len() > 30, "too few lines collected: {}", said.len());
    let matched: Vec<&String> = said
        .iter()
        .filter(|l| l.contains(".contexture/") || l.contains("rhythms/"))
        .collect();
    assert!(
        matched.is_empty(),
        "a line named a rhythm folder: {matched:?}"
    );
    let control = "a planted line naming .contexture/rhythms/probe.md";
    let mut combined = said.clone();
    combined.push(control.to_string());
    let planted: Vec<&String> = combined
        .iter()
        .filter(|l| l.contains(".contexture/") || l.contains("rhythms/"))
        .collect();
    assert_eq!(planted.len(), 1, "planted control count: {planted:?}");
}

fn no_leak_line(line: &str) -> bool {
    ![
        ".contexture/config",
        ".contexture/modules",
        ".contexture/storage.conf",
        ".contexture/store",
        ".contexture/units",
        ".contexture/tmp",
        "config.lock",
        "storage-moving",
        "state.md",
        "backlog.md",
        "journal.md",
        "knowledge.md",
        "recipe",
        "report.md",
    ]
    .iter()
    .any(|needle| line.contains(needle))
}

fn assert_no_leaks(label: &str, bytes: &[u8]) {
    let body = String::from_utf8_lossy(bytes);
    for line in body.lines() {
        assert!(
            no_leak_line(line),
            "{label}: a line named a drawer path: {line:?}"
        );
    }
}

fn config_bytes(case: &support::Case) -> Vec<u8> {
    std::fs::read(case.root.join(".contexture/config")).unwrap_or_default()
}

fn no_config_stage_or_lock(case: &support::Case) {
    let entries: Vec<String> = std::fs::read_dir(case.root.join(".contexture"))
        .expect("the drawer folder")
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    let stages: Vec<&String> = entries
        .iter()
        .filter(|n| n.starts_with("config.tmp."))
        .collect();
    assert!(stages.is_empty(), "a config stage stayed: {stages:?}");
    assert!(
        !case.root.join(".contexture/tmp/locks/config.lock").exists(),
        "a config lock stayed"
    );
}

fn plant_knobs(case: &support::Case, name: &str) {
    case.write(
        &format!(".contexture/modules/{name}/module"),
        b"# config: owner\n# description:\n# A module with no code.\n",
    );
    case.write(
        &format!(".contexture/modules/{name}/config"),
        b"mode: optional string one-of fast|slow default fast\n  Picks the mode.\nretries: optional integer min 1 max 9 default 3\n",
    );
}

fn declare_container(
    case: &support::Case,
    name: &str,
    description: &str,
    minting: &str,
    fields: &[&str],
) {
    let mut args: Vec<String> = vec![
        format!("containers/{name}"),
        format!("--description={description}"),
        format!("--minting={minting}"),
    ];
    for f in fields {
        args.push(format!("--add-fields={f}"));
    }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    ok(
        &format!("declare {name}"),
        case.store("put", &refs),
        &format!("{name}\n"),
    );
}

#[test]
fn config_owner_help_surfaces_teach_only_their_own_forms_without_leaks() {
    let _serial = support::serial();
    let case = support::case("cfg-owner-help");
    let forms: [&[&str]; 5] = [
        &["search", "config"],
        &["search", "config", "--help"],
        &["search", "config", "set", "--help"],
        &["store", "config"],
        &["store", "config", "schema", "--help"],
    ];
    for form in forms {
        let got = case.cli(form);
        assert_eq!(got.2, 0, "{form:?} rc, stderr: {}", text(&got.1));
        assert_eq!(text(&got.1), "", "{form:?} stderr");
        assert!(!got.0.is_empty(), "{form:?} printed no table");
        assert_no_leaks(&format!("{form:?}"), &got.0);
    }
    let owner = case.cli(&["search", "config"]);
    assert_eq!(owner.2, 0, "search config rc: {}", text(&owner.1));
    assert_eq!(text(&owner.1), "", "search config stderr");
    assert_eq!(
        text(&owner.0),
        "usage: ctx search config <subcommand> [args...]\nsubcommands:\n  load [--json]         show effective configuration for search\n  get <key>             read one configuration value for search\n  set <key> <value>     validate and write one configuration value for search\n  unset <key>           remove one configuration value for search\n  schema [--json]       show configuration schema for search\n",
        "the configuration owner table bytes"
    );
}

#[test]
fn bogus_module_named_config_is_rejected_at_discovery_even_with_the_config_builtin() {
    let _serial = support::serial();
    let case = support::case("config-shadow-check");
    case.write(
        ".contexture/modules/config/module",
        b"# summary: shadowing config\n# command: hi bin/hi\n",
    );
    case.write(".contexture/modules/config/help/hi", b"summary: hi\n");
    case.write(".contexture/modules/config/bin/hi", b"#!/bin/sh\necho hi\n");
    let help = case.cli(&["help"]);
    assert_eq!(help.2, 0, "help rc");
    assert_eq!(
        text(&help.1),
        "ctx: reserved name refused (shadow): config\n",
        "the bogus module named config is refused"
    );
    assert!(
        !text(&help.0).contains("shadowing config"),
        "the refused module was listed: {:?}",
        text(&help.0)
    );
}

#[test]
fn config_builtin_help_forms_answer_rc_zero_empty_stderr_and_no_leaks() {
    let _serial = support::serial();
    let case = support::case("cfg-builtin-help");
    let forms: [&[&str]; 16] = [
        &["config"],
        &["config", "--help"],
        &["config", "-h"],
        &["config", "help"],
        &["config", "help", "load"],
        &["config", "help", "get"],
        &["config", "help", "schema"],
        &["config", "help", "help"],
        &["config", "load", "--help"],
        &["config", "load", "-h"],
        &["config", "get", "--help"],
        &["config", "get", "-h"],
        &["config", "schema", "--help"],
        &["config", "schema", "-h"],
        &["config", "help", "--help"],
        &["config", "help", "-h"],
    ];
    for form in forms {
        let got = case.cli(form);
        assert_eq!(got.2, 0, "{form:?} rc, stderr: {}", text(&got.1));
        assert_eq!(text(&got.1), "", "{form:?} stderr");
        assert!(!text(&got.0).trim().is_empty(), "{form:?} printed no table");
        assert_no_leaks(&format!("{form:?}"), &got.0);
    }
    let top = case.cli(&["help"]);
    assert_eq!(top.2, 0, "help rc");
    assert!(text(&top.0).contains("ctx config load"));
    assert!(text(&top.0).contains("ctx config get"));
    assert!(text(&top.0).contains("ctx config schema"));
    let load_table = case.cli(&["config", "help", "load"]);
    let load_flag = case.cli(&["config", "load", "--help"]);
    assert_eq!(load_table.0, load_flag.0, "load help forms differ");
    let bare = case.cli(&["config"]);
    assert_eq!(bare.2, 0, "config help rc: {}", text(&bare.1));
    assert_eq!(text(&bare.1), "", "config help stderr");
    assert_eq!(
        text(&bare.0),
        "ctx config: inspect effective workspace configuration and declared schemas (read only)\n\nusage:\n  ctx config load [--module=<ns>] [--json]  assemble effective workspace configuration; unset keys without defaults are omitted\n  ctx config get <ns>.<key>                 read one effective configuration value by <namespace>.<key>\n  ctx config schema [<ns>] [--json]         show declared configuration schemas across core and modules\n  ctx config help [<sub-verb>]              show this summary or one sub-verb's detail\n\nnotes:\n  ctx config is read only; change settings through their owning verbs:\n  ctx store config, ctx search config, ctx run config, ctx extension, or ctx <module> config\n",
        "the ctx config help content bytes"
    );
}

#[test]
fn config_set_and_unset_refuse_pointing_to_the_owning_domain_verbs_and_write_nothing() {
    let _serial = support::serial();
    let case = support::case("cfg-refuse-mutate");
    case.set_config("storage.driver: posix\n");
    let before = config_bytes(&case);
    for args in [
        &["set", "storage.driver", "fixture"][..],
        &["unset", "storage.driver"][..],
        &["set"][..],
        &["unset"][..],
    ] {
        let got = case.config(args);
        let verb = args[0];
        let want = format!(
            "ctx: config {verb}: ctx config is read only; use the owning domain verb: ctx store config, ctx search config, ctx extension, or ctx <module> config\n"
        );
        assert_eq!(got.2, 1, "config {args:?} rc");
        assert_eq!(text(&got.0), "", "config {args:?} stdout");
        assert_eq!(text(&got.1), want, "config {args:?} stderr");
        assert_eq!(
            config_bytes(&case),
            before,
            "config {args:?} changed config"
        );
        no_config_stage_or_lock(&case);
    }
}

#[test]
fn config_schema_views_print_todays_text_and_json_bytes() {
    let _serial = support::serial();
    let case = support::case("config-schema-views");
    ok(
        "config schema storage",
        case.config(&["schema", "storage"]),
        "storage:\n  driver: optional string default posix\n    Active storage backend driver name.\n",
    );
    ok(
        "config schema storage json",
        case.config(&["schema", "storage", "--json"]),
        "{\"schemas\":[{\"namespace\":\"storage\",\"keys\":[{\"key\":\"driver\",\"full_key\":\"storage.driver\",\"presence\":\"optional\",\"type\":\"string\",\"default\":\"posix\",\"description\":\"Active storage backend driver name.\"}]}]}\n",
    );
    ok(
        "config load storage",
        case.config(&["load", "--module=storage"]),
        "storage.driver: posix (default)\n",
    );
    ok(
        "config get storage.driver",
        case.config(&["get", "storage.driver"]),
        "posix\n",
    );
}

#[test]
fn config_builtin_runs_pre_discovery_with_a_broken_extension_module_and_no_warnings() {
    let _serial = support::serial();
    let case = support::case("cfg-prediscovery");
    case.write(
        ".contexture/extensions/modules/broken/module",
        b"# requires: base>=1.0.0\n",
    );
    case.write(
        ".contexture/modules/alpha/module",
        b"# summary: alpha module\n",
    );
    case.write(
        ".contexture/modules/alpha/config",
        b"mode: optional string default fast\n  Operation mode.\n",
    );
    let broken = case.cli(&["help"]);
    assert_eq!(broken.2, 0, "help rc");
    assert!(
        text(&broken.1)
            .contains("skipping module broken: line 1: requires is reserved and refused"),
        "the broken extension module printed no warning: {:?}",
        text(&broken.1)
    );
    let official = format!(
        "ahmetegesel/contexture/extensions@v{}",
        env!("CARGO_PKG_VERSION")
    );
    let got = case.config(&["load"]);
    assert_eq!(got.2, 0, "config load rc, stderr: {}", text(&got.1));
    assert_eq!(text(&got.1), "", "config load stderr");
    assert_eq!(
        text(&got.0),
        format!(
            "search.timeout: 10 (default)\nrecord.format: 2\nstorage.driver: posix (default)\ncatalog.official: {official} (default)\nalpha.mode: fast (default)\n"
        )
    );
}

#[test]
fn config_builtin_aliases_legacy_warnings_and_edge_forms_answer_todays_bytes() {
    let _serial = support::serial();
    let case = support::case("cfg-edges");
    case.write(
        ".contexture/extensions/modules/memo2/config",
        b"limit: optional integer min 1 default 20\n  Max memos.\n",
    );
    case.write(
        ".contexture/extensions/.state/pkg-memo.files",
        b"package pkg-memo\nmodule memo2 memo\n",
    );
    case.set_config("session.storage.driver: posix\nmemo2.limit: 42\n");
    case.write(".contexture/storage.conf", b"storage.driver: posix\n");

    let load_alias = case.config(&["load", "--module=memo2", "--json"]);
    assert_eq!(
        load_alias.2,
        0,
        "load alias rc, stderr: {}",
        text(&load_alias.1)
    );
    assert_eq!(text(&load_alias.1), "", "load alias stderr");
    assert_eq!(
        text(&load_alias.0),
        "{\"entries\":[{\"namespace\":\"memo2\",\"key\":\"limit\",\"full_key\":\"memo2.limit\",\"alias_of\":\"memo\",\"value\":\"42\",\"type\":\"integer\",\"source\":\"config\"}]}\n"
    );
    ok(
        "get memo2.limit",
        case.config(&["get", "memo2.limit"]),
        "42\n",
    );

    let load_storage = case.config(&["load", "--module=storage"]);
    assert_eq!(load_storage.2, 0, "load storage rc");
    let warnings = text(&load_storage.1);
    assert!(
        warnings.contains("legacy storage configuration is deprecated; move settings into the workspace configuration"),
        "legacy storage warning missing: {warnings:?}"
    );
    assert!(
        warnings
            .contains("legacy key 'session.storage.driver' is deprecated; use 'storage.driver'"),
        "legacy key warning missing: {warnings:?}"
    );

    let load_unit = case.config(&["load", "--module=unit", "--json"]);
    assert_eq!(
        load_unit.2,
        0,
        "load unit rc, stderr: {}",
        text(&load_unit.1)
    );
    assert_eq!(text(&load_unit.1), "", "load unit stderr");
    assert_eq!(text(&load_unit.0), "{\"entries\":[]}\n");

    for bad in [".key", "ns.", "ns.BadKey"] {
        let got = case.config(&["get", bad]);
        assert_eq!(got.2, 1, "bad key {bad:?} rc");
        assert_eq!(text(&got.0), "", "bad key {bad:?} stdout");
        assert!(
            text(&got.1).contains("ERR_INVALID_ARGUMENT"),
            "bad key {bad:?} stderr: {:?}",
            text(&got.1)
        );
    }

    case.write(
        ".contexture/modules/broken/module",
        b"# summary: broken schema\n",
    );
    case.write(
        ".contexture/modules/broken/config",
        b"broken line without colon\n",
    );
    assert_eq!(case.config(&["load"]).2, 1, "malformed schema load rc");
    assert_eq!(case.config(&["schema"]).2, 1, "malformed schema rc");

    let pkg = support::case("cfg-package-line");
    pkg.set_config("package.my-pkg: my-pkg\nsearch.timeout: 30\n");
    let load = pkg.config(&["load"]);
    assert_eq!(load.2, 1, "package line load rc");
    assert_eq!(text(&load.0), "", "package line load stdout");
    assert!(
        text(&load.1).contains("ctx migrate") && text(&load.1).contains("package.<name>"),
        "package line load stderr: {:?}",
        text(&load.1)
    );
    let get = pkg.config(&["get", "package.my-pkg"]);
    assert_eq!(get.2, 1, "package line get rc");
    assert_eq!(text(&get.0), "", "package line get stdout");
    assert!(
        text(&get.1).contains("ctx migrate"),
        "package line get stderr: {:?}",
        text(&get.1)
    );
}

#[test]
fn config_aliases_reserved_names_and_workspace_path_with_spaces_hold() {
    let _serial = support::serial();
    let case = support::case("cfg spaces");
    assert!(
        case.root.to_string_lossy().contains(' '),
        "the case root carries no space: {}",
        case.root.display()
    );
    case.write(
        ".contexture/modules/with/config",
        b"opt: optional string default ok\n",
    );
    case.write(
        ".contexture/modules/help/config",
        b"opt: optional string default h\n",
    );
    case.write(
        ".contexture/extensions/modules/memo2/config",
        b"retention: optional integer default 30\n",
    );
    case.write(
        ".contexture/extensions/.state/pkg-memo.files",
        b"package pkg-memo\nmodule memo2 memo\n",
    );
    ok(
        "config get with.opt through the located drawer",
        case.cli_main(&["config", "get", "with.opt"]),
        "ok\n",
    );
    failed(
        "reserved help namespace",
        case.config(&["get", "help.opt"]),
        "ctx config: error: unknown configuration namespace 'help' (ERR_ENTITY_NOT_FOUND)\n",
        1,
    );
    ok(
        "schema memo2 alias",
        case.config(&["schema", "memo2"]),
        "memo2 (alias of memo from extension pkg-memo):\n  retention: optional integer default 30\n",
    );
}

#[test]
fn config_folder_reads_as_no_drawer_and_leaves_no_stage_or_lock() {
    let _serial = support::serial();
    let case = support::case("cfg-folder-nodrawer");
    let conf = case.root.join(".contexture/config");
    std::fs::remove_file(&conf).expect("remove the config file");
    std::fs::create_dir(&conf).expect("the config folder");
    let got = case.cli_main(&["search", "config", "set", "timeout", "25"]);
    assert_eq!(got.2, 1, "config folder rc");
    assert_eq!(text(&got.0), "", "config folder stdout");
    let root = String::from_utf8(case.root_bytes.clone()).expect("the case root bytes");
    assert_eq!(
        text(&got.1),
        format!(
            "ctx: no drawer found from {root} up to {root}; run ctx init to set up a workspace (ERR_ENTITY_NOT_FOUND)\n"
        ),
        "config folder stderr"
    );
    assert!(conf.is_dir(), "the config folder was replaced");
    let inside: Vec<_> = std::fs::read_dir(&conf)
        .expect("the config folder")
        .filter_map(Result::ok)
        .collect();
    assert!(
        inside.is_empty(),
        "the config folder was written: {inside:?}"
    );
    no_config_stage_or_lock(&case);
}

#[test]
fn module_config_verb_answers_owner_forms_without_leaks_and_scopes_aliases() {
    let _serial = support::serial();
    let case = support::case("module-config-knobs");
    plant_knobs(&case, "knobs");
    let top = case.cli(&["help"]);
    assert_eq!(top.2, 0, "help rc");
    assert!(
        !text(&top.0).contains("knobs"),
        "the commandless config module was listed: {:?}",
        text(&top.0)
    );
    let table = case.module_config("knobs", &[]);
    assert_eq!(table.2, 0, "knobs config rc, stderr: {}", text(&table.1));
    assert_eq!(text(&table.1), "", "knobs config stderr");
    assert_no_leaks("knobs config", &table.0);
    assert!(text(&table.0).contains("usage: ctx knobs config <subcommand> [args...]"));
    for line in [
        "load [--json]         show effective configuration for knobs",
        "get <key>             read one configuration value for knobs",
        "set <key> <value>     validate and write one configuration value for knobs",
        "unset <key>           remove one configuration value for knobs",
        "schema [--json]       show configuration schema for knobs",
    ] {
        assert!(
            text(&table.0).contains(line),
            "knobs config table omits {line:?}"
        );
    }
    ok(
        "knobs config load",
        case.module_config("knobs", &["load"]),
        "knobs.mode: fast (default)\nknobs.retries: 3 (default)\n",
    );
    ok(
        "knobs config get mode",
        case.module_config("knobs", &["get", "mode"]),
        "fast\n",
    );
    let set = case.module_config("knobs", &["set", "mode", "slow"]);
    assert_eq!(set.2, 0, "knobs config set mode rc: {}", text(&set.1));
    assert_eq!(text(&set.0), "", "knobs config set stdout");
    assert_eq!(text(&set.1), "", "knobs config set stderr");
    ok(
        "knobs config get mode after set",
        case.module_config("knobs", &["get", "mode"]),
        "slow\n",
    );
    ok(
        "config get knobs.mode",
        case.config(&["get", "knobs.mode"]),
        "slow\n",
    );
    assert!(
        text(&config_bytes(&case)).contains("knobs.mode: slow\n"),
        "config file did not record knobs.mode"
    );
    let bad = case.module_config("knobs", &["set", "retries", "10"]);
    assert_eq!(bad.2, 1, "knobs config set bad rc");
    assert_eq!(text(&bad.0), "", "knobs config set bad stdout");
    assert!(
        text(&bad.1).contains("ERR_SCHEMA_VIOLATION"),
        "knobs config set bad stderr: {:?}",
        text(&bad.1)
    );
    ok(
        "knobs config get retries",
        case.module_config("knobs", &["get", "retries"]),
        "3\n",
    );
    let unset = case.module_config("knobs", &["unset", "retries"]);
    assert_eq!(unset.2, 0, "knobs config unset rc: {}", text(&unset.1));
    ok(
        "knobs config get retries after unset",
        case.module_config("knobs", &["get", "retries"]),
        "3\n",
    );
    ok(
        "knobs config schema",
        case.module_config("knobs", &["schema"]),
        "knobs:\n  mode: optional string one-of fast|slow default fast\n    Picks the mode.\n  retries: optional integer min 1 max 9 default 3\n",
    );
    ok(
        "knobs config schema json",
        case.module_config("knobs", &["schema", "--json"]),
        "{\"schemas\":[{\"namespace\":\"knobs\",\"keys\":[{\"key\":\"mode\",\"full_key\":\"knobs.mode\",\"presence\":\"optional\",\"type\":\"string\",\"one_of\":[\"fast\",\"slow\"],\"default\":\"fast\",\"description\":\"Picks the mode.\"},{\"key\":\"retries\",\"full_key\":\"knobs.retries\",\"presence\":\"optional\",\"type\":\"integer\",\"min\":1,\"max\":9,\"default\":\"3\"}]}]}\n",
    );
    let help = case.cli(&["knobs", "help", "config"]);
    assert_eq!(help.2, 0, "knobs help config rc: {}", text(&help.1));
    assert_eq!(text(&help.1), "", "knobs help config stderr");
    assert!(text(&help.0)
        .contains("ctx knobs config: module configuration (load, get, set, unset, schema)"));
    assert!(text(&help.0).contains("detail: ctx knobs help config <subcommand>"));
    let help_flag = case.module_config("knobs", &["--help"]);
    assert_eq!(
        help.0, help_flag.0,
        "knobs help config and config --help differ"
    );
    let section = case.cli(&["knobs", "help", "config", "get"]);
    ok(
        "knobs help config get",
        section.clone(),
        "ctx knobs config get: read one configuration value\n\nusage: ctx knobs config get <key>\nread one configuration value for knobs using its local key name\n",
    );
    let section_flag = case.module_config("knobs", &["get", "-h"]);
    assert_eq!(
        section.0, section_flag.0,
        "knobs config get -h differs from its section"
    );
    let unknown = case.module_config("knobs", &["bogus"]);
    assert_eq!(unknown.2, 1, "knobs config bogus rc");
    assert_eq!(text(&unknown.0), "", "knobs config bogus stdout");
    assert!(
        text(&unknown.1).contains("unknown subcommand: bogus"),
        "knobs config bogus stderr: {:?}",
        text(&unknown.1)
    );

    let alias = support::case("module-config-alias");
    alias.write(
        ".contexture/extensions/modules/notes/module",
        b"# config: owner\n# description:\n# A memos module with no code.\n",
    );
    alias.write(
        ".contexture/extensions/modules/notes/config",
        b"retention: optional integer min 1 default 30\n  Days to retain.\n",
    );
    alias.write(
        ".contexture/extensions/.state/cfg-pkg.files",
        b"package cfg-pkg\nmodule notes memos\n",
    );
    ok(
        "alias notes config get retention",
        alias.module_config("notes", &["get", "retention"]),
        "30\n",
    );
    let set = alias.module_config("notes", &["set", "retention", "45"]);
    assert_eq!(set.2, 0, "alias notes set rc: {}", text(&set.1));
    assert_eq!(text(&set.0), "", "alias notes set stdout");
    ok(
        "config get notes.retention",
        alias.config(&["get", "notes.retention"]),
        "45\n",
    );
    ok(
        "alias notes config load",
        alias.module_config("notes", &["load"]),
        "notes.retention: 45\n",
    );
    ok(
        "config schema notes",
        alias.config(&["schema", "notes"]),
        "notes (alias of memos from extension cfg-pkg):\n  retention: optional integer min 1 default 30\n    Days to retain.\n",
    );
    assert!(
        text(&alias.cli(&["notes", "help", "config"]).0)
            .contains("ctx notes config: module configuration"),
        "alias notes help config missing header"
    );
    failed(
        "original module name refused",
        alias.cli(&["memos", "config"]),
        "ctx: unknown command: memos\n",
        1,
    );
    failed(
        "unlisted alias help refused",
        alias.cli(&["notes", "help"]),
        "ctx: unknown command: notes\n",
        1,
    );
}

#[test]
fn module_config_lists_a_command_modules_config_verb_and_refuses_bad_config_lines() {
    let _serial = support::serial();
    let listed = support::case("module-config-listed");
    listed.write(
        ".contexture/modules/tuner/module",
        b"# summary: the tuner\n# command: tune bin/tune\n# config: owner\n",
    );
    listed.write(
        ".contexture/modules/tuner/help/tune",
        b"summary: tune the module\n",
    );
    listed.write(
        ".contexture/modules/tuner/bin/tune",
        b"#!/bin/sh\necho tuned\n",
    );
    listed.write(
        ".contexture/modules/tuner/config",
        b"level: optional integer default 2\n",
    );
    let table = listed.cli(&["tuner", "help"]);
    assert_eq!(table.2, 0, "tuner help rc, stderr: {}", text(&table.1));
    assert_eq!(text(&table.1), "", "tuner help stderr");
    assert!(
        text(&table.0)
            .contains("  config     module configuration (load, get, set, unset, schema)\n"),
        "tuner help omits the config verb: {:?}",
        text(&table.0)
    );
    ok(
        "tuner config get level",
        listed.module_config("tuner", &["get", "level"]),
        "2\n",
    );
    let set = listed.module_config("tuner", &["set", "level", "5"]);
    assert_eq!(set.2, 0, "tuner set rc: {}", text(&set.1));
    ok(
        "tuner config get level after set",
        listed.module_config("tuner", &["get", "level"]),
        "5\n",
    );

    let noschema = support::case("module-config-noschema");
    noschema.write(
        ".contexture/modules/noschema/module",
        b"# summary: no schema\n# command: hi bin/hi\n# config: owner\n",
    );
    noschema.write(".contexture/modules/noschema/help/hi", b"summary: hi\n");
    noschema.write(
        ".contexture/modules/noschema/bin/hi",
        b"#!/bin/sh\necho hi\n",
    );
    let before = listed_snapshot(&noschema, ".contexture/modules/noschema");
    let top = noschema.cli(&["help"]);
    assert_eq!(top.2, 0, "noschema help rc");
    assert_eq!(
        text(&top.1),
        "ctx: skipping module noschema: line 3: the config line needs a config schema file beside the manifest\n",
        "noschema discovery warning"
    );
    let refused_noschema = noschema.cli(&["noschema", "config"]);
    assert_eq!(refused_noschema.2, 1, "noschema config rc");
    assert_eq!(text(&refused_noschema.0), "", "noschema config stdout");
    assert!(
        text(&refused_noschema.1).contains("ctx: unknown command: noschema\n"),
        "noschema config stderr: {:?}",
        text(&refused_noschema.1)
    );
    assert_eq!(
        listed_snapshot(&noschema, ".contexture/modules/noschema"),
        before,
        "noschema help or attempt wrote nothing"
    );

    let cfgcmd = support::case("module-config-command");
    cfgcmd.write(
        ".contexture/modules/cfgcmd/module",
        b"# summary: own config\n# command: config bin/config\n# config: owner\n",
    );
    cfgcmd.write(
        ".contexture/modules/cfgcmd/help/config",
        b"summary: own config\n",
    );
    cfgcmd.write(
        ".contexture/modules/cfgcmd/bin/config",
        b"#!/bin/sh\necho own\n",
    );
    cfgcmd.write(
        ".contexture/modules/cfgcmd/config",
        b"mode: optional string\n",
    );
    let before = listed_snapshot(&cfgcmd, ".contexture/modules/cfgcmd");
    let top = cfgcmd.cli(&["help"]);
    assert_eq!(top.2, 0, "cfgcmd help rc");
    assert_eq!(
        text(&top.1),
        "ctx: skipping module cfgcmd: line 3: a module declaring # config: owner cannot declare a config command\n",
        "cfgcmd discovery warning"
    );
    let refused_cfgcmd = cfgcmd.cli(&["cfgcmd", "config"]);
    assert_eq!(refused_cfgcmd.2, 1, "cfgcmd config rc");
    assert_eq!(text(&refused_cfgcmd.0), "", "cfgcmd config stdout");
    assert!(
        text(&refused_cfgcmd.1).contains("ctx: unknown command: cfgcmd\n"),
        "cfgcmd config stderr: {:?}",
        text(&refused_cfgcmd.1)
    );
    assert_eq!(
        listed_snapshot(&cfgcmd, ".contexture/modules/cfgcmd"),
        before,
        "cfgcmd help or attempt wrote nothing"
    );

    let plain = support::case("module-config-plain");
    plain.write(
        ".contexture/modules/plain/module",
        b"# summary: the plain module\n# command: go bin/go\n",
    );
    plain.write(".contexture/modules/plain/help/go", b"summary: go\n");
    plain.write(
        ".contexture/modules/plain/bin/go",
        b"#!/bin/sh\necho gone\n",
    );
    let got = plain.cli(&["plain", "config"]);
    assert_eq!(got.2, 1, "plain config rc");
    assert_eq!(text(&got.0), "", "plain config stdout");
    assert!(
        text(&got.1).contains("unknown verb: config"),
        "plain config stderr: {:?}",
        text(&got.1)
    );
    let own = support::case("module-config-own");
    let program = format!("bin/config{}", std::env::consts::EXE_SUFFIX);
    own.write(
        ".contexture/modules/own/module",
        format!("# summary: the own module\n# command: config {program}\n").as_bytes(),
    );
    own.write(
        ".contexture/modules/own/help/config",
        b"summary: own config\n",
    );
    let own_program = own.root.join(".contexture/modules/own").join(&program);
    std::fs::create_dir_all(own_program.parent().expect("the bin folder"))
        .expect("the module bin folder");
    std::fs::copy(support::own_config_program(), &own_program).expect("the own config program");
    let module_dir = own.root.join(".contexture/modules/own");
    let md_bytes = ctx_storage::sys::os_bytes(module_dir.as_os_str());
    let prog_bytes = program.as_bytes().to_vec();
    let mut command = ctx_engine::program::command(&md_bytes, &prog_bytes, &[])
        .expect("the declared config command resolves");
    let run = command.output().expect("the declared config command runs");
    assert_eq!(
        String::from_utf8_lossy(&run.stdout),
        "own config\n",
        "the declared config command printed its line"
    );
    assert!(run.status.success(), "the declared config command exits 0");
}

fn listed_snapshot(case: &support::Case, relative: &str) -> Vec<(String, Vec<u8>)> {
    let base = case.root.join(relative);
    let mut out = Vec::new();
    fn walk(base: &std::path::Path, dir: &std::path::Path, out: &mut Vec<(String, Vec<u8>)>) {
        let mut entries: Vec<std::path::PathBuf> = std::fs::read_dir(dir)
            .expect("the snapshot folder")
            .filter_map(Result::ok)
            .map(|e| e.path())
            .collect();
        entries.sort();
        for path in entries {
            if path.is_dir() {
                walk(base, &path, out);
            } else {
                let rel = path
                    .strip_prefix(base)
                    .expect("relative snapshot path")
                    .to_string_lossy()
                    .into_owned();
                out.push((rel, std::fs::read(&path).expect("snapshot bytes")));
            }
        }
    }
    if base.is_dir() {
        walk(&base, &base, &mut out);
    }
    out.sort();
    out
}

#[test]
fn store_config_help_forms_answer_with_no_leaks_and_help_is_no_subcommand() {
    let _serial = support::serial();
    let case = support::case("store-config-help");
    let forms: [&[&str]; 8] = [
        &["store", "config"],
        &["store", "config", "--help"],
        &["store", "config", "-h"],
        &["store", "config", "load", "--help"],
        &["store", "config", "get", "--help"],
        &["store", "config", "set", "--help"],
        &["store", "config", "unset", "--help"],
        &["store", "config", "schema", "--help"],
    ];
    for form in forms {
        let got = case.cli(form);
        assert_eq!(got.2, 0, "{form:?} rc, stderr: {}", text(&got.1));
        assert_eq!(text(&got.1), "", "{form:?} stderr");
        assert!(!got.0.is_empty(), "{form:?} printed no table");
        assert_no_leaks(&format!("{form:?}"), &got.0);
    }
    let help = case.cli(&["store", "help", "config"]);
    let flag = case.store_config(&["--help"]);
    assert_eq!(
        help.0, flag.0,
        "store help config and store config --help differ"
    );
    let table = text(&help.0);
    assert!(
        !table.lines().any(|l| l.starts_with("  help ")),
        "the table listed help as a subcommand"
    );
    for sub in ["load", "get", "set", "unset", "schema"] {
        let section = case.cli(&["store", "help", "config", sub]);
        assert_eq!(section.2, 0, "store help config {sub} rc");
        assert_eq!(text(&section.1), "", "store help config {sub} stderr");
        let sec_text = text(&section.0);
        assert!(
            sec_text.starts_with(&format!("ctx store config {sub}: ")),
            "section header for {sub}: {sec_text:?}"
        );
        assert!(
            sec_text.contains(&format!("  ctx store config {sub} ")),
            "section usage for {sub}: {sec_text:?}"
        );
        for flag in ["--help", "-h"] {
            let got = case.store_config(&[sub, flag]);
            assert_eq!(
                got.0, section.0,
                "store config {sub} {flag} differs from section"
            );
            assert_eq!(got.2, 0, "store config {sub} {flag} rc");
            assert_eq!(text(&got.1), "", "store config {sub} {flag} stderr");
        }
    }
    assert!(
        text(&case.cli(&["store", "help", "config", "set"]).0)
            .contains("the driver belongs to the driver extension lifecycle"),
        "store config set help omits lifecycle sentence"
    );
    for form in [
        &["store", "config", "help"][..],
        &["store", "config", "help", "--help"][..],
        &["store", "help", "config", "help"][..],
    ] {
        let got = case.cli(form);
        assert_eq!(got.2, 1, "{form:?} rc");
        assert_eq!(text(&got.0), "", "{form:?} stdout");
        let err = text(&got.1);
        let first = err.lines().next().unwrap_or_default();
        assert_eq!(
            first, "ctx: store config: unknown subcommand: help",
            "{form:?} first stderr line"
        );
        assert!(
            err.contains(table.trim_end()),
            "{form:?} stderr omits the table"
        );
    }
}

#[test]
fn store_config_dangling_driver_unset_and_edge_refusals_hold() {
    let _serial = support::serial();
    let dangling = support::case("store-config-dangling");
    dangling.set_config("storage.driver: gone\nsearch.timeout: 25\n");
    let got = dangling.store_config(&["unset", "driver"]);
    assert_eq!(got.2, 0, "dangling unset rc: {}", text(&got.1));
    assert_eq!(text(&got.0), "", "dangling unset stdout");
    assert_eq!(
        text(&got.1),
        "notice: storage.driver named 'gone', which resolves nothing, so it is unset and the record reads from posix again\n"
    );
    assert_eq!(
        text(&config_bytes(&dangling)),
        "search.timeout: 25\n",
        "dangling unset leaves search.timeout"
    );
    ok(
        "driver reads posix again",
        dangling.store_config(&["get", "driver"]),
        "posix\n",
    );

    let edges = support::case("store-config-edges");
    for args in [&["load", "--bad"][..], &["schema", "--bad"][..]] {
        let r = edges.store_config(args);
        assert_eq!(r.2, 1, "store config {args:?} rc");
        assert_eq!(text(&r.0), "", "store config {args:?} stdout");
        assert_eq!(
            text(&r.1),
            "ctx store config: error: unknown argument '--bad' (ERR_INVALID_ARGUMENT)\n",
            "store config {args:?} stderr"
        );
    }
    let help_word = edges.cli(&["store", "config", "help", "load", "extra"]);
    assert_eq!(help_word.2, 1, "store config help word rc");
    assert_eq!(text(&help_word.0), "", "store config help word stdout");
    assert_eq!(
        text(&help_word.1).lines().next().unwrap_or_default(),
        "ctx: store config: unknown subcommand: help"
    );
    let no_root = support::unset_env("CTX_ROOT");
    ok(
        "store config get driver without CTX_ROOT",
        edges.store_config(&["get", "driver"]),
        "posix\n",
    );
    drop(no_root);

    let refusal = "ctx store config: error: storage.driver belongs to the driver extension lifecycle: install a driver extension (ctx extension install <extension>) or uninstall it (ctx extension uninstall <extension>) to change it (ERR_INVALID_ARGUMENT)\n";
    edges.write(".contexture/storage.conf", b"storage.driver: alt\n");
    let from_conf = edges.store_config(&["set", "driver", "posix"]);
    assert_eq!(from_conf.2, 1, "set driver over storage.conf rc");
    assert_eq!(
        text(&from_conf.0),
        "",
        "set driver over storage.conf stdout"
    );
    assert_eq!(
        text(&from_conf.1),
        refusal,
        "set driver over storage.conf stderr"
    );

    std::fs::remove_file(edges.root.join(".contexture/storage.conf")).expect("remove storage.conf");
    edges.set_config("session.storage.driver: alt\n");
    let from_legacy = edges.store_config(&["set", "driver", "posix"]);
    assert_eq!(from_legacy.2, 1, "set driver over legacy line rc");
    assert_eq!(
        text(&from_legacy.0),
        "",
        "set driver over legacy line stdout"
    );
    assert_eq!(
        text(&from_legacy.1),
        refusal,
        "set driver over legacy line stderr"
    );
    assert_eq!(
        text(&config_bytes(&edges)),
        "session.storage.driver: alt\n",
        "set driver over legacy line left the config untouched"
    );
}

#[test]
fn store_config_lands_an_installed_drivers_setting_when_it_holds_nothing() {
    let _serial = support::serial();
    let case = support::case("store-config-held-nothing");
    case.write(
        ".contexture/extensions/storage/drivers/held/config",
        b"location: optional string default here\n  Where the held driver keeps its store.\n",
    );
    let driver = case
        .root
        .join(".contexture/extensions/storage/drivers/held")
        .join(format!("driver{}", std::env::consts::EXE_SUFFIX));
    std::fs::copy(support::empty_driver(), &driver).expect("the empty driver copy");
    let got = case.store_config(&["set", "location", "there"]);
    assert_eq!(got.2, 0, "holds-nothing set rc: {}", text(&got.1));
    assert_eq!(text(&got.0), "", "holds-nothing set stdout");
    assert_eq!(text(&got.1), "", "holds-nothing set stderr");
    assert_eq!(
        text(&config_bytes(&case)),
        "record.format: 2\nstorage.location: there\n",
        "holds-nothing set landed the line"
    );
}

fn plant_notes_data(case: &support::Case) {
    case.write(
        ".contexture/modules/notes/module",
        b"# summary: a module with a drawer of its own\n# data-format: 1\n",
    );
    case.write(
        ".contexture/modules/notes/data",
        b"root: .contexture/notes\nkey: <id>\nfield: what: required block\nfield: status: optional line one-of OPEN|DONE default OPEN\n",
    );
}

#[test]
fn data_door_get_fingerprint_keeps_earlier_lines_before_a_failing_key_and_its_code() {
    let _serial = support::serial();
    let case = support::case("data-fingerprint-fault");
    plant_notes_data(&case);
    case.write(".contexture/notes/r1", b"one\n");
    case.write(".contexture/notes/r2", b"two\n");
    let _fail = support::wrapper_fail_on(
        &case.root,
        "store.get",
        "r2",
        "store.get: error: stubbed store.get failure (ERR_STORAGE_READ)",
        2,
    );
    let got = case.data("notes", &["get", "r1", "r2", "--fingerprint"]);
    let fp = String::from_utf8(ctx_storage::sha256::hex(b"one\n")).expect("hex");
    assert_eq!(got.2, 2, "failing fingerprint rc");
    assert_eq!(
        text(&got.0),
        format!("{{\"key\":\"r1\",\"fingerprint\":\"{fp}\",\"value\":\"one\\n\"}}\n"),
        "earlier fingerprint line"
    );
    assert_eq!(
        text(&got.1),
        "store.get: error: stubbed store.get failure (ERR_STORAGE_READ)\n",
        "storage failure line"
    );
    ok("data get raw", case.data("notes", &["get", "r1"]), "one\n");
    ok(
        "data get fingerprint one",
        case.data("notes", &["get", "r1", "--fingerprint"]),
        &format!("{{\"key\":\"r1\",\"fingerprint\":\"{fp}\",\"value\":\"one\\n\"}}\n"),
    );
    ok(
        "data root",
        case.data("notes", &["root"]),
        "{\"namespace\":\"notes\",\"root\":\".contexture/notes\"}\n",
    );
}

#[test]
fn data_door_root_answers_the_drivers_place_bytes_for_posix_alias_no_files_and_unknown_driver() {
    let _serial = support::serial();
    let case = support::case("data-root-place");
    plant_notes_data(&case);
    let extra = case.data("notes", &["root", "extra"]);
    assert_eq!(extra.2, 1, "root extra arg rc");
    assert_eq!(text(&extra.0), "", "root extra arg stdout");
    assert_eq!(
        text(&extra.1),
        "ctx _data: error: root takes no argument\n",
        "root extra arg stderr"
    );
    ok(
        "data root posix",
        case.data("notes", &["root"]),
        "{\"namespace\":\"notes\",\"root\":\".contexture/notes\"}\n",
    );
    case.write(
        ".contexture/extensions/modules/kb/data",
        b"root: .contexture/docs\nkey: <repo>/<slug>\n",
    );
    case.write(
        ".contexture/extensions/.state/pkg-kb.files",
        b"module kb docs\n",
    );
    std::fs::create_dir_all(case.root.join(".contexture/modules/kb"))
        .expect("the alias module folder");
    ok(
        "data root alias",
        case.data("kb", &["root"]),
        "{\"namespace\":\"kb\",\"root\":\"kb\"}\n",
    );
    let driver_name = if cfg!(windows) {
        "driver.exe"
    } else {
        "driver"
    };
    let dest = case
        .root
        .join(".contexture/extensions/storage/drivers/empty")
        .join(driver_name);
    std::fs::create_dir_all(dest.parent().expect("the driver folder")).expect("the driver folder");
    std::fs::copy(support::empty_driver(), &dest).expect("the empty driver copy");
    case.set_config("storage.driver: empty\n");
    ok(
        "data root no files driver",
        case.data("notes", &["root"]),
        "{\"namespace\":\"notes\",\"root\":\"\"}\n",
    );
    case.set_config("storage.driver: ghost\n");
    let ghost = case.data("notes", &["root"]);
    assert_eq!(ghost.2, 2, "unknown driver rc: {}", text(&ghost.1));
    assert_eq!(text(&ghost.0), "", "unknown driver stdout");
    assert_eq!(
        text(&ghost.1),
        "driver-resolver: ERROR: storage driver 'ghost' is neither the core posix driver nor an installed driver package (ERR_DRIVER_NOT_FOUND)\n",
        "unknown driver stderr"
    );
}

fn plant_empty_driver(case: &support::Case) {
    let driver_name = if cfg!(windows) {
        "driver.exe"
    } else {
        "driver"
    };
    let dest = case
        .root
        .join(".contexture/extensions/storage/drivers/empty")
        .join(driver_name);
    std::fs::create_dir_all(dest.parent().expect("the driver folder")).expect("the driver folder");
    std::fs::copy(support::empty_driver(), &dest).expect("the empty driver copy");
    case.set_config("storage.driver: empty\n");
}

/// The child entry `support::data_door_child` starts: runs the private door's main over the
/// case's root with the wire its standard input carries, framing both captured streams.
#[test]
fn data_batch_child() {
    let Ok(root) = std::env::var("CTX_ENGINE_DATA_ROOT") else {
        return;
    };
    let raw = std::env::var("CTX_ENGINE_DATA_ARGS").unwrap_or_default();
    let args: Vec<std::ffi::OsString> = if raw.is_empty() {
        Vec::new()
    } else {
        raw.split('\n').map(std::ffi::OsString::from).collect()
    };
    let root_bytes = root.into_bytes();
    let drawer = ctx_engine::listing::Drawer {
        dir: ctx_storage::sys::q(&[&root_bytes, b"/.contexture"]),
        root: root_bytes,
    };
    let mut out = ctx_engine::stream::Output::capture();
    let app = ctx_engine::inputs::app(&drawer);
    let rc = ctx_engine::data::main(&drawer, &app, &args, &mut out);
    use std::io::Write;
    let mut stdout = std::io::stdout();
    let _ = stdout.write_all(support::DATA_START);
    let _ = stdout.write_all(out.out_text());
    let _ = stdout.write_all(support::DATA_END);
    let _ = stdout.flush();
    let mut stderr = std::io::stderr();
    let _ = stderr.write_all(support::DATA_START);
    let _ = stderr.write_all(out.err_text());
    let _ = stderr.write_all(support::DATA_END);
    let _ = stderr.flush();
    std::process::exit(rc);
}

#[test]
fn data_door_retired_raw_write_ops_refuse_with_the_read_usage() {
    let _serial = support::serial();
    let case = support::case("data-retired-writes");
    plant_notes_data(&case);
    let usage = "usage: ctx _data get <key>... [--fingerprint | --raw] | list [<prefix>] | scan | search <text> | root | record-get <key> [--json] | record-write\n";
    for args in [
        vec!["put", "k"],
        vec!["delete", "k"],
        vec!["batch"],
        vec!["fields"],
        vec!["record-put", "r1"],
        vec!["record-set", "r1"],
        vec!["record-check", "r1"],
    ] {
        let got = case.data("notes", &args);
        assert_eq!(got.2, 1, "retired {:?} rc: {}", args, text(&got.1));
        assert_eq!(text(&got.0), "", "retired {:?} stdout", args);
        assert_eq!(text(&got.1), usage, "retired {:?} stderr", args);
    }
}

// SC-23 [the-engine-r-cond1, the-engine-r21]
#[test]
fn data_door_record_write_creates_reads_removes_and_refuses_through_the_product_program() {
    let _serial = support::serial();
    let case = support::case("data-record-write");
    plant_notes_data(&case);
    case.write(
        ".contexture/notes/_decl/note",
        b"module: \"notes\"\nparent: \"\"\nname: \"note\"\ndescription: \"a note in notes\"\nminting: \"given\"\nfields: \"what: required block\"\nfields: \"status: optional line one-of OPEN|DONE default OPEN\"\n_born: \"2026-12-25T09:00:00.000000Z\"\n_changed: \"2026-12-25T09:00:00.000000Z\"\n_change: \"not_said\"\n_version: \"1\"\n",
    );
    let bad = support::data_door_child(&case, "notes", &["record-write"], b"item=patch\n");
    failed(
        "record-write unknown item",
        bad,
        "record.write: error: item 1: unknown item 'patch' (record or remove) (ERR_INVALID_ARGUMENT)\n",
        1,
    );
    let missing_ref = support::data_door_child(
        &case,
        "notes",
        &["record-write"],
        b"item=record\ncontainer=note\naddress=r2\nwhat ::\n  x\nref: \"file#no-such-file\"\n",
    );
    failed(
        "record-write walks its reference in the checked policy",
        missing_ref,
        "record.write: error: ref 'file#no-such-file': target not found (ERR_ENTITY_NOT_FOUND)\n",
        1,
    );
    let created = support::data_door_child(
        &case,
        "notes",
        &["record-write"],
        b"item=record\ncontainer=note\naddress=r1\nif-version=absent\nwhat ::\n  the body\n",
    );
    assert_eq!(created.2, 0, "record-write create rc: {}", text(&created.1));
    assert_eq!(text(&created.1), "", "record-write create stderr");
    let line = text(&created.0);
    assert!(
        line.starts_with("{\"key\":\"r1\",\"state\":\"created\",\"version\":1,\"fingerprint\":\""),
        "record-write create answer: {line}"
    );
    assert!(
        line.ends_with("\",\"trace\":\"\"}\n"),
        "record-write create answer: {line}"
    );
    let stored = std::fs::read(case.root.join(".contexture/notes/r1")).expect("the created record");
    let stored_text = text(&stored);
    assert!(
        stored_text.starts_with("what ::\n  the body\nstatus: \"OPEN\"\n_born: \""),
        "the created record bytes: {stored_text}"
    );
    assert!(
        stored_text.contains("\"\n_changed: \""),
        "the created record bytes: {stored_text}"
    );
    assert!(
        stored_text.ends_with("\"\n_change: \"not_said\"\n_version: \"1\"\n"),
        "the created record bytes: {stored_text}"
    );
    let got = support::data_door_child(&case, "notes", &["record-get", "r1"], b"");
    assert_eq!(got.2, 0, "record-get stored rc: {}", text(&got.1));
    assert_eq!(text(&got.0), text(&stored), "record-get stored bytes");
    let removed = support::data_door_child(
        &case,
        "notes",
        &["record-write"],
        b"item=remove\ncontainer=note\naddress=r1\nif-version=1\nreason=the note was let go\n",
    );
    assert_eq!(removed.2, 0, "record-write remove rc: {}", text(&removed.1));
    assert!(
        text(&removed.0).starts_with("{\"key\":\"r1\",\"state\":\"removed\",\"version\":1"),
        "record-write remove answer: {}",
        text(&removed.0)
    );
    let gone = support::data_door_child(&case, "notes", &["record-get", "r1"], b"");
    assert_eq!(gone.2, 0, "record-get removed rc: {}", text(&gone.1));
    let answer = text(&gone.0);
    assert!(
        answer.starts_with("{\"namespace\":\"notes\",\"key\":\"r1\",\"state\":\"removed\",\"why\":\"the note was let go\",\"at\":\""),
        "record-get removed answer: {answer}"
    );
    assert!(
        answer.ends_with("\"}\n"),
        "record-get removed answer: {answer}"
    );
    plant_empty_driver(&case);
    let retired = case.data("notes", &["batch"]);
    assert_eq!(retired.2, 1, "external retired batch rc");
    assert!(
        text(&retired.1).starts_with("usage: ctx _data "),
        "external retired batch usage: {}",
        text(&retired.1)
    );
}

#[test]
fn store_verb_help_forms_and_list_containers_print_todays_bytes() {
    let _serial = support::serial();
    let case = support::case("store-list-containers");
    for verb in ["get", "list", "put"] {
        let flag = case.cli(&["store", verb, "--help"]);
        let help = case.cli(&["store", "help", verb]);
        assert_eq!(flag.2, 0, "store {verb} --help rc: {}", text(&flag.1));
        assert_eq!(text(&flag.1), "", "store {verb} --help stderr");
        assert!(!flag.0.is_empty(), "store {verb} --help printed no table");
        assert_eq!(
            flag.0, help.0,
            "store {verb} --help differs from help {verb}"
        );
    }
    let get_help = case.cli(&["store", "get", "--help"]);
    assert_eq!(
        text(&get_help.0),
        "ctx store get: print one record or one container declaration whole\n\nusage:\n  ctx store get <container>/<id> [--json]\n\nhelp:\n  prints the record in its canonical layout, an absent field that has a static default read as that default; get containers/<name> prints a declaration whole (description, minting, fields, the retired ids, and dropped when dropped), an extension's owner line when the store keeps one, so a declaration an extension owns reads its owner beside its content; --json answers {container, id, address, record}\n  a removed record answers rc 0 that it was removed, when, and why, matching ctx unit get store#<container>/<id>: the text reads store#<container>/<id>: removed with why and at lines, and --json answers {address, container, name, status: \"removed\", why, at}; a retired id carried by the migration answers why retired before the migration and the migration clock's at; a legacy declaration's retired id with no removal record answers why retired before the migration and an empty at\n  read only and lock free; a missing record, or an undeclared or dropped container, refuses rc 1 (ERR_ENTITY_NOT_FOUND) naming it; a malformed path rc 1 (ERR_INVALID_ARGUMENT)\n  example: ctx store get containers/notes\n",
        "the store get help content bytes"
    );
    let get_head = ctx_engine::builtin::module(b"store")
        .and_then(|m| m.verb(b"get"))
        .expect("the builtin store get header")
        .head;
    assert!(
        std::str::from_utf8(get_head)
            .expect("utf8 help header")
            .contains("\n# usage: ctx store get <container>/<id> [--json]\n"),
        "the builtin store get help header line kept byte-exact"
    );
    declare_container(
        &case,
        "memos",
        "the memos container",
        "generated",
        &["body: required block"],
    );
    declare_container(
        &case,
        "ideas",
        "the ideas container",
        "given",
        &[
            "what: required block",
            "why: optional block",
            "status: optional line one-of OPEN|PICKED|DROPPED default OPEN",
            "dumped: optional line default today",
            "picked_by: optional line",
        ],
    );
    ok(
        "store list containers",
        case.store("list", &["containers"]),
        "ideas | description: the ideas container | minting: given\nmemos | description: the memos container | minting: generated\n",
    );
    let json = case.store("list", &["containers", "--json"]);
    assert_eq!(json.2, 0, "list containers json rc");
    assert_eq!(text(&json.1), "", "list containers json stderr");
    assert_eq!(
        text(&json.0),
        "{\"container\":\"containers\",\"records\":[{\"id\":\"ideas\",\"address\":\"store#containers/ideas\",\"record\":{\"module\":\"store\",\"parent\":\"\",\"name\":\"ideas\",\"description\":\"the ideas container\",\"minting\":\"given\",\"fields\":[\"what: required block\",\"why: optional block\",\"status: optional line one-of OPEN|PICKED|DROPPED default OPEN\",\"dumped: optional line default today\",\"picked_by: optional line\"],\"_born\":\"2026-09-27T00:00:00.000000Z\",\"_changed\":\"2026-09-27T00:00:00.000000Z\",\"_change\":\"not_said\",\"_version\":\"1\"}},{\"id\":\"memos\",\"address\":\"store#containers/memos\",\"record\":{\"module\":\"store\",\"parent\":\"\",\"name\":\"memos\",\"description\":\"the memos container\",\"minting\":\"generated\",\"fields\":[\"body: required block\"],\"_born\":\"2026-09-27T00:00:00.000000Z\",\"_changed\":\"2026-09-27T00:00:00.000000Z\",\"_change\":\"not_said\",\"_version\":\"1\"}}],\"total\":2}\n"
    );
}

#[test]
fn store_records_views_and_refusals_print_todays_bytes() {
    let _serial = support::serial();
    let case = support::case("store-records-views");
    declare_container(
        &case,
        "items",
        "the items container",
        "given",
        &[
            "what: required line",
            "status: optional line one-of OPEN|DONE default OPEN",
            "note: optional block",
            "tags: optional line list",
        ],
    );
    ok(
        "store put item",
        case.store(
            "put",
            &["items/one", "--what=hello", "--add-tags=a", "--add-tags=b"],
        ),
        "one\n",
    );
    ok(
        "store get item",
        case.store("get", &["items/one"]),
        "what: \"hello\"\nstatus: \"OPEN\"\ntags: \"a\"\ntags: \"b\"\n_born: \"2026-09-27T00:00:00.000000Z\"\n_changed: \"2026-09-27T00:00:00.000000Z\"\n_change: \"not_said\"\n_version: \"1\"\n",
    );
    ok(
        "store get item json",
        case.store("get", &["items/one", "--json"]),
        "{\"container\":\"items\",\"id\":\"one\",\"address\":\"store#items/one\",\"record\":{\"what\":\"hello\",\"status\":\"OPEN\",\"tags\":[\"a\",\"b\"],\"_born\":\"2026-09-27T00:00:00.000000Z\",\"_changed\":\"2026-09-27T00:00:00.000000Z\",\"_change\":\"not_said\",\"_version\":\"1\"}}\n",
    );
    ok(
        "store set item",
        case.store("set", &["items/one", "--status=DONE"]),
        "one\n",
    );
    ok(
        "store get item after set",
        case.store("get", &["items/one"]),
        "what: \"hello\"\nstatus: \"DONE\"\ntags: \"a\"\ntags: \"b\"\n_born: \"2026-09-27T00:00:00.000000Z\"\n_changed: \"2026-09-27T00:00:00.000000Z\"\n_change: \"not_said\"\n_version: \"2\"\n",
    );
    failed(
        "set without flags",
        case.store("set", &["items/one"]),
        "store set: error: set takes at least one field flag (ERR_INVALID_ARGUMENT)\n",
        1,
    );
    ok(
        "store delete item",
        case.store("delete", &["items/one", "--why=checked out"]),
        "one\n",
    );
    ok(
        "get removed record",
        case.store("get", &["items/one"]),
        "store#items/one: removed\n  why: checked out\n  at: 2026-09-27T00:00:00.000000Z\n",
    );
    ok(
        "get removed record json",
        case.store("get", &["items/one", "--json"]),
        "{\"address\":\"store#items/one\",\"container\":\"items\",\"name\":\"one\",\"status\":\"removed\",\"why\":\"checked out\",\"at\":\"2026-09-27T00:00:00.000000Z\"}\n",
    );
    declare_container(
        &case,
        "checks",
        "the checks container",
        "given",
        &[
            "what: required line",
            "status: optional line one-of OPEN|DONE default OPEN",
        ],
    );
    ok(
        "store check conforming",
        case.store("check", &["checks"]),
        "",
    );
    case.write(
        ".contexture/store/checks/bad",
        b"status: \"MAYBE\"\ncolour: \"red\"\n",
    );
    let checked = case.store("check", &["checks"]);
    assert_eq!(checked.2, 1, "store check bad rc");
    assert_eq!(text(&checked.1), "", "store check bad stderr");
    assert_eq!(
        text(&checked.0),
        "checks/bad: what: required and absent\nchecks/bad: status: 'MAYBE' is not one of OPEN|DONE\nchecks/bad: colour: not declared (a leftover field)\n"
    );
    failed(
        "check malformed container",
        case.store("check", &["a.b"]),
        "store check: error: malformed container name 'a.b' (letters, digits, underscore, and dash, starting with a letter or digit) (ERR_INVALID_ARGUMENT)\n",
        1,
    );
    failed(
        "check empty container",
        case.store("check", &[""]),
        "store check: error: malformed container name '' (letters, digits, underscore, and dash, starting with a letter or digit) (ERR_INVALID_ARGUMENT)\n",
        1,
    );
    failed(
        "check usage",
        case.store("check", &[]),
        "store check: error: usage: ctx store check <container> [--declaration=<file>] | --leftovers [--sweep [--dry-run] [--delete]] (ERR_INVALID_ARGUMENT)\n",
        1,
    );
}

// SC-60 [store-r1]
// SC-61 [store-r1]
// SC-62 [store-r1]
#[test]
fn store_put_containers_refuses_malformed_id_nested_path_and_reserved_name() {
    let _serial = support::serial();
    let case = support::case("store-containers-put-refusals");
    failed(
        "malformed container id",
        case.store(
            "put",
            &["containers/-x", "--description=x", "--minting=given"],
        ),
        "store put: error: malformed id '-x' (letters, digits, underscore, and dash, starting with a letter or digit) (ERR_INVALID_ARGUMENT)\n",
        1,
    );
    failed(
        "nested path",
        case.store(
            "put",
            &["containers/a/b", "--description=x", "--minting=given"],
        ),
        "store put: error: malformed path 'containers/a/b' (a path is <container>/<id>) (ERR_INVALID_ARGUMENT)\n",
        1,
    );
    failed(
        "reserved container name",
        case.store(
            "put",
            &[
                "containers/containers",
                "--description=x",
                "--minting=given",
            ],
        ),
        "store put: error: 'containers' is the store's reserved container name (ERR_INVALID_ARGUMENT)\n",
        1,
    );
    let listing = case.store("list", &["containers"]);
    assert_eq!(
        (listing.2, text(&listing.0), text(&listing.1)),
        (0, String::new(), String::new()),
        "the refused declarations wrote no container"
    );
}

#[test]
fn store_write_refusals_print_todays_lines_and_write_nothing() {
    let _serial = support::serial();
    let case = support::case("store-write-refusals");
    declare_container(
        &case,
        "items",
        "the items container",
        "given",
        &[
            "what: required line",
            "status: optional line one-of OPEN|DONE default OPEN",
            "note: optional block",
            "tags: optional line list",
        ],
    );
    failed(
        "unknown argument",
        case.store("put", &["items/new", "loose"]),
        "store put: error: unknown argument 'loose' (a write takes --<field>=<value>, --add-<field>=<item>, --remove-<field>=<item>, --unset=<field>, or --stdin=<field>) (ERR_INVALID_ARGUMENT)\n",
        1,
    );
    let bad_line = {
        let mut v = b"--what=".to_vec();
        v.extend_from_slice(b"bad \xff byte");
        v
    };
    failed(
        "invalid utf8 in line field",
        case.store_raw("put", &[b"items/new".to_vec(), bad_line]),
        "store put: error: field 'what': the value is not valid UTF-8 (ERR_INVALID_ARGUMENT)\n",
        1,
    );
    let bad_ref = {
        let mut v = b"--add-ref=unit#".to_vec();
        v.extend_from_slice(b"bad \xff byte");
        v
    };
    failed(
        "invalid utf8 in ref",
        case.store_raw(
            "put",
            &[b"items/new".to_vec(), b"--what=w".to_vec(), bad_ref],
        ),
        "store put: error: field 'ref': the value is not valid UTF-8 (ERR_INVALID_ARGUMENT)\n",
        1,
    );
    failed(
        "two blocks in one call",
        case.store(
            "put",
            &["items/new", "--what=w", "--stdin=note", "--stdin=note"],
        ),
        "store put: error: one block per call: --stdin names 'note' already (ERR_INVALID_ARGUMENT)\n",
        1,
    );
    failed(
        "field name newline",
        case.store("put", &["items/new", "--what=w", "--co\nlour=x"]),
        "store put: error: argument '--co\\nlour=x' names a malformed field (ERR_INVALID_ARGUMENT)\n",
        1,
    );
    failed(
        "field name tab",
        case.store("put", &["items/new", "--what=w", "--add-co\tlour=x"]),
        "store put: error: argument '--add-co\\tlour=x' names a malformed field (ERR_INVALID_ARGUMENT)\n",
        1,
    );
    failed(
        "list bare flag",
        case.store("list", &["items", "-x"]),
        "store list: error: unknown flag '-x' (a filter is --<field>=<value>) (ERR_INVALID_ARGUMENT)\n",
        1,
    );
}

#[test]
fn store_search_text_json_and_direct_refusals_print_todays_bytes() {
    let _serial = support::serial();
    let case = support::case("store-search");
    declare_container(
        &case,
        "ideas",
        "the ideas container",
        "given",
        &[
            "what: required block",
            "title: optional line",
            "status: optional line one-of OPEN|PICKED|DROPPED default OPEN",
        ],
    );
    case.write(
        ".contexture/store/ideas/a-needle",
        b"what ::\n  a Needle in a block\ntitle: \"first needle line\"\nstatus: \"OPEN\"\n",
    );
    case.write(
        ".contexture/store/ideas/b-plain",
        b"what ::\n  nothing here\ntitle: \"second needle line\"\nstatus: \"PICKED\"\n",
    );
    let found = case.store("search", &["needle"]);
    assert_eq!(found.2, 0, "store search rc: {}", text(&found.1));
    assert_eq!(text(&found.1), "", "store search stderr");
    assert_eq!(
        text(&found.0),
        "search \"needle\": 2 matches, 2 shown\n  ideas store#ideas/a-needle: a Needle in a block\n  ideas store#ideas/b-plain: title: \"second needle line\"\nread one: ctx store get <container>/<id> (the address after store#)\n"
    );
    let found_json = case.store("search", &["needle", "--json"]);
    assert_eq!(found_json.2, 0, "store search json rc");
    assert_eq!(text(&found_json.1), "", "store search json stderr");
    assert_eq!(
        text(&found_json.0),
        "{\"query\":\"needle\",\"mode\":\"exact\",\"total\":2,\"rows\":[{\"module\":\"store\",\"container\":\"ideas\",\"type\":\"ideas\",\"id\":\"a-needle\",\"address\":\"store#ideas/a-needle\",\"snippet\":\"a Needle in a block\",\"read\":\"ctx store get ideas/a-needle\"},{\"module\":\"store\",\"container\":\"ideas\",\"type\":\"ideas\",\"id\":\"b-plain\",\"address\":\"store#ideas/b-plain\",\"snippet\":\"title: \\\"second needle line\\\"\",\"read\":\"ctx store get ideas/b-plain\"}]}\n"
    );
    let zero = case.store("search", &["nothing-matches-this"]);
    ok(
        "zero hits text form",
        zero,
        "search \"nothing-matches-this\": 0 matches, 0 shown\nread one: ctx store get <container>/<id> (the address after store#)\n",
    );
    let json_zero = case.store("search", &["nothing-matches-this", "--json"]);
    ok(
        "zero hits json form",
        json_zero,
        "{\"query\":\"nothing-matches-this\",\"mode\":\"exact\",\"total\":0,\"rows\":[]}\n",
    );
    failed(
        "limit zero",
        case.store("search", &["needle", "--limit=0"]),
        "store search: error: --limit takes a positive whole number, not '0' (ERR_INVALID_ARGUMENT)\n",
        1,
    );
    failed(
        "second query",
        case.store("search", &["needle", "again"]),
        "store search: error: search takes one query (ERR_INVALID_ARGUMENT)\n",
        1,
    );
    failed(
        "empty query",
        case.store("search", &[""]),
        "store search: error: usage: ctx store search \"<query>\" [--container=<c>] [--type=<t>] [--mode=<m>] [--limit=<n>] [--json] (ERR_INVALID_ARGUMENT)\n",
        1,
    );
    failed(
        "unknown flag",
        case.store("search", &["needle", "--module=x"]),
        "store search: error: unknown flag '--module=x' (usage: ctx store search \"<query>\" [--container=<c>] [--type=<t>] [--mode=<m>] [--limit=<n>] [--json]) (ERR_INVALID_ARGUMENT)\n",
        1,
    );
    for i in 0..25 {
        case.write(
            &format!(".contexture/store/ideas/overflow-{i}"),
            format!("what ::\n  overflow {i}\nstatus: \"OPEN\"\n").as_bytes(),
        );
    }
    let over = case.store(
        "search",
        &["overflow", "--limit=999999999999999999999999", "--json"],
    );
    assert_eq!(over.2, 0, "overflow limit rc: {}", text(&over.1));
    assert_eq!(text(&over.1), "", "overflow limit stderr");
    let mut order: Vec<usize> = (0..25).collect();
    order.sort_by_key(|i| format!("overflow-{i}"));
    let mut want =
        String::from("{\"query\":\"overflow\",\"mode\":\"exact\",\"total\":25,\"rows\":[");
    for (idx, i) in order.iter().enumerate() {
        if idx > 0 {
            want.push(',');
        }
        want.push_str(&format!(
            "{{\"module\":\"store\",\"container\":\"ideas\",\"type\":\"ideas\",\"id\":\"overflow-{i}\",\"address\":\"store#ideas/overflow-{i}\",\"snippet\":\"overflow {i}\",\"read\":\"ctx store get ideas/overflow-{i}\"}}"
        ));
    }
    want.push_str("]}\n");
    assert_eq!(text(&over.0), want, "overflow limit shows every row");
}

// ---------------------------------------------------------------------------------------------
// The reference-check-and-turns family's retiring command-line-own rows moved inward: the byte
// rules, the ref rules, the ref-refusal app wiring, and the in-process verb-output census.

const BAD_UTF8: &[u8] = b"bad \xff byte";

type CensusCase = (&'static str, (Vec<u8>, Vec<u8>, i32), &'static str);

fn raw_flag(name: &str, value: &[u8]) -> Vec<u8> {
    let mut out = format!("--{name}=").into_bytes();
    out.extend_from_slice(value);
    out
}

fn rc_zero(label: &str, got: (Vec<u8>, Vec<u8>, i32)) {
    assert_eq!(
        got.2,
        0,
        "{label} rc, stdout: {} stderr: {}",
        text(&got.0),
        text(&got.1)
    );
    assert_eq!(text(&got.1), "", "{label} stderr");
}

fn body_line_count(out: &str, line: &str) -> usize {
    out.lines().filter(|l| *l == line).count()
}

fn units_snapshot(case: &support::Case) -> Vec<(String, Vec<u8>)> {
    case.snapshot_files(".contexture/units")
}

// E3-d [the-record-r9, the-record-r12] rows 71,74-84,86-88 invalid UTF-8 on every write field
// refuses naming its field and exits 1, nothing landed; row 70 the shell's check order refuses
// another bad argument first; rows 78-80 lane report's shared --body byte check (stdin path held
// by the kept lane report door case).
#[test]
fn direct_invalid_utf8_refuses_every_field_and_lands_nothing() {
    let _serial = support::serial();
    let case = support::case("direct-utf8");
    case.unit("in-unit");
    rc_zero(
        "seed task",
        case.task(&["add", "in-unit", "in-task", "--objective=a task"]),
    );
    rc_zero(
        "seed finding",
        case.finding(&["add", "in-unit", "IN_ONE", "--summary=One"]),
    );
    rc_zero(
        "seed entry",
        case.record(&[
            "in-unit",
            "--what=a closer target",
            "--slug=2026-09-27-in-target",
        ]),
    );
    rc_zero(
        "seed lane",
        lr_lane_run(
            &case,
            "create",
            &lr_lane_args("in-unit", "in-lane", &lr_lane_flags(&[])),
        ),
    );
    let before = units_snapshot(&case);

    let mut words = support::word_args(&["in-unit"]);
    words.push(raw_flag("what", BAD_UTF8));
    let record_what = case.record_raw(&words);

    let mut words = support::word_args(&["in-unit", "--what=ok"]);
    words.push(raw_flag("thread", BAD_UTF8));
    let record_thread = case.record_raw(&words);

    let mut words = support::word_args(&["add", "in-unit", "in-u8"]);
    words.push(raw_flag("objective", BAD_UTF8));
    let task_add_objective = case.task_raw(&words);

    let mut words = support::word_args(&["add", "in-unit", "in-u8", "--objective=fine"]);
    let mut bad_desc = b"line one\nline ".to_vec();
    bad_desc.extend_from_slice(BAD_UTF8);
    words.push(raw_flag("desc", &bad_desc));
    let task_add_desc = case.task_raw(&words);

    let mut words = support::word_args(&["update", "in-unit", "in-task"]);
    words.push(raw_flag("details", BAD_UTF8));
    let task_update_details = case.task_raw(&words);

    let mut words = support::word_args(&["complete", "in-unit", "in-task"]);
    words.push(raw_flag("evidence", BAD_UTF8));
    let task_complete_evidence = case.task_raw(&words);

    let mut words = support::word_args(&["add", "in-unit", "IN_U8"]);
    words.push(raw_flag("summary", BAD_UTF8));
    let finding_add_summary = case.finding_raw(&words);

    let mut words = support::word_args(&["record", "in-unit", "in-lane"]);
    words.push(raw_flag("what", BAD_UTF8));
    let lane_record_what = case.lane_record_raw(&words);

    let mut words = support::word_args(&["in-unit", "in-u8-lane"]);
    words.push(raw_flag("goal", BAD_UTF8));
    for flag in lr_lane_flags(&["--goal="]).into_iter().take(4) {
        words.push(flag.into_bytes());
    }
    let lane_create_goal = case.lane_create_raw(&words);

    let bootstrap_objective = case.bootstrap_raw(&[b"in-u8-unit".to_vec(), BAD_UTF8.to_vec()]);
    let objective_objective = case.objective_raw(&[b"in-unit".to_vec(), BAD_UTF8.to_vec()]);
    let search_query = case.search_raw(&[BAD_UTF8.to_vec(), b"--unit=in-unit".to_vec()]);

    let mut words = support::word_args(&["in-unit", "in-lane"]);
    words.push(raw_flag("body", BAD_UTF8));
    let lane_report_body = case.lane_report_raw(&words);

    let cases: [CensusCase; 13] = [
        (
            "record --what",
            record_what,
            "record: error: what is not valid UTF-8 (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            "record --thread",
            record_thread,
            "record: error: thread is not valid UTF-8 (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            "task add --objective",
            task_add_objective,
            "task: error: objective is not valid UTF-8 (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            "task add --desc",
            task_add_desc,
            "task: error: desc is not valid UTF-8 (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            "task update --details",
            task_update_details,
            "task: error: details is not valid UTF-8 (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            "task complete --evidence",
            task_complete_evidence,
            "task: error: evidence is not valid UTF-8 (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            "finding add --summary",
            finding_add_summary,
            "finding: error: summary is not valid UTF-8 (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            "lane record --what",
            lane_record_what,
            "lane record: error: what is not valid UTF-8 (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            "lane create --goal",
            lane_create_goal,
            "lane create: error: goal is not valid UTF-8 (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            "bootstrap objective",
            bootstrap_objective,
            "bootstrap: error: objective is not valid UTF-8 (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            "objective objective",
            objective_objective,
            "objective: error: objective is not valid UTF-8 (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            "search query",
            search_query,
            "search: error: query is not valid UTF-8 (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            "lane report --body",
            lane_report_body,
            "lane report: error: the report is not valid UTF-8 (ERR_INVALID_ARGUMENT)\n",
        ),
    ];
    for (label, got, want) in cases {
        failed(label, got, want, 1);
        assert_eq!(
            units_snapshot(&case),
            before,
            "{label} changed a unit artifact"
        );
    }
    let mut nul_words = support::word_args(&["in-unit", "in-lane"]);
    let mut nul_body = b"--body=VERDICT :: done".to_vec();
    nul_body.push(0);
    nul_words.push(nul_body);
    failed(
        "lane report --body NUL",
        case.lane_report_raw(&nul_words),
        "lane report: error: the report holds a NUL byte (ERR_INVALID_ARGUMENT)\n",
        1,
    );
    assert_eq!(
        case.lane_files("in-unit", "in-lane"),
        vec![
            (
                "recipe",
                std::fs::read(
                    case.root
                        .join(".contexture/units/in-unit/lanes/in-lane/recipe.md")
                )
                .ok()
            ),
            (
                "journal",
                std::fs::read(
                    case.root
                        .join(".contexture/units/in-unit/lanes/in-lane/journal.md")
                )
                .ok()
            ),
            (
                "report",
                std::fs::read(
                    case.root
                        .join(".contexture/units/in-unit/lanes/in-lane/report.md")
                )
                .ok()
            ),
        ],
        "NUL report changed a lane artifact"
    );
    assert!(
        case.lane_files("in-unit", "in-u8-lane")[0].1.is_none(),
        "lane create invalid goal wrote a recipe"
    );
    assert_eq!(
        units_snapshot(&case),
        before,
        "invalid UTF-8 changed a unit artifact"
    );

    // row 70: an invalid UTF-8 query with another bad argument refuses the other argument first
    let sh = case.search_raw(&[BAD_UTF8.to_vec(), b"--type=bogus".to_vec()]);
    failed(
        "search shell-order invalid query with bad type",
        sh,
        "search: error: unknown type 'bogus' (task, entry, finding, lane, lane_entry, session, all) (ERR_INVALID_ARGUMENT)\n",
        1,
    );
}

// E3-d [the-record-r12] row 72 labels stay each verb's own under a lane/scripts workspace path
#[test]
fn direct_verb_labels_hold_under_a_lane_scripts_workspace_path() {
    let _serial = support::serial();
    let case = support::case("lane/scripts/ws");
    case.unit("in-unit");
    rc_zero(
        "seed lane",
        lr_lane_run(
            &case,
            "create",
            &lr_lane_args("in-unit", "in-lane", &lr_lane_flags(&[])),
        ),
    );
    let mut words = support::word_args(&["in-unit"]);
    words.push(raw_flag("what", BAD_UTF8));
    failed(
        "unit record label",
        case.record_raw(&words),
        "record: error: what is not valid UTF-8 (ERR_INVALID_ARGUMENT)\n",
        1,
    );
    let mut words = support::word_args(&["add", "in-unit", "in-u8"]);
    words.push(raw_flag("objective", BAD_UTF8));
    failed(
        "task add label",
        case.task_raw(&words),
        "task: error: objective is not valid UTF-8 (ERR_INVALID_ARGUMENT)\n",
        1,
    );
    let mut words = support::word_args(&["record", "in-unit", "in-lane"]);
    words.push(raw_flag("what", BAD_UTF8));
    failed(
        "lane record label",
        case.lane_record_raw(&words),
        "lane record: error: what is not valid UTF-8 (ERR_INVALID_ARGUMENT)\n",
        1,
    );
}

// E3-d [the-record-r12] row 73 valid UTF-8 of every length lands in a WHAT and a lane create
// --goal and reads back byte for byte
#[test]
fn direct_valid_utf8_of_every_length_lands_and_reads_back() {
    let _serial = support::serial();
    let case = support::case("direct-utf8-ok");
    case.unit("in-unit");
    let good = "ascii, çalışma, 日本, \u{1f600}";
    let what = format!("--what={good}");
    rc_zero(
        "record valid utf8",
        case.record(&["in-unit", &what, "--slug=2026-09-27-e3-u8ok"]),
    );
    let shown = case.entry(&["show", "in-unit", "2026-09-27-e3-u8ok"]);
    assert_eq!(shown.2, 0, "entry show valid utf8 rc");
    assert!(
        text(&shown.0).contains(&format!("WHAT: \"{good}\"")),
        "entry show valid utf8: {}",
        text(&shown.0)
    );
    let goal = format!("--goal={good}");
    let flags = lr_lane_flags(&[goal.as_str()]);
    rc_zero(
        "lane create valid utf8",
        lr_lane_run(
            &case,
            "create",
            &lr_lane_args("in-unit", "in-u8-lane", &flags),
        ),
    );
    let recipe = case.lane("show", &["in-unit", "in-u8-lane", "recipe"]);
    assert_eq!(recipe.2, 0, "lane show recipe rc");
    assert!(
        text(&recipe.0).contains(&format!("\nGOAL ::\n  {good}\n\n")),
        "recipe goal: {}",
        text(&recipe.0)
    );
}

// E3-e [the-record-r12] row 89 a legacy entry holding a non-UTF-8 byte reads as stored
#[test]
fn direct_legacy_non_utf8_entry_reads_as_stored() {
    let _serial = support::serial();
    let case = support::case("direct-legacy-bytes");
    case.unit("in-unit");
    let journal = case.root.join(".contexture/units/in-unit/journal.md");
    let mut file = std::fs::OpenOptions::new()
        .append(true)
        .open(&journal)
        .expect("the journal opens");
    let mut extra = b"\n@entry 2026-09-20-e3-bytes\n  ANCHOR: A1\n  WHAT: \"legacy ".to_vec();
    extra.push(0xff);
    extra.extend_from_slice(b" bytes\"\n  THREAD: none\n");
    std::io::Write::write_all(&mut file, &extra).expect("the legacy bytes append");
    drop(file);
    let shown = case.entry(&["show", "in-unit", "2026-09-20-e3-bytes"]);
    assert_eq!(shown.2, 0, "legacy entry show rc: {}", text(&shown.1));
    let mut needle = b"legacy ".to_vec();
    needle.push(0xff);
    needle.extend_from_slice(b" bytes");
    assert!(
        shown.0.windows(needle.len()).any(|w| w == needle),
        "legacy entry output lost its bytes: {:?}",
        shown.0
    );
    let board = case.board(&["in-unit"]);
    assert_eq!(board.2, 0, "legacy board rc: {}", text(&board.1));
}

// Y-a R1 [the-record-r12] row 100 two-line blocks land as indented body lines, literal
// backslashes stay verbatim, and the JSON views escape them
#[test]
fn direct_two_line_blocks_and_literal_backslashes_land_verbatim() {
    let _serial = support::serial();
    let case = support::case("direct-y-a-block");
    case.unit("in-unit");
    rc_zero(
        "task add two-line block",
        case.task(&[
            "add",
            "in-unit",
            "y-multi",
            "--objective=Multi-line task",
            "--desc=first body line\nsecond body line",
        ]),
    );
    let shown = case.task(&["show", "in-unit", "y-multi"]);
    assert_eq!(shown.2, 0, "task show y-multi rc");
    assert_eq!(
        body_line_count(&text(&shown.0), "    first body line"),
        1,
        "first body line: {}",
        text(&shown.0)
    );
    assert_eq!(
        body_line_count(&text(&shown.0), "    second body line"),
        1,
        "second body line: {}",
        text(&shown.0)
    );
    rc_zero(
        "task add backslashes",
        case.task(&[
            "add",
            "in-unit",
            "y-bs",
            r"--objective=path C:\new\table",
            r"--desc=literal \n and \t stay",
        ]),
    );
    let bs = case.task(&["show", "in-unit", "y-bs"]);
    assert_eq!(bs.2, 0, "task show y-bs rc");
    let bs_text = text(&bs.0);
    let bs_lines: Vec<&str> = bs_text.lines().collect();
    assert!(
        bs_lines.contains(&r#"  OBJECTIVE: "path C:\new\table""#),
        "objective line: {bs_text}"
    );
    assert!(
        bs_lines.contains(&r"    literal \n and \t stay"),
        "description line: {bs_text}"
    );
    let json = case.task(&["show", "in-unit", "y-bs", "--json"]);
    assert!(
        text(&json.0).contains(r#""objective":"path C:\\new\\table""#),
        "json objective: {}",
        text(&json.0)
    );
    let found = case.search(&["C:\\new", "--unit=in-unit", "--json"]);
    assert!(
        !text(&found.0).contains("\"total\":0"),
        "search backslash payload: {}",
        text(&found.0)
    );
}

// Y-a R1 [the-record-r12] row 101 task update and finding add and update with two-line blocks
// keep every item
#[test]
fn direct_two_line_blocks_keep_every_item() {
    let _serial = support::serial();
    let case = support::case("direct-y-a-items");
    case.unit("in-unit");
    rc_zero(
        "seed task",
        case.task(&["add", "in-unit", "in-task", "--objective=a task"]),
    );
    rc_zero(
        "seed finding",
        case.finding(&["add", "in-unit", "IN_ONE", "--summary=One"]),
    );
    rc_zero(
        "task update two-line block",
        case.task(&[
            "update",
            "in-unit",
            "in-task",
            "--desc=first body line\nsecond body line",
        ]),
    );
    let listed = case.task(&["list", "in-unit", "--status=all"]);
    let task_lines = text(&listed.0)
        .lines()
        .filter(|l| l.starts_with("  ["))
        .count();
    assert_eq!(task_lines, 1, "task list rows: {}", text(&listed.0));
    let shown = case.task(&["show", "in-unit", "in-task"]);
    assert_eq!(
        body_line_count(&text(&shown.0), "    first body line"),
        1,
        "updated first body line: {}",
        text(&shown.0)
    );
    rc_zero(
        "finding add two-line summary",
        case.finding(&[
            "add",
            "in-unit",
            "Y_MULTI",
            "--summary=first line\nsecond line",
        ]),
    );
    let shown = case.finding(&["show", "in-unit", "Y_MULTI"]);
    assert_eq!(shown.2, 0, "finding show Y_MULTI rc");
    rc_zero(
        "finding add backslashes",
        case.finding(&["add", "in-unit", "Y_BS", r"--summary=literal \n here"]),
    );
    let shown = case.finding(&["show", "in-unit", "Y_BS"]);
    assert!(
        text(&shown.0).lines().any(|l| l == r"    literal \n here"),
        "finding backslash line: {}",
        text(&shown.0)
    );
    rc_zero(
        "finding update two-line summary",
        case.finding(&[
            "update",
            "in-unit",
            "Y_BS",
            "--summary=first line\nsecond line",
        ]),
    );
    let list = case.finding(&["list", "in-unit"]);
    assert_eq!(list.2, 0, "finding list rc: {}", text(&list.1));
    let seeded = text(&list.0)
        .lines()
        .filter(|l| l.starts_with("  Y_") || l.starts_with("  IN_"))
        .count();
    assert_eq!(seeded, 3, "finding list rows: {}", text(&list.0));
}

// Q-a R3 [the-record-r12] row 90 a block scalar keeps its newline
#[test]
fn direct_block_scalar_keeps_its_newline() {
    let _serial = support::serial();
    let case = support::case("direct-q-a-block");
    case.unit("in-unit");
    rc_zero(
        "task add block scalar",
        case.task(&[
            "add",
            "in-unit",
            "q-d",
            "--objective=Task D",
            "--desc=first line\nsecond line",
        ]),
    );
}

// Q-a R3 [the-record-r9, the-record-r12] rows 91-99 embedded newlines refuse naming the field and
// change nothing
#[test]
fn direct_embedded_newlines_refuse_and_change_nothing() {
    let _serial = support::serial();
    let case = support::case("direct-q-a-newline");
    case.unit("in-unit");
    rc_zero(
        "seed task",
        case.task(&["add", "in-unit", "in-task", "--objective=a task"]),
    );
    rc_zero(
        "seed lane",
        lr_lane_run(
            &case,
            "create",
            &lr_lane_args("in-unit", "in-lane", &lr_lane_flags(&[])),
        ),
    );
    let before = units_snapshot(&case);
    let cases: [CensusCase; 9] = [
        (
            "lane record --what",
            case.lane("record", &["in-unit", "in-lane", "--what=one\ntwo"]),
            "ERROR: embedded newline in --what (one line)\n",
        ),
        (
            "lane record --thread",
            case.lane(
                "record",
                &["in-unit", "in-lane", "--what=ok", "--thread=a\nb"],
            ),
            "ERROR: embedded newline in --thread (one line)\n",
        ),
        (
            "record --what",
            case.record(&["in-unit", "--what=one\ntwo"]),
            "ERROR: embedded newline in a record flag value (one line)\n",
        ),
        (
            "record --thread",
            case.record(&[
                "in-unit",
                "--what=one line",
                "--thread=first line\nsecond line",
            ]),
            "ERROR: embedded newline in a record flag value (one line)\n",
        ),
        (
            "record --group",
            case.record(&[
                "in-unit",
                "--what=one line",
                "--group=first line\nsecond line",
            ]),
            "ERROR: embedded newline in a record flag value (one line)\n",
        ),
        (
            "task add --objective",
            case.task(&[
                "add",
                "in-unit",
                "q-b",
                "--objective=first line\nsecond line",
            ]),
            "ERROR: embedded newline in --objective (one line)\n",
        ),
        (
            "task update --objective",
            case.task(&[
                "update",
                "in-unit",
                "in-task",
                "--objective=first line\nsecond line",
            ]),
            "ERROR: embedded newline in --objective (one line)\n",
        ),
        (
            "task complete --evidence",
            case.task(&[
                "complete",
                "in-unit",
                "in-task",
                "--evidence=first line\nsecond line",
            ]),
            "ERROR: embedded newline in --evidence (one line)\n",
        ),
        (
            "task drop --reason",
            case.task(&[
                "drop",
                "in-unit",
                "in-task",
                "--reason=first line\nsecond line",
            ]),
            "ERROR: embedded newline in --reason (one line)\n",
        ),
    ];
    for (label, got, want) in cases {
        failed(label, got, want, 1);
        assert_eq!(
            units_snapshot(&case),
            before,
            "{label} changed a unit artifact"
        );
    }
}

// Y-c R2 [the-record-r9, the-record-r12] rows 102-106 carriage returns refuse rc 1 and change
// nothing
#[test]
fn direct_carriage_returns_refuse_and_change_nothing() {
    let _serial = support::serial();
    let case = support::case("direct-y-c-cr");
    case.unit("in-unit");
    rc_zero(
        "seed task",
        case.task(&["add", "in-unit", "in-task", "--objective=a task"]),
    );
    rc_zero(
        "seed finding",
        case.finding(&["add", "in-unit", "IN_ONE", "--summary=One"]),
    );
    rc_zero(
        "seed entry",
        case.record(&[
            "in-unit",
            "--what=a closer target",
            "--slug=2026-09-27-in-target",
        ]),
    );
    rc_zero(
        "seed lane",
        lr_lane_run(
            &case,
            "create",
            &lr_lane_args("in-unit", "in-lane", &lr_lane_flags(&[])),
        ),
    );
    let before = units_snapshot(&case);
    let field = "ERROR: embedded carriage return in a field value (the dialect is LF)\n";
    let record_flag =
        "ERROR: embedded carriage return in a record flag value (the dialect is LF)\n";
    let cases: [CensusCase; 5] = [
        (
            "task add --desc",
            case.task(&[
                "add",
                "in-unit",
                "y-cr",
                "--objective=CR task",
                "--desc=carriage\rreturn",
            ]),
            field,
        ),
        (
            "finding add --summary",
            case.finding(&["add", "in-unit", "Y_CR", "--summary=carriage\rreturn"]),
            field,
        ),
        (
            "record --what",
            case.record(&["in-unit", "--what=carriage\rreturn"]),
            record_flag,
        ),
        (
            "record --closes",
            case.record(&[
                "in-unit",
                "--what=one line",
                "--closes=2026-09-27-in-target (folded: carriage\rreturn)",
            ]),
            record_flag,
        ),
        (
            "lane record --what",
            case.lane("record", &["in-unit", "in-lane", "--what=carriage\rreturn"]),
            field,
        ),
    ];
    for (label, got, want) in cases {
        failed(label, got, want, 1);
        assert_eq!(
            units_snapshot(&case),
            before,
            "{label} changed a unit artifact"
        );
    }
    rc_zero(
        "task still startable after Y-c refusals",
        case.task(&["start", "in-unit", "in-task"]),
    );
}

fn b_strings() -> (
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
) {
    (
        r#"B a\b c\\d \n e\"#,
        r#"B a\\b c\\\\d \\n e\\"#,
        r#"body a\b c\\d"#,
        r#"body \n lit \t lit end\"#,
        r#"S a\b c\\d \n e\"#,
        r#"S a\\b c\\\\d \\n e\\"#,
    )
}

// B [the-record-r12] row 69 backslash payloads travel through task add, show, and the --json
// views byte for byte
#[test]
fn direct_task_backslash_payloads_travel_verbatim() {
    let _serial = support::serial();
    let case = support::case("direct-b-task");
    case.unit("in-unit");
    let (obj, json, l1, l2, _, _) = b_strings();
    let objective = format!("--objective={obj}");
    let desc = format!("--desc={l1}\n{l2}");
    rc_zero(
        "task add backslash payload",
        case.task(&["add", "in-unit", "b-task", &objective, &desc]),
    );
    let shown = case.task(&["show", "in-unit", "b-task"]);
    assert_eq!(shown.2, 0, "task show b-task rc: {}", text(&shown.1));
    let shown_text = text(&shown.0);
    let lines: Vec<&str> = shown_text.lines().collect();
    let objective_line = format!("  OBJECTIVE: \"{obj}\"");
    assert!(
        lines.contains(&objective_line.as_str()),
        "task objective line: {shown_text}"
    );
    let first_body = format!("    {l1}");
    let second_body = format!("    {l2}");
    assert_eq!(
        lines
            .iter()
            .filter(|l| **l == first_body.as_str() || **l == second_body.as_str())
            .count(),
        2,
        "task body lines: {shown_text}"
    );
    let stored = std::fs::read_to_string(case.root.join(".contexture/units/in-unit/backlog.md"))
        .expect("the stored backlog");
    assert_eq!(
        stored
            .lines()
            .filter(|l| *l == format!("    {l1}") || *l == format!("    {l2}"))
            .count(),
        2,
        "stored body lines: {stored}"
    );
    let json_show = case.task(&["show", "in-unit", "b-task", "--json"]);
    assert!(
        text(&json_show.0).contains(&format!("\"objective\":\"{json}\"")),
        "task json objective: {}",
        text(&json_show.0)
    );
    let json_list = case.task(&["list", "in-unit", "--json"]);
    assert!(
        text(&json_list.0).contains(&format!("\"objective\":\"{json}\"")),
        "task list json objective: {}",
        text(&json_list.0)
    );
}

// B [the-record-r12] row 68 backslash payloads travel through finding add, record, board, entry
// show, and search
#[test]
fn direct_finding_and_record_backslash_payloads_travel_verbatim() {
    let _serial = support::serial();
    let case = support::case("direct-b-find");
    case.unit("in-unit");
    let (_, _, _, _, sum, sum_json) = b_strings();
    let summary = format!("--summary={sum}");
    rc_zero(
        "finding add backslash payload",
        case.finding(&["add", "in-unit", "B_BS", &summary]),
    );
    let knowledge =
        std::fs::read_to_string(case.root.join(".contexture/units/in-unit/knowledge.md"))
            .expect("the stored knowledge");
    assert!(
        knowledge.lines().any(|l| l == format!("    {sum}")),
        "stored knowledge line: {knowledge}"
    );
    let shown = case.finding(&["show", "in-unit", "B_BS"]);
    assert!(
        text(&shown.0).lines().any(|l| l == format!("    {sum}")),
        "finding show line: {}",
        text(&shown.0)
    );
    let listed = case.finding(&["list", "in-unit", "--json"]);
    assert!(
        text(&listed.0).contains(sum_json),
        "finding list json: {}",
        text(&listed.0)
    );
    let what = r#"W a\b c\\d \n e\"#;
    let what_json = r#"W a\\b c\\\\d \\n e\\"#;
    let what_arg = format!("--what={what}");
    rc_zero(
        "record backslash payload",
        case.record(&["in-unit", &what_arg, "--slug=2026-09-27-b-bs"]),
    );
    let entry_show = case.entry(&["show", "in-unit", "2026-09-27-b-bs"]);
    assert!(
        text(&entry_show.0)
            .lines()
            .any(|l| l == format!("  WHAT: \"{what}\"")),
        "entry show line: {}",
        text(&entry_show.0)
    );
    let board = case.board(&["in-unit"]);
    assert!(
        text(&board.0)
            .lines()
            .any(|l| l == format!("  WHAT: \"{what}\"")),
        "board line: {}",
        text(&board.0)
    );
    let json = case.entry(&["show", "in-unit", "2026-09-27-b-bs", "--json"]);
    assert!(
        text(&json.0).contains(what_json),
        "entry show json: {}",
        text(&json.0)
    );
    let found = case.search(&["c\\\\d", "--unit=in-unit", "--json"]);
    assert!(
        !text(&found.0).contains("\"total\":0"),
        "search backslash payload: {}",
        text(&found.0)
    );
}

// B [the-record-r12, the-record-r16] row 67 backslash payloads travel through lane record and a
// lane report, the write echo one line with its size
#[test]
fn direct_lane_backslash_payloads_travel_verbatim() {
    let _serial = support::serial();
    let case = support::case("direct-b-lane");
    case.unit("in-unit");
    rc_zero(
        "seed lane",
        lr_lane_run(
            &case,
            "create",
            &lr_lane_args("in-unit", "in-lane", &lr_lane_flags(&[])),
        ),
    );
    let lw = r#"L a\b c\\d \n e\"#;
    let lw_arg = format!("--what={lw}");
    rc_zero(
        "lane record backslash payload",
        case.lane("record", &["in-unit", "in-lane", &lw_arg]),
    );
    let journal = case.lane("show", &["in-unit", "in-lane", "journal"]);
    assert!(
        text(&journal.0).contains(lw),
        "lane journal missed payload: {}",
        text(&journal.0)
    );
    let report = "r1 a\\b\nr2 c\\\\d\nr3 \\n lit\n\\\nr5 trailing\\\nVERDICT :: done, the backslash report\nFINDINGS :: the backslash findings\n";
    let mut words = support::word_args(&["in-unit", "in-lane"]);
    words.push(raw_flag("body", report.as_bytes()));
    let echo = case.lane_report_raw(&words);
    assert_eq!(echo.2, 0, "lane report rc: {}", text(&echo.1));
    assert_eq!(text(&echo.1), "", "lane report stderr");
    assert_eq!(
        echo.0,
        format!(
            "lane report written: in-lane in in-unit ({} bytes)\n",
            report.len()
        )
        .into_bytes(),
        "lane report echo"
    );
    let shown = case.lane("show", &["in-unit", "in-lane", "report"]);
    assert_eq!(shown.0, report.as_bytes(), "lane report read-back");
    assert_eq!(
        std::fs::read(
            case.root
                .join(".contexture/units/in-unit/lanes/in-lane/report.md")
        )
        .expect("the stored report"),
        report.as_bytes(),
        "stored report bytes"
    );
}

fn seed_ref_case(label: &str) -> support::Case {
    let case = support::case(label);
    case.unit("e3-unit");
    rc_zero(
        "seed task",
        case.task(&["add", "e3-unit", "e3-task", "--objective=a task"]),
    );
    rc_zero(
        "seed finding",
        case.finding(&["add", "e3-unit", "E3_ONE", "--summary=one"]),
    );
    rc_zero(
        "seed entry",
        case.record(&["e3-unit", "--what=the target", "--slug=2026-09-27-e3-t"]),
    );
    rc_zero(
        "seed lane",
        lr_lane_run(
            &case,
            "create",
            &lr_lane_args("e3-unit", "e3-lane", &lr_lane_flags(&[])),
        ),
    );
    case
}

fn short_ref_line(label: &str, value: &str, full: &str) -> String {
    format!(
        "{label}: error: malformed ref '{value}': a reference is a full address <owner>#<path>; write {full} (ERR_INVALID_ARGUMENT)\n"
    )
}

fn shape_ref_line(label: &str, value: &str) -> String {
    format!(
        "{label}: error: malformed ref '{value}': a reference is <owner>#<path>, one token without blanks, control characters, or double quotes (ERR_INVALID_ARGUMENT)\n"
    )
}

// E3-c [the-record-r18] row 127 a legacy free-text REF reads as stored
#[test]
fn direct_legacy_free_text_ref_reads_as_stored() {
    let _serial = support::serial();
    let case = seed_ref_case("direct-e3-c");
    let journal = case.root.join(".contexture/units/e3-unit/journal.md");
    let mut file = std::fs::OpenOptions::new()
        .append(true)
        .open(&journal)
        .expect("the journal opens");
    std::io::Write::write_all(
        &mut file,
        b"\n@entry 2026-09-20-e3-legacy\n  ANCHOR: A1\n  WHAT: \"legacy ref\"\n  THREAD: none\n  REF: \"a free text legacy reference\"\n",
    )
    .expect("the legacy ref appends");
    drop(file);
    let shown = case.entry(&["show", "e3-unit", "2026-09-20-e3-legacy"]);
    assert_eq!(shown.2, 0, "legacy ref show rc: {}", text(&shown.1));
    assert!(
        text(&shown.0)
            .lines()
            .any(|l| l == "  REF: \"a free text legacy reference\""),
        "legacy ref line: {}",
        text(&shown.0)
    );
}

// E3-e [the-record-r-xbt3g] row 143 lane create takes --task and --decision as unit# addresses
// checked to exist, and refuses the retired forms naming the full one
#[test]
fn direct_lane_create_task_and_decision_addresses() {
    let _serial = support::serial();
    let case = seed_ref_case("direct-e3-e");
    let flags = lr_lane_flags(&[
        "--task=unit#e3-unit/task/e3-task",
        "--decision=unit#e3-unit/entry/2026-09-27-e3-t",
    ]);
    rc_zero(
        "lane create full task and decision addresses",
        lr_lane_run(&case, "create", &lr_lane_args("e3-unit", "e3-td", &flags)),
    );
    let recipe = case.lane("show", &["e3-unit", "e3-td", "recipe"]);
    assert_eq!(
        recipe.2,
        0,
        "lane show e3-td recipe rc: {}",
        text(&recipe.1)
    );
    assert!(
        text(&recipe.0).contains(
            "  TASKS: unit#e3-unit/task/e3-task\n  DECISIONS: unit#e3-unit/entry/2026-09-27-e3-t\n"
        ),
        "recipe task and decision lines: {}",
        text(&recipe.0)
    );
    let flags = lr_lane_flags(&["--task=backlog#e3-task"]);
    failed(
        "lane create retired task form",
        lr_lane_run(
            &case,
            "create",
            &lr_lane_args("e3-unit", "e3-t2", &flags),
        ),
        "lane create: error: malformed task 'backlog#e3-task': a task is unit#<unit>/task/<slug>; write unit#e3-unit/task/e3-task (ERR_INVALID_ARGUMENT)\n",
        1,
    );
    assert!(
        case.lane_files("e3-unit", "e3-t2")[0].1.is_none(),
        "refused retired task form wrote a recipe"
    );
    let flags = lr_lane_flags(&["--decision=unit#e3-unit/entry/2026-09-27-nope"]);
    failed(
        "lane create missing decision address",
        lr_lane_run(
            &case,
            "create",
            &lr_lane_args("e3-unit", "e3-t3", &flags),
        ),
        "lane create: error: ref 'unit#e3-unit/entry/2026-09-27-nope': target not found (ERR_ENTITY_NOT_FOUND)\n",
        1,
    );
    assert!(
        case.lane_files("e3-unit", "e3-t3")[0].1.is_none(),
        "refused missing decision wrote a recipe"
    );
}

// E3-a [the-record-r9, the-record-r18] rows 115-122 every write path refuses a retired short
// form naming its full address, a malformed value by the shape check, and a newline, and lands
// nothing; S1-g [the-record-r2] row 174 a plain full ref lands through record --ref (the
// no-child/docs route holds in the loop's reference_route test)
#[test]
fn direct_ref_refusals_on_every_write_path() {
    let _serial = support::serial();
    let case = seed_ref_case("direct-e3-a-writes");
    let before = units_snapshot(&case);
    let full = "unit#e3-unit/entry/x";
    let long = "unit#e3-unit/entry/x\ny";

    let got = case.record(&["e3-unit", "--what=ref probe", "--ref=journal#x"]);
    failed(
        "record --ref short",
        got,
        &short_ref_line("record", "journal#x", full),
        1,
    );
    failed(
        "record --ref malformed",
        case.record(&["e3-unit", "--what=ref probe", "--ref=bareword"]),
        &shape_ref_line("record", "bareword"),
        1,
    );
    failed(
        "record --ref newline",
        case.record(&["e3-unit", "--what=ref probe", &format!("--ref={long}")]),
        "ERROR: embedded newline in a record flag value (one line)\n",
        1,
    );

    failed(
        "finding add --ref short",
        case.finding(&[
            "add",
            "e3-unit",
            "E3_TWO",
            "--summary=two",
            "--ref=journal#x",
        ]),
        &short_ref_line("finding", "journal#x", full),
        1,
    );
    failed(
        "finding add --ref malformed",
        case.finding(&[
            "add",
            "e3-unit",
            "E3_TWO",
            "--summary=two",
            "--ref=bareword",
        ]),
        &shape_ref_line("finding", "bareword"),
        1,
    );
    failed(
        "finding add --ref newline",
        case.finding(&[
            "add",
            "e3-unit",
            "E3_TWO",
            "--summary=two",
            &format!("--ref={long}"),
        ]),
        "ERROR: embedded newline in --ref (one line)\n",
        1,
    );

    failed(
        "finding update --ref short",
        case.finding(&["update", "e3-unit", "E3_ONE", "--ref=journal#x"]),
        &short_ref_line("finding", "journal#x", full),
        1,
    );
    failed(
        "finding update --ref malformed",
        case.finding(&["update", "e3-unit", "E3_ONE", "--ref=bareword"]),
        &shape_ref_line("finding", "bareword"),
        1,
    );
    failed(
        "finding update --ref newline",
        case.finding(&["update", "e3-unit", "E3_ONE", &format!("--ref={long}")]),
        "ERROR: embedded newline in --ref (one line)\n",
        1,
    );

    failed(
        "finding supersede --ref short",
        case.finding(&[
            "supersede",
            "e3-unit",
            "E3_ONE",
            "E3_THREE",
            "--summary=three",
            "--ref=journal#x",
        ]),
        &short_ref_line("finding", "journal#x", full),
        1,
    );
    failed(
        "finding supersede --ref malformed",
        case.finding(&[
            "supersede",
            "e3-unit",
            "E3_ONE",
            "E3_THREE",
            "--summary=three",
            "--ref=bareword",
        ]),
        &shape_ref_line("finding", "bareword"),
        1,
    );
    failed(
        "finding supersede --ref newline",
        case.finding(&[
            "supersede",
            "e3-unit",
            "E3_ONE",
            "E3_THREE",
            "--summary=three",
            &format!("--ref={long}"),
        ]),
        "ERROR: embedded newline in --ref (one line)\n",
        1,
    );

    failed(
        "lane record --ref short",
        case.lane(
            "record",
            &["e3-unit", "e3-lane", "--what=lane probe", "--ref=journal#x"],
        ),
        &short_ref_line("lane record", "journal#x", full),
        1,
    );
    failed(
        "lane record --ref malformed",
        case.lane(
            "record",
            &["e3-unit", "e3-lane", "--what=lane probe", "--ref=bareword"],
        ),
        &shape_ref_line("lane record", "bareword"),
        1,
    );
    let newline_ref = format!("--ref={long}");
    failed(
        "lane record --ref newline",
        case.lane(
            "record",
            &[
                "e3-unit",
                "e3-lane",
                "--what=lane probe",
                newline_ref.as_str(),
            ],
        ),
        "ERROR: embedded newline in --ref (one line)\n",
        1,
    );

    for (label, value, want) in [
        (
            "lane create --ref short",
            "--ref=journal#x",
            short_ref_line("lane create", "journal#x", full),
        ),
        (
            "lane create --ref malformed",
            "--ref=bareword",
            shape_ref_line("lane create", "bareword"),
        ),
        (
            "lane create --ref newline",
            newline_ref.as_str(),
            "lane create: error: --ref holds a newline; each value is one line (ERR_INVALID_ARGUMENT)\n".to_string(),
        ),
    ] {
        let flags = lr_lane_flags(&[value]);
        let lane = format!("e3-{}", label.replace(' ', "-"));
        let got = lr_lane_run(
            &case,
            "create",
            &lr_lane_args("e3-unit", &lane, &flags),
        );
        failed(label, got, &want, 1);
        assert!(
            case.lane_files("e3-unit", &lane)[0].1.is_none(),
            "{label} wrote a recipe"
        );
    }

    failed(
        "task add --refs short",
        case.task(&[
            "add",
            "e3-unit",
            "e3-bad",
            "--objective=bad refs",
            "--refs=unit#e3-unit/task/e3-task journal#x",
        ]),
        &short_ref_line("task add", "journal#x", full),
        1,
    );
    failed(
        "task add --refs malformed",
        case.task(&[
            "add",
            "e3-unit",
            "e3-bad",
            "--objective=bad refs",
            "--refs=unit#e3-unit/task/e3-task bareword",
        ]),
        &shape_ref_line("task add", "bareword"),
        1,
    );
    failed(
        "task add --refs newline",
        case.task(&[
            "add",
            "e3-unit",
            "e3-bad",
            "--objective=bad refs",
            &format!("--refs=unit#e3-unit/task/e3-task {long}"),
        ]),
        "ERROR: embedded newline in --refs (one line)\n",
        1,
    );

    failed(
        "task update --refs short",
        case.task(&["update", "e3-unit", "e3-task", "--refs=journal#x"]),
        &short_ref_line("task update", "journal#x", full),
        1,
    );
    failed(
        "task update --refs malformed",
        case.task(&["update", "e3-unit", "e3-task", "--refs=bareword"]),
        &shape_ref_line("task update", "bareword"),
        1,
    );
    failed(
        "task update --refs newline",
        case.task(&["update", "e3-unit", "e3-task", &format!("--refs={long}")]),
        "ERROR: embedded newline in --refs (one line)\n",
        1,
    );

    assert_eq!(
        units_snapshot(&case),
        before,
        "a refused ref write changed a unit artifact"
    );
    rc_zero(
        "record --ref plain full address",
        case.record(&[
            "e3-unit",
            "--what=ref probe",
            "--ref=file#.contexture/config",
            "--slug=2026-09-27-ref-plain",
        ]),
    );
    let shown = case.entry(&["show", "e3-unit", "2026-09-27-ref-plain"]);
    assert!(
        text(&shown.0)
            .lines()
            .any(|l| l == "  REF: \"file#.contexture/config\""),
        "plain ref landed: {}",
        text(&shown.0)
    );
}

// [the-record-r-xbt3g] rows 166-169 lane create --replace reruns the create check with a
// malformed, retired, empty-spaced, or empty ref and refuses with its one stderr line keeping
// recipe, journal, and report byte equal; [the-record-r9, the-record-r-xbt3g] rows 170-173 lane
// create with the same refs refuses and writes nothing
#[test]
fn direct_lane_create_ref_and_replace_refusals() {
    let _serial = support::serial();
    let case = seed_ref_case("direct-e3-lane-create-refs");
    rc_zero(
        "seed replace lane",
        lr_lane_run(
            &case,
            "create",
            &lr_lane_args("e3-unit", "sub-lane", &lr_lane_flags(&[])),
        ),
    );
    rc_zero(
        "seed replace journal event",
        case.lane(
            "record",
            &[
                "e3-unit",
                "sub-lane",
                "--what=the event",
                "--slug=2026-09-27-sub-e1",
            ],
        ),
    );
    let report = "VERDICT :: done\nFINDINGS :: the stored findings";
    let mut words = support::word_args(&["e3-unit", "sub-lane"]);
    words.push(raw_flag("body", report.as_bytes()));
    rc_zero("seed replace report", case.lane_report_raw(&words));
    let before = units_snapshot(&case);

    let malformed = shape_ref_line("lane create", "bare word");
    let retired = short_ref_line(
        "lane create",
        "lanes/x-lane/report",
        "unit#e3-unit/lane/x-lane/report",
    );
    let empty = shape_ref_line("lane create", "");

    let replace_cases: [(&str, Vec<&str>, String); 4] = [
        (
            "replace malformed",
            vec!["--replace", "--ref=bare word"],
            malformed.clone(),
        ),
        (
            "replace retired",
            vec!["--replace", "--ref=lanes/x-lane/report"],
            retired.clone(),
        ),
        (
            "replace empty spaced",
            vec!["--replace", "--ref", ""],
            empty.clone(),
        ),
        ("replace empty", vec!["--replace", "--ref="], empty.clone()),
    ];
    for (label, extra, want) in replace_cases {
        let flags = lr_lane_flags(&extra);
        failed(
            label,
            lr_lane_run(
                &case,
                "create",
                &lr_lane_args("e3-unit", "sub-lane", &flags),
            ),
            &want,
            1,
        );
        assert_eq!(units_snapshot(&case), before, "{label} changed an artifact");
    }

    let create_cases: [(&str, Vec<&str>, String); 4] = [
        ("create malformed", vec!["--ref=bare word"], malformed),
        ("create retired", vec!["--ref=lanes/x-lane/report"], retired),
        ("create empty spaced", vec!["--ref", ""], empty.clone()),
        ("create empty", vec!["--ref="], empty),
    ];
    for (label, extra, want) in create_cases {
        let flags = lr_lane_flags(&extra);
        let lane = label.replace(' ', "-");
        failed(
            label,
            lr_lane_run(&case, "create", &lr_lane_args("e3-unit", &lane, &flags)),
            &want,
            1,
        );
        assert!(
            case.lane_files("e3-unit", &lane)[0].1.is_none(),
            "{label} wrote a recipe"
        );
    }
    assert_eq!(
        units_snapshot(&case),
        before,
        "refused lane create refs changed an artifact"
    );
}

// [the-record-r14] rows 175-179 refs-to refuses a retired short target naming its full address
// and an owner shape broken after a lowercase first letter as malformed, never as no referrer
#[test]
fn direct_refs_to_target_refusals() {
    let _serial = support::serial();
    let case = seed_ref_case("direct-refs-to-refusals");
    for (target, full) in [
        ("IDEAS.md#y", "store#ideas/y"),
        ("journal#x", "unit#<unit>/entry/x"),
        ("knowledge#X", "unit#<unit>/finding/X"),
        (
            "lane#la/report#VERDICT",
            "unit#<unit>/lane/la/report/VERDICT",
        ),
    ] {
        failed(
            &format!("refs-to retired target {target}"),
            case.refs_to(&[target]),
            &short_ref_line("refs-to", target, full),
            1,
        );
    }
    for target in ["fooBAR#x", "aB#x", "a@b#x", "a:b#x"] {
        failed(
            &format!("refs-to broken shape {target}"),
            case.refs_to(&[target]),
            &shape_ref_line("refs-to", target),
            1,
        );
        let json = case.refs_to(&[target, "--json"]);
        assert_eq!(json.2, 1, "refs-to --json {target} rc");
    }
}

type CensusTables = Vec<(String, Vec<(String, Vec<String>)>)>;

struct CensusRow {
    key: String,
    code: i32,
    out: Vec<u8>,
}

fn csv(args: &[&str]) -> Vec<String> {
    args.iter().map(|a| (*a).to_string()).collect()
}

fn census_copy_tree(from: &std::path::Path, to: &std::path::Path) {
    std::fs::create_dir_all(to).expect("the copied folder");
    let mut entries: Vec<std::path::PathBuf> = std::fs::read_dir(from)
        .expect("the source folder")
        .filter_map(Result::ok)
        .map(|e| e.path())
        .collect();
    entries.sort();
    for path in entries {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let parent = path
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .unwrap_or("");
        if path.is_dir() {
            if parent == "rust" && (name == "target" || name == "dist") {
                continue;
            }
            census_copy_tree(&path, &to.join(name));
        } else {
            std::fs::copy(&path, to.join(name)).expect("the copied file");
        }
    }
}

fn census_stage(case: &support::Case) {
    let root = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
    for module in ["lane", "rhythm"] {
        let from = root.join("base/.contexture/modules").join(module);
        census_copy_tree(&from, &case.root.join(".contexture/modules").join(module));
    }
    let extensions = root.join("extensions");
    let mut dirs: Vec<std::path::PathBuf> = std::fs::read_dir(&extensions)
        .expect("the extensions folder")
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();
    for dir in dirs {
        let payload = dir.join(".contexture");
        if payload.is_dir() {
            census_copy_tree(&payload, &case.root.join(".contexture"));
        }
    }
    case.write("census-note.txt", b"the census note\n");
}

fn census_listed(out: &str, head: &str) -> Vec<String> {
    let marker = format!("{head}:\n");
    let start = out
        .find(&marker)
        .map(|i| i + marker.len())
        .unwrap_or(out.len());
    let block = out[start..].split("\n\n").next().unwrap_or("");
    block
        .lines()
        .filter(|l| {
            l.starts_with("  ")
                && l.chars()
                    .nth(2)
                    .map(|c| c.is_ascii_lowercase())
                    .unwrap_or(false)
        })
        .map(|l| l.split_whitespace().next().unwrap_or("").to_string())
        .collect()
}

fn census_read_tables(case: &support::Case) -> CensusTables {
    let mut tables = CensusTables::new();
    for module in ["unit", "lane", "rhythm", "store"] {
        let help = case.cli(&[module, "help"]);
        assert_eq!(help.2, 0, "{module} help rc: {}", text(&help.1));
        let verbs = census_listed(&text(&help.0), "verbs");
        let mut rows = Vec::new();
        for verb in verbs {
            let table = case.cli(&[module, "help", &verb]);
            assert_eq!(table.2, 0, "{module} help {verb} rc: {}", text(&table.1));
            let subs = census_listed(&text(&table.0), "subcommands");
            rows.push((verb, subs));
        }
        tables.push((module.to_string(), rows));
    }
    tables
}

fn census_subs<'a>(tables: &'a CensusTables, module: &str, verb: &str) -> &'a [String] {
    tables
        .iter()
        .find(|(m, _)| m == module)
        .and_then(|(_, verbs)| verbs.iter().find(|(v, _)| v == verb))
        .map(|(_, subs)| subs.as_slice())
        .unwrap_or(&[])
}

fn census_key_of(tables: &CensusTables, argv: &[&str]) -> String {
    let module = argv.first().copied().unwrap_or("");
    let verb = argv.get(1).copied().unwrap_or("");
    let subs = census_subs(tables, module, verb);
    let sub = argv
        .get(2..)
        .unwrap_or(&[])
        .iter()
        .find(|a| subs.iter().any(|s| s == *a));
    match sub {
        Some(s) => format!("{module} {verb} {s}"),
        None => format!("{module} {verb}"),
    }
}

fn census_required(tables: &CensusTables) -> Vec<String> {
    let mut out = Vec::new();
    for (module, verbs) in tables {
        for (verb, subs) in verbs {
            if subs.is_empty() {
                out.push(format!("{module} {verb}"));
            } else {
                for sub in subs {
                    out.push(format!("{module} {verb} {sub}"));
                }
            }
        }
    }
    out
}

fn census_call(case: &support::Case, argv: &[&str]) -> (Vec<u8>, Vec<u8>, i32) {
    use ctx_engine::inputs::Inputs;
    use ctx_engine::stream::Output;
    let words: Vec<Vec<u8>> = argv.iter().map(|a| a.as_bytes().to_vec()).collect();
    let mut out = Output::capture();
    let module = argv.first().copied().unwrap_or("");
    let verb = argv.get(1).copied().unwrap_or("");
    if module == "store" && verb == "config" {
        let args: Vec<&str> = argv.get(2..).unwrap_or(&[]).to_vec();
        return case.store_config(&args);
    }
    let drawer_hook = matches!((module, verb), ("unit", "load") | ("unit", "refresh"));
    if drawer_hook {
        case.use_noop_drawer_hook();
    }
    let inputs: Inputs = case.inputs();
    if module == "unit" && verb == "lane" {
        let args = &words[2..];
        let report = args.first().map(Vec::as_slice) == Some(b"report");
        let rc = if report {
            ctx_engine::unit_verbs::lane::run_with_stdin(
                &inputs,
                args,
                &mut out,
                b"CHANGED :: the census report\nLEFT_ON_DISK :: none\n",
            )
        } else {
            ctx_engine::unit_verbs::lane::run(&inputs, args, &mut out)
        };
        return (out.out_text().to_vec(), out.err_text().to_vec(), rc);
    }
    let rc = match module {
        "unit" => {
            let f: fn(&Inputs, &[Vec<u8>], &mut Output) -> i32 = match verb {
                "begin" => ctx_engine::unit_verbs::begin::run,
                "bootstrap" => ctx_engine::unit_verbs::bootstrap::run,
                "check" => ctx_engine::unit_verbs::check::run,
                "close" => ctx_engine::unit_verbs::close::run,
                "events" => ctx_engine::unit_verbs::events::run,
                "history" => ctx_engine::unit_verbs::history::run,
                "lane" => ctx_engine::unit_verbs::lane::run,
                "note" => ctx_engine::unit_verbs::note::run,
                "objective" => ctx_engine::unit_verbs::objective::run,
                "plan" => ctx_engine::unit_verbs::plan::run,
                "record" => ctx_engine::unit_verbs::record::run,
                "refers" => ctx_engine::unit_verbs::refers::run,
                "reopen" => ctx_engine::unit_verbs::reopen::run,
                "refs" => ctx_engine::unit_verbs::refs::run,
                "stamp" => ctx_engine::unit_verbs::stamp::run,
                "task" => ctx_engine::unit_verbs::task::run,
                "wait" => ctx_engine::unit_verbs::wait::run,
                "finding" => ctx_engine::unit_verbs::finding::run,
                "entry" => ctx_engine::unit_verbs::entry::run,
                "list" => ctx_engine::unit_verbs::list::run,
                "migrate" => ctx_engine::unit_verbs::migrate::run,
                "get" => ctx_engine::unit_verbs::get::run,
                "load" => ctx_engine::unit_verbs::load::run,
                "refresh" => ctx_engine::unit_verbs::refresh::run,
                "board" => ctx_engine::unit_verbs::board::run,
                "audit" => ctx_engine::unit_verbs::audit::run,
                "search" => ctx_engine::unit_verbs::search::run,
                "diagnose" => ctx_engine::unit_verbs::diagnose::run,
                "refs-to" => ctx_engine::unit_verbs::refs_to::run,
                "scope" => ctx_engine::unit_verbs::scope::run,
                "transfer" => ctx_engine::unit_verbs::transfer::run,
                "update" => ctx_engine::unit_verbs::update::run,
                other => panic!("census unknown unit verb {other}"),
            };
            f(&inputs, &words[2..], &mut out)
        }
        "lane" => {
            let f: fn(&Inputs, &[Vec<u8>], &mut Output) -> i32 = match verb {
                "create" => ctx_engine::lane_verbs::create::run,
                "record" => ctx_engine::lane_verbs::record::run,
                "report" => ctx_engine::lane_verbs::report::run,
                "show" => ctx_engine::lane_verbs::show::run,
                other => panic!("census unknown lane verb {other}"),
            };
            f(&inputs, &words[2..], &mut out)
        }
        "rhythm" => {
            if verb == "write" {
                let name = words
                    .get(2)
                    .cloned()
                    .unwrap_or_else(|| b"census-rhythm".to_vec());
                let text = format!(
                    "@rhythm {}\n  use when: the census writes one workspace copy\n  activation: propose\n  1. ONE: the first census gate\n",
                    String::from_utf8_lossy(&name)
                );
                ctx_engine::rhythm_verbs::write::run_with_stdin(
                    &inputs,
                    &words[2..],
                    &mut out,
                    text.into_bytes(),
                )
            } else {
                let f: fn(&Inputs, &[Vec<u8>], &mut Output) -> i32 = match verb {
                    "current" => ctx_engine::rhythm_verbs::current::run,
                    "list" => ctx_engine::rhythm_verbs::list::run,
                    "show" => ctx_engine::rhythm_verbs::show::run,
                    "remove" => ctx_engine::rhythm_verbs::remove::run,
                    other => panic!("census unknown rhythm verb {other}"),
                };
                f(&inputs, &words[2..], &mut out)
            }
        }
        "store" => {
            let f: fn(&Inputs, &[Vec<u8>], &mut Output) -> i32 = match verb {
                "get" => ctx_engine::store_verbs::records::get,
                "list" => ctx_engine::store_verbs::records::list,
                "put" => ctx_engine::store_verbs::records::put,
                "set" => ctx_engine::store_verbs::records::set,
                "delete" => ctx_engine::store_verbs::records::delete,
                "search" => ctx_engine::store_verbs::search::run,
                "check" => ctx_engine::store_verbs::check::run,
                "config" => ctx_engine::store_verbs::config::run,
                other => panic!("census unknown store verb {other}"),
            };
            f(&inputs, &words[2..], &mut out)
        }
        other => panic!("census unknown module {other}"),
    };
    if drawer_hook {
        case.clear_drawer_hook();
    }
    (out.out_text().to_vec(), out.err_text().to_vec(), rc)
}

fn record_waiting(
    case: &support::Case,
    args: &[&str],
    wait: std::time::Duration,
) -> (Vec<u8>, Vec<u8>, i32) {
    let inputs = case.inputs();
    let words: Vec<Vec<u8>> = args.iter().map(|a| a.as_bytes().to_vec()).collect();
    let mut out = ctx_engine::stream::Output::capture();
    let rc = ctx_engine::unit_verbs::record::run_waiting(&inputs, &words, wait, &mut out);
    (out.out_text().to_vec(), out.err_text().to_vec(), rc)
}

fn task_waiting(
    case: &support::Case,
    args: &[&str],
    wait: std::time::Duration,
) -> (Vec<u8>, Vec<u8>, i32) {
    let inputs = case.inputs();
    let words: Vec<Vec<u8>> = args.iter().map(|a| a.as_bytes().to_vec()).collect();
    let mut out = ctx_engine::stream::Output::capture();
    let rc = ctx_engine::unit_verbs::task::run_waiting(&inputs, &words, wait, &mut out);
    (out.out_text().to_vec(), out.err_text().to_vec(), rc)
}

fn census_push(
    tables: &CensusTables,
    rows: &mut Vec<CensusRow>,
    argv: &[String],
    got: &(Vec<u8>, Vec<u8>, i32),
) {
    let refs: Vec<&str> = argv.iter().map(String::as_str).collect();
    let key = census_key_of(tables, &refs);
    let mut out = got.0.clone();
    out.extend_from_slice(&got.1);
    rows.push(CensusRow {
        key,
        code: got.2,
        out,
    });
}

fn census_take(
    case: &support::Case,
    tables: &CensusTables,
    rows: &mut Vec<CensusRow>,
    argv: &[String],
) -> (Vec<u8>, Vec<u8>, i32) {
    let refs: Vec<&str> = argv.iter().map(String::as_str).collect();
    let got = census_call(case, &refs);
    census_push(tables, rows, argv, &got);
    got
}

fn census_leak(line: &str) -> bool {
    let s: String = line
        .chars()
        .filter(|c| !matches!(c, '"' | '\'' | '`' | '\\'))
        .collect();
    for needle in [
        ".contexture/units",
        ".contexture/sessions",
        "tmp/locks",
        "locks/unit",
        "config.lock",
        "storage-moving",
        ".contexture/config",
        ".contexture/storage.conf",
        "state.md",
        "backlog.md",
        "journal.md",
        "knowledge.md",
        "recipe.md",
        "report.md",
    ] {
        if s.contains(needle) {
            return true;
        }
    }
    for marker in [".contexture/extensions/modules", ".contexture/modules"] {
        if let Some(pos) = s.find(marker) {
            let after = &s[pos + marker.len()..];
            if !after
                .chars()
                .next()
                .map(|c| c.is_ascii_alphanumeric() || c == '_')
                .unwrap_or(false)
            {
                return true;
            }
        }
    }
    let mut rest = s.as_str();
    while let Some(pos) = rest.find("lanes/") {
        let tail = &rest[pos + "lanes/".len()..];
        let chunk = tail.split_whitespace().next().unwrap_or("");
        if chunk.contains("/recipe") || chunk.contains("/journal") || chunk.contains("/report") {
            return true;
        }
        rest = tail;
    }
    let mut rest = s.as_str();
    while let Some(pos) = rest.find("store-") {
        let tail = &rest[pos + "store-".len()..];
        let chunk = tail.split_whitespace().next().unwrap_or("");
        if chunk.contains(".lock") {
            return true;
        }
        rest = tail;
    }
    for word in [
        "session folder",
        "session drawer",
        "session directory",
        "sessions folder",
        "sessions drawer",
        "sessions directory",
    ] {
        if s.contains(word) {
            return true;
        }
    }
    false
}

fn census_hits(rows: &[CensusRow]) -> Vec<String> {
    let mut out = Vec::new();
    for row in rows {
        let body = String::from_utf8_lossy(&row.out);
        for line in body.split('\n') {
            if census_leak(line) {
                out.push(format!("{}: {line}", row.key));
            }
        }
    }
    out
}

fn census_pages(out: &str) -> usize {
    for line in out.lines() {
        if let Some(pos) = line.find(" pages") {
            let before = &line[..pos];
            let digits: String = before
                .chars()
                .rev()
                .take_while(|c| c.is_ascii_digit())
                .collect::<String>()
                .chars()
                .rev()
                .collect();
            if let Ok(n) = digits.parse::<usize>() {
                return n;
            }
        }
    }
    1
}

fn census_to_fallback(case: &support::Case, slug: &str) {
    let fallback = case.root.join(".contexture/sessions");
    std::fs::create_dir_all(&fallback).expect("the fallback root");
    let units = case.root.join(".contexture/units");
    let file = units.join(format!("{slug}.md"));
    if file.exists() {
        std::fs::rename(&file, fallback.join(format!("{slug}.md")))
            .expect("the unit record moves to the fallback root");
    }
    let dir = units.join(slug);
    if dir.exists() {
        std::fs::rename(&dir, fallback.join(slug))
            .expect("the unit's records move to the fallback root");
    }
}

// [the-record-r14, the-record-r-4gj4k] row 190 every census row answers rc 0, the legacy unit is
// read before its first landing write, the store is swept after; [the-record-r14] row 193 the
// help tables' every verb and sub-verb has a row above the floor; row 194 no row prints a record
// root, lock layout, lane artifact path, artifact file name, or module implementation path;
// [the-record-r14, the-record-r16] row 191 a planted record path read back through lane show
// leaves exactly one remainder. Ported in process over a staged extension tree with direct verb
// calls and Output capture, no started product binary as the verb under test.
#[test]
fn direct_verb_output_census_rows_tables_and_leaks() {
    let _serial = support::serial();
    let sb = support::case("direct-census");
    census_stage(&sb);
    let tables = census_read_tables(&sb);
    let mut rows: Vec<CensusRow> = Vec::new();
    const D: &str = "2026-09-27";
    const REPO: &str = "census-repo";
    let report_body = "VERDICT :: done\nFINDINGS ::\n  F1 the census finding\nNOTE ::\n  none\nLEFT_ON_DISK :: none\n";
    {
        let now = b"2026-12-25T08:00:00.000000Z";
        for d in ctx_core::unit_records::declarations::unit_declarations(now) {
            let key = d.key().expect("declaration key");
            let mut path = sb.root.join(".contexture/units");
            for seg in String::from_utf8_lossy(&key).split('/') {
                path = path.join(seg);
            }
            let file = format!("{}.md", path.display());
            let file = std::path::PathBuf::from(file);
            if let Some(parent) = file.parent() {
                std::fs::create_dir_all(parent).expect("declaration folder");
            }
            std::fs::write(&file, d.emit()).expect("declaration record");
        }
    }
    {
        let mut take = |argv: &[String]| -> (Vec<u8>, Vec<u8>, i32) {
            census_take(&sb, &tables, &mut rows, argv)
        };
        take(&csv(&["unit", "bootstrap", "cu", "the census unit", REPO]));
        take(&csv(&["unit", "bootstrap", "lg", "the legacy unit", REPO]));
        take(&csv(&[
            "unit",
            "bootstrap",
            "lh",
            "the unit nobody writes",
            "other-repo",
        ]));
        // the record-drawer commands read entries carried as records; plant the old entries the
        // census reads and references
        let entry_record = |what: &str, date: &str, period: &str, thread: &str| {
            format!(
                "what: \"{what}\"\ndate: \"{date}\"\nperiod: \"{period}\"\ngroup: \"census\"\nthread: \"{thread}\"\nknowledge: \"false\"\nstatus: \"in_front\"\n_born: \"2026-12-25T08:00:00.000000Z\"\n_changed: \"2026-12-25T08:00:00.000000Z\"\n_change: \"not_said\"\n_version: \"1\"\n"
            )
        };
        for (slug, what, period, thread) in [
            (
                format!("{D}-cu-e1"),
                "the first census entry",
                "A1",
                "the census reader",
            ),
            (format!("{D}-cu-e2"), "a stamped census entry", "A2", "none"),
            (
                format!("{D}-cu-e3"),
                "the census reader answered",
                "A3",
                "none",
            ),
        ] {
            sb.write(
                &format!(".contexture/units/cu/entry/{slug}.md"),
                entry_record(what, D, period, thread).as_bytes(),
            );
        }
        sb.write(
            &format!(".contexture/units/lg/entry/{D}-lg-e1.md"),
            entry_record("the legacy entry", D, "A1", "none").as_bytes(),
        );
        take(&csv(&[
            "unit",
            "task",
            "add",
            "lg",
            "lg-task",
            "--objective=the legacy task",
        ]));
        take(&csv(&["unit", "record", "lg", "--what=the legacy entry"]));
        census_to_fallback(&sb, "lg");
        census_to_fallback(&sb, "lh");
        take(&csv(&["unit", "load", "lg"]));
        take(&csv(&["unit", "board", "lg"]));
        take(&csv(&["unit", "audit", "lg"]));
        take(&csv(&["unit", "list"]));
        take(&csv(&["unit", "list", "--all"]));
        take(&csv(&["unit", "get", "lg/task/lg-task"]));
        let path = format!("lg/entry/{D}-lg-e1");
        take(&csv(&["unit", "get", &path]));
        take(&csv(&[
            "unit",
            "record",
            "lg",
            "--what=the first landing write moves the unit",
        ]));

        take(&csv(&[
            "unit",
            "record",
            "cu",
            "--what=the first census entry",
        ]));
        let ref_flag = format!("--ref=unit#cu/entry/{D}-cu-e1");
        take(&csv(&[
            "unit",
            "record",
            "cu",
            "--what=a stamped census entry",
            "--rhythm=authoring 1 WHAT",
            &ref_flag,
        ]));
        take(&csv(&[
            "unit",
            "record",
            "cu",
            "--what=the census reader answered",
        ]));
        take(&csv(&["unit", "stamp", "cu"]));
        let task_ref = format!("--refs=unit#cu/entry/{D}-cu-e1");
        take(&csv(&[
            "unit",
            "task",
            "add",
            "cu",
            "t1",
            "--objective=the census task t1",
            &task_ref,
        ]));
        take(&csv(&[
            "unit",
            "task",
            "update",
            "cu",
            "t1",
            "--desc=the census description",
            "--criteria=the census criterion",
        ]));
        take(&csv(&["unit", "task", "reopen", "cu", "t1"]));
        take(&csv(&["unit", "task", "start", "cu", "t1"]));
        take(&csv(&[
            "unit",
            "task",
            "complete",
            "cu",
            "t1",
            "--evidence=the census evidence",
        ]));
        take(&csv(&["unit", "task", "reopen", "cu", "t1"]));
        for t in ["t2", "t3"] {
            let objective = format!("--objective=the census task {t}");
            take(&csv(&[
                "unit", "task", "add", "cu", t, &objective, &task_ref,
            ]));
        }
        take(&csv(&[
            "unit",
            "task",
            "drop",
            "cu",
            "t3",
            "--reason=the census drop",
        ]));
        let file_ref = "file#census-note.txt";
        take(&csv(&[
            "unit",
            "finding",
            "add",
            "cu",
            "F_ONE",
            "--summary=the census finding",
            &format!("--ref={file_ref}"),
        ]));
        take(&csv(&[
            "unit",
            "finding",
            "update",
            "cu",
            "F_ONE",
            "--summary=the census finding, updated",
        ]));
        take(&csv(&[
            "unit",
            "finding",
            "supersede",
            "cu",
            "F_ONE",
            "F_TWO",
            "--summary=the census successor",
            &format!("--ref={file_ref}"),
        ]));
        take(&csv(&[
            "unit",
            "finding",
            "add",
            "cu",
            "F_DROP",
            "--summary=the finding to drop",
        ]));
        take(&csv(&["unit", "finding", "drop", "cu", "F_DROP"]));

        let mut lane_args = csv(&["lane", "create", "cu", "cl"]);
        lane_args.extend(lr_lane_flags(&[
            "--ref=unit#cu/scope/t1",
            "--task=unit#cu/task/t1",
            "--rhythm=authoring 1 WHAT",
            "--report=VERDICT :: what the census verdict carries",
            "--report=FINDINGS :: what the census findings carry",
            "--report=NOTE :: what the census note carries",
        ]));
        take(&lane_args);
        let mut lane_args = csv(&["lane", "create", "cu", "cr"]);
        lane_args.extend(lr_lane_flags(&[]));
        take(&lane_args);
        let mut lane_args = csv(&["lane", "create", "cu", "cr"]);
        lane_args.extend(lr_lane_flags(&[
            "--fact=the replaced census brief",
            "--replace",
        ]));
        take(&lane_args);
        let slug = format!("--slug={D}-cl-l1");
        take(&csv(&[
            "lane",
            "record",
            "cu",
            "cl",
            "--what=the census lane event",
            &slug,
            "--ref=unit#cu/scope/t1",
        ]));
        let body_flag = format!("--body={report_body}");
        take(&csv(&["lane", "report", "cu", "cl", &body_flag]));
        take(&csv(&["unit", "refs", "cu", "lg"]));
        take(&csv(&[
            "unit",
            "bootstrap",
            "ct",
            "the transfer target",
            REPO,
        ]));
        take(&csv(&[
            "unit",
            "task",
            "add",
            "cu",
            "t4",
            "--objective=the census task that moves",
            &task_ref,
        ]));
        take(&csv(&["unit", "transfer", "cu", "ct", "--task=t4"]));
        take(&csv(&[
            "store",
            "put",
            "containers/cn",
            "--description=the census container",
            "--minting=given",
            "--add-fields=what: required line",
        ]));
        for argv in [
            &["store", "get", "containers/cn"][..],
            &["store", "get", "containers/cn", "--json"][..],
            &["store", "list", "containers"][..],
            &["store", "list", "containers", "--json"][..],
        ] {
            take(&csv(argv));
        }
        take(&csv(&[
            "store",
            "put",
            "cn/c1",
            "--what=one",
            "--add-ref=unit#cu/task/t1",
        ]));
        take(&csv(&["store", "set", "cn/c1", "--what=two"]));
        for argv in [
            &["store", "get", "cn/c1"][..],
            &["store", "get", "cn/c1", "--json"][..],
            &["store", "list", "cn"][..],
            &["store", "list", "cn", "--what=two", "--json"][..],
            &["store", "check", "cn"][..],
            &["store", "check", "--leftovers"][..],
            &["store", "search", "two"][..],
            &["store", "search", "two", "--json"][..],
        ] {
            take(&csv(argv));
        }
        take(&csv(&["store", "put", "cn/c2", "--what=gone"]));
        take(&csv(&[
            "store",
            "delete",
            "cn/c2",
            "--why=the census removes c2",
        ]));
        take(&csv(&[
            "store",
            "set",
            "containers/cn",
            "--add-fields=note: optional line",
        ]));
        take(&csv(&[
            "store",
            "put",
            "containers/cd",
            "--description=the dropped census container",
            "--minting=generated",
        ]));
        take(&csv(&[
            "store",
            "delete",
            "containers/cd",
            "--why=the census drops cd",
        ]));
        take(&csv(&["store", "list", "containers", "--dropped"]));
        for argv in [
            &["store", "config", "load"][..],
            &["store", "config", "get", "driver"][..],
            &["store", "config", "schema"][..],
        ] {
            take(&csv(argv));
        }
        sb.write(
            ".contexture/extensions/storage/drivers/census/config",
            b"note: optional string default calm\n  A census driver setting.\n",
        );
        take(&csv(&["store", "config", "unset", "note"]));
        take(&csv(&["store", "config", "set", "note", "calm"]));

        let first = take(&csv(&["unit", "load", "cu"]));
        let listing = take(&csv(&["rhythm", "list"]));
        let pages = census_pages(&text(&first.0));
        let names: Vec<String> = text(&listing.0)
            .lines()
            .filter(|l| l.contains(" | "))
            .map(|l| l.split(" | ").next().unwrap_or("").to_string())
            .collect();
        for argv in [
            &["unit", "task", "list", "cu", "--status=all"][..],
            &["unit", "task", "show", "cu", "t1"][..],
            &["unit", "finding", "show", "cu", "F_TWO"][..],
            &["unit", "finding", "list", "cu"][..],
            &["unit", "entry", "show", "cu", "2026-09-27-cu-e2"][..],
            &["unit", "entry", "list", "cu"][..],
            &["unit", "entry", "closure", "cu", "2026-09-27-cu-e1"][..],
        ] {
            take(&csv(argv));
        }
        for artifact in ["recipe", "journal", "report"] {
            take(&csv(&["lane", "show", "cu", "cl", artifact]));
        }
        for page in 2..=pages {
            let page_text = page.to_string();
            take(&csv(&["unit", "load", "cu", &page_text]));
        }
        take(&csv(&["unit", "board", "cu"]));
        for argv in [
            &[][..],
            &["--active"][..],
            &["--all"][..],
            &["--repo=census-repo"][..],
            &["--active", "--repo=census-repo"][..],
            &["--all", "--repo=census-repo"][..],
        ] {
            let mut v = csv(&["unit", "list"]);
            v.extend(argv.iter().map(|s| (*s).to_string()));
            take(&v);
        }
        take(&csv(&["unit", "audit", "cu"]));
        take(&csv(&["unit", "refresh", "cu"]));
        take(&csv(&["unit", "refs-to", "lg"]));
        for path in [
            "cu/task/t1".to_string(),
            format!("cu/entry/{D}-cu-e2"),
            "cu/finding/F_TWO".to_string(),
            "cu/lane/cl/recipe".to_string(),
            "cu/lane/cl/report".to_string(),
            "cu/lane/cl/report/FINDINGS".to_string(),
            format!("cu/lane/cl/journal/{D}-cl-l1"),
        ] {
            take(&csv(&["unit", "get", &path]));
            take(&csv(&["unit", "get", &path, "--json"]));
        }
        take(&csv(&["unit", "search", "census", "--unit=cu"]));
        take(&csv(&["unit", "search", "census", "--all", "--json"]));
        for name in &names {
            take(&csv(&["rhythm", "show", name]));
        }
        take(&csv(&["rhythm", "current", "cu"]));
        take(&csv(&["rhythm", "write", "cw"]));
        take(&csv(&["rhythm", "remove", "cw"]));
        take(&csv(&["unit", "diagnose"]));
        take(&csv(&["unit", "diagnose", "--leftovers"]));
        take(&csv(&["unit", "diagnose", "--leftovers", "--json"]));
        take(&csv(&[
            "unit",
            "wait",
            "let-go",
            "cu",
            "w2",
            "--why=the census is done",
        ]));
        for scope in ["t4", "t2", "t1"] {
            take(&csv(&[
                "unit",
                "scope",
                "drop",
                "cu",
                scope,
                "--why=the census is done",
            ]));
        }
        take(&csv(&[
            "unit",
            "objective",
            "cu",
            "the census unit, reworded",
        ]));
        take(&csv(&[
            "unit",
            "close",
            "cu",
            "--outcome=the census is done",
        ]));
        take(&csv(&["unit", "reopen", "cu"]));
        take(&csv(&["unit", "migrate", "--sweep", "--dry-run", "--all"]));
        take(&csv(&["unit", "migrate", "--sweep", "--all"]));
        take(&csv(&[
            "store",
            "check",
            "--leftovers",
            "--sweep",
            "--dry-run",
        ]));
        take(&csv(&["store", "check", "--leftovers", "--sweep"]));
        take(&csv(&[
            "unit",
            "begin",
            "rnew",
            "--objective=The record census unit",
        ]));
        take(&csv(&[
            "unit",
            "scope",
            "begin",
            "rnew",
            "rscope",
            "--objective=The record scope",
            "--plan=first line",
        ]));
        take(&csv(&[
            "unit",
            "scope",
            "begin",
            "rnew",
            "rlater",
            "--objective=Later scope",
            "--later",
            "--part-of=none",
        ]));
        take(&csv(&["unit", "scope", "turn-to", "rnew", "rlater"]));
        take(&csv(&["unit", "scope", "park", "rnew", "rlater"]));
        take(&csv(&[
            "unit",
            "scope",
            "drop",
            "rnew",
            "rlater",
            "--why=not needed",
        ]));
        take(&csv(&[
            "unit",
            "scope",
            "reopen",
            "rnew",
            "rlater",
            "--changed=needed again",
        ]));
        take(&csv(&[
            "unit",
            "scope",
            "conclude",
            "rnew",
            "rlater",
            "--outcome=Done",
        ]));
        take(&csv(&[
            "unit",
            "scope",
            "update",
            "rnew",
            "rscope",
            "--part=objective",
            "--set=Updated",
            "--changed=reworded",
        ]));
        take(&csv(&[
            "unit",
            "plan",
            "add",
            "rnew",
            "rscope",
            "--line=second line",
        ]));
        take(&csv(&[
            "unit", "plan", "tick", "rnew", "rscope", "--line=1",
        ]));
        take(&csv(&[
            "unit",
            "update",
            "rnew",
            "--part=title",
            "--set=Record census",
            "--changed=named",
        ]));
        take(&csv(&["unit", "check", "rnew"]));
        take(&csv(&[
            "unit",
            "note",
            "add",
            "rnew",
            "--what=the census note",
            "--about=rscope",
        ]));
        take(&csv(&[
            "unit",
            "note",
            "update",
            "rnew",
            "n1",
            "--part=about",
            "--set=none",
            "--changed=the census moved it",
        ]));
        take(&csv(&[
            "unit",
            "note",
            "let-go",
            "rnew",
            "n1",
            "--why=census",
        ]));
        take(&csv(&[
            "unit",
            "wait",
            "on",
            "rnew",
            "--on=human",
            "--for=the census answer",
            "--about=rscope",
        ]));
        take(&csv(&[
            "unit",
            "wait",
            "update",
            "rnew",
            "w1",
            "--part=for",
            "--set=the census answer, reworded",
            "--changed=the census reworded it",
        ]));
        take(&csv(&[
            "unit",
            "wait",
            "arrived",
            "rnew",
            "w1",
            "--what=the census came",
        ]));
        take(&csv(&[
            "unit",
            "wait",
            "on",
            "rnew",
            "--on=human",
            "--for=the second census answer",
            "--about=none",
        ]));
        take(&csv(&[
            "unit",
            "wait",
            "let-go",
            "rnew",
            "w2",
            "--why=census",
        ]));
        take(&csv(&[
            "unit",
            "finding",
            "settle",
            "rnew",
            "CENSUS_SETTLE",
            "--statement=the census finding stands",
            "--reason=the census settles it",
            "--in=rscope",
        ]));
        take(&csv(&[
            "unit",
            "finding",
            "settle",
            "rnew",
            "CENSUS_OLD",
            "--statement=the old census finding",
            "--reason=the census settles it",
            "--in=rscope",
        ]));
        take(&csv(&[
            "unit",
            "finding",
            "replace",
            "rnew",
            "CENSUS_NEW",
            "--replaces=CENSUS_OLD",
            "--statement=the new census finding",
            "--reason=the census merged them",
            "--in=rscope",
        ]));
        take(&csv(&[
            "unit",
            "finding",
            "withdraw",
            "rnew",
            "CENSUS_NEW",
            "--why=the census let it go",
        ]));
        take(&csv(&[
            "unit",
            "note",
            "add",
            "rnew",
            "--what=grounded in the census finding",
            "--ref=unit#rnew/finding/CENSUS_SETTLE",
        ]));
        take(&csv(&[
            "unit",
            "lane",
            "delegate",
            "rnew",
            "rcensus",
            "--goal=the census lane goal",
            "--branch=the census branch",
            "--writes=read only",
            "--scope=the census lane scope",
            "--report=CHANGED :: what changed",
            "--part-of=rscope",
        ]));
        take(&csv(&[
            "unit",
            "lane",
            "record",
            "rnew",
            "rcensus",
            "--what=the census lane event",
            "--slug=census-lane-entry",
        ]));
        take(&csv(&["unit", "lane", "report", "rnew", "rcensus"]));
        take(&csv(&["unit", "refers", "unit#rnew/finding/CENSUS_SETTLE"]));
        take(&csv(&["unit", "history", "unit#rnew/note/n1"]));
        take(&csv(&["unit", "events", "rnew"]));
    }

    // row 193: every help-table verb and sub-verb has a row keyed from the argv it ran
    let want = census_required(&tables);
    assert!(want.len() >= 43, "table floor: {} keys", want.len());
    for module in ["unit", "lane", "rhythm", "store"] {
        assert!(
            want.iter().any(|k| k.starts_with(&format!("{module} "))),
            "no required key starts {module} "
        );
    }
    let keys: std::collections::BTreeSet<String> = rows.iter().map(|r| r.key.clone()).collect();
    let missing: Vec<&String> = want.iter().filter(|k| !keys.contains(*k)).collect();
    assert_eq!(missing, Vec::<&String>::new(), "missing census rows");
    assert_eq!(
        rows.iter().filter(|r| r.key == "lane show").count(),
        3,
        "lane show rows"
    );
    assert_eq!(
        census_key_of(&tables, &["lane", "show", "cu", "cl", "journal"]),
        "lane show"
    );
    assert_eq!(
        census_key_of(&tables, &["unit", "task", "add", "cu", "t1"]),
        "unit task add"
    );
    assert_eq!(
        census_key_of(&tables, &["store", "config", "get", "driver"]),
        "store config get"
    );
    let unit_subs: Vec<String> = tables
        .iter()
        .find(|(m, _)| m == "unit")
        .map(|(_, verbs)| {
            verbs
                .iter()
                .filter(|(_, subs)| !subs.is_empty())
                .map(|(v, subs)| format!("{v} {}", subs.len()))
                .collect()
        })
        .unwrap_or_default();
    assert_eq!(
        unit_subs,
        vec![
            "entry 3",
            "finding 9",
            "lane 3",
            "note 3",
            "plan 2",
            "scope 7",
            "task 8",
            "wait 4"
        ]
    );

    // row 190: every row rc 0, legacy warnings, migrate dry run first, rows above 90
    let failed_rows: Vec<String> = rows
        .iter()
        .filter(|r| r.code != 0 && r.key != "unit transfer")
        .map(|r| {
            let first = String::from_utf8_lossy(&r.out)
                .lines()
                .next()
                .unwrap_or("")
                .to_string();
            format!("{}: rc {}: {first}", r.key, r.code)
        })
        .collect();
    assert_eq!(failed_rows, Vec::<String>::new(), "census row failures");
    let legacy = rows
        .iter()
        .filter(|r| {
            String::from_utf8_lossy(&r.out)
                .contains("WARNING: the record was read from its deprecated root")
        })
        .count();
    assert!(legacy >= 5, "legacy warnings: {legacy}");
    let migrate_row = rows
        .iter()
        .find(|r| r.key == "unit migrate")
        .map(|r| String::from_utf8_lossy(&r.out).into_owned())
        .unwrap_or_default();
    assert!(
        migrate_row.lines().any(|l| l.starts_with("dry run: ")),
        "migrate row dry run line: {migrate_row}"
    );
    assert!(
        !migrate_row.lines().any(|l| l.starts_with("migrated: ")),
        "migrate row migrated line: {migrate_row}"
    );
    assert!(rows.len() > 90, "census rows: {}", rows.len());

    // row 194: no row prints record storage
    assert_eq!(census_hits(&rows), Vec::<String>::new(), "census leaks");

    // row 191: a planted record path, read back through lane show, leaves exactly one remainder
    let planted = "the record sits in .contexture/units/cu";
    let planted_report = format!("CHANGED :: planted\n  {planted}\nLEFT_ON_DISK :: none\n");
    let body_flag = format!("--body={planted_report}");
    let written = census_call(&sb, &["lane", "report", "rnew", "rcensus", &body_flag]);
    assert_eq!(written.2, 0, "planted report rc: {}", text(&written.1));
    let shown = census_call(&sb, &["lane", "show", "rnew", "rcensus", "report"]);
    let shown_row = CensusRow {
        key: "lane show report".to_string(),
        code: shown.2,
        out: {
            let mut out = shown.0;
            out.extend_from_slice(&shown.1);
            out
        },
    };
    assert_eq!(
        census_hits(&[shown_row]),
        vec![format!("lane show report:     {planted}")],
        "planted remainder"
    );
}

fn census_hold_lock(case: &support::Case, lock: &str) -> std::path::PathBuf {
    let dir = case.root.join(".contexture/tmp/locks").join(lock);
    std::fs::create_dir_all(&dir).expect("the lock folder");
    std::fs::write(dir.join("pid"), format!("{}\n", std::process::id())).expect("the lock pid");
    dir
}

fn census_release_lock(dir: &std::path::Path) {
    let _ = std::fs::remove_dir_all(dir);
}

// [the-record-r14] row 192 every refusal row (a missing entity per verb family, a write under a
// held unit lock and a held namespace lock, a write into a read-only unit folder, a write to a
// unit in both roots, and a hand switch of the storage driver by set and by unset) answers rc
// not 0 with a line and prints no record storage.
#[test]
fn direct_verb_output_census_refusals() {
    let _serial = support::serial();
    let rb = support::case("direct-census-refusals");
    census_stage(&rb);
    let tables = census_read_tables(&rb);
    let mut refusals: Vec<CensusRow> = Vec::new();
    {
        let mut r = |why: &str, argv: &[&str]| {
            let got = census_call(&rb, argv);
            let mut out = got.0.clone();
            out.extend_from_slice(&got.1);
            let key = format!("{} ({why})", census_key_of(&tables, argv));
            refusals.push(CensusRow {
                key,
                code: got.2,
                out,
            });
        };
        let must = |argv: &[&str]| {
            let got = census_call(&rb, argv);
            assert_eq!(
                got.2,
                0,
                "seed {:?} rc: {}{}",
                argv,
                text(&got.0),
                text(&got.1)
            );
        };
        must(&["unit", "bootstrap", "ru", "the refusal unit"]);
        must(&["unit", "bootstrap", "rl", "the unit in both roots"]);
        let mut lane_args = csv(&["lane", "create", "ru", "rk"]);
        lane_args.extend(lr_lane_flags(&[]));
        let refs: Vec<&str> = lane_args.iter().map(String::as_str).collect();
        let created = census_call(&rb, &refs);
        assert_eq!(created.2, 0, "seed lane rc: {}", text(&created.1));
        census_to_fallback(&rb, "rl");
        census_copy_tree(
            &rb.root.join(".contexture/sessions/rl"),
            &rb.root.join(".contexture/units/rl"),
        );
        r("a missing unit", &["unit", "load", "nounit"]);
        r(
            "a write to a missing unit",
            &["unit", "record", "nounit", "--what=the missing unit write"],
        );
        r("a missing task", &["unit", "task", "show", "ru", "nope"]);
        r(
            "a missing finding",
            &["unit", "finding", "show", "ru", "NOPE"],
        );
        r("a missing entry", &["unit", "entry", "show", "ru", "nope"]);
        r("a missing reference", &["unit", "get", "ru/task/nope"]);
        r("a missing entity", &["unit", "get", "ru/task/nope"]);
        r("a missing unit to move", &["unit", "migrate", "nounit"]);
        r("a missing lane", &["lane", "show", "ru", "nolane"]);
        r(
            "a write to a missing lane",
            &[
                "lane",
                "record",
                "ru",
                "nolane",
                "--what=the missing lane write",
            ],
        );
        r("a missing rhythm", &["rhythm", "show", "nosuch"]);
        r(
            "a missing unit for the rhythm",
            &["rhythm", "current", "nounit"],
        );
        r("a missing container", &["store", "get", "containers/nope"]);
        r(
            "a write to a missing container",
            &["store", "put", "nope/x", "--what=w"],
        );
        r("a missing record", &["store", "set", "nope/x", "--what=w"]);
        r(
            "an unknown store config key",
            &["store", "config", "get", "nope"],
        );
        r(
            "a hand switch of the driver",
            &["store", "config", "set", "driver", "posix"],
        );
        r(
            "a hand unset of the driver",
            &["store", "config", "unset", "driver"],
        );
    }
    let read_only_row;
    {
        // The unit turn is the command line's own wait: hand in a short wait under a live unit
        // holder and read the exact relayed line. A held driver namespace lock waits in the
        // resolver child on the one product constant, so its exact refusal line is relayed
        // through the wrapper here with no wait; the storage and loop tests prove the wait.
        let rb_unit = support::case("direct-census-lock-unit");
        census_stage(&rb_unit);
        rb_unit.unit("ru");
        let rb_ns = support::case("direct-census-lock-ns");
        census_stage(&rb_ns);
        rb_ns.unit("ru");
        let unit_lock = census_hold_lock(&rb_unit, "unit/ru.lock");
        let started = std::time::Instant::now();
        let unit_got = record_waiting(
            &rb_unit,
            &["ru", "--what=the locked write"],
            std::time::Duration::from_millis(150),
        );
        let elapsed = started.elapsed();
        assert_eq!(unit_got.2, 2, "the held unit lock rc");
        assert!(unit_got.0.is_empty(), "the held unit lock stdout");
        assert_eq!(
            String::from_utf8_lossy(&unit_got.1),
            "entry.record: error: the unit lock of 'ru' is held (60 s timeout) (ERR_STORAGE_LOCKED)\n",
            "the held unit lock exact line"
        );
        assert!(
            elapsed >= std::time::Duration::from_millis(100)
                && elapsed < std::time::Duration::from_secs(5),
            "the unit lock short wait elapsed: {elapsed:?}"
        );
        assert!(unit_lock.is_dir(), "the unit holder's lock was removed");
        census_release_lock(&unit_lock);
        let ns_got;
        {
            let _wrapped = support::wrapper_mode(
                &rb_ns.root,
                "own",
                Some("store.batch: error: the storage layer's namespace 'unit' is locked (60 s timeout) (ERR_STORAGE_LOCKED)"),
                &rb_ns.root,
            );
            ns_got = census_call(&rb_ns, &["unit", "record", "ru", "--what=the locked write"]);
        }
        assert_eq!(ns_got.2, 2, "the namespace lock refusal rc");
        assert!(ns_got.0.is_empty(), "the namespace lock refusal stdout");
        assert_eq!(
            String::from_utf8_lossy(&ns_got.1),
            "entry.record: error: the storage layer's namespace 'unit' is locked (60 s timeout) (ERR_STORAGE_LOCKED)\n",
            "the namespace lock refusal exact line"
        );
        for (why, got) in [
            ("a held unit lock", unit_got),
            ("a held namespace lock", ns_got),
        ] {
            let mut out = got.0.clone();
            out.extend_from_slice(&got.1);
            refusals.push(CensusRow {
                key: format!(
                    "{} ({why})",
                    census_key_of(&tables, &["unit", "record", "ru"])
                ),
                code: got.2,
                out,
            });
        }

        // read-only unit folder: skipped as root where a mode denies nothing
        let ru_dir = rb.root.join(".contexture/units/ru");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut included = false;
            let _ = std::fs::set_permissions(&ru_dir, std::fs::Permissions::from_mode(0o555));
            let probe = ru_dir.join(".write-probe");
            let writable = std::fs::write(&probe, b"x").is_ok();
            if writable {
                let _ = std::fs::remove_file(&probe);
            } else {
                let got = census_call(&rb, &["unit", "record", "ru", "--what=the read only write"]);
                let mut out = got.0.clone();
                out.extend_from_slice(&got.1);
                refusals.push(CensusRow {
                    key: format!(
                        "{} (a read only unit folder)",
                        census_key_of(&tables, &["unit", "record", "ru"])
                    ),
                    code: got.2,
                    out,
                });
                included = true;
            }
            let _ = std::fs::set_permissions(&ru_dir, std::fs::Permissions::from_mode(0o755));
            read_only_row = included;
        }
        #[cfg(not(unix))]
        {
            let saved = rb.snapshot_files(".contexture/units/ru");
            let _ = std::fs::remove_dir_all(&ru_dir);
            std::fs::write(&ru_dir, b"not a folder\n").expect("the read-only file plant");
            let got = census_call(&rb, &["unit", "record", "ru", "--what=the read only write"]);
            let mut out = got.0.clone();
            out.extend_from_slice(&got.1);
            refusals.push(CensusRow {
                key: format!(
                    "{} (a read only unit folder)",
                    census_key_of(&tables, &["unit", "record", "ru"])
                ),
                code: got.2,
                out,
            });
            read_only_row = true;
            let _ = std::fs::remove_file(&ru_dir);
            std::fs::create_dir_all(&ru_dir).expect("the restored unit folder");
            for (rel, bytes) in saved {
                let path = ru_dir.join(rel);
                if let Some(parent) = path.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let _ = std::fs::write(path, bytes);
            }
        }
        let got = census_call(
            &rb,
            &["unit", "record", "rl", "--what=the write to both roots"],
        );
        let mut out = got.0.clone();
        out.extend_from_slice(&got.1);
        refusals.push(CensusRow {
            key: format!(
                "{} (a unit in both roots)",
                census_key_of(&tables, &["unit", "record", "rl"])
            ),
            code: got.2,
            out,
        });
        let expected = if read_only_row { 22 } else { 21 };
        assert!(
            refusals.len() >= expected,
            "refusal rows: {} expected at least {expected}",
            refusals.len()
        );
    }
    let bad: Vec<String> = refusals
        .iter()
        .filter(|r| r.code == 0 || String::from_utf8_lossy(&r.out).trim().is_empty())
        .map(|r| {
            let first = String::from_utf8_lossy(&r.out)
                .lines()
                .next()
                .unwrap_or("")
                .to_string();
            format!("{}: rc {}: {first}", r.key, r.code)
        })
        .collect();
    assert_eq!(bad, Vec::<String>::new(), "census refusal rows");
    assert_eq!(
        census_hits(&refusals),
        Vec::<String>::new(),
        "census refusal leaks"
    );
}

// E3-d [the-record-r9] rows 129-142 engine layer: record --ref and finding add --ref walk the
// missing target and the uninstalled or no-get owners through refs_wire::exist and refuse exact
// lines without landing; the direct minimal drawer has only unit and store modules, docs absent
#[test]
fn direct_record_and_finding_ref_walks_refuse_missing_and_owner_kinds() {
    let _serial = support::serial();
    let case = seed_ref_case("direct-walk-record-finding");
    case.use_walk_drawer_ctx();
    let before = units_snapshot(&case);
    let missing = "unit#e3-unit/entry/2026-09-27-nope";

    failed(
        "record --ref missing target",
        case.record(&["e3-unit", "--what=walk probe", &format!("--ref={missing}")]),
        &format!("record: error: ref '{missing}': target not found (ERR_ENTITY_NOT_FOUND)\n"),
        1,
    );
    failed(
        "finding add --ref missing target",
        case.finding(&[
            "add",
            "e3-unit",
            "WALK_MISSING",
            "--summary=walk probe",
            &format!("--ref={missing}"),
        ]),
        &format!("finding: error: ref '{missing}': target not found (ERR_ENTITY_NOT_FOUND)\n"),
        1,
    );
    for (value, owner) in [
        ("memos#x/y", "memos"),
        ("compose#x", "compose"),
        ("docs#workspace/the-record/the-record-r999", "docs"),
    ] {
        failed(
            &format!("record --ref owner not installed {value}"),
            case.record(&["e3-unit", "--what=walk probe", &format!("--ref={value}")]),
            &format!(
                "record: error: ref '{value}': owner '{owner}' is not installed (ERR_ENTITY_NOT_FOUND)\n"
            ),
            1,
        );
    }
    failed(
        "record --ref owner no get verb",
        case.record(&["e3-unit", "--what=walk probe", "--ref=run#x"]),
        "record: error: ref 'run#x': owner 'run' has no get verb (ERR_ENTITY_NOT_FOUND)\n",
        1,
    );
    assert_eq!(
        units_snapshot(&case),
        before,
        "a refused walk changed a unit artifact"
    );
    case.clear_drawer_hook();
}

// E3-d [the-record-r9] rows 129-142 engine layer: task add --refs and lane create --ref walk
// dangling and owner-classified full addresses through the built ctx child and refuse exact
// lines without landing; docs is absent in the direct minimal drawer, so docs# answers owner
// not installed, never target not found
#[test]
fn direct_task_and_lane_ref_walks_refuse_missing_and_owner_kinds() {
    let _serial = support::serial();
    let case = seed_ref_case("direct-walk-task-lane");
    let before = units_snapshot(&case);
    let missing = "unit#e3-unit/entry/2026-09-27-nope";
    let cases: [(&str, &str); 5] = [
        (missing, "target not found"),
        ("memos#x/y", "owner 'memos' is not installed"),
        ("run#x", "owner 'run' has no get verb"),
        ("compose#x", "owner 'compose' is not installed"),
        (
            "docs#workspace/the-record/the-record-r999",
            "owner 'docs' is not installed",
        ),
    ];
    for (i, (value, sentence)) in cases.iter().enumerate() {
        let task = format!("walk-task-{i}");
        failed(
            &format!("task add --refs {value}"),
            case.task(&[
                "add",
                "e3-unit",
                &task,
                "--objective=walk probe",
                &format!("--refs={value}"),
            ]),
            &format!("task add: error: ref '{value}': {sentence} (ERR_ENTITY_NOT_FOUND)\n"),
            1,
        );
        let lane = format!("walk-lane-{i}");
        let lane_ref = format!("--ref={value}");
        let flags = lr_lane_flags(&[lane_ref.as_str()]);
        failed(
            &format!("lane create --ref {value}"),
            lr_lane_run(&case, "create", &lr_lane_args("e3-unit", &lane, &flags)),
            &format!("lane create: error: ref '{value}': {sentence} (ERR_ENTITY_NOT_FOUND)\n"),
            1,
        );
        assert!(
            case.lane_files("e3-unit", &lane)[0].1.is_none(),
            "refused lane create {value} wrote a recipe"
        );
    }
    assert_eq!(
        units_snapshot(&case),
        before,
        "a refused walk changed a unit artifact"
    );
}

fn address_outcome_for(case: &support::Case, value: &[u8]) -> ctx_core::contract::AddressOutcome {
    let inputs = case.inputs();
    let store = ctx_loop::store::Store::open(&inputs.opened, &inputs.edge, b"unit");
    let r = ctx_core::contract::Ref::new(value).expect("a full ref");
    match ctx_loop::address::answer(&store, &inputs.ctx_bin, &r) {
        ctx_core::contract::Ask::Address { answer, .. } => answer.expect("the probe answers"),
        other => panic!("expected an address answer, got {other:?}"),
    }
}

#[test]
fn store_probe_parity_with_ctx_store_get() {
    let _serial = support::serial();
    let case = support::case("store-probe-parity");
    assert_eq!(
        case.store(
            "put",
            &[
                "containers/notes",
                "--description=the notes",
                "--minting=given",
                "--add-fields=what: required line",
            ]
        )
        .2,
        0
    );
    assert_eq!(case.store("put", &["notes/live", "--what=hello"]).2, 0);
    assert_eq!(case.store("put", &["notes/gone", "--what=bye"]).2, 0);
    assert_eq!(case.store("delete", &["notes/gone", "--why=gone"]).2, 0);
    case.write(
        ".contexture/store/containers/legacy",
        b"description: \"the legacy\"\nminting: \"given\"\nfields: \"what: required line\"\nretired: \"r1\"\n",
    );
    case.write(".contexture/store/_decl/bad", b"not a record\n");
    case.write(
        ".contexture/store/_decl/strict",
        b"module: \"store\"\nparent: \"\"\nname: \"strict\"\ndescription: \"strict\"\nminting: \"given\"\nfields: \"what: required line\"\n_born: \"2026-12-25T09:00:00.000000Z\"\n_changed: \"2026-12-25T09:00:00.000000Z\"\n_change: \"not_said\"\n_version: \"1\"\n",
    );
    case.write(".contexture/store/strict/s1", b"broken line\n");
    case.write(".contexture/store/ghost/g1", b"what: \"ghost\"\n");
    let cases: &[(&str, bool)] = &[
        ("store#notes/live", true),
        ("store#notes/gone", true),
        ("store#legacy/r1", true),
        ("store#containers/notes", true),
        ("store#containers/nope", false),
        ("store#notes/nope", false),
        ("store#notes/live/extra", false),
        ("store#notes/", false),
        ("store#/notes/live", false),
        ("store#containers", false),
        ("store#notes", false),
        ("store#ghost/g1", false),
        ("store#bad/x", false),
        ("store#strict/s1", false),
        ("store#--help", false),
    ];
    for (value, seen) in cases {
        let raw = value.strip_prefix("store#").expect("a store path");
        let got = case.store_raw("get", &[raw.as_bytes().to_vec()]);
        let engine_seen = got.2 == 0;
        let probe = address_outcome_for(&case, value.as_bytes());
        let want_probe = if *seen {
            ctx_core::contract::AddressOutcome::Seen
        } else {
            ctx_core::contract::AddressOutcome::Missing
        };
        assert_eq!(
            engine_seen,
            *seen,
            "{value}: engine store get rc {} stderr {}",
            got.2,
            text(&got.1)
        );
        assert_eq!(probe, want_probe, "{value}: local store probe");
    }
}

#[test]
fn a_write_whose_refs_are_core_owners_starts_no_reference_child() {
    let _serial = support::serial();
    let case = seed_ref_case("core-ref-zero-child");
    assert_eq!(
        case.store(
            "put",
            &[
                "containers/crate",
                "--description=crate",
                "--minting=given",
                "--add-fields=what: required line",
            ]
        )
        .2,
        0
    );
    assert_eq!(case.store("put", &["crate/r1", "--what=hello"]).2, 0);
    let child_log = case.root.join("children.log");
    let child_text = child_log.to_string_lossy().into_owned();
    let _env = support::set_env("CTX_TEST_CHILD_LOG", &child_text);
    let baseline = case.task(&["add", "e3-unit", "plain-task", "--objective=no refs"]);
    assert_eq!(baseline.2, 0, "baseline task rc: {}", text(&baseline.1));
    let base_children = std::fs::read_to_string(&child_log)
        .unwrap_or_default()
        .lines()
        .count();
    let _ = std::fs::remove_file(&child_log);
    let with_refs = case.task(&[
        "add",
        "e3-unit",
        "core-refs-task",
        "--objective=core refs",
        "--refs=unit#e3-unit/task/e3-task, store#crate/r1",
    ]);
    assert_eq!(with_refs.2, 0, "core refs task rc: {}", text(&with_refs.1));
    let ref_children = std::fs::read_to_string(&child_log)
        .unwrap_or_default()
        .lines()
        .count();
    assert_eq!(
        ref_children, base_children,
        "a write whose refs are core owners started a reference child: baseline {base_children}, with refs {ref_children}"
    );
}

// E-3 [the-record-r9] task update with no field refuses by the fixed line, raw --desc= and
// --json included, changes nothing, and the update section help names the rule
#[test]
fn task_update_no_field_refuses_with_the_fixed_line_and_help_names_it() {
    let _serial = support::serial();
    let case = support::case("e3");
    case.unit("sem-unit");
    ok(
        "seed task",
        case.task(&["add", "sem-unit", "task-1", "--objective=First objective"]),
        "task added: task-1 (TODO)\n",
    );
    let before = units_snapshot(&case);
    let refuse = "task update: error: no field to update (give --objective, --desc, --criteria, --details, or --refs) (ERR_INVALID_ARGUMENT)\n";
    failed(
        "task update no field",
        case.task(&["update", "sem-unit", "task-1"]),
        refuse,
        1,
    );
    failed(
        "task update empty desc raw",
        case.task_raw(&support::word_args(&[
            "update", "sem-unit", "task-1", "--desc=",
        ])),
        refuse,
        1,
    );
    failed(
        "task update json raw",
        case.task_raw(&support::word_args(&[
            "update", "sem-unit", "task-1", "--json",
        ])),
        refuse,
        1,
    );
    assert_eq!(
        units_snapshot(&case),
        before,
        "task update no field changed a unit artifact"
    );
    assert!(
        text(&case.task(&["show", "sem-unit", "task-1"]).0)
            .contains("OBJECTIVE: \"First objective\""),
        "task update no field changed the task"
    );
    let table = "ctx unit task update: rewrite a scope's parts (quiet alias of ctx unit scope update)\n\nusage:\n  ctx unit task update <unit> <slug> [--objective=\"...\"] [--desc=\"...\"] [--criteria=\"...\"] [--details=\"...\"] [--refs=\"a,b\"] [--json]\n";
    let flag = case.cli(&["unit", "task", "update", "--help"]);
    let short = case.cli(&["unit", "task", "update", "-h"]);
    let held = case.cli(&["unit", "help", "task", "update"]);
    for (form, got) in [("--help", &flag), ("-h", &short), ("help", &held)] {
        assert_eq!(got.2, 0, "task update {form} rc: {}", text(&got.1));
        assert_eq!(text(&got.1), "", "task update {form} stderr");
        assert_eq!(text(&got.0), table, "task update {form} table");
    }
}

// OB-b [the-record-r-objv1] objective refuses malformed slug, missing unit, whitespace-only,
// carriage return, newline, empty objective, one argument, bare help word and three arguments
// by today's exact lines and writes nothing
#[test]
fn objective_refuses_bad_arguments_with_todays_lines_and_writes_nothing() {
    let _serial = support::serial();
    let case = support::case("ob-b");
    case.unit("ob-unit");
    let before = units_snapshot(&case);
    let usage = "Usage: ctx unit objective <unit> \"<objective>\"\nhelp: ctx unit help\n";
    let cases: [(&str, &[&str], &str); 9] = [
        ("malformed slug", &["bad slug", "a wording"], usage),
        (
            "missing unit",
            &["nosuch", "a wording"],
            "ERROR: missing state: unit nosuch\n",
        ),
        (
            "whitespace-only",
            &["ob-unit", " \t "],
            "ERROR: whitespace-only objective\n",
        ),
        (
            "carriage return",
            &["ob-unit", "carriage\rreturn"],
            "ERROR: embedded carriage return in objective (the dialect is LF)\n",
        ),
        (
            "newline",
            &["ob-unit", "first\nsecond"],
            "ERROR: embedded newline in objective\n",
        ),
        (
            "empty objective",
            &["ob-unit", ""],
            "ERROR: empty objective\n",
        ),
        ("one argument", &["ob-unit"], usage),
        ("bare help word alone", &["help"], usage),
        ("three arguments", &["ob-unit", "a wording", "extra"], usage),
    ];
    for (label, args, line) in cases {
        failed(
            &format!("objective {label}"),
            case.objective_raw(&support::word_args(args)),
            line,
            1,
        );
    }
    assert_eq!(
        units_snapshot(&case),
        before,
        "objective refusals wrote a unit artifact"
    );
}

// OB-c [the-record-r12, the-record-r-objv1] bootstrap and objective refuse bad objective text
// by the same exact line through the shared check and create no unit
#[test]
fn bootstrap_and_objective_refuse_bad_objective_text_share_the_line_and_create_no_unit() {
    let _serial = support::serial();
    let case = support::case("ob-c");
    case.unit("ob-unit");
    let before = units_snapshot(&case);
    let cases: [(&str, &str, &str); 4] = [
        ("empty objective", "", "ERROR: empty objective\n"),
        (
            "embedded newline",
            "first\nsecond",
            "ERROR: embedded newline in objective\n",
        ),
        (
            "embedded carriage return",
            "carriage\rreturn",
            "ERROR: embedded carriage return in objective (the dialect is LF)\n",
        ),
        (
            "whitespace-only",
            " \t ",
            "ERROR: whitespace-only objective\n",
        ),
    ];
    for (label, value, line) in cases {
        failed(
            &format!("bootstrap {label}"),
            case.bootstrap_raw(&support::word_args(&["ob-new", value])),
            line,
            1,
        );
        failed(
            &format!("objective {label}"),
            case.objective_raw(&support::word_args(&["ob-unit", value])),
            line,
            1,
        );
    }
    assert!(
        !case.root.join(".contexture/units/ob-new").exists(),
        "bootstrap with bad objective text created a unit"
    );
    assert_eq!(
        units_snapshot(&case),
        before,
        "bad objective text wrote a unit artifact"
    );
}

// OB-d [the-engine-r7] objective --help and -h print the table unit help objective prints,
// rc 0, stderr empty and equal bytes
#[test]
fn objective_help_flags_print_the_help_table() {
    let _serial = support::serial();
    help_flags_print_the_table(
        "objective",
        "ctx unit objective <slug> \"<objective>\"",
        &[
            "answers as ctx unit update <unit> --part=objective --set=\"<objective>\": rewrites the objective in place with one trace and prints the update answer; the old verb took no changed or wrong reason, so it is recorded as not said",
            "the objective is one line; an objective equal to the stored one answers unchanged with nothing written; a missing or closed unit refuses, and a closed unit accepts only wrong, never changed",
            "exit codes: 0 objective updated and printed, or unchanged; 1 a missing or closed unit, missing arguments, or malformed input; 2 a storage failure",
            "example: ctx unit objective my-unit \"Ship feature X behind a flag\"",
        ],
    );
}

// OB-e [the-engine-r7, the-record-r-objv1] a unit named help is the unit, never the flag:
// objective rewords it rc 0 and lands its state and journal receipt
#[test]
fn objective_treats_a_unit_named_help_as_a_unit() {
    let _serial = support::serial();
    let case = support::case("ob-e");
    case.unit("help");
    ok(
        "objective on unit named help",
        case.objective_raw(&support::word_args(&["help", "the help unit, reworded"])),
        "objective: \"the help unit, reworded\"\n",
    );
    let state = std::fs::read_to_string(case.root.join(".contexture/units/help/state.md"))
        .expect("the help unit state");
    assert!(
        state
            .lines()
            .any(|l| l == "objective: \"the help unit, reworded\""),
        "state objective not rewritten: {state}"
    );
    let journal = std::fs::read_to_string(case.root.join(".contexture/units/help/journal.md"))
        .expect("the help unit journal");
    assert!(
        journal.contains(
            "WHAT: \"objective reworded from \"The command line test unit help\" to \"the help unit, reworded\"\"\n"
        ),
        "journal receipt missing: {journal}"
    );
    assert!(
        journal.contains("THREAD: none\n"),
        "journal receipt lacks THREAD: none: {journal}"
    );
}

// V-b [modules-r2] the six writing verbs with no argument answer rc 1 and their exact usage lines
#[test]
fn writing_verbs_with_no_argument_answer_their_exit_code() {
    let _serial = support::serial();
    let case = support::case("v-b-writing");
    let cases: [(&str, &str); 6] = [
        (
            "bootstrap",
            "Usage: ctx unit bootstrap <slug> \"<objective>\" [<repos>]\nhelp: ctx unit help\n",
        ),
        (
            "close",
            "Usage: ctx unit close <unit>\nhelp: ctx unit help\n",
        ),
        (
            "objective",
            "Usage: ctx unit objective <unit> \"<objective>\"\nhelp: ctx unit help\n",
        ),
        (
            "refs",
            "Usage: ctx unit refs <unit> [<unit> ...]\nhelp: ctx unit help\n",
        ),
        (
            "reopen",
            "Usage: ctx unit reopen <unit>\nhelp: ctx unit help\n",
        ),
        (
            "stamp",
            "Usage: ctx unit stamp <unit>\nhelp: ctx unit help\n",
        ),
    ];
    for (verb, line) in cases {
        let got = match verb {
            "bootstrap" => case.bootstrap_raw(&[]),
            "close" => case.close_raw(&[]),
            "objective" => case.objective_raw(&[]),
            "refs" => case.refs_raw(&[]),
            "reopen" => case.reopen_raw(&[]),
            "stamp" => case.stamp_raw(&[]),
            other => panic!("unknown writing verb {other}"),
        };
        failed(&format!("{verb} no argument"), got, line, 1);
    }
}

// [the-engine-r18] the command-line unit turn refuses an unmakeable lock folder at once with
// the task verb's exact relayed line, rc 2, stdout empty, nothing landed, and no lock made
#[test]
fn the_command_line_unit_turn_refuses_a_lock_folder_it_cannot_make() {
    let _serial = support::serial();
    let case = support::case("turn-folder-line");
    case.unit("u");
    let backlog = case.root.join(".contexture/units/u/backlog.md");
    let before = std::fs::read(&backlog).expect("the empty backlog");
    let tmp = case.root.join(".contexture/tmp");
    std::fs::create_dir_all(&tmp).expect("the tmp folder");
    let locks = tmp.join("locks");
    std::fs::write(&locks, b"not a folder\n").expect("the lock folder plant");
    let started = std::time::Instant::now();
    let got = case.task(&["add", "u", "t1", "--objective=one"]);
    let elapsed = started.elapsed();
    assert_eq!(
        got.2,
        2,
        "rc, stdout: {}, stderr: {}",
        String::from_utf8_lossy(&got.0),
        String::from_utf8_lossy(&got.1)
    );
    assert!(
        got.0.is_empty(),
        "stdout: {}",
        String::from_utf8_lossy(&got.0)
    );
    assert_eq!(
        String::from_utf8_lossy(&got.1),
        "task.add: error: cannot create the lock folder (ERR_STORAGE_WRITE)\n",
        "the folder refusal line"
    );
    assert!(
        elapsed < std::time::Duration::from_secs(5),
        "the no-wait refusal elapsed: {elapsed:?}"
    );
    assert_eq!(
        std::fs::read(&backlog).expect("the backlog after"),
        before,
        "a refused turn wrote the backlog"
    );
    assert!(
        std::fs::metadata(&locks).expect("the plant").is_file(),
        "the planted lock file changed"
    );
    assert!(
        !case.root.join(".contexture/tmp/locks/unit").exists(),
        "a refused turn made the unit lock folder"
    );
    let _ = std::fs::remove_file(&locks);
}

// [the-engine-r18] the command-line task verb handed a short wait refuses a live unit holder
// with its exact relayed line, rc 2, stdout empty, the holder's lock kept, and nothing landed
#[test]
fn the_command_line_task_verb_refuses_a_live_unit_holder_at_the_short_wait() {
    let _serial = support::serial();
    let case = support::case("turn-live-short");
    case.unit("w-x");
    let backlog = case.root.join(".contexture/units/w-x/backlog.md");
    let before = std::fs::read(&backlog).expect("the empty backlog");
    let lock = case.root.join(".contexture/tmp/locks/unit/w-x.lock");
    std::fs::create_dir_all(&lock).expect("the holder lock folder");
    let pid = std::process::id();
    std::fs::write(lock.join("pid"), format!("{pid}\n")).expect("the holder pid");
    let started = std::time::Instant::now();
    let got = task_waiting(
        &case,
        &["add", "w-x", "t1", "--objective=one"],
        std::time::Duration::from_millis(150),
    );
    let elapsed = started.elapsed();
    assert_eq!(
        got.2,
        2,
        "rc, stdout: {}, stderr: {}",
        String::from_utf8_lossy(&got.0),
        String::from_utf8_lossy(&got.1)
    );
    assert!(
        got.0.is_empty(),
        "stdout: {}",
        String::from_utf8_lossy(&got.0)
    );
    assert_eq!(
        String::from_utf8_lossy(&got.1),
        "task.add: error: the unit lock of 'w-x' is held (60 s timeout) (ERR_STORAGE_LOCKED)\n",
        "the live holder refusal line"
    );
    assert!(
        elapsed >= std::time::Duration::from_millis(100)
            && elapsed < std::time::Duration::from_secs(5),
        "the short wait elapsed: {elapsed:?}"
    );
    assert!(lock.is_dir(), "the live holder's lock folder was removed");
    assert_eq!(
        std::fs::read(lock.join("pid")).expect("the holder pid after"),
        format!("{pid}\n").into_bytes(),
        "the live holder's pid changed"
    );
    assert_eq!(
        std::fs::read(&backlog).expect("the backlog after"),
        before,
        "a refused turn wrote the backlog"
    );
    let _ = std::fs::remove_dir_all(&lock);
}

// ---------------------------------------------------------------- rhythm records (family four)

fn record_rhythm_record(name: &str, use_when: &str, gates: &[(&str, &str)], extra: &str) -> String {
    let mut out =
        format!("name: \"{name}\"\nuse_when: \"{use_when}\"\nactivation: \"propose\"\nsteps ::\n");
    for (i, (gate, outcome)) in gates.iter().enumerate() {
        out.push_str(&format!("  {}. {gate}: {outcome}\n", i + 1));
    }
    out.push_str(extra);
    out.push_str(
        "status: \"in_use\"\n_born: \"2026-12-25T08:00:00.000000Z\"\n_changed: \"2026-12-25T08:00:00.000000Z\"\n_change: \"not_said\"\n_version: \"1\"\n",
    );
    out
}

fn record_rhythm_probe_three() -> String {
    record_rhythm_record(
        "probe",
        "the suite needs an index line",
        &[
            ("OPEN", "the workspace probe gate"),
            ("CLOSE", "the workspace probe close gate"),
            ("LAND", "the workspace probe land gate"),
        ],
        "",
    )
}

fn record_unit_with_stamp(unit: &str, stamp: Option<(&str, &str, &str)>) -> String {
    let mut out =
        format!("title: \"{unit}\"\nobjective: \"{unit} objective\"\nstatus: \"active\"\n");
    if let Some((name, step, gate)) = stamp {
        out.push_str(&format!(
            "rhythm_stamp ::\n  name: \"{name}\"\n  step: \"{step}\"\n  gate: \"{gate}\"\n"
        ));
    }
    out.push_str(
        "_born: \"2026-12-25T08:00:00.000000Z\"\n_changed: \"2026-12-25T08:00:00.000000Z\"\n_change: \"not_said\"\n_version: \"1\"\n",
    );
    out
}

#[test]
fn record_rhythm_list_and_show_read_the_records_and_builtin_authoring() {
    let _serial = support::serial();
    let case = support::case("rhythm-records-list-show");
    case.plant_rhythm_module();
    case.write(
        ".contexture/rhythms/probe.md",
        record_rhythm_record(
            "probe",
            "the suite needs an index line",
            &[
                ("OPEN", "the workspace probe gate"),
                ("CLOSE", "the workspace probe close gate"),
            ],
            "",
        )
        .as_bytes(),
    );
    case.write(
        ".contexture/rhythms/suite/extprobe.md",
        b"name: \"extprobe\"\nuse_when: \"the suite needs an extension index line\"\nactivation: \"propose\"\nsteps ::\n  1. OPEN: the extension probe gate\n  2. CLOSE: the extension probe close gate\nstatus: \"in_use\"\n_born: \"2026-12-25T08:00:00.000000Z\"\n_changed: \"2026-12-25T08:00:00.000000Z\"\n_change: \"not_said\"\n_version: \"1\"\n",
    );
    ok(
        "list records",
        case.rhythm("list", &[]),
        &format!(
            "probe | workspace | use when: the suite needs an index line | activation: propose\nextprobe | extension | use when: the suite needs an extension index line | activation: propose\n{LR_AUTHORING_LINE}\n{LR_SELECT}\n"
        ),
    );
    ok(
        "show record",
        case.rhythm("show", &["probe"]),
        "@rhythm probe\n  use when: the suite needs an index line\n  activation: propose\n  1. OPEN: the workspace probe gate\n  2. CLOSE: the workspace probe close gate\nstamp: pass --rhythm=\"probe <N> <GATE>\" on an act that writes into the unit (ctx rhythm current <unit> names the next gate)\n",
    );
    let authoring = case.rhythm("show", &["authoring"]);
    assert_eq!(authoring.2, 0, "show authoring rc");
    assert_eq!(text(&authoring.1), "", "show authoring stderr");
    let authoring_text = text(&authoring.0);
    assert!(
        authoring_text.starts_with("@rhythm authoring\n  use when: a human wants a new extension"),
        "{authoring_text}"
    );
    assert!(
        authoring_text.contains(
            "\nstamp: pass --rhythm=\"authoring <N> <GATE>\" on an act that writes into the unit (ctx rhythm current <unit> names the next gate)\n"
        ),
        "{authoring_text}"
    );
    assert!(
        !authoring_text.contains("ctx unit record"),
        "{authoring_text}"
    );
    failed(
        "show missing",
        case.rhythm("show", &["nosuch"]),
        "refused: rhythm show: nosuch names no rhythm; see the rhythms (ctx rhythm list)\n",
        1,
    );
    failed(
        "show malformed name",
        case.rhythm("show", &["bad.name"]),
        "refused: rhythm show: bad.name names no rhythm; see the rhythms (ctx rhythm list)\n",
        1,
    );
}

#[test]
fn record_rhythm_current_reads_the_unit_record_rhythm_stamp() {
    let _serial = support::serial();
    let case = support::case("rhythm-records-current");
    case.plant_rhythm_module();
    case.write(
        ".contexture/rhythms/probe.md",
        record_rhythm_probe_three().as_bytes(),
    );
    case.write(
        ".contexture/units/force-u.md",
        record_unit_with_stamp("force-u", Some(("probe", "2", "CLOSE"))).as_bytes(),
    );
    case.write(
        ".contexture/units/done-u.md",
        record_unit_with_stamp("done-u", Some(("probe", "3", "LAND"))).as_bytes(),
    );
    case.write(
        ".contexture/units/none-u.md",
        record_unit_with_stamp("none-u", None).as_bytes(),
    );
    case.write(
        ".contexture/units/piano-at-forty.md",
        record_unit_with_stamp("piano-at-forty", Some(("tidepool-own", "2", "BUILD"))).as_bytes(),
    );
    case.write(
        ".contexture/units/stale-u.md",
        record_unit_with_stamp("stale-u", Some(("probe", "2", "SHUT"))).as_bytes(),
    );
    ok(
        "current in force",
        case.rhythm("current", &["force-u"]),
        "rhythm in force: probe at 2 CLOSE; next gate: 3 LAND: the workspace probe land gate\n",
    );
    ok(
        "current last step",
        case.rhythm("current", &["done-u"]),
        "rhythm completed: probe at its last gate 3 LAND\n",
    );
    ok(
        "current none",
        case.rhythm("current", &["none-u"]),
        "rhythm none in force in none-u: the design loop runs until the human confirms a rhythm (ctx rhythm list)\n",
    );
    ok(
        "current no copy",
        case.rhythm("current", &["piano-at-forty"]),
        "rhythm stale: tidepool-own 2 BUILD matches no step of the effective rhythm; no copy of tidepool-own is in effect now: write it again (ctx rhythm write tidepool-own)\n",
    );
    ok(
        "current stale gate",
        case.rhythm("current", &["stale-u"]),
        "rhythm stale: probe 2 SHUT matches no step of the effective rhythm; read it: ctx rhythm show probe\n",
    );
    failed(
        "current missing unit",
        case.rhythm("current", &["no-such-u"]),
        "refused: current: unit no-such-u names nothing; check the name (ctx unit list)\n",
        1,
    );
    failed(
        "current malformed unit",
        case.rhythm("current", &["bad.unit"]),
        "refused: current: unit bad.unit names nothing; check the name (ctx unit list)\n",
        1,
    );
}

#[test]
fn record_rhythm_remove_marks_out_of_use_and_keeps_the_record_with_one_trace() {
    let _serial = support::serial();
    let case = support::case("rhythm-records-remove");
    case.plant_rhythm_module();
    case.write(
        ".contexture/rhythms/work.md",
        record_rhythm_record(
            "work",
            "a work request arrives",
            &[("GATHER", "the facts"), ("LAND", "the landing")],
            "lines ::\n  ground: the rules\n",
        )
        .as_bytes(),
    );
    ok(
        "remove work",
        case.rhythm("remove", &["work"]),
        "took rhythm work out of use; a copy under it, if one exists, shows again\nnext: carry on; ctx rhythm write work brings it back\n",
    );
    let kept = std::fs::read_to_string(case.root.join(".contexture/rhythms/work.md"))
        .expect("record kept");
    assert!(kept.contains("status: \"out_of_use\"\n"), "{kept}");
    assert!(kept.contains("_version: \"2\"\n"), "{kept}");
    let trace = std::fs::read_to_string(case.root.join(".contexture/rhythms/_trace/work/1.md"))
        .expect("one trace");
    assert!(trace.contains("record: \"rhythm#work\"\n"), "{trace}");
    assert!(trace.contains("whole ::\n"), "{trace}");
    assert!(!case
        .root
        .join(".contexture/rhythms/_trace/work/removed.md")
        .exists());
    ok(
        "remove already out of use",
        case.rhythm("remove", &["work"]),
        "rhythm work is out of use already; nothing changes\n",
    );
    failed(
        "remove missing",
        case.rhythm("remove", &["nosuch"]),
        "refused: rhythm remove: nosuch names no workspace rhythm; only the workspace's own copy is taken out of use (ctx rhythm list shows the copies), write one with ctx rhythm write nosuch < rhythm.txt, and ctx rhythm show nosuch reads any copy\n",
        1,
    );
}

#[test]
fn record_rhythm_help_lists_five_verbs_and_their_usage_lines() {
    let _serial = support::serial();
    let case = support::case("rhythm-records-help");
    case.plant_rhythm_module();
    let (out, err, rc) = case.cli(&["rhythm", "help"]);
    assert_eq!((rc, text(&err)), (0, String::new()), "rhythm help");
    let main = text(&out);
    for verb in ["current", "list", "remove", "show", "write"] {
        assert!(
            main.contains(&format!("\n  {verb} ")),
            "help names {verb}: {main}"
        );
    }
    let usage = case.cli(&["rhythm", "help", "--usage"]);
    assert_eq!(
        (usage.2, text(&usage.1)),
        (0, String::new()),
        "rhythm help --usage"
    );
    assert_eq!(
        text(&usage.0),
        "usage:\n  ctx rhythm current <unit>\n  ctx rhythm list\n  ctx rhythm remove <name>\n  ctx rhythm show <name>\n  ctx rhythm write <name> < rhythm.txt\n"
    );
    let write = case.cli(&["rhythm", "help", "write"]);
    assert_eq!(write.2, 0, "rhythm help write rc");
    assert!(
        text(&write.0).contains("usage:\n  ctx rhythm write <name> < rhythm.txt"),
        "{}",
        text(&write.0)
    );
}

// [the-engine-r4, the-engine-r7] the record commands' help usage lines and their no-argument and
// undeclared-option refusals answer in process with the exact lines the builtin heads declare
#[test]
fn record_commands_help_usage_and_refusal_lines_answer_directly() {
    let _serial = support::serial();
    let case = support::case("record-family-one-usage");
    let usage = case.cli(&[
        "unit", "help", "--usage", "begin", "plan", "scope", "update", "close", "reopen", "load",
    ]);
    assert_eq!(usage.2, 0, "usage rc stderr: {}", text(&usage.1));
    assert_eq!(text(&usage.1), "", "usage stderr");
    assert_eq!(
        text(&usage.0),
        "usage:\n  ctx unit begin <unit> --objective=\"...\" [--note=\"...\"] [--part-of=<unit#<unit>/scope/<scope>>] [--rhythm=\"<name> <N> <GATE>\"]\n  ctx unit plan <subcommand> <unit> [args...]\n  ctx unit plan add <unit> [<scope>] --line=\"...\"... [--rhythm=\"<name> <N> <GATE>\"]\n  ctx unit plan tick <unit> [<scope>] --line=<N>[,<N>...] [--rhythm=\"<name> <N> <GATE>\"]\n  ctx unit scope <subcommand> <unit> [args...]\n  ctx unit scope begin <unit> <scope> --objective=\"...\" [--criteria=\"...\"] [--description=\"...\"] [--details=\"...\"] [--plan=\"...\"]... [--later] [--part-of=this|none|<unit#<unit>/scope/<scope>>] [--ref=<address>]... [--rhythm=\"<name> <N> <GATE>\"]\n  ctx unit scope turn-to <unit> <scope> [--rhythm=\"<name> <N> <GATE>\"]\n  ctx unit scope park <unit> [<scope>] [--rhythm=\"<name> <N> <GATE>\"]\n  ctx unit scope conclude <unit> [<scope>] --outcome=\"...\" [--met=\"...\"] [--digests=<address>...] [--rhythm=\"<name> <N> <GATE>\"]\n  ctx unit scope drop <unit> [<scope>] --why=\"...\" [--rhythm=\"<name> <N> <GATE>\"]\n  ctx unit scope reopen <unit> [<scope>] (--changed=\"<why>\" | --wrong=\"<why>\") [--rhythm=\"<name> <N> <GATE>\"]\n  ctx unit scope update <unit> [<scope>] --part=<part> [--line=<N>] (--replace=<old> --with=<new> | --add=<text> | --set=<value>) (--changed=\"<why>\" | --wrong=\"<why>\") (set-only parts take --set alone: part_of) [--rhythm=\"<name> <N> <GATE>\"]\n  ctx unit update <unit> --part=<part> (--replace=<old> --with=<new> | --add=<text> | --set=<value>) (--changed=\"<why>\" | --wrong=\"<why>\") (set-only parts take --set alone: repos, part_of, ref_units) [--rhythm=\"<name> <N> <GATE>\"]\n  ctx unit close <unit> --outcome=\"...\" [--rhythm=\"<name> <N> <GATE>\"]\n  ctx unit reopen <unit> [--changed=\"<why>\" | --wrong=\"<why>\"] [--rhythm=\"<name> <N> <GATE>\"]\n  ctx unit load <unit> [<page>] [--lane=<lane>] [--json]\n  ctx unit load refs <ref_1> ... <ref_N> [<page>]\n",
        "usage stdout"
    );
    let begin = case.cli(&["unit", "begin"]);
    assert_eq!(
        (begin.2, text(&begin.0), text(&begin.1)),
        (
            1,
            String::new(),
            "Usage: ctx unit begin <unit> --objective=\"...\" [--note=\"...\"] [--part-of=<unit#<unit>/scope/<scope>>] [--rhythm=\"<name> <N> <GATE>\"]\nhelp: ctx unit help\n".to_string()
        ),
        "begin no-argument usage"
    );
    let scope = case.cli(&["unit", "scope"]);
    assert_eq!(
        (scope.2, text(&scope.0), text(&scope.1)),
        (
            1,
            String::new(),
            "usage: ctx unit scope <subcommand> <unit> [args...]\nsubcommands: begin, turn-to, park, conclude, drop, reopen, update\n".to_string()
        ),
        "scope no-subcommand usage"
    );
    let plan = case.cli(&["unit", "plan"]);
    assert_eq!(
        (plan.2, text(&plan.0), text(&plan.1)),
        (
            1,
            String::new(),
            "usage: ctx unit plan <subcommand> <unit> [args...]\nsubcommands: add, tick\n"
                .to_string()
        ),
        "plan no-subcommand usage"
    );
    let update = case.cli(&["unit", "update"]);
    assert_eq!(
        (update.2, text(&update.0), text(&update.1)),
        (
            1,
            String::new(),
            "Usage: ctx unit update <unit> --part=<part> (--replace=<old> --with=<new> | --add=<text> | --set=<value>) (--changed=\"<why>\" | --wrong=\"<why>\") (set-only parts take --set alone: repos, part_of, ref_units) [--rhythm=\"<name> <N> <GATE>\"]\nhelp: ctx unit help\n".to_string()
        ),
        "update no-argument usage"
    );
    std::fs::create_dir_all(case.root.join(".contexture/units")).expect("units folder");
    std::fs::write(
        case.root.join(".contexture/units/seed.md"),
        "objective: \"seed\"\nstatus: \"active\"\n",
    )
    .expect("seed record");
    for (args, act, help) in [
        (
            vec!["unit", "begin", "u", "--objective=O", "--gate=x"],
            "begin",
            "begin",
        ),
        (
            vec!["unit", "close", "u", "--outcome=O", "--yes=now"],
            "close",
            "close",
        ),
        (
            vec![
                "unit",
                "scope",
                "begin",
                "u",
                "s",
                "--objective=O",
                "--lane=l",
            ],
            "scope begin",
            "scope",
        ),
        (
            vec!["unit", "plan", "add", "u", "--line=l", "--piece=x"],
            "plan add",
            "plan",
        ),
        (
            vec![
                "unit",
                "update",
                "u",
                "--part=title",
                "--set=t",
                "--wrong=w",
                "--lane=l",
            ],
            "update",
            "update",
        ),
    ] {
        let words: Vec<&str> = args.clone();
        let got = case.cli(&words);
        let want = format!(
            "refused: {act}: unknown option '{}'; check the flags (ctx unit help {help})\n",
            args.iter()
                .rev()
                .find(|a| a.starts_with("--gate")
                    || a.starts_with("--yes")
                    || a.starts_with("--lane")
                    || a.starts_with("--piece"))
                .unwrap_or(&"")
        );
        assert_eq!(
            (got.2, text(&got.0), text(&got.1)),
            (1, String::new(), want),
            "undeclared flag on {act}"
        );
    }
    let begin_help = case.cli(&["unit", "help", "scope", "begin"]);
    assert_eq!(begin_help.2, 0, "scope begin help rc");
    assert_eq!(text(&begin_help.1), "", "scope begin help stderr");
    for line in [
        "  ctx unit scope begin <unit> <scope> --objective=\"...\" [--criteria=\"...\"] [--description=\"...\"] [--details=\"...\"] [--plan=\"...\"]...",
        "--criteria, --description (the context and the reach of the scope), --details (the specification and how it lands), and each --plan line land with it (an empty --description or --details counts as missing)",
        "what is left to do is the plan's and neither description nor details says where a scope stands",
    ] {
        assert!(
            text(&begin_help.0).contains(line),
            "scope begin help missing {line:?}: {}",
            text(&begin_help.0)
        );
    }
    let desc = case.cli(&[
        "unit",
        "scope",
        "begin",
        "u",
        "s",
        "--objective=O",
        "--desc=x",
    ]);
    assert_eq!(
        (desc.2, text(&desc.0), text(&desc.1)),
        (
            1,
            String::new(),
            "refused: scope begin: unknown option '--desc=x'; check the flags (ctx unit help scope)\n"
                .to_string()
        ),
        "short desc is alias-only"
    );
    let settle_help = case.cli(&["unit", "help", "finding", "settle"]);
    assert_eq!(settle_help.2, 0, "finding settle help rc");
    assert_eq!(text(&settle_help.1), "", "finding settle help stderr");
    for line in [
        "  ctx unit finding settle <unit> <NAME> --statement=\"...\" [--reason=\"<why>\"] [--digests=<note|address>...] [--ruled-out=\"...\"] [--details=\"...\"]",
        "the statement, the reason, and what was ruled out are the truth in front whole, and a statement says when its details are to be read",
        "--details holds what is behind them, how it came, its cases, and the words of the day, stays out of the load and prints whole by ctx unit get, marked there by one short line, and nothing that binds an act stands in the details alone",
    ] {
        assert!(
            text(&settle_help.0).contains(line),
            "finding settle help missing {line:?}: {}",
            text(&settle_help.0)
        );
    }
    let replace_help = case.cli(&["unit", "help", "finding", "replace"]);
    assert_eq!(replace_help.2, 0, "finding replace help rc");
    for line in [
        "  ctx unit finding replace <unit> <NAME> --replaces=<NAME>[,<NAME>...] --statement=\"...\" [--reason=\"<why>\"] [--digests=<note|address>...] [--ruled-out=\"...\"] [--details=\"...\"]",
        "a replaced finding keeps its own details and its successor inherits none unless --details is passed",
        "nothing that binds an act stands in the details alone",
    ] {
        assert!(
            text(&replace_help.0).contains(line),
            "finding replace help missing {line:?}: {}",
            text(&replace_help.0)
        );
    }
    let withdraw_help = case.cli(&["unit", "help", "finding", "withdraw"]);
    assert_eq!(withdraw_help.2, 0, "finding withdraw help rc");
    for line in [
        "the statement, the reason, and what was ruled out are the truth in front whole, and a statement says when its details are to be read",
        "details hold what is behind them, how it came, its cases, and the words of the day, stay out of the load and are marked there, and nothing that binds an act stands in the details alone",
    ] {
        assert!(
            text(&withdraw_help.0).contains(line),
            "finding withdraw help missing {line:?}: {}",
            text(&withdraw_help.0)
        );
    }
    let update_help = case.cli(&["unit", "help", "finding", "update"]);
    assert_eq!(update_help.2, 0, "finding update help rc");
    for line in [
        "parts are statement, reason, ruled_out, details, settled_in, digests, refs, withdrawn_why",
        "details takes any of the three granular forms (--replace with --with, --add, or --set) and its trace names the part details",
        "a statement says when its details are to be read",
        "nothing that binds an act stands in the details alone",
    ] {
        assert!(
            text(&update_help.0).contains(line),
            "finding update help missing {line:?}: {}",
            text(&update_help.0)
        );
    }
    let load_help = case.cli(&["unit", "help", "load"]);
    assert_eq!(load_help.2, 0, "load help rc");
    assert!(
        text(&load_help.0).contains("details: present"),
        "load help lacks the finding details mark: {}",
        text(&load_help.0)
    );
    let settle_usage = case.cli(&["unit", "finding", "settle", "u"]);
    assert_eq!(settle_usage.2, 1, "finding settle missing operand rc");
    assert!(
        text(&settle_usage.1).contains(
            "Usage: ctx unit finding settle <unit> <NAME> --statement=\"...\" [--reason=\"<why>\"] [--digests=<note|address>...] [--ruled-out=\"...\"] [--details=\"...\"]"
        ),
        "finding settle usage line lacks details: {}",
        text(&settle_usage.1)
    );
    let replace_usage = case.cli(&["unit", "finding", "replace", "u"]);
    assert_eq!(replace_usage.2, 1, "finding replace missing operand rc");
    assert!(
        text(&replace_usage.1).contains(
            "Usage: ctx unit finding replace <unit> <NAME> --replaces=<NAME>[,<NAME>...] --statement=\"...\" [--reason=\"<why>\"] [--digests=<note|address>...] [--ruled-out=\"...\"] [--details=\"...\"]"
        ),
        "finding replace usage line lacks details: {}",
        text(&replace_usage.1)
    );
}

// [the-engine-r4, the-engine-r7] the family three record commands' help usage lines and their
// no-argument and undeclared-option refusals answer in process with the exact lines the builtin
// heads declare
#[test]
fn family_three_commands_help_usage_and_direct_refusals() {
    let _serial = support::serial();
    let case = support::case("record-family-three-usage");
    let usage = case.cli(&[
        "unit", "help", "--usage", "note", "wait", "finding", "get", "history", "refers", "events",
        "check",
    ]);
    assert_eq!(usage.2, 0, "usage rc stderr: {}", text(&usage.1));
    assert_eq!(text(&usage.1), "", "usage stderr");
    let got = text(&usage.0);
    for line in [
        "  ctx unit note <subcommand> <unit> [args...]",
        "  ctx unit note add <unit> --what=\"...\" [--said-by=human|<name>] [--about=<scope>[,<scope>...]|none] [--puts-right=<unit#<unit>/note/<note>>] [--ref=<address>]... [--rhythm=\"<name> <N> <GATE>\"]",
        "  ctx unit note let-go <unit> <note|address> --why=\"...\" [--rhythm=\"<name> <N> <GATE>\"]",
        "  ctx unit note update <unit> <note|address> --part=about --set=<scope>[,<scope>...]|none (--changed=\"<why>\" | --wrong=\"<why>\") (set-only parts take --set alone: about) [--rhythm=\"<name> <N> <GATE>\"]",
        "  ctx unit wait <subcommand> <unit> [args...]",
        "  ctx unit wait on <unit> --on=human|<name> --for=\"...\" --about=<scope>[,<scope>...]|none [--child=<lane>] [--rhythm=\"<name> <N> <GATE>\"]",
        "  ctx unit wait arrived <unit> <wait> [--what=\"...\"] [--read-at=<address>] [--rhythm=\"<name> <N> <GATE>\"]",
        "  ctx unit wait arrived <unit> <wait> [--what=\"...\"] [--read-at=<address>] [--rhythm=\"<name> <N> <GATE>\"] + finding settle <unit> <NAME> --statement=\"...\" [--reason=\"<why>\"] [--digests=<note|address>...] [--ruled-out=\"...\"] [--details=\"...\"] [--said-by=human|<name>] [--in=<scope>] [--ref=<address>]... [--rhythm=\"<name> <N> <GATE>\"]",
        "  ctx unit wait let-go <unit> <wait> --why=\"...\" [--rhythm=\"<name> <N> <GATE>\"]",
        "  ctx unit wait update <unit> <wait> --part=<part> (--replace=<old> --with=<new> | --add=<text> | --set=<value>) (--changed=\"<why>\" | --wrong=\"<why>\") (set-only parts take --set alone: on, about, read_at, finding) [--rhythm=\"<name> <N> <GATE>\"]",
        "  ctx unit finding update <unit> <NAME> --part=<part> (--replace=<old> --with=<new> | --add=<text> | --set=<value>) (--changed=\"<why>\" | --wrong=\"<why>\") (set-only parts take --set alone: settled_in, digests) [--rhythm=\"<name> <N> <GATE>\"]",
        "  ctx unit get <address>... [--json]",
        "  ctx unit history <address>",
        "  ctx unit refers <address> [--all] [--json]",
        "  ctx unit events <unit>",
        "  ctx unit check <unit> [<container>]",
    ] {
        assert!(got.contains(line), "usage line missing: {line}\n{got}");
    }
    let note = case.cli(&["unit", "note"]);
    assert_eq!(
        (note.2, text(&note.0), text(&note.1)),
        (
            1,
            String::new(),
            "usage: ctx unit note <subcommand> <unit> [args...]\nsubcommands: add, let-go, update\n".to_string()
        ),
        "note no-subcommand usage"
    );
    let wait = case.cli(&["unit", "wait"]);
    assert_eq!(
        (wait.2, text(&wait.0), text(&wait.1)),
        (
            1,
            String::new(),
            "usage: ctx unit wait <subcommand> <unit> [args...]\nsubcommands: on, arrived, let-go, update\n".to_string()
        ),
        "wait no-subcommand usage"
    );
    let check = case.cli(&["unit", "check"]);
    assert_eq!(
        (check.2, text(&check.0), text(&check.1)),
        (
            1,
            String::new(),
            "Usage: ctx unit check <unit> [<container>]\nhelp: ctx unit help\n".to_string()
        ),
        "check no-argument usage"
    );
    let finding = case.cli(&["unit", "finding"]);
    assert_eq!(
        (finding.2, text(&finding.0), text(&finding.1)),
        (
            1,
            String::new(),
            "usage: ctx unit finding <subcommand> <unit> [args...]\nsubcommands: settle, replace, withdraw, update, add, show, supersede, drop, list\n".to_string()
        ),
        "finding no-subcommand usage"
    );
    for (args, act, help) in [
        (
            vec!["unit", "note", "add", "u", "--what=x", "--gate=now"],
            "note add",
            "note",
        ),
        (
            vec![
                "unit",
                "wait",
                "on",
                "u",
                "--on=human",
                "--for=x",
                "--about=none",
                "--piece=x",
            ],
            "wait on",
            "wait",
        ),
        (
            vec![
                "unit",
                "finding",
                "settle",
                "u",
                "NAME",
                "--statement=x",
                "--gate=now",
            ],
            "finding settle",
            "finding",
        ),
        (
            vec!["unit", "history", "u", "--bogus=1"],
            "history",
            "history",
        ),
        (vec!["unit", "refers", "u", "--bogus=1"], "refers", "refers"),
        (vec!["unit", "events", "u", "--bogus=1"], "events", "events"),
        (vec!["unit", "check", "u", "--bogus=1"], "check", "check"),
    ] {
        let words: Vec<&str> = args.clone();
        let got = case.cli(&words);
        let want = format!(
            "refused: {act}: unknown option '{}'; check the flags (ctx unit help {help})\n",
            args.iter()
                .rev()
                .find(|a| a.starts_with("--gate")
                    || a.starts_with("--piece")
                    || a.starts_with("--bogus"))
                .unwrap_or(&"")
        );
        assert_eq!(
            (got.2, text(&got.0), text(&got.1)),
            (1, String::new(), want),
            "undeclared flag on {act}"
        );
    }
}

/// A minimal drawer put at the record-shaped unit world the sweep's record path reads: the
/// unit module's shipped declaration with no unsearched lines and the unit declaration record
/// standing in the record root.
fn record_world_case(case: &support::Case) {
    let data = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../../base/.contexture/modules/unit/data"),
    )
    .expect("the shipped unit declaration");
    std::fs::write(case.root.join(".contexture/modules/unit/data"), data)
        .expect("the shipped unit declaration written");
    let units = case.root.join(".contexture/units");
    std::fs::create_dir_all(units.join("_decl")).expect("the declaration area");
    std::fs::write(
        units.join("_decl/unit.md"),
        b"description: unit records\nkey: <unit...>\n",
    )
    .expect("the unit declaration record");
}

fn plant_unit_record(case: &support::Case, key: &str, bytes: &[u8]) {
    let path = case
        .root
        .join(".contexture/units")
        .join(format!("{key}.md"));
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("the record folder");
    }
    std::fs::write(path, bytes).expect("the unit record file");
}

#[test]
fn the_unit_leftovers_measure_agrees_across_nudge_diagnose_and_the_dry_run_on_a_record_drawer() {
    let _serial = support::serial();
    let case = support::case("record-leftovers-measure");
    record_world_case(&case);
    plant_unit_record(
        &case,
        "garden",
        b"status: \"active\"\nobjective: \"Garden\"\n",
    );
    plant_unit_record(
        &case,
        "garden/scope/s1",
        b"status: \"waiting\"\nobjective: \"Scope\"\n",
    );
    plant_unit_record(&case, "garden/widget/w-one", b"title: \"no container\"\n");
    write_under(&case, ".contexture/units/garden/notes.txt", b"12345");
    write_under(&case, ".contexture/units/garden/bad name.md", b"1234567");
    std::fs::create_dir_all(case.root.join(".contexture/units/garden/locked"))
        .expect("the empty folder");
    remove_mark(&case);
    let listed = case.list(&[]);
    assert_eq!(listed.2, 0, "record list rc stderr: {}", text(&listed.1));
    assert_eq!(
        text(&listed.1),
        nudge_line("4 items", 34),
        "the nudge names every kind including the records of no declared container"
    );
    let diagnose = case.diagnose(&["--leftovers"]);
    assert_eq!(
        diagnose.2,
        0,
        "record diagnose rc stderr: {}",
        text(&diagnose.1)
    );
    let body = text(&diagnose.0);
    assert!(
        body.contains("root: 3 records in ") && body.contains(
            "beyond them: stray files 1 (5 bytes), empty folders 1 (0 bytes), keys the key rule refuses 1 (7 bytes), records of no declared container 1 (22 bytes)"
        ),
        "diagnose record line: {body}"
    );
    let json = text(&case.diagnose(&["--leftovers", "--json"]).0);
    assert!(
        json.contains("\"record_leftovers\":{\"count\":1,\"bytes\":22}"),
        "diagnose json record kind: {json}"
    );
    let dry = case.migrate(&["--sweep", "--dry-run", "--all"]);
    assert_eq!(dry.2, 0, "record dry rc stderr: {}", text(&dry.1));
    assert_eq!(
        text(&dry.0),
        concat!(
            "unit garden: stray files 1 (5 bytes), empty folders 1 (0 bytes), keys the key rule refuses 1 (7 bytes), records of no declared container 1 (22 bytes); 1 folder emptied\n",
            "outside the units: nothing beyond the records\n",
            "dry run: would move 4 items (34 bytes) and empty 1 folder; nothing written\n",
        ),
        "record dry stdout"
    );
}

#[test]
fn duplicate_unit_names_count_once_in_the_record_dry_run() {
    let _serial = support::serial();
    let case = support::case("record-duplicate-units");
    record_world_case(&case);
    plant_unit_record(
        &case,
        "garden",
        b"status: \"active\"\nobjective: \"Garden\"\n",
    );
    plant_unit_record(
        &case,
        "garden/scope/s1",
        b"status: \"waiting\"\nobjective: \"Scope\"\n",
    );
    plant_unit_record(&case, "garden/widget/w-one", b"title: \"no container\"\n");
    let dry = case.migrate(&["--sweep", "--dry-run", "garden", "garden"]);
    assert_eq!(dry.2, 0, "duplicate dry rc stderr: {}", text(&dry.1));
    assert_eq!(
        text(&dry.0),
        concat!(
            "unit garden: records of no declared container 1 (22 bytes); 1 folder emptied\n",
            "dry run: would move 1 item (22 bytes) and empty 1 folder; nothing written\n",
        ),
        "duplicate dry stdout"
    );
}

#[cfg(unix)]
#[test]
fn a_folder_that_stays_is_not_counted_emptied_and_unreadable_folders_are_left_and_named() {
    use std::os::unix::fs::PermissionsExt;
    let _serial = support::serial();
    let case = support::case("record-folder-stays");
    record_world_case(&case);
    plant_unit_record(
        &case,
        "garden",
        b"status: \"active\"\nobjective: \"Garden\"\n",
    );
    plant_unit_record(
        &case,
        "garden/scope/s1",
        b"status: \"waiting\"\nobjective: \"Scope\"\n",
    );
    plant_unit_record(&case, "garden/widget/w-one", b"title: \"no container\"\n");
    let shut = case.root.join(".contexture/units/garden/widget/shut");
    let locked = case.root.join(".contexture/units/garden/locked");
    std::fs::create_dir_all(&shut).expect("the unreadable subfolder");
    std::fs::create_dir_all(&locked).expect("the unreadable folder");
    std::fs::set_permissions(&shut, std::fs::Permissions::from_mode(0o000))
        .expect("the subfolder made unreadable");
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000))
        .expect("the folder made unreadable");
    let dry = case.migrate(&["--sweep", "--dry-run", "--all"]);
    std::fs::set_permissions(&shut, std::fs::Permissions::from_mode(0o755))
        .expect("the subfolder rights restored");
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755))
        .expect("the folder rights restored");
    assert_eq!(dry.2, 0, "folder dry rc stderr: {}", text(&dry.1));
    assert_eq!(
        text(&dry.0),
        concat!(
            "unit garden: records of no declared container 1 (22 bytes); 0 folders emptied, leaving 2 unreadable folders untouched (their rights need fixing)\n",
            "outside the units: nothing beyond the records\n",
            "dry run: would move 1 item (22 bytes) and empty 0 folders, leaving 2 unreadable folders untouched (their rights need fixing); nothing written\n",
        ),
        "folder dry stdout"
    );
    let _ = std::fs::set_permissions(&shut, std::fs::Permissions::from_mode(0o000));
    let _ = std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000));
    let swept = case.migrate(&["--sweep", "--all"]);
    let _ = std::fs::set_permissions(&shut, std::fs::Permissions::from_mode(0o755));
    let _ = std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755));
    assert_eq!(swept.2, 0, "folder sweep rc stderr: {}", text(&swept.1));
    assert_eq!(
        text(&swept.0),
        concat!(
            "unit garden: records of no declared container 1 (22 bytes); 0 folders emptied, leaving 2 unreadable folders untouched (their rights need fixing)\n",
            "outside the units: nothing beyond the records\n",
            "swept: moved 1 item (22 bytes) into the backup stamped 20260927-000000-4242 and emptied 0 folders, leaving 2 unreadable folders untouched (their rights need fixing)\n",
        ),
        "folder sweep stdout"
    );
    assert!(
        case.root.join(".contexture/units/garden/widget").is_dir(),
        "the folder that stays was removed"
    );
    assert!(
        !case
            .root
            .join(".contexture/units/garden/widget/w-one.md")
            .exists(),
        "the record leftover was not moved"
    );
    assert_eq!(
        read_document(&case.root.join(
            ".contexture/backups/sweep-20260927-000000-4242/unit/root/garden/widget/w-one.md"
        )),
        "title: \"no container\"\n",
        "the record leftover did not reach the backup"
    );
    assert!(shut.is_dir(), "the unreadable subfolder was removed");
}

#[cfg(unix)]
#[test]
fn a_link_at_a_key_path_names_the_path_and_stops_only_its_own_units_sweep_under_all() {
    use std::os::unix::fs::symlink;
    let _serial = support::serial();
    let case = support::case("record-link-key-path");
    record_world_case(&case);
    plant_unit_record(
        &case,
        "garden",
        b"status: \"active\"\nobjective: \"Garden\"\n",
    );
    plant_unit_record(
        &case,
        "garden/scope/s1",
        b"status: \"waiting\"\nobjective: \"Scope\"\n",
    );
    plant_unit_record(&case, "zulu", b"status: \"active\"\nobjective: \"Zulu\"\n");
    std::fs::create_dir_all(case.root.join(".contexture/units/garden")).expect("the garden folder");
    symlink(
        "../garden.md",
        case.root.join(".contexture/units/garden/linkfile.md"),
    )
    .expect("the link at the key path");
    plant_unit_record(&case, "zulu/widget/w-zulu", b"12345");
    let dry = case.migrate(&["--sweep", "--dry-run", "--all"]);
    assert_eq!(dry.2, 2, "link dry rc: {}", text(&dry.1));
    assert!(
        text(&dry.1).contains(
            "unit.sweep: error: unit 'garden': an entry the sweep would take is, or holds, a symbolic link at a document's key path 'garden/linkfile.md', which a read follows as the document, so it swept nothing (put the document in place of the link or remove the link first) (ERR_STORAGE_WRITE)\n"
        ),
        "link dry refused line: {}",
        text(&dry.1)
    );
    assert!(
        text(&dry.0).contains(
            "unit zulu: records of no declared container 1 (5 bytes); 2 folders emptied\n"
        ),
        "link dry other unit line: {}",
        text(&dry.0)
    );
    assert!(
        !case.root.join(".contexture/backups").exists(),
        "the dry run wrote a backup"
    );
    let run = case.migrate(&["--sweep", "--all"]);
    assert_eq!(run.2, 2, "link run rc: {}", text(&run.1));
    assert!(
        text(&run.1).contains(
            "unit.sweep: error: unit 'garden': an entry the sweep would take is, or holds, a symbolic link at a document's key path 'garden/linkfile.md', which a read follows as the document, so it swept nothing (put the document in place of the link or remove the link first) (ERR_STORAGE_WRITE)\n"
        ),
        "link run refused line: {}",
        text(&run.1)
    );
    assert!(
        !case
            .root
            .join(".contexture/units/zulu/widget/w-zulu.md")
            .exists(),
        "the other unit was not swept"
    );
    assert!(
        case.root
            .join(".contexture/units/garden/linkfile.md")
            .exists(),
        "the link at the key path was moved"
    );
    assert_eq!(
        read_document(&case.root.join(
            ".contexture/backups/sweep-20260927-000000-4242/unit/root/zulu/widget/w-zulu.md"
        )),
        "12345",
        "the other unit's leftover did not reach the backup"
    );
}

fn store_leftover_fixture(case: &support::Case) -> (usize, usize) {
    store_clean_fixture(case);
    let record = b"title: \"no container\"\n";
    let stray = b"stray\n";
    write_under(case, ".contexture/store/ghosts/g1", record);
    write_under(case, ".contexture/store/items/stray.txt.bak", stray);
    write_under(
        case,
        ".contexture/store/_decl/items",
        b"module: \"store\"\nparent: \"\"\nname: \"items\"\ndescription: \"the items container\"\nminting: \"given\"\nfields: \"what: required line\"\n_born: \"2026-12-26T09:00:00.000000Z\"\n_changed: \"2026-12-26T09:00:00.000000Z\"\n_change: \"not_said\"\n_version: \"1\"\n",
    );
    write_under(
        case,
        ".contexture/store/_trace/items/a/removed",
        b"why: \"kept\"\n",
    );
    (record.len(), stray.len())
}

#[test]
fn store_check_leftovers_names_undeclared_records_and_declared_strays_and_list_and_check_answer_the_good_records(
) {
    let _serial = support::serial();
    let case = support::case("store-leftovers-records");
    let (record_bytes, stray_bytes) = store_leftover_fixture(&case);
    let probe = case.store("check", &["--leftovers"]);
    assert_eq!(probe.2, 1, "store leftovers rc stderr: {}", text(&probe.1));
    assert_eq!(text(&probe.1), "", "store leftovers stderr");
    assert_eq!(
        text(&probe.0),
        format!(
            "root: records of no declared container: 1 ({record_bytes} bytes)\nroot: stray files under a declared container: 1 ({stray_bytes} bytes)\n"
        ),
        "store leftovers stdout"
    );
    let listed = case.store("list", &["items"]);
    assert_eq!(
        listed.2,
        0,
        "store list stray rc stderr: {}",
        text(&listed.1)
    );
    assert_eq!(text(&listed.1), "", "store list stray stderr");
    assert_eq!(
        text(&listed.0),
        "a | what: a\nb | what: b\nitems/stray.txt.bak: not a record: the record is malformed at line 1\n",
        "store list stray stdout"
    );
    let listed_json = case.store("list", &["items", "--json"]);
    assert_eq!(listed_json.2, 0, "store list json stray rc");
    assert_eq!(
        text(&listed_json.0),
        "{\"container\":\"items\",\"records\":[{\"id\":\"a\",\"address\":\"store#items/a\",\"record\":{\"what\":\"a\"}},{\"id\":\"b\",\"address\":\"store#items/b\",\"record\":{\"what\":\"b\"}}],\"total\":2,\"strays\":[{\"key\":\"items/stray.txt.bak\",\"reason\":\"not a record: the record is malformed at line 1\"}]}\n",
        "store list json stray stdout"
    );
    let checked = case.store("check", &["items"]);
    assert_eq!(
        checked.2,
        1,
        "store check stray rc stderr: {}",
        text(&checked.1)
    );
    assert_eq!(text(&checked.1), "", "store check stray stderr");
    assert_eq!(
        text(&checked.0),
        "items/stray.txt.bak: not a record: the record is malformed at line 1\n",
        "store check stray stdout"
    );
}

#[test]
fn store_check_leftovers_sweep_takes_undeclared_records_and_declared_strays_and_keeps_declarations_traces_and_removals(
) {
    let _serial = support::serial();
    let case = support::case("store-leftovers-sweep");
    let (record_bytes, stray_bytes) = store_leftover_fixture(&case);
    let total = record_bytes + stray_bytes;
    let declaration = read_document(&case.root.join(".contexture/store/containers/items"));
    let decl_record = read_document(&case.root.join(".contexture/store/_decl/items"));
    let removal = read_document(&case.root.join(".contexture/store/_trace/items/a/removed"));
    let dry = case.store("check", &["--leftovers", "--sweep", "--dry-run"]);
    assert_eq!(dry.2, 0, "store sweep dry rc stderr: {}", text(&dry.1));
    assert_eq!(text(&dry.1), "", "store sweep dry stderr");
    assert_eq!(
        text(&dry.0),
        format!(
            "root: records of no declared container: 1 ({record_bytes} bytes)\nroot: stray files under a declared container: 1 ({stray_bytes} bytes)\ndry run: would move 2 items ({total} bytes) and empty 0 folders; nothing written\n"
        ),
        "store sweep dry stdout"
    );
    let swept = case.store("check", &["--leftovers", "--sweep"]);
    assert_eq!(swept.2, 0, "store sweep rc stderr: {}", text(&swept.1));
    assert_eq!(text(&swept.1), "", "store sweep stderr");
    assert_eq!(
        text(&swept.0),
        format!(
            "root: records of no declared container: 1 ({record_bytes} bytes)\nroot: stray files under a declared container: 1 ({stray_bytes} bytes)\nswept: moved 2 items ({total} bytes) into the backup stamped 20260927-000000-4242 and emptied 0 folders\n"
        ),
        "store sweep stdout"
    );
    let backup = case
        .root
        .join(".contexture/backups/sweep-20260927-000000-4242/store/root");
    assert_eq!(
        read_document(&backup.join("ghosts/g1")),
        "title: \"no container\"\n",
        "the undeclared record did not reach the standard backup tree"
    );
    assert_eq!(
        read_document(&backup.join("items/stray.txt.bak")),
        "stray\n",
        "the declared container's stray did not reach the standard backup tree"
    );
    assert!(
        !case.root.join(".contexture/store/ghosts").exists(),
        "the emptied container folder stays"
    );
    assert_eq!(
        read_document(&case.root.join(".contexture/store/containers/items")),
        declaration,
        "the legacy declaration was touched"
    );
    assert_eq!(
        read_document(&case.root.join(".contexture/store/_decl/items")),
        decl_record,
        "the declaration record was touched"
    );
    assert_eq!(
        read_document(&case.root.join(".contexture/store/_trace/items/a/removed")),
        removal,
        "the removal record was touched"
    );
    let again = case.store("check", &["--leftovers"]);
    assert_eq!(
        (again.2, text(&again.0), text(&again.1)),
        (0, String::new(), String::new()),
        "the store is clean after the sweep"
    );
    let again_sweep = case.store("check", &["--leftovers", "--sweep"]);
    assert_eq!(
        (again_sweep.2, text(&again_sweep.0)),
        (
            0,
            "swept: nothing beyond the records; nothing moved\n".to_string()
        )
    );
}

#[test]
fn lane_alias_views_refuse_an_unwritten_report_and_read_the_lane_load_line() {
    let _serial = support::serial();
    let case = support::case("lane-alias-reads");
    record_world_case(&case);
    case.plant_lane_module();
    plant_unit_record(
        &case,
        "garden",
        b"title: \"Garden\"\nobjective: \"Water the garden\"\nstatus: \"active\"\n",
    );
    plant_unit_record(
        &case,
        "garden/scope/wire",
        b"title: \"wire\"\nobjective: \"Wire the sensor\"\nstatus: \"in_hand\"\npart_of: \"unit#garden\"\n",
    );
    plant_unit_record(
        &case,
        "garden/lane/silent-lane",
        b"brief ::\n  goal: Wait for a word\n  report: RESULT :: what it carries\nhanded_from: \"unit#garden/scope/wire\"\n",
    );
    plant_unit_record(
        &case,
        "garden/lane/read-datasheet",
        b"brief ::\n  goal: Read the datasheet\n  report: RESULT :: what it carries\nreport ::\n  RESULT ::\n    3.3 V supply\nhanded_from: \"unit#garden/scope/wire\"\n",
    );
    plant_unit_record(
        &case,
        "garden/lane/read-datasheet/journal/first-read",
        b"what: \"Read page one\"\ndate: \"2026-12-29\"\n_born: \"2026-12-29T08:00:00.000000Z\"\n_changed: \"2026-12-29T08:00:00.000000Z\"\n_change: \"not_said\"\n_version: \"1\"\n",
    );
    plant_unit_record(
        &case,
        "garden/wait/w3",
        b"on: \"lane\"\nfor: \"Never reports\"\nabout: \"unit#garden/scope/wire\"\nstatus: \"open\"\nchild: \"unit#garden/lane/silent-lane\"\n_born: \"2026-12-25T09:10:00.000000Z\"\n",
    );
    let refused_report = "refused: get: lane report unit#garden/lane/silent-lane/report is not written yet; write it (ctx unit lane report garden silent-lane)\n";
    for args in [
        vec!["unit", "get", "unit#garden/lane/silent-lane/report"],
        vec![
            "unit",
            "get",
            "unit#garden/lane/silent-lane/report",
            "--json",
        ],
        vec!["lane", "show", "garden", "silent-lane", "report"],
        vec!["lane", "show", "garden", "silent-lane", "report", "--json"],
        vec!["lane", "report", "garden", "silent-lane"],
        vec!["lane", "report", "garden", "silent-lane", "--json"],
    ] {
        let got = if args.starts_with(&["lane", "report"]) {
            case.lane_report_with_stdin(&args[2..], b"")
        } else {
            case.cli(&args)
        };
        assert_eq!(
            (got.2, text(&got.0), text(&got.1)),
            (1, String::new(), refused_report.to_string()),
            "unwritten report refusal: {args:?}"
        );
    }
    let history = case.cli(&["unit", "history", "unit#garden/lane/silent-lane/report"]);
    assert_eq!(
        (history.2, text(&history.0), text(&history.1)),
        (
            1,
            String::new(),
            "refused: history: lane report unit#garden/lane/silent-lane/report is not written yet; write it (ctx unit lane report garden silent-lane)\n".to_string()
        ),
        "unwritten report history"
    );
    let section_json = case.cli(&[
        "unit",
        "get",
        "unit#garden/lane/read-datasheet/report/RESULT",
        "--json",
    ]);
    assert_eq!(
        (
            section_json.2,
            text(&section_json.0),
            text(&section_json.1)
        ),
        (
            0,
            "{\"address\":\"unit#garden/lane/read-datasheet/report/RESULT\",\"container\":\"lane\",\"name\":\"RESULT\",\"text\":\"3.3 V supply\"}\n".to_string(),
            String::new()
        ),
        "report section json"
    );
    let empty_text = case.cli(&["lane", "show", "garden", "silent-lane", "journal"]);
    assert_eq!(
        (empty_text.2, text(&empty_text.0), text(&empty_text.1)),
        (
            0,
            "unit#garden/lane/silent-lane/journal: no journal entries yet\n".to_string(),
            String::new()
        ),
        "empty journal text"
    );
    let empty_json = case.cli(&["lane", "show", "garden", "silent-lane", "journal", "--json"]);
    assert_eq!(
        (empty_json.2, text(&empty_json.0), text(&empty_json.1)),
        (
            0,
            "{\"address\":\"unit#garden/lane/silent-lane/journal\",\"container\":\"journal\",\"name\":\"silent-lane\",\"entries\":[]}\n".to_string(),
            String::new()
        ),
        "empty journal json"
    );
    let journal_json = case.cli(&[
        "unit",
        "get",
        "unit#garden/lane/read-datasheet/journal",
        "--json",
    ]);
    assert_eq!(
        (journal_json.2, text(&journal_json.0), text(&journal_json.1)),
        (
            0,
            "{\"address\":\"unit#garden/lane/read-datasheet/journal\",\"container\":\"journal\",\"name\":\"read-datasheet\",\"entries\":[{\"address\":\"unit#garden/lane/read-datasheet/journal/first-read\",\"container\":\"journal\",\"name\":\"first-read\",\"what\":\"Read page one\",\"date\":\"2026-12-29\",\"_born\":\"2026-12-29T08:00:00.000000Z\",\"_changed\":\"2026-12-29T08:00:00.000000Z\",\"_change\":\"not_said\",\"_version\":\"1\"}]}\n".to_string(),
            String::new()
        ),
        "journal json"
    );
    let unit_load = case.cli(&["unit", "load", "garden"]);
    assert_eq!(
        unit_load.2,
        0,
        "unit load rc stderr: {}",
        text(&unit_load.1)
    );
    assert!(
        text(&unit_load.0)
            .contains("OPEN WAITS\n  w3 on lane silent-lane, for Never reports (about wire)"),
        "unit load open wait line: {}",
        text(&unit_load.0)
    );
    let lane_load = case.cli(&["unit", "load", "garden", "--lane=silent-lane"]);
    assert_eq!(
        lane_load.2,
        0,
        "lane load rc stderr: {}",
        text(&lane_load.1)
    );
    assert!(
        text(&lane_load.0)
            .contains("HANDED FROM wire: Wire the sensor\nOPEN WAITS\n  w3 on lane silent-lane, for Never reports (about wire)"),
        "lane load open wait line: {}",
        text(&lane_load.0)
    );
    for (args, needle) in [
        (vec!["unit", "help", "load"], "on lane <lane>"),
        (
            vec!["unit", "help", "load"],
            "the open waits whose child is that lane under OPEN WAITS after HANDED FROM",
        ),
        (
            vec!["unit", "help", "get"],
            "a lane's report that was never written refuses rc 1",
        ),
        (
            vec!["unit", "help", "get"],
            "a lane's journal with no entry answers its address and no journal entries yet",
        ),
        (
            vec!["unit", "help", "lane"],
            "a report never written refuses rc 1",
        ),
        (
            vec!["unit", "help", "lane"],
            "a journal with no entry answers <address>: no journal entries yet",
        ),
    ] {
        let help = case.cli(&args);
        assert_eq!(help.2, 0, "help rc: {args:?}");
        assert!(
            text(&help.0).contains(needle),
            "help {args:?} missing {needle:?}: {}",
            text(&help.0)
        );
    }
}

#[test]
fn unit_history_of_a_store_declaration_reads_decl_and_its_traces() {
    let _serial = support::serial();
    let decl_old = "module: \"store\"\nparent: \"\"\nname: \"memo\"\ndescription: \"Short memos\"\nminting: \"given\"\nfields: \"title: required line\"\nremove: \"never\"\n_born: \"2026-12-20T09:00:00.000001Z\"\n_changed: \"2026-12-20T09:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n";
    let decl_new = "module: \"store\"\nparent: \"\"\nname: \"memo\"\ndescription: \"Short memos, better\"\nminting: \"given\"\nfields: \"title: required line\"\nremove: \"never\"\n_born: \"2026-12-20T09:00:00.000001Z\"\n_changed: \"2026-12-29T12:53:00.000000Z\"\n_change: \"not_said\"\n_version: \"2\"\n";
    let case = support::case("history-store-decl");
    write_under(&case, ".contexture/store/_decl/memo", decl_new.as_bytes());
    let trace =
        ctx_core::record_write::trace::build_trace(&ctx_core::record_write::trace::TraceSpec {
            module: b"store",
            record_name: b"_decl/memo",
            version: 1,
            at: b"2026-12-29T12:53:00.000000Z",
            change: ctx_core::record_write::mechanical::Change::NotSaid,
            why: None,
            part: None,
            caller: None,
            unit: None,
            scope: None,
            old_bytes: decl_old.as_bytes(),
        });
    write_under(&case, ".contexture/store/_trace/_decl/memo/1", &trace);
    let got = case.cli(&["unit", "history", "store#containers/memo"]);
    assert_eq!(
        (got.2, text(&got.0), text(&got.1)),
        (
            0,
            "history of store#containers/memo\n  2026-12-29 12:53 UTC part description, not said; before: Short memos\n".to_string(),
            String::new(),
        ),
        "declaration history with a trace"
    );
    let untraced = support::case("history-store-decl-empty");
    write_under(
        &untraced,
        ".contexture/store/_decl/memo",
        decl_new.as_bytes(),
    );
    let got = untraced.cli(&["unit", "history", "store#containers/memo"]);
    assert_eq!(
        (got.2, text(&got.0), text(&got.1)),
        (
            0,
            "history of store#containers/memo\n  no traces\n".to_string(),
            String::new(),
        ),
        "declaration history with no traces"
    );
}

#[test]
fn help_of_history_get_refers_events_and_load_carries_the_round_five_lines() {
    let _serial = support::serial();
    let case = support::case("help-round-five-reads");
    for (verb, needles) in [
        (
            "history",
            vec![
                "every time marked UTC",
                "never another part's text",
                "a store record's lines name each changed field and refs",
                "a store declaration answers its field lines or no traces",
                "a lane's brief, report, and report section show that part alone",
            ],
        ),
        (
            "get",
            vec!["a reopened active unit omits outcome while it is active"],
        ),
        ("refers", vec!["closed units were left out (add --all)"]),
        (
            "events",
            vec!["every time marked UTC", "a scope reopened reads reopened"],
        ),
        ("load", vec!["every time the load prints marked UTC"]),
    ] {
        let help = case.cli(&["unit", "help", verb]);
        assert_eq!(help.2, 0, "{verb} help rc");
        assert_eq!(text(&help.1), "", "{verb} help stderr");
        for needle in needles {
            assert!(
                text(&help.0).contains(needle),
                "{verb} help missing {needle:?}: {}",
                text(&help.0)
            );
        }
    }
}

fn t9_record_case(label: &str) -> support::Case {
    let case = support::case(label);
    case.use_noop_hooks();
    let now = b"2026-12-25T08:00:00.000000Z";
    for d in ctx_core::unit_records::declarations::unit_declarations(now) {
        let key = d.key().expect("declaration key");
        let mut path = case.root.join(".contexture/units");
        for seg in String::from_utf8_lossy(&key).split('/') {
            path = path.join(seg);
        }
        let file = std::path::PathBuf::from(format!("{}.md", path.display()));
        if let Some(parent) = file.parent() {
            std::fs::create_dir_all(parent).expect("declaration folder");
        }
        std::fs::write(&file, d.emit()).expect("declaration record");
    }
    case.write(
        ".contexture/rhythms/probe.md",
        b"name: \"probe\"\nuse_when: \"the suite needs an index line\"\nactivation: \"propose\"\nsteps ::\n  1. OPEN: the workspace probe gate\n  2. CLOSE: the workspace probe close gate\nstatus: \"in_use\"\n_born: \"2026-12-25T08:00:00.000000Z\"\n_changed: \"2026-12-25T08:00:00.000000Z\"\n_change: \"not_said\"\n_version: \"1\"\n",
    );
    case.plant_rhythm_module();
    case.plant_lane_module();
    case
}

fn t9_walk(base: &std::path::Path, dir: &std::path::Path, out: &mut Vec<(String, Vec<u8>)>) {
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                t9_walk(base, &p, out);
            } else if p.is_file() {
                let rel = p
                    .strip_prefix(base)
                    .unwrap_or(&p)
                    .to_string_lossy()
                    .into_owned();
                out.push((rel, std::fs::read(&p).unwrap_or_default()));
            }
        }
    }
}

fn t9_units(case: &support::Case) -> Vec<(String, Vec<u8>)> {
    let root = case.root.join(".contexture/units");
    let mut out = Vec::new();
    t9_walk(&root, &root, &mut out);
    out.sort();
    out
}

fn t9_record(case: &support::Case, key: &str) -> String {
    std::fs::read_to_string(
        case.root
            .join(".contexture/units")
            .join(format!("{key}.md")),
    )
    .unwrap_or_default()
}

fn t9_ok(case: &support::Case, label: &str, words: &[&str], needle: &str) -> Vec<u8> {
    let got = case.cli(words);
    assert_eq!(
        got.2,
        0,
        "{label} rc, stdout: {} stderr: {}",
        text(&got.0),
        text(&got.1)
    );
    assert_eq!(text(&got.1), "", "{label} stderr");
    assert!(
        text(&got.0).contains(needle),
        "{label} stdout missing {needle:?}: {}",
        text(&got.0)
    );
    got.0
}

fn t9_unchanged_refusal(case: &support::Case, label: &str, words: &[&str], needle: &str) {
    let before = t9_units(case);
    let got = case.cli(words);
    assert_eq!(
        got.2,
        1,
        "{label} rc, stdout: {} stderr: {}",
        text(&got.0),
        text(&got.1)
    );
    assert!(
        got.0.is_empty(),
        "{label} stdout on a refusal: {}",
        text(&got.0)
    );
    assert!(
        text(&got.1).contains(needle),
        "{label} stderr missing {needle:?}: {}",
        text(&got.1)
    );
    assert_eq!(before, t9_units(case), "{label} changed the state");
}

#[test]
fn alias_walk_of_unit_aliases_refuses_untaken_flags_and_gone_verbs_answer_gone() {
    let _serial = support::serial();
    let case = t9_record_case("t9-unit-alias");
    assert_eq!(
        case.cli(&["unit", "begin", "upt", "--objective=Unit T"]).2,
        0
    );
    assert_eq!(
        case.cli(&["unit", "begin", "other", "--objective=Other unit"])
            .2,
        0
    );

    for (arg, flag) in [
        ("--objective=alias born", "--objective"),
        ("--note=first", "--note"),
        ("--part-of=none", "--part-of"),
        ("--rhythm=probe 1 OPEN", "--rhythm"),
    ] {
        let before = t9_units(&case);
        let got = case.cli(&["unit", "bootstrap", "u4", arg]);
        let want = format!(
            "refused: bootstrap: {flag} is not a flag of the alias; write the objective by place: ctx unit bootstrap <slug> \"<objective>\" [<repos>]\n"
        );
        failed("bootstrap positional flag", got, &want, 1);
        assert_eq!(
            before,
            t9_units(&case),
            "bootstrap refusal changed state for {arg}"
        );
    }
    t9_ok(
        &case,
        "bootstrap by place",
        &["unit", "bootstrap", "born", "An objective", "repo-a,repo-b"],
        "begun unit born: An objective",
    );
    let born = t9_record(&case, "born");
    assert!(born.contains("objective: \"An objective\"\n"), "{born}");
    assert!(
        born.contains("repos: \"repo-a\"\nrepos: \"repo-b\"\n"),
        "{born}"
    );
    for (arg, flag) in [
        ("--part=objective", "--part"),
        ("--replace=x", "--replace"),
        ("--with=y", "--with"),
        ("--add=z", "--add"),
        ("--set=w", "--set"),
        ("--changed=c", "--changed"),
        ("--wrong=w", "--wrong"),
        ("--rhythm=probe 1 OPEN", "--rhythm"),
    ] {
        let before = t9_units(&case);
        let got = case.cli(&["unit", "objective", "upt", arg]);
        let want = format!(
            "refused: objective: {flag} is not a flag of the alias; write the objective by place: ctx unit objective <unit> \"<objective>\"\n"
        );
        failed("objective positional flag", got, &want, 1);
        assert_eq!(
            before,
            t9_units(&case),
            "objective refusal changed state for {arg}"
        );
    }
    t9_ok(
        &case,
        "objective by place",
        &["unit", "objective", "upt", "New objective"],
        "updated unit#upt, part objective: not said",
    );
    assert!(t9_record(&case, "upt").contains("objective: \"New objective\"\n"));
    for (arg, flag) in [
        ("--part=ref_units", "--part"),
        ("--replace=x", "--replace"),
        ("--with=y", "--with"),
        ("--add=z", "--add"),
        ("--set=other", "--set"),
        ("--changed=c", "--changed"),
        ("--wrong=w", "--wrong"),
        ("--rhythm=probe 1 OPEN", "--rhythm"),
    ] {
        let before = t9_units(&case);
        let got = case.cli(&["unit", "refs", "upt", arg]);
        let want = format!(
            "refused: refs: {flag} is not a flag of the alias; name units by place: ctx unit refs <unit> [<unit> ...]\n"
        );
        failed("refs positional flag", got, &want, 1);
        assert_eq!(
            before,
            t9_units(&case),
            "refs refusal changed state for {arg}"
        );
    }
    t9_ok(
        &case,
        "refs by place",
        &["unit", "refs", "upt", "other"],
        "now: unit#other",
    );
    assert!(t9_record(&case, "upt").contains("ref_units: \"unit#other\"\n"));
    for arg in ["--json", "--lane=l1", "--bogus=x"] {
        let flag = arg.split('=').next().unwrap_or(arg);
        t9_unchanged_refusal(&case, "board flag", &["unit", "board", "upt", arg], flag);
    }
    t9_ok(&case, "board", &["unit", "board", "upt"], "New objective");
    t9_ok(
        &case,
        "refs-to --all",
        &["unit", "refs-to", "unit#other", "--all"],
        "what refers",
    );
    let rj = case.cli(&["unit", "refs-to", "unit#other", "--json"]);
    assert_eq!(rj.2, 0, "refs-to json rc stderr: {}", text(&rj.1));
    assert!(!rj.0.is_empty(), "refs-to json empty");
    t9_unchanged_refusal(
        &case,
        "refs-to flag",
        &["unit", "refs-to", "unit#other", "--bogus=x"],
        "--bogus",
    );

    for arg in [
        "--said-by=human",
        "--about=none",
        "--puts-right=unit#upt/note/n1",
        "--thread=the human",
        "--closes=n1 (done: closed)",
        "--supersedes=n1 (done: replaced)",
        "--knowledge",
    ] {
        let flag = arg.split('=').next().unwrap_or(arg);
        t9_unchanged_refusal(
            &case,
            "record untaken flag",
            &["unit", "record", "upt", "--what=a note", arg],
            flag,
        );
    }
    let rec = t9_ok(
        &case,
        "record pass-through",
        &[
            "unit",
            "record",
            "upt",
            "--what=a note",
            "--ref=file#.contexture/config",
            "--rhythm=probe 1 OPEN",
            "--thread=none",
            "--group=g",
            "--slug=s",
        ],
        "accepted and not carried: --thread=none, --group, --slug",
    );
    assert!(
        text(&rec).contains("noted n1, about no scope\n"),
        "{}",
        text(&rec)
    );
    assert!(text(&rec).contains("next gate: 2 CLOSE: the workspace probe close gate\n"));
    let note = t9_record(&case, "upt/note/n1");
    assert!(note.contains("text: \"a note\"\n"), "{note}");
    assert!(
        note.contains("ref: \"file#.contexture/config\"\n"),
        "{note}"
    );

    let stamp_line = |u: &str| {
        format!(
            "ctx unit stamp is gone: the stamp is the --rhythm flag on an act that writes into the unit, and ctx rhythm current {u} names where it stands; carry on (ctx rhythm current {u})\n"
        )
    };
    let audit_line = |u: &str| {
        format!(
            "ctx unit audit is gone: checks live at the command that can put a thing right, and the unit audit is no more; carry on (ctx unit check {u})\n"
        )
    };
    let refresh_line = |u: &str| {
        format!(
            "ctx unit refresh is gone: no refresh sweep; a conclusion's answer is the last look and the plan is tidied before a context ends; carry on (ctx unit load {u})\n"
        )
    };
    for (args, want) in [
        (vec!["unit", "stamp"], stamp_line("<unit>")),
        (
            vec!["unit", "stamp", "u1", "authoring 1 X"],
            stamp_line("u1"),
        ),
        (vec!["unit", "stamp", "--bogus"], stamp_line("<unit>")),
        (vec!["unit", "audit"], audit_line("<unit>")),
        (
            vec!["unit", "audit", "a1", "extra", "--json"],
            audit_line("a1"),
        ),
        (vec!["unit", "audit", "--bogus=x"], audit_line("<unit>")),
        (vec!["unit", "refresh"], refresh_line("<unit>")),
        (
            vec!["unit", "refresh", "r1", "now", "--x"],
            refresh_line("r1"),
        ),
        (vec!["unit", "refresh", "--bogus"], refresh_line("<unit>")),
    ] {
        let before = t9_units(&case);
        let got = case.cli(&args);
        ok(&format!("gone verb {args:?}"), got, &want);
        assert_eq!(before, t9_units(&case), "gone verb {args:?} wrote state");
    }
    let retired = b"refused: transfer is retired; write it in the right unit first (ctx unit note add, ctx unit scope begin, ctx unit wait on, ctx unit finding settle), then let go, withdraw, or drop the thing in the wrong unit (ctx unit note let-go, ctx unit wait let-go, ctx unit finding withdraw, ctx unit scope drop); two writes, each its own command\n";
    for args in [
        vec!["unit", "transfer"],
        vec!["unit", "transfer", "a", "b", "--task=x"],
        vec!["unit", "transfer", "--bogus"],
    ] {
        let before = t9_units(&case);
        let got = case.cli(&args);
        assert_eq!(got.2, 1, "transfer {args:?} rc");
        assert!(got.0.is_empty(), "transfer {args:?} stdout");
        assert_eq!(got.1, retired.to_vec(), "transfer {args:?} stderr");
        assert_eq!(before, t9_units(&case), "transfer {args:?} wrote state");
    }
    let dump = t9_units(&case);
    let all_stored: String = dump
        .iter()
        .map(|(_, b)| String::from_utf8_lossy(b).into_owned())
        .collect();
    for text_flag in [
        "--objective=alias born",
        "--plan=",
        "--lane=",
        "--bogus",
        "--said-by=",
        "--about=",
        "--puts-right=",
        "--thread=",
        "--closes=",
        "--supersedes=",
    ] {
        assert!(
            !all_stored.contains(text_flag),
            "stored state holds flag text {text_flag}"
        );
    }
}

#[test]
fn alias_walk_of_task_and_finding_aliases_takes_and_refuses_each_flag_by_name() {
    let _serial = support::serial();
    let case = t9_record_case("t9-task-finding-alias");
    assert_eq!(
        case.cli(&["unit", "begin", "upt", "--objective=Unit T"]).2,
        0
    );
    assert_eq!(
        case.cli(&["unit", "begin", "other", "--objective=Other unit"])
            .2,
        0
    );
    assert_eq!(
        case.cli(&[
            "unit",
            "scope",
            "begin",
            "upt",
            "s1",
            "--objective=Objective one"
        ])
        .2,
        0
    );
    assert_eq!(
        case.cli(&[
            "unit",
            "scope",
            "begin",
            "upt",
            "s2",
            "--objective=Objective two",
            "--later",
            "--part-of=none"
        ])
        .2,
        0
    );
    assert_eq!(
        case.cli(&[
            "unit",
            "scope",
            "begin",
            "upt",
            "s3",
            "--objective=Objective three",
            "--later",
            "--part-of=none"
        ])
        .2,
        0
    );
    assert_eq!(
        case.cli(&[
            "unit",
            "finding",
            "settle",
            "upt",
            "F1",
            "--statement=First fact",
            "--reason=because"
        ])
        .2,
        0
    );

    for (arg, flag) in [
        ("--plan=secret-plan", "--plan"),
        ("--later", "--later"),
        ("--part-of=none", "--part-of"),
        ("--ref=file#.contexture/config", "--ref"),
        ("--rhythm=probe 1 OPEN", "--rhythm"),
    ] {
        t9_unchanged_refusal(
            &case,
            "task add untaken flag",
            &[
                "unit",
                "task",
                "add",
                "upt",
                "ta-untaken",
                "--objective=Obj",
                arg,
            ],
            flag,
        );
    }
    assert!(
        !std::path::Path::new(&format!(
            "{}/.contexture/units/upt/scope/ta-untaken.md",
            case.root.display()
        ))
        .exists(),
        "task add refusal created a scope"
    );
    t9_ok(
        &case,
        "task add taken flags",
        &[
            "unit",
            "task",
            "add",
            "upt",
            "ta-1",
            "--objective=Obj",
            "--criteria=Crit",
            "--desc=Desc",
            "--details=Det",
            "--refs=file#.contexture/config",
        ],
        "begun scope ta-1, in hand: Obj",
    );
    let ta = t9_record(&case, "upt/scope/ta-1");
    for needle in [
        "objective: \"Obj\"\n",
        "criteria: \"Crit\"\n",
        "description: \"Desc\"\n",
        "details: \"Det\"\n",
        "ref: \"file#.contexture/config\"\n",
    ] {
        assert!(
            ta.contains(needle),
            "task add stored missing {needle:?}: {ta}"
        );
    }
    assert_eq!(
        case.cli(&[
            "unit",
            "scope",
            "update",
            "upt",
            "ta-1",
            "--part=part_of",
            "--set=none",
            "--changed=not part of s1"
        ])
        .2,
        0,
        "detach ta-1 from s1"
    );
    for (arg, flag) in [
        ("--part=objective", "--part"),
        ("--replace=Obj", "--replace"),
        ("--with=New", "--with"),
        ("--add=x", "--add"),
        ("--set=y", "--set"),
        ("--changed=c", "--changed"),
        ("--wrong=w", "--wrong"),
        ("--line=1", "--line"),
        ("--rhythm=probe 1 OPEN", "--rhythm"),
    ] {
        t9_unchanged_refusal(
            &case,
            "task update untaken flag",
            &["unit", "task", "update", "upt", "ta-1", arg],
            flag,
        );
    }
    t9_ok(
        &case,
        "task update taken flags",
        &[
            "unit",
            "task",
            "update",
            "upt",
            "ta-1",
            "--objective=Obj2",
            "--desc=Desc2",
            "--criteria=Crit2",
            "--details=Det2",
            "--refs=file#.contexture/config",
        ],
        "updated unit#upt/scope/ta-1, part objective: not said",
    );
    let ta = t9_record(&case, "upt/scope/ta-1");
    for needle in [
        "objective: \"Obj2\"\n",
        "criteria: \"Crit2\"\n",
        "description: \"Desc2\"\n",
        "details: \"Det2\"\n",
    ] {
        assert!(
            ta.contains(needle),
            "task update stored missing {needle:?}: {ta}"
        );
    }
    t9_unchanged_refusal(
        &case,
        "task start untaken flag",
        &[
            "unit",
            "task",
            "start",
            "upt",
            "s2",
            "--rhythm=probe 1 OPEN",
        ],
        "--rhythm",
    );
    let started = case.cli(&["unit", "task", "start", "upt", "s2", "--json"]);
    assert_eq!(started.2, 0, "task start json rc: {}", text(&started.1));
    assert!(text(&started.0).starts_with('{'), "{}", text(&started.0));
    assert!(t9_record(&case, "upt/scope/s2").contains("status: \"in_hand\"\n"));
    for (arg, flag) in [
        ("--outcome=secret-outcome", "--outcome"),
        ("--met=secret-met", "--met"),
        ("--digests=secret-digests", "--digests"),
        ("--rhythm=probe 1 OPEN", "--rhythm"),
    ] {
        t9_unchanged_refusal(
            &case,
            "task complete untaken flag",
            &[
                "unit",
                "task",
                "complete",
                "upt",
                "s1",
                "--evidence=done",
                arg,
            ],
            flag,
        );
    }
    t9_ok(
        &case,
        "task complete taken flag",
        &[
            "unit",
            "task",
            "complete",
            "upt",
            "s1",
            "--evidence=the evidence",
        ],
        "concluded s1",
    );
    let s1 = t9_record(&case, "upt/scope/s1");
    assert!(s1.contains("status: \"concluded\"\n"), "{s1}");
    assert!(s1.contains("outcome: \"the evidence\"\n"), "{s1}");
    for (arg, flag) in [
        ("--changed=secret-changed", "--changed"),
        ("--wrong=secret-wrong", "--wrong"),
        ("--rhythm=probe 1 OPEN", "--rhythm"),
    ] {
        t9_unchanged_refusal(
            &case,
            "task reopen untaken flag",
            &["unit", "task", "reopen", "upt", "s2", arg],
            flag,
        );
    }
    t9_ok(
        &case,
        "task reopen parks in hand",
        &["unit", "task", "reopen", "upt", "s2"],
        "parked s2",
    );
    assert!(t9_record(&case, "upt/scope/s2").contains("status: \"waiting\"\n"));
    t9_ok(
        &case,
        "task reopen reopens concluded",
        &["unit", "task", "reopen", "upt", "s1"],
        "reopened s1",
    );
    assert!(t9_record(&case, "upt/scope/s1").contains("status: \"waiting\"\n"));
    t9_unchanged_refusal(
        &case,
        "task drop untaken why",
        &["unit", "task", "drop", "upt", "s3", "--why=secret-why"],
        "--why",
    );
    t9_unchanged_refusal(
        &case,
        "task drop untaken rhythm",
        &["unit", "task", "drop", "upt", "s3", "--rhythm=probe 1 OPEN"],
        "--rhythm",
    );
    t9_ok(
        &case,
        "task drop taken reason",
        &[
            "unit",
            "task",
            "drop",
            "upt",
            "s3",
            "--reason=no longer needed",
        ],
        "dropped scope s3",
    );
    let s3 = t9_record(&case, "upt/scope/s3");
    assert!(s3.contains("status: \"dropped\"\n"), "{s3}");
    assert!(s3.contains("dropped_why: \"no longer needed\"\n"), "{s3}");
    t9_unchanged_refusal(
        &case,
        "task list untaken lane",
        &["unit", "task", "list", "upt", "--lane=l1"],
        "--lane",
    );
    let listed = case.cli(&["unit", "task", "list", "upt", "--status=all", "--json"]);
    assert_eq!(listed.2, 0, "task list json rc: {}", text(&listed.1));
    assert!(
        text(&listed.0).contains("\"scopes\""),
        "{}",
        text(&listed.0)
    );
    t9_unchanged_refusal(
        &case,
        "task show untaken flag",
        &["unit", "task", "show", "upt", "ta-1", "--bogus=x"],
        "--bogus",
    );
    let shown = case.cli(&["unit", "task", "show", "upt", "ta-1", "--json"]);
    assert_eq!(shown.2, 0, "task show json rc: {}", text(&shown.1));
    assert!(text(&shown.0).starts_with('{'), "{}", text(&shown.0));

    for (arg, flag) in [
        ("--reason=secret-reason", "--reason"),
        ("--digests=secret-digests", "--digests"),
        ("--ruled-out=secret-ruled", "--ruled-out"),
        ("--details=secret-details", "--details"),
        ("--said-by=human", "--said-by"),
        ("--in=s1", "--in"),
    ] {
        t9_unchanged_refusal(
            &case,
            "finding add untaken flag",
            &[
                "unit",
                "finding",
                "add",
                "upt",
                "F_ADD",
                "--summary=Statement",
                arg,
            ],
            flag,
        );
    }
    let added = case.cli(&[
        "unit",
        "finding",
        "add",
        "upt",
        "F2",
        "--summary=Second fact",
        "--ref=unit#upt/scope/s2",
        "--rhythm=probe 1 OPEN",
        "--json",
    ]);
    assert_eq!(added.2, 0, "finding add json rc: {}", text(&added.1));
    assert!(text(&added.0).starts_with('{'), "{}", text(&added.0));
    let f2 = t9_record(&case, "upt/finding/F2");
    assert!(f2.contains("statement: \"Second fact\"\n"), "{f2}");
    assert!(f2.contains("ref: \"unit#upt/scope/s2\"\n"), "{f2}");
    assert!(
        t9_record(&case, "upt").contains("rhythm_stamp ::\n  name: \"probe\"\n"),
        "finding add did not stamp"
    );
    let fshow = case.cli(&["unit", "finding", "show", "upt", "F2", "--json"]);
    assert_eq!(fshow.2, 0, "finding show json rc: {}", text(&fshow.1));
    assert!(text(&fshow.0).starts_with('{'), "{}", text(&fshow.0));
    t9_unchanged_refusal(
        &case,
        "finding show untaken flag",
        &["unit", "finding", "show", "upt", "F2", "--bogus=x"],
        "--bogus",
    );
    t9_unchanged_refusal(
        &case,
        "finding show positional flag",
        &["unit", "finding", "show", "upt", "--json"],
        "--json",
    );
    t9_ok(
        &case,
        "finding update old flags",
        &[
            "unit",
            "finding",
            "update",
            "upt",
            "F2",
            "--summary=Second fact two",
            "--ref=unit#upt/scope/s2",
            "--rhythm=probe 1 OPEN",
        ],
        "part statement: not said",
    );
    assert!(t9_record(&case, "upt/finding/F2").contains("statement: \"Second fact two\"\n"));
    t9_ok(
        &case,
        "finding update new flags",
        &[
            "unit",
            "finding",
            "update",
            "upt",
            "F2",
            "--part=reason",
            "--set=reason set by test",
            "--changed=reason known",
        ],
        "part reason: changed: reason known",
    );
    assert!(t9_record(&case, "upt/finding/F2").contains("reason: \"reason set by test\"\n"));
    t9_unchanged_refusal(
        &case,
        "finding update untaken flag",
        &["unit", "finding", "update", "upt", "F2", "--bogus=x"],
        "--bogus",
    );
    for (arg, flag) in [
        ("--reason=secret-reason", "--reason"),
        ("--digests=secret-digests", "--digests"),
        ("--ruled-out=secret-ruled", "--ruled-out"),
        ("--details=secret-details", "--details"),
        ("--said-by=human", "--said-by"),
        ("--in=s1", "--in"),
    ] {
        t9_unchanged_refusal(
            &case,
            "finding supersede untaken flag",
            &[
                "unit",
                "finding",
                "supersede",
                "upt",
                "F2",
                "F3",
                "--summary=Replacement",
                arg,
            ],
            flag,
        );
    }
    let superseded = case.cli(&[
        "unit",
        "finding",
        "supersede",
        "upt",
        "F2",
        "F3",
        "--summary=Replacement",
        "--ref=unit#upt/scope/s1",
        "--rhythm=probe 1 OPEN",
        "--json",
    ]);
    assert_eq!(
        superseded.2,
        0,
        "finding supersede json rc: {}",
        text(&superseded.1)
    );
    assert!(
        text(&superseded.0).starts_with('{'),
        "{}",
        text(&superseded.0)
    );
    let f3 = t9_record(&case, "upt/finding/F3");
    assert!(f3.contains("statement: \"Replacement\"\n"), "{f3}");
    assert!(t9_record(&case, "upt/finding/F2").contains("status: \"replaced\"\n"));
    t9_unchanged_refusal(
        &case,
        "finding drop untaken why",
        &["unit", "finding", "drop", "upt", "F3", "--why=secret-why"],
        "--why",
    );
    t9_ok(
        &case,
        "finding drop taken json",
        &["unit", "finding", "drop", "upt", "F3", "--json"],
        "\"name\":\"F3\"",
    );
    let f3 = t9_record(&case, "upt/finding/F3");
    assert!(f3.contains("status: \"withdrawn\"\n"), "{f3}");
    t9_unchanged_refusal(
        &case,
        "finding list untaken lane",
        &["unit", "finding", "list", "upt", "--lane=l1"],
        "--lane",
    );
    let flist = case.cli(&["unit", "finding", "list", "upt", "--active-only", "--json"]);
    assert_eq!(flist.2, 0, "finding list json rc: {}", text(&flist.1));
    assert!(
        text(&flist.0).contains("\"findings\""),
        "{}",
        text(&flist.0)
    );
    let dump = t9_units(&case);
    let all_stored: String = dump
        .iter()
        .map(|(_, b)| String::from_utf8_lossy(b).into_owned())
        .collect();
    for text_flag in [
        "--plan=",
        "--outcome=",
        "--met=",
        "--lane=",
        "--reason=",
        "--ruled-out=",
        "--details=",
        "--why=",
        "--changed=",
        "--wrong=",
        "--part=",
        "--bogus",
    ] {
        assert!(
            !all_stored.contains(text_flag),
            "stored state holds flag text {text_flag}"
        );
    }
}

#[test]
fn alias_walk_of_entry_and_lane_aliases_takes_and_refuses_each_flag_by_name() {
    let _serial = support::serial();
    let case = t9_record_case("t9-entry-lane-alias");
    assert_eq!(
        case.cli(&["unit", "begin", "upt", "--objective=Unit T"]).2,
        0
    );
    assert_eq!(
        case.cli(&["unit", "scope", "begin", "upt", "s", "--objective=Scope S"])
            .2,
        0
    );
    case.write(
        ".contexture/units/upt/entry/2026-10-02-boot-a1.md",
        b"what: \"Boot at A1: unit begun\"\ndate: \"2026-10-02\"\nperiod: \"A1\"\ngroup: \"boot\"\nknowledge: \"false\"\nstatus: \"in_front\"\n_born: \"2026-12-25T08:00:00.000000Z\"\n_changed: \"2026-12-25T08:00:00.000000Z\"\n_change: \"not_said\"\n_version: \"1\"\n",
    );

    let eshow_json = case.cli(&[
        "unit",
        "entry",
        "show",
        "upt",
        "2026-10-02-boot-a1",
        "--json",
    ]);
    assert_eq!(
        eshow_json.2,
        0,
        "entry show json rc: {}",
        text(&eshow_json.1)
    );
    assert!(
        text(&eshow_json.0).starts_with('{'),
        "{}",
        text(&eshow_json.0)
    );
    t9_ok(
        &case,
        "entry show text",
        &["unit", "entry", "show", "upt", "2026-10-02-boot-a1"],
        "Boot at A1: unit begun",
    );
    t9_unchanged_refusal(
        &case,
        "entry show untaken flag",
        &[
            "unit",
            "entry",
            "show",
            "upt",
            "2026-10-02-boot-a1",
            "--bogus=x",
        ],
        "--bogus",
    );
    t9_unchanged_refusal(
        &case,
        "entry show positional flag",
        &["unit", "entry", "show", "upt", "--json"],
        "--json",
    );
    let closure = case.cli(&[
        "unit",
        "entry",
        "closure",
        "upt",
        "2026-10-02-boot-a1",
        "--json",
    ]);
    assert_eq!(closure.2, 0, "entry closure json rc: {}", text(&closure.1));
    assert!(text(&closure.0).starts_with('{'), "{}", text(&closure.0));
    t9_unchanged_refusal(
        &case,
        "entry closure untaken flag",
        &[
            "unit",
            "entry",
            "closure",
            "upt",
            "2026-10-02-boot-a1",
            "--bogus=x",
        ],
        "--bogus",
    );
    t9_unchanged_refusal(
        &case,
        "entry list untaken lane",
        &["unit", "entry", "list", "upt", "--lane=l1"],
        "--lane",
    );
    let elist = case.cli(&[
        "unit",
        "entry",
        "list",
        "upt",
        "--anchor=A1",
        "--group=boot",
        "--json",
    ]);
    assert_eq!(elist.2, 0, "entry list json rc: {}", text(&elist.1));
    assert!(text(&elist.0).contains("\"entries\""), "{}", text(&elist.0));
    assert!(
        text(&elist.0).contains("2026-10-02-boot-a1"),
        "{}",
        text(&elist.0)
    );

    t9_unchanged_refusal(
        &case,
        "lane create unknown flag",
        &[
            "lane",
            "create",
            "upt",
            "l1b",
            "--goal=G",
            "--branch=B",
            "--writes=W",
            "--scope=One step",
            "--report=R :: text",
            "--part-of=unit#upt/scope/s",
            "--bogus=x",
        ],
        "--bogus",
    );
    let created = case.cli(&[
        "lane",
        "create",
        "upt",
        "l1",
        "--goal=Goal of lane",
        "--branch=Branch of lane",
        "--writes=Writes of lane",
        "--scope=One step; done when done",
        "--report=R :: text",
        "--part-of=unit#upt/scope/s",
        "--ref=file#.contexture/config",
        "--task=unit#upt/scope/s",
        "--decision=unit#upt/entry/2026-10-02-boot-a1",
        "--rhythm=probe 1 OPEN",
        "--fact=A fact",
        "--substrate=The substrate",
    ]);
    assert_eq!(created.2, 0, "lane create rc: {}", text(&created.1));
    assert_eq!(text(&created.1), "", "lane create stderr");
    assert!(
        text(&created.0).contains("You are a dispatched subagent working lane l1 of unit upt."),
        "{}",
        text(&created.0)
    );
    let lane = t9_record(&case, "upt/lane/l1");
    assert!(lane.contains("goal: Goal of lane\n"), "{lane}");
    assert!(
        lane.contains("handed_from: \"unit#upt/scope/s\"\n"),
        "{lane}"
    );
    t9_unchanged_refusal(
        &case,
        "lane record unknown flag",
        &[
            "lane",
            "record",
            "upt",
            "l1",
            "--what=entry one",
            "--bogus=y",
        ],
        "--bogus",
    );
    let lrec = case.cli(&[
        "lane",
        "record",
        "upt",
        "l1",
        "--what=entry one",
        "--slug=e1",
        "--thread=none",
        "--ref=file#.contexture/config",
        "--json",
    ]);
    assert_eq!(lrec.2, 0, "lane record json rc: {}", text(&lrec.1));
    assert!(text(&lrec.0).starts_with('{'), "{}", text(&lrec.0));
    let entry = t9_record(&case, "upt/lane/l1/journal/e1");
    assert!(entry.contains("what: \"entry one\"\n"), "{entry}");
    assert!(
        entry.contains("ref: \"file#.contexture/config\"\n"),
        "{entry}"
    );
    t9_unchanged_refusal(
        &case,
        "lane report unknown flag",
        &["lane", "report", "upt", "l1", "--bogus=x"],
        "--bogus",
    );
    let written = case.cli(&[
        "lane",
        "report",
        "upt",
        "l1",
        "--body=R :: wrote the report\nLEFT_ON_DISK :: none",
    ]);
    assert_eq!(written.2, 0, "lane report write rc: {}", text(&written.1));
    assert!(
        t9_record(&case, "upt/lane/l1").contains("report ::"),
        "{}",
        t9_record(&case, "upt/lane/l1")
    );
    let lview = case.lane_report_with_stdin(&["upt", "l1", "--json"], b"");
    assert_eq!(lview.2, 0, "lane report view rc: {}", text(&lview.1));
    assert!(text(&lview.0).starts_with('{'), "{}", text(&lview.0));
    t9_ok(
        &case,
        "lane show text",
        &["lane", "show", "upt", "l1", "recipe"],
        "Goal of lane",
    );
    let lshow = case.cli(&["lane", "show", "upt", "l1", "--json"]);
    assert_eq!(lshow.2, 0, "lane show json rc: {}", text(&lshow.1));
    assert!(text(&lshow.0).starts_with('{'), "{}", text(&lshow.0));
    t9_unchanged_refusal(
        &case,
        "lane show untaken flag",
        &["lane", "show", "upt", "l1", "--bogus=x"],
        "--bogus",
    );
    let dump = t9_units(&case);
    let all_stored: String = dump
        .iter()
        .map(|(_, b)| String::from_utf8_lossy(b).into_owned())
        .collect();
    assert!(
        !all_stored.contains("--bogus"),
        "stored state holds flag text --bogus"
    );
}

#[test]
fn help_usage_alias_resolution_gone_lines_texts_and_refusals_answer_as_built() {
    let _serial = support::serial();
    let case = support::case("t9-help-usage-refusals");
    case.plant_lane_module();

    let boot = case.cli(&["unit", "help", "--usage", "bootstrap"]);
    ok(
        "usage bootstrap",
        boot,
        "usage:\n  ctx unit begin <unit> --objective=\"...\" [--note=\"...\"] [--part-of=<unit#<unit>/scope/<scope>>] [--rhythm=\"<name> <N> <GATE>\"]\n",
    );
    let gone = case.cli(&["unit", "help", "--usage", "audit", "stamp", "refresh"]);
    ok(
        "usage gone verbs",
        gone,
        "usage:\n  ctx unit audit: gone (the old unit audit; ctx unit check <unit>)\n  ctx unit stamp: gone (the stamp is the --rhythm flag on an act that writes into the unit; ctx rhythm current <unit>)\n  ctx unit refresh: gone (no refresh sweep; ctx unit load <unit>)\n",
    );
    let lane_usage = case.cli(&["lane", "help", "--usage"]);
    ok(
        "lane help --usage",
        lane_usage,
        "usage:\n  ctx unit lane delegate <unit> <lane> --goal=\"...\" --branch=\"...\" --writes=\"...\" --scope=\"...\"... --report=\"...\"... [--part-of=<scope>] [--ref=<address>]... [--task=<unit#<unit>/scope/<slug>>]... [--decision=<address>]... [--rhythm=\"<name> <N> <GATE>\"] [--fact=\"...\"]... [--substrate=\"...\"] [--replace]\n  ctx unit lane record <unit> <lane> --what=\"...\" [--slug=<slug>] [--thread=\"<what it awaits>\"] [--ref=<address>]...\n  ctx unit lane report <unit> <lane> < report.txt\n  ctx unit get <address>... [--json]\n",
    );
    let task_usage = case.cli(&["unit", "help", "--usage", "task"]);
    assert_eq!(task_usage.2, 0, "task usage rc: {}", text(&task_usage.1));
    let task_usage_text = text(&task_usage.0);
    let task_lines: Vec<&str> = task_usage_text.lines().collect();
    assert_eq!(task_lines[0], "usage:");
    assert_eq!(
        task_lines[1],
        "  ctx unit scope begin <unit> <scope> --objective=\"...\" [--criteria=\"...\"] [--description=\"...\"] [--details=\"...\"] [--plan=\"...\"]... [--later] [--part-of=this|none|<unit#<unit>/scope/<scope>>] [--ref=<address>]... [--rhythm=\"<name> <N> <GATE>\"]"
    );
    assert_eq!(
        task_lines.len(),
        11,
        "task usage lines: {}",
        text(&task_usage.0)
    );

    case.write(
        ".contexture/modules/demo/module",
        b"# summary: demo module\n# command: go ./bin/go\n",
    );
    case.write(
        ".contexture/modules/demo/help/go",
        b"summary: a demo verb with no usage lines\n",
    );
    let empty = case.cli(&["demo", "help", "--usage"]);
    failed(
        "empty usage",
        empty,
        "refused: help usage: demo has no usage lines to show\n",
        1,
    );
    let empty_one = case.cli(&["demo", "help", "--usage", "go"]);
    failed(
        "empty usage one verb",
        empty_one,
        "refused: help usage: demo has no usage lines to show\n",
        1,
    );

    let task_help = case.cli(&["unit", "help", "task"]);
    assert_eq!(task_help.2, 0, "task help rc");
    let task_text = text(&task_help.0);
    assert!(
        task_text.contains("several parts given together land in one write, all or nothing"),
        "{task_text}"
    );
    assert!(!task_text.contains("joined by +"), "{task_text}");
    assert!(!task_text.contains("acts joined"), "{task_text}");
    let wait_help = case.cli(&["unit", "help", "wait"]);
    assert_eq!(wait_help.2, 0, "wait help rc");
    assert!(
        text(&wait_help.0).contains("+ finding settle"),
        "{}",
        text(&wait_help.0)
    );
    let finding_help = case.cli(&["unit", "help", "finding"]);
    assert_eq!(finding_help.2, 0, "finding help rc");
    assert!(
        text(&finding_help.0)
            .contains("the unit module holds the record rules: a closed unit refuses writes except an update saying --wrong;"),
        "{}",
        text(&finding_help.0)
    );
    for (sub, act) in [("settle", "settles"), ("replace", "replaces")] {
        let h = case.cli(&["unit", "help", "finding", sub]);
        assert_eq!(h.2, 0, "finding {sub} help rc");
        let ht = text(&h.0);
        assert!(
            ht.contains("[--reason=\"<why>\"] [--digests=<note|address>...]"),
            "{sub}: {ht}"
        );
        assert!(
            ht.contains("its --reason or its --digests (at least one; both may land together)"),
            "{sub}: {ht}"
        );
        let _ = act;
    }
    let begin_help = case.cli(&["unit", "help", "scope", "begin"]);
    assert_eq!(begin_help.2, 0, "scope begin help rc");
    assert!(
        text(&begin_help.0).contains(
            "a scope for later says --part-of outright (required with --later; this needs one scope in hand, none, or a scope address)"
        ),
        "{}",
        text(&begin_help.0)
    );
    let conclude_help = case.cli(&["unit", "help", "scope", "conclude"]);
    assert_eq!(conclude_help.2, 0, "scope conclude help rc");
    assert!(
        text(&conclude_help.0).contains(
            "when the scope carries criteria, --met=\"<what shows them met>\" is required (its value prints as criteria shown met, never stored)"
        ),
        "{}",
        text(&conclude_help.0)
    );
    let tick_help = case.cli(&["unit", "help", "plan", "tick"]);
    assert_eq!(tick_help.2, 0, "plan tick help rc");
    assert!(
        text(&tick_help.0).contains("--line=<N>[,<N>...]"),
        "{}",
        text(&tick_help.0)
    );
    let tick_usage = case.cli(&["unit", "plan", "tick", "upt", "s"]);
    assert_eq!(tick_usage.2, 1, "plan tick missing line rc");
    assert!(
        text(&tick_usage.1).contains("--line=<N>"),
        "{}",
        text(&tick_usage.1)
    );

    let case = t9_record_case("t9-refusals");
    assert_eq!(
        case.cli(&["unit", "begin", "upt", "--objective=Unit T"]).2,
        0
    );
    let retired = "refused: transfer is retired; write it in the right unit first (ctx unit note add, ctx unit scope begin, ctx unit wait on, ctx unit finding settle), then let go, withdraw, or drop the thing in the wrong unit (ctx unit note let-go, ctx unit wait let-go, ctx unit finding withdraw, ctx unit scope drop); two writes, each its own command\n";
    let xfer = case.cli(&["unit", "transfer", "upt", "other", "--task=s"]);
    assert_eq!(xfer.2, 1, "transfer rc");
    assert_eq!(text(&xfer.0), "", "transfer stdout");
    assert_eq!(text(&xfer.1), retired, "transfer stderr");
    let transfer_help = case.cli(&["unit", "help", "transfer"]);
    assert_eq!(transfer_help.2, 0, "transfer help rc");
    assert!(
        text(&transfer_help.0).contains(
            "first write it in the right unit (ctx unit note add, ctx unit scope begin, ctx unit wait on, ctx unit finding settle), then let go"
        ),
        "{}",
        text(&transfer_help.0)
    );

    let rule = "a letter or digit, then letters, digits, underscore, dash";
    let before = t9_units(&case);
    for (args, act, name, kind) in [
        (
            vec!["unit", "begin", "plan.md", "--objective=o"],
            "begin",
            "plan.md",
            "unit",
        ),
        (
            vec!["unit", "scope", "begin", "upt", "scope.md", "--objective=o"],
            "scope begin",
            "scope.md",
            "scope",
        ),
        (
            vec![
                "unit",
                "lane",
                "delegate",
                "upt",
                "lane.md",
                "--goal=G",
                "--branch=B",
                "--writes=W",
                "--scope=S",
                "--report=R :: text",
            ],
            "lane delegate",
            "lane.md",
            "lane",
        ),
    ] {
        let got = case.cli(&args);
        let want = format!("refused: {act}: {name} is not a {kind} name; {rule}\n");
        assert_eq!(got.2, 1, "bad name {act} rc");
        assert_eq!(text(&got.0), "", "bad name {act} stdout");
        assert_eq!(text(&got.1), want, "bad name {act} stderr");
    }
    assert_eq!(before, t9_units(&case), "bad name refusals wrote state");

    assert_eq!(
        case.cli(&[
            "unit",
            "scope",
            "begin",
            "upt",
            "s",
            "--objective=Scope S",
            "--ref=file#.contexture/config"
        ])
        .2,
        0,
        "scope begin for refs"
    );
    assert_eq!(
        case.cli(&[
            "unit",
            "finding",
            "settle",
            "upt",
            "F",
            "--statement=Fact",
            "--reason=why",
            "--ref=file#.contexture/config"
        ])
        .2,
        0,
        "finding settle for refs"
    );
    for (a, act, tgt) in [
        ("--add", "scope update", "file#.contexture/nope"),
        ("--replace", "scope update", "file#.contexture/nope"),
        ("--with", "scope update", "file#.contexture/nope"),
        ("--add", "finding update", "file#.contexture/nope"),
        ("--replace", "finding update", "file#.contexture/nope"),
        ("--with", "finding update", "file#.contexture/nope"),
    ] {
        let (args, want) = match (act, a) {
            ("scope update", "--add") => (
                vec![
                    "unit",
                    "scope",
                    "update",
                    "upt",
                    "s",
                    "--part=refs",
                    "--add=file#.contexture/nope",
                    "--changed=x",
                ],
                format!(
                    "refused: scope update: {tgt} names nothing; check the address or drop the flag (--add)\n"
                ),
            ),
            ("scope update", "--replace") => (
                vec![
                    "unit",
                    "scope",
                    "update",
                    "upt",
                    "s",
                    "--part=refs",
                    "--replace=file#.contexture/nope",
                    "--with=file#.contexture/config",
                    "--changed=x",
                ],
                format!(
                    "refused: scope update: {tgt} names nothing; check the old address or drop the flag (--replace)\n"
                ),
            ),
            ("scope update", _) => (
                vec![
                    "unit",
                    "scope",
                    "update",
                    "upt",
                    "s",
                    "--part=refs",
                    "--replace=file#.contexture/config",
                    "--with=file#.contexture/nope",
                    "--changed=x",
                ],
                format!(
                    "refused: scope update: {tgt} names nothing; check the new address or drop the flag (--with)\n"
                ),
            ),
            ("finding update", "--add") => (
                vec![
                    "unit",
                    "finding",
                    "update",
                    "upt",
                    "F",
                    "--part=refs",
                    "--add=file#.contexture/nope",
                    "--changed=x",
                ],
                format!(
                    "refused: finding update: {tgt} names nothing; check the address or drop the flag (--add)\n"
                ),
            ),
            ("finding update", "--replace") => (
                vec![
                    "unit",
                    "finding",
                    "update",
                    "upt",
                    "F",
                    "--part=refs",
                    "--replace=file#.contexture/nope",
                    "--with=file#.contexture/config",
                    "--changed=x",
                ],
                format!(
                    "refused: finding update: {tgt} names nothing; check the old address or drop the flag (--replace)\n"
                ),
            ),
            _ => (
                vec![
                    "unit",
                    "finding",
                    "update",
                    "upt",
                    "F",
                    "--part=refs",
                    "--replace=file#.contexture/config",
                    "--with=file#.contexture/nope",
                    "--changed=x",
                ],
                format!(
                    "refused: finding update: {tgt} names nothing; check the new address or drop the flag (--with)\n"
                ),
            ),
        };
        let before = t9_units(&case);
        let got = case.cli(&args);
        assert_eq!(got.2, 1, "refs {act} {a} rc: {}", text(&got.1));
        assert_eq!(text(&got.0), "", "refs {act} {a} stdout");
        assert_eq!(text(&got.1), want, "refs {act} {a} stderr");
        assert_eq!(before, t9_units(&case), "refs refusal {act} {a} wrote");
    }

    let text_bad = "@rhythm work\n  use when: a work request arrives\n  activation: propose\n  1. GO: go\nstamp: pass --rhythm=\"other <N> <GATE>\" on an act that writes into the unit (ctx rhythm current <unit> names the next gate)\n";
    let mut out = ctx_engine::stream::Output::capture();
    let rc = ctx_engine::rhythm_verbs::write::run_with_stdin(
        &case.inputs(),
        &[b"work".to_vec()],
        &mut out,
        text_bad.as_bytes().to_vec(),
    );
    assert_eq!(rc, 1, "rhythm write stamp defect rc");
    assert!(out.out_text().is_empty(), "rhythm write stdout");
    assert_eq!(
        String::from_utf8_lossy(out.err_text()),
        "refused: rhythm write: the text is no rhythm, line 5: the stamp line reads not as the generated hint for work; write @rhythm work at column 0 with use when, activation, and numbered steps (stdin)\n"
    );
}

// S4-B app threading: the app values are built once at the edge, every store opens over them,
// and the private door hands the app's ctx binary value to its checked reference walk.
#[test]
fn app_edge_snapshots_env_and_verbs_hold_the_handed_inputs() {
    let _serial = support::serial();
    let case = support::case("app-edge-snapshot");
    case.unit("snap-u");
    let _posix = support::set_env("CTX_STORAGE_DRIVER", "posix");
    let app = ctx_engine::inputs::app(&case.drawer);
    let inputs = case.inputs();
    let _other = support::set_env("CTX_STORAGE_DRIVER", "ghost");
    let gathered = ctx_engine::inputs::gather(&app);
    assert_eq!(app.edge.env_driver, b"posix".to_vec(), "edge snapshot");
    assert_eq!(gathered.storage_driver, b"posix".to_vec(), "gather driver");
    assert_eq!(gathered.opened.root, case.root_bytes, "gather root");
    let store = ctx_loop::store::Store::open(&app.opened, &app.edge, b"unit");
    assert!(store.list(b"").is_ok(), "store from app values reads");
    let mut out = ctx_engine::stream::Output::capture();
    let rc = ctx_engine::unit_verbs::list::run(&inputs, &[], &mut out);
    assert_eq!(rc, 0, "list rc, stderr: {}", text(out.err_text()));
    assert!(text(out.out_text()).contains("snap-u"), "list answer");
}

#[test]
fn app_sources_open_every_store_from_the_app_values() {
    fn rs_files(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(dir).expect("source folder") {
            let p = entry.expect("source entry").path();
            if p.is_dir() {
                rs_files(&p, out);
            } else if p.extension().is_some_and(|e| e == "rs") {
                out.push(p);
            }
        }
    }
    let manifest = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let mut files = Vec::new();
    rs_files(&manifest.join("src"), &mut files);
    rs_files(&manifest.join("../record/src"), &mut files);
    for f in &files {
        let src = std::fs::read_to_string(f).expect("source read");
        let rel = f.display().to_string();
        for banned in [
            "Store::open(&inputs.root",
            "Store::open(root,",
            "Store::open(&d.root",
            "Store::open(ws,",
            "Store::open(&self.ws",
            "Store::open(&self.d.root",
            "store_data::call(",
        ] {
            assert!(!src.contains(banned), "{rel} still holds {banned}");
        }
    }
    let engine = manifest.join("src");
    let inputs_rs = std::fs::read_to_string(engine.join("inputs.rs")).expect("inputs.rs");
    assert!(inputs_rs.contains("pub struct App {"));
    assert!(inputs_rs.contains("pub fn app(d: &Drawer) -> App {"));
    assert!(inputs_rs.contains("pub fn gather(app: &App) -> Inputs {"));
    let ctx_rs = std::fs::read_to_string(engine.join("ctx.rs")).expect("ctx.rs");
    assert!(ctx_rs.contains("let app = crate::inputs::app(d);"));
    assert!(!ctx_rs.contains("inputs::gather(&d.root"));
    let migrate_rs = std::fs::read_to_string(engine.join("migrate.rs")).expect("migrate.rs");
    assert_eq!(migrate_rs.matches(".with_help(dry)").count(), 2);
    assert!(!migrate_rs.contains("set_var(\"CTX_HELP\""));
    assert!(!migrate_rs.contains("remove_var(\"CTX_HELP\""));
    let record_lib =
        std::fs::read_to_string(manifest.join("../record/src/lib.rs")).expect("record lib.rs");
    assert!(record_lib.contains("Store::new(&opened, &edge, argv0)"));
    assert!(record_lib.contains("store_root()"));
    let search_rs = std::fs::read_to_string(engine.join("search.rs")).expect("search.rs");
    let modes = search_rs
        .split("fn modes_list(")
        .nth(1)
        .and_then(|s| s.split("/// The registry's names").next())
        .expect("modes_list slice");
    assert!(modes.contains("store.modes()"));
    assert!(!modes.contains("Command::new"));
    let unit_search_rs =
        std::fs::read_to_string(engine.join("unit_verbs/search.rs")).expect("unit search.rs");
    let umodes = unit_search_rs
        .split("fn modes(inputs:")
        .nth(1)
        .expect("unit modes slice");
    assert!(umodes.contains("store.modes()"));
    assert!(!umodes.contains("Command::new"));
    let verbs_rs =
        std::fs::read_to_string(engine.join("package/verbs.rs")).expect("package verbs.rs");
    let kept = verbs_rs
        .split("fn kept(&self)")
        .nth(1)
        .and_then(|s| s.split("fn list(&self").next())
        .expect("kept slice");
    assert!(kept.contains("store_data::retained"));
    assert!(!kept.contains("store-data"));
}

#[test]
fn app_migrate_dry_run_reads_through_the_case_store() {
    let _serial = support::serial();
    let case = support::case("app-migrate-dry");
    case.unit("mig-u");
    let got = case.cli(&["migrate", "--dry-run"]);
    assert_eq!(got.2, 0, "migrate dry rc, stderr: {}", text(&got.1));
    assert!(text(&got.0).contains("dry run:"), "migrate dry stdout");
    assert!(
        text(&got.0).contains("u: unit 1"),
        "migrate dry plan reads the unit through the opened store: {}",
        text(&got.0)
    );
}

#[test]
fn app_private_door_record_write_uses_the_app_ctx_bin_for_extension_refs() {
    let _serial = support::serial();
    let case = support::case("data-ctx-bin");
    plant_notes_data(&case);
    case.write(
        ".contexture/notes/_decl/note",
        b"module: \"notes\"\nparent: \"\"\nname: \"note\"\ndescription: \"a note in notes\"\nminting: \"given\"\nfields: \"what: required block\"\n_born: \"2026-12-25T09:00:00.000000Z\"\n_changed: \"2026-12-25T09:00:00.000000Z\"\n_change: \"not_said\"\n_version: \"1\"\n",
    );
    case.write(
        ".contexture/units/e3-unit.md",
        record_unit_with_stamp("e3-unit", None).as_bytes(),
    );
    let declared = case.store(
        "put",
        &[
            "containers/crate",
            "--description=crate",
            "--minting=given",
            "--add-fields=what: required line",
        ],
    );
    assert_eq!(declared.2, 0, "store declare rc: {}", text(&declared.1));
    let written = case.store("put", &["crate/r1", "--what=hello"]);
    assert_eq!(written.2, 0, "store put rc: {}", text(&written.1));
    let fake = support::fake_owner_ctx();
    let name = if cfg!(windows) { "ctx.exe" } else { "ctx" };
    let dest = case.root.join(".contexture").join(name);
    std::fs::copy(&fake, &dest).expect("the fake ctx entry");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&dest, std::fs::Permissions::from_mode(0o755))
            .expect("the fake ctx mode");
    }
    case.write("note.txt", b"local file\n");
    let log = case.root.join("fake-ctx.log");
    let log_text = log.to_string_lossy().into_owned();
    let _log_env = support::set_env("CTX_FAKE_CTX_LOG", &log_text);
    let created = support::data_door_child(
        &case,
        "notes",
        &["record-write"],
        b"item=record\ncontainer=note\naddress=d1\nif-version=absent\nwhat ::\n  the body\nref: \"docs#workspace/the-record/the-record-r999\"\n",
    );
    assert_eq!(created.2, 0, "extension ref rc: {}", text(&created.1));
    assert_eq!(text(&created.1), "", "extension ref stderr");
    let calls = text(&std::fs::read(&log).unwrap_or_default());
    assert!(
        calls.lines().any(|l| l == "_owner docs"),
        "owner class call: {calls}"
    );
    assert!(
        calls
            .lines()
            .any(|l| l.starts_with("docs get workspace/the-record/the-record-r999")),
        "owner get call: {calls}"
    );
    std::fs::remove_file(&log).expect("the fake ctx log cleared");
    let core = support::data_door_child(
        &case,
        "notes",
        &["record-write"],
        b"item=record\ncontainer=note\naddress=d2\nif-version=absent\nwhat ::\n  the body\nref: \"file#./note.txt\"\n",
    );
    assert_eq!(core.2, 0, "core ref rc: {}", text(&core.1));
    assert_eq!(text(&core.1), "", "core ref stderr");
    assert!(
        !log.exists(),
        "a core reference started the ctx: {}",
        text(&std::fs::read(&log).unwrap_or_default())
    );
    let unit_and_store = support::data_door_child(
        &case,
        "notes",
        &["record-write"],
        b"item=record\ncontainer=note\naddress=d3\nif-version=absent\nwhat ::\n  the body\nref: \"unit#e3-unit\"\nref: \"store#crate/r1\"\n",
    );
    assert_eq!(
        unit_and_store.2,
        0,
        "core unit/store refs rc: {}",
        text(&unit_and_store.1)
    );
    assert_eq!(text(&unit_and_store.1), "", "core unit/store refs stderr");
    assert!(
        !log.exists(),
        "core unit/store references started the ctx: {}",
        text(&std::fs::read(&log).unwrap_or_default())
    );
}

#[test]
fn app_search_modes_and_diagnose_answer_through_the_opened_store() {
    let _serial = support::serial();
    let case = support::case("app-modes");
    let modes = case.cli(&["search", "--modes"]);
    assert_eq!(modes.2, 0, "search modes rc, stderr: {}", text(&modes.1));
    assert!(
        text(&modes.0).contains("exact      a case-insensitive substring"),
        "search modes registry: {}",
        text(&modes.0)
    );
    let diag = case.cli(&["unit", "diagnose"]);
    assert_eq!(diag.2, 0, "diagnose rc, stderr: {}", text(&diag.1));
    assert!(
        text(&diag.0).contains("search modes:"),
        "diagnose modes line: {}",
        text(&diag.0)
    );
}

#[test]
fn app_migrate_dry_run_leaves_a_dead_writers_batch() {
    let _serial = support::serial();
    let case = support::case("app-migrate-dead");
    case.unit("u");
    let planted = case.root.join(".contexture/units/u/planted.txt");
    std::fs::write(&planted, b"planted\n").expect("the planted file");
    let stage = case.root.join(".contexture/tmp/store-batch.dry-read");
    std::fs::create_dir_all(&stage).expect("the dead stage");
    let log = format!(
        "posix-batch 1 99999999 unit {}\np - .contexture/units/u/planted.txt\n",
        case.root.display()
    );
    std::fs::write(stage.join("log"), log.as_bytes()).expect("the dead batch log");
    let got = case.cli(&["migrate", "--dry-run"]);
    assert_eq!(got.2, 0, "migrate dry rc, stderr: {}", text(&got.1));
    assert!(
        planted.exists(),
        "the dry run settled the dead batch's file"
    );
    assert!(stage.is_dir(), "the dry run removed the dead batch stage");
    assert_eq!(
        text(&std::fs::read(stage.join("log")).expect("the log")),
        log,
        "the dry run changed the dead batch log"
    );
}
