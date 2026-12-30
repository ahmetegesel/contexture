//! The load and board read joins: the unit record is read once per page and seeded into the
//! loop, the repos field reuses the same bytes, and the rhythm reader lists once and reads the
//! listed keys in one batched get; printed bytes are pinned and the exact storage calls counted.

#![cfg(test)]

mod support;

use std::fs;
use std::path::PathBuf;

use ctx_core::rhythm_records::{
    emit_rhythm_record, RhythmActivation, RhythmDraft, RhythmOrigin, RhythmRecord,
    RhythmStandingLine, RhythmStepDef,
};
use ctx_core::store_text::{Field, Record};

fn line(name: &[u8], values: &[&[u8]]) -> Field {
    Field::line(name, values.iter().map(|v| v.to_vec()).collect())
}

fn block(name: &[u8], body: &[u8]) -> Field {
    Field::block(name, body.to_vec())
}

fn rec(fields: Vec<Field>) -> Vec<u8> {
    Record { fields }.emit(&[])
}

fn rhythm_record(name: &[u8], origin: RhythmOrigin, ext: Option<&[u8]>) -> Vec<u8> {
    let draft = RhythmDraft {
        name: name.to_vec(),
        use_when: b"a test trigger".to_vec(),
        activation: RhythmActivation::Propose,
        steps: vec![
            RhythmStepDef {
                gate: b"GATHER".to_vec(),
                outcome: b"gather the ground".to_vec(),
            },
            RhythmStepDef {
                gate: b"EXECUTE".to_vec(),
                outcome: b"execute the task".to_vec(),
            },
            RhythmStepDef {
                gate: b"GUARDS".to_vec(),
                outcome: b"the checks".to_vec(),
            },
        ],
        lines: vec![RhythmStandingLine {
            name: b"ground".to_vec(),
            text: b"the rules".to_vec(),
        }],
    };
    emit_rhythm_record(&RhythmRecord::from_draft(draft, origin, ext.map(Vec::from)))
        .expect("storable rhythm record")
}

fn fixture(case: &support::Case) {
    case.plant_rhythm_module();
    for (key, name, origin, ext) in [
        (
            "docs-discipline/docs-authoring",
            "docs-authoring",
            RhythmOrigin::Extension,
            Some("docs-discipline"),
        ),
        (
            "docs-discipline/docs-drift",
            "docs-drift",
            RhythmOrigin::Extension,
            Some("docs-discipline"),
        ),
        (
            "release-train",
            "release-train",
            RhythmOrigin::Workspace,
            None,
        ),
        (
            "starter-rhythms/debug",
            "debug",
            RhythmOrigin::Extension,
            Some("starter-rhythms"),
        ),
        (
            "starter-rhythms/work",
            "work",
            RhythmOrigin::Extension,
            Some("starter-rhythms"),
        ),
        ("work", "work", RhythmOrigin::Workspace, None),
    ] {
        case.write(
            &format!(".contexture/rhythms/{key}.md"),
            &rhythm_record(name.as_bytes(), origin, ext.map(str::as_bytes)),
        );
    }
    case.write(
        ".contexture/units/u.md",
        &rec(vec![
            line(b"title", &[b"Test unit"]),
            line(b"objective", &[b"the probe unit"]),
            line(b"status", &[b"active"]),
            line(b"repos", &[b"contexture"]),
            block(
                b"rhythm_stamp",
                b"name: \"work\"\nstep: \"2\"\ngate: \"EXECUTE\"",
            ),
            line(b"_born", &[b"2026-12-25T09:00:00.000001Z"]),
            line(b"_changed", &[b"2026-12-25T10:00:00.000000Z"]),
            line(b"_change", &[b"not_said"]),
            line(b"_version", &[b"1"]),
        ]),
    );
    case.write(
        ".contexture/units/u/scope/s1.md",
        &rec(vec![
            line(b"title", &[b"s1"]),
            line(b"objective", &[b"one scope"]),
            line(b"status", &[b"in_hand"]),
            line(b"part_of", &[b"unit#u"]),
            line(b"_born", &[b"2026-12-25T09:01:00.000000Z"]),
            line(b"_changed", &[b"2026-12-25T09:10:00.000000Z"]),
            line(b"_change", &[b"not_said"]),
            line(b"_version", &[b"1"]),
        ]),
    );
    case.write(
        ".contexture/units/u/note/n1.md",
        &rec(vec![
            line(b"text", &[b"a note"]),
            line(b"about", &[b"unit#u/scope/s1"]),
            line(b"status", &[b"in_front"]),
            line(b"_born", &[b"2026-12-25T09:02:00.000000Z"]),
            line(b"_changed", &[b"2026-12-25T09:02:00.000000Z"]),
            line(b"_change", &[b"not_said"]),
            line(b"_version", &[b"1"]),
        ]),
    );
    case.write(
        ".contexture/units/u/finding/F.md",
        &rec(vec![
            line(b"title", &[b"F"]),
            line(b"status", &[b"active"]),
            line(b"_born", &[b"2026-12-25T09:03:00.000000Z"]),
            line(b"_changed", &[b"2026-12-25T09:03:00.000000Z"]),
            line(b"_change", &[b"not_said"]),
            line(b"_version", &[b"1"]),
        ]),
    );
    case.write(
        ".contexture/units/u/entry/e1.md",
        &rec(vec![
            line(b"what", &[b"an entry"]),
            line(b"_born", &[b"2026-12-25T09:04:00.000000Z"]),
            line(b"_changed", &[b"2026-12-25T09:04:00.000000Z"]),
            line(b"_change", &[b"not_said"]),
            line(b"_version", &[b"1"]),
        ]),
    );
}

struct Trace {
    trace: Vec<String>,
    storage: Vec<String>,
    children: usize,
}

fn traced<T>(case: &support::Case, label: &str, run: impl FnOnce() -> T) -> (T, Trace) {
    let base = case.root.join(format!(".contexture/tmp/trace-{label}"));
    let log = base.with_extension("log");
    let trace = base.with_extension("trace.jsonl");
    let child = base.with_extension("children.log");
    let _ = fs::remove_file(&log);
    let _ = fs::remove_file(&trace);
    let _ = fs::remove_file(&child);
    std::env::set_var("CTX_TEST_STORAGE_LOG", &log);
    std::env::set_var("CTX_TEST_STORAGE_TRACE", &trace);
    std::env::set_var("CTX_TEST_CHILD_LOG", &child);
    let result = run();
    std::env::remove_var("CTX_TEST_STORAGE_LOG");
    std::env::remove_var("CTX_TEST_STORAGE_TRACE");
    std::env::remove_var("CTX_TEST_CHILD_LOG");
    let lines = |path: PathBuf| -> Vec<String> {
        fs::read_to_string(path)
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect()
    };
    let trace_lines = lines(trace.clone());
    let storage_lines = lines(log.clone());
    let children = lines(child.clone()).len();
    let _ = fs::remove_file(&log);
    let _ = fs::remove_file(&trace);
    let _ = fs::remove_file(&child);
    (
        result,
        Trace {
            trace: trace_lines,
            storage: storage_lines,
            children,
        },
    )
}

fn expected_page() -> Vec<String> {
    vec![
        "{\"op\":\"record.get\",\"args\":[\"unit\",\"u\"]}".to_string(),
        "{\"op\":\"store.list\",\"args\":[\"unit\",\"u/scope/\"]}".to_string(),
        "{\"op\":\"store.get\",\"args\":[\"unit\",\"u/scope/s1\"]}".to_string(),
        "{\"op\":\"store.list\",\"args\":[\"unit\",\"u/note/\"]}".to_string(),
        "{\"op\":\"store.get\",\"args\":[\"unit\",\"u/note/n1\"]}".to_string(),
        "{\"op\":\"store.list\",\"args\":[\"unit\",\"u/wait/\"]}".to_string(),
        "{\"op\":\"store.list\",\"args\":[\"unit\",\"u/finding/\"]}".to_string(),
        "{\"op\":\"store.get\",\"args\":[\"unit\",\"u/finding/F\"]}".to_string(),
        "{\"op\":\"store.list\",\"args\":[\"unit\",\"u/entry/\"]}".to_string(),
        "{\"op\":\"store.get\",\"args\":[\"unit\",\"u/entry/e1\"]}".to_string(),
        "{\"op\":\"store.list\",\"args\":[\"rhythm\",\"\"]}".to_string(),
        "{\"op\":\"record.get\",\"args\":[\"rhythm\",\"docs-discipline/docs-authoring\",\"docs-discipline/docs-drift\",\"release-train\",\"starter-rhythms/debug\",\"starter-rhythms/work\",\"work\"]}".to_string(),
    ]
}

#[test]
fn load_page1_reads_the_unit_record_once_and_batches_the_rhythm_get() {
    let _serial = support::serial();
    let case = support::case("load-joins-page1");
    fixture(&case);
    let ((out, err, rc), trace) = traced(&case, "page1", || case.load(&["u", "1"]));
    assert_eq!(rc, 0, "stderr: {}", String::from_utf8_lossy(&err));
    assert_eq!(err, b"");
    assert_eq!(trace.children, 0);
    assert_eq!(trace.trace, expected_page());
    assert_eq!(
        trace.storage,
        vec![
            "record.get",
            "store.list",
            "store.get",
            "store.list",
            "store.get",
            "store.list",
            "store.list",
            "store.get",
            "store.list",
            "store.get",
            "store.list",
            "record.get",
        ]
    );
    assert_eq!(
        String::from_utf8(ctx_storage::sha256::hex(&out)).expect("hex"),
        "b4f2986ca71c97f42673c9982bbd8b2fef6b964d3d9a63d3ca678343b94f900a",
        "stdout: {}",
        String::from_utf8_lossy(&out)
    );
}

#[test]
fn board_reads_the_unit_record_once_and_prints_the_load_page_bytes() {
    let _serial = support::serial();
    let case = support::case("load-joins-board");
    fixture(&case);
    let ((load_out, load_err, load_rc), _) = traced(&case, "board-load", || case.load(&["u", "1"]));
    assert_eq!((load_rc, load_err.as_slice()), (0, b"".as_slice()));
    let ((board_out, board_err, board_rc), trace) = traced(&case, "board", || case.board(&["u"]));
    assert_eq!(
        board_rc,
        0,
        "stderr: {}",
        String::from_utf8_lossy(&board_err)
    );
    assert_eq!(board_err, b"");
    assert_eq!(trace.children, 0);
    assert_eq!(trace.trace, expected_page());
    assert_eq!(board_out, load_out);
}

#[test]
fn rhythm_list_reads_one_listing_and_one_batched_get() {
    let _serial = support::serial();
    let case = support::case("load-joins-rhythm");
    fixture(&case);
    let ((out, err, rc), trace) = traced(&case, "rhythm", || case.rhythm("list", &[]));
    assert_eq!(rc, 0, "stderr: {}", String::from_utf8_lossy(&err));
    assert_eq!(err, b"");
    assert_eq!(trace.children, 0);
    assert_eq!(
        trace.trace,
        vec![
            "{\"op\":\"store.list\",\"args\":[\"rhythm\",\"\"]}".to_string(),
            "{\"op\":\"record.get\",\"args\":[\"rhythm\",\"docs-discipline/docs-authoring\",\"docs-discipline/docs-drift\",\"release-train\",\"starter-rhythms/debug\",\"starter-rhythms/work\",\"work\"]}".to_string(),
        ]
    );
    assert_eq!(
        String::from_utf8(ctx_storage::sha256::hex(&out)).expect("hex"),
        "456db92ed5148b4aa5608e4f1d6e22f0cc0253be7ff000ce2cb0ef14b7525689",
        "stdout: {}",
        String::from_utf8_lossy(&out)
    );
}

#[test]
fn rhythm_in_force_without_manifest_reads_one_listing_and_one_batched_get() {
    let _serial = support::serial();
    let case = support::case("load-joins-rhythm-no-manifest");
    fixture(&case);
    fs::remove_file(case.root.join(".contexture/modules/rhythm/module"))
        .expect("the rhythm module manifest");
    let ((out, err, rc), trace) = traced(&case, "no-manifest", || case.load(&["u", "1"]));
    assert_eq!(rc, 0, "stderr: {}", String::from_utf8_lossy(&err));
    assert_eq!(err, b"");
    assert_eq!(trace.children, 0);
    assert_eq!(trace.trace, expected_page());
    assert_eq!(
        String::from_utf8(ctx_storage::sha256::hex(&out)).expect("hex"),
        "b4f2986ca71c97f42673c9982bbd8b2fef6b964d3d9a63d3ca678343b94f900a",
        "stdout: {}",
        String::from_utf8_lossy(&out)
    );
}

#[test]
fn missing_unit_load_keeps_the_missing_refusal_bytes() {
    let _serial = support::serial();
    let case = support::case("load-joins-missing");
    fixture(&case);
    let ((out, err, rc), _) = traced(&case, "missing", || case.load(&["nope", "1"]));
    assert_eq!(rc, 1);
    assert_eq!(out, b"");
    assert_eq!(
        err,
        b"refused: load: unit nope names nothing; check the name (ctx unit list)\n"
    );
}
