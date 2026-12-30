//! The rhythm's record reader: the loop opens the rhythm namespace, decodes the workspace and
//! extension records, resolves the effective copy (workspace in use above extension copies in
//! extension name byte order above the builtin authoring copy), and answers the steps, show
//! layout, catalog, and rhythm-in-force questions over the opened file driver serving record files.

#![cfg(test)]

pub mod common;

use std::sync::Arc;

use ctx_core::contract::{
    ReadCall, ReadFailed, ReadFailure, RhythmAnswer, RhythmInForce, RhythmOrigin, RhythmText,
};
use ctx_core::record_write::mechanical::Change;
use ctx_core::rhythm_records::{
    emit_rhythm_record, RhythmActivation, RhythmDraft, RhythmOrigin as RecOrigin, RhythmRecord,
    RhythmStandingLine, RhythmStatus, RhythmStepDef,
};
use ctx_loop::rhythm::{catalog, in_force, present, records, show_text, steps, text};
use ctx_storage::front::{DriverCall, DriverSeam, DriverValue};
use ctx_storage::posix::Answer as PosixAnswer;
use ctx_storage::sys::{mkdir_p, path_of, q, remove_tree};

fn scratch(name: &str) -> Vec<u8> {
    let root = q(&[
        env!("CARGO_MANIFEST_DIR").as_bytes(),
        b"/../../../.contexture/tmp/r0-rhythm-record-reader/loop-",
        name.as_bytes(),
        b"-",
        std::process::id().to_string().as_bytes(),
    ]);
    remove_tree(&root);
    mkdir_p(&root);
    root
}

fn drawer(name: &str) -> Vec<u8> {
    let root = scratch(name);
    common::init_workspace(&root);
    put_file(
        &q(&[&root, b"/.contexture/modules/rhythm/data"]),
        b"root: .contexture/rhythms\nsuffix: .md\nkey: <name...>\n",
    );
    root
}

fn put_file(path: &[u8], bytes: &[u8]) {
    if let Some(slash) = path.iter().rposition(|&c| c == b'/') {
        mkdir_p(&path[..slash]);
    }
    std::fs::write(path_of(path), bytes).expect("the file");
}

fn rel(root: &[u8], path: &[u8]) -> Vec<u8> {
    q(&[root, b"/", path])
}

fn module(root: &[u8]) {
    put_file(
        &rel(root, b".contexture/modules/rhythm/module"),
        b"# module\n",
    );
}

fn plant(root: &[u8], key: &[u8], rec: &RhythmRecord) {
    let bytes = emit_rhythm_record(rec).expect("storable record");
    plant_raw(root, key, &bytes);
}

fn plant_raw(root: &[u8], key: &[u8], bytes: &[u8]) {
    put_file(&q(&[root, b"/.contexture/rhythms/", key, b".md"]), bytes);
}

fn record(
    name: &[u8],
    origin: RecOrigin,
    ext: Option<&[u8]>,
    gates: &[(&[u8], &[u8])],
) -> RhythmRecord {
    let draft = RhythmDraft {
        name: name.to_vec(),
        use_when: q(&[b"the ", name, b" trigger"]),
        activation: RhythmActivation::Propose,
        steps: gates
            .iter()
            .map(|(g, o)| RhythmStepDef {
                gate: g.to_vec(),
                outcome: o.to_vec(),
            })
            .collect(),
        lines: vec![RhythmStandingLine {
            name: b"ground".to_vec(),
            text: b"the rules".to_vec(),
        }],
    };
    RhythmRecord::from_draft(draft, origin, ext.map(Vec::from)).with_mechanical(
        Some(b"2026-12-25T09:50:00.000022Z".to_vec()),
        Some(b"2026-12-25T09:50:00.000022Z".to_vec()),
        Change::NotSaid,
        1,
    )
}

fn probe_ws() -> RhythmRecord {
    record(
        b"probe",
        RecOrigin::Workspace,
        None,
        &[(b"OPEN", b"open it"), (b"CLOSE", b"close it")],
    )
}

#[test]
fn an_uninstalled_rhythm_module_answers_no_such_rhythm() {
    let root = drawer("absent");
    let store = common::store(&root, b"rhythm");
    assert!(!present(&store).expect("rhythm read"));
    assert_eq!(
        steps(&store, b"probe").expect("rhythm read"),
        RhythmAnswer::Missing
    );
    assert_eq!(
        in_force(&store, None).expect("rhythm read"),
        RhythmInForce::Absent
    );
    assert_eq!(
        in_force(&store, Some(b"probe")).expect("rhythm read"),
        RhythmInForce::Absent
    );
    assert_eq!(
        text(&store, b"probe").expect("rhythm read"),
        RhythmText::Missing
    );
}

#[test]
fn a_workspace_record_answers_steps_show_layout_and_list() {
    let root = drawer("workspace");
    let store = common::store(&root, b"rhythm");
    plant(&root, b"probe", &probe_ws());
    assert!(
        present(&store).expect("rhythm read"),
        "a rhythm record makes the source present"
    );
    match steps(&store, b"probe").expect("rhythm read") {
        RhythmAnswer::Steps { declared, steps } => {
            assert_eq!(declared, b"probe".to_vec());
            assert_eq!(
                steps
                    .into_iter()
                    .map(|s| (s.step, s.gate, s.outcome))
                    .collect::<Vec<_>>(),
                vec![
                    (1, b"OPEN".to_vec(), b"open it".to_vec()),
                    (2, b"CLOSE".to_vec(), b"close it".to_vec())
                ]
            );
        }
        other => panic!("expected the steps, got {other:?}"),
    }
    assert_eq!(
        steps(&store, b"nosuch").expect("rhythm read"),
        RhythmAnswer::Missing
    );
    let expected = "@rhythm probe\n  use when: the probe trigger\n  activation: propose\n  1. OPEN: open it\n  2. CLOSE: close it\n  ground: the rules\nstamp: pass --rhythm=\"probe <N> <GATE>\" on an act that writes into the unit (ctx rhythm current <unit> names the next gate)\n";
    assert_eq!(
        text(&store, b"probe").expect("rhythm read"),
        RhythmText::Text(expected.as_bytes().to_vec())
    );
    let c = catalog(&store).expect("rhythm read");
    let names: Vec<Vec<u8>> = c.rhythms.iter().map(|r| r.name.clone()).collect();
    assert_eq!(names, vec![b"probe".to_vec(), b"authoring".to_vec()]);
    let line = &c.rhythms[0];
    assert_eq!(line.origin, RhythmOrigin::Workspace);
    assert!(!line.extension_copy);
    assert!(!line.builtin_copy);
    assert_eq!(line.use_when, b"the probe trigger".to_vec());
    assert_eq!(line.activation, b"propose".to_vec());
    assert!(line.defects.is_empty());
    assert_eq!(c.rhythms[1].origin, RhythmOrigin::Builtin);
}

#[test]
fn the_builtin_authoring_rhythm_answers_its_eight_steps_and_pinned_show_layout() {
    let root = drawer("builtin");
    let store = common::store(&root, b"rhythm");
    module(&root);
    match steps(&store, b"authoring").expect("rhythm read") {
        RhythmAnswer::Steps { declared, steps } => {
            assert_eq!(declared, b"authoring".to_vec());
            assert_eq!(steps.len(), 8);
            assert_eq!(steps[0].step, 1);
            assert_eq!(steps[0].gate, b"WHAT".to_vec());
            assert_eq!(steps[7].gate, b"SETTLE".to_vec());
        }
        other => panic!("expected the steps, got {other:?}"),
    }
    let body = match text(&store, b"authoring").expect("rhythm read") {
        RhythmText::Text(body) => body,
        other => panic!("expected the builtin's show text, got {other:?}"),
    };
    let shown = String::from_utf8(body.clone()).expect("utf8");
    assert!(shown.starts_with("@rhythm authoring\n  use when: a human wants a new extension or wants to change one, from a declarations-only idea to a program that ships\n  activation: propose\n  1. WHAT:"));
    assert!(shown.contains("  8. SETTLE: findings the authoring taught are settled or replaced (ctx unit finding settle, ctx unit finding replace), notes no longer in front are let go (ctx unit note let-go), and ctx unit check <unit> reads clean\n"));
    assert!(shown.ends_with("stamp: pass --rhythm=\"authoring <N> <GATE>\" on an act that writes into the unit (ctx rhythm current <unit> names the next gate)\n"));
    assert_eq!(body, show_text(&record_from_builtin_text()));
    let c = catalog(&store).expect("rhythm read");
    assert_eq!(c.rhythms.len(), 1);
    let line = &c.rhythms[0];
    assert_eq!(line.name, b"authoring".to_vec());
    assert_eq!(line.origin, RhythmOrigin::Builtin);
    assert!(!line.extension_copy);
    assert!(line.builtin_copy);
    assert!(line.defects.is_empty());
    assert_eq!(line.activation, b"propose".to_vec());
    assert_eq!(
        in_force(&store, None).expect("rhythm read"),
        RhythmInForce::Present
    );
    match in_force(&store, Some(b"authoring")).expect("rhythm read") {
        RhythmInForce::Steps { declared, steps } => {
            assert_eq!(declared, b"authoring".to_vec());
            assert_eq!(steps.len(), 8);
        }
        other => panic!("expected the builtin's steps, got {other:?}"),
    }
}

fn record_from_builtin_text() -> RhythmRecord {
    let body = include_bytes!("../src/builtin_data/rhythm/authoring");
    let draft = ctx_core::rhythm_records::parse_rhythm_text(body, b"authoring").expect("builtin");
    RhythmRecord::from_draft(draft, RecOrigin::Builtin, None)
}

#[test]
fn present_follows_the_module_marker_or_rhythm_records() {
    let root = drawer("present");
    let store = common::store(&root, b"rhythm");
    assert!(!present(&store).expect("rhythm read"));
    // the base mirror module marker is enough for presence
    put_file(
        &rel(&root, b"base/.contexture/modules/rhythm/module"),
        b"# module\n",
    );
    assert!(present(&store).expect("rhythm read"));
    assert_eq!(
        in_force(&store, None).expect("rhythm read"),
        RhythmInForce::Present
    );
    assert_eq!(
        in_force(&store, Some(b"probe")).expect("rhythm read"),
        RhythmInForce::Missing
    );
    // records alone make the source present without any manifest
    let root = drawer("present-records");
    let store = common::store(&root, b"rhythm");
    plant(&root, b"probe", &probe_ws());
    assert!(present(&store).expect("rhythm read"));
    assert_eq!(
        in_force(&store, None).expect("rhythm read"),
        RhythmInForce::Present
    );
    match in_force(&store, Some(b"probe")).expect("rhythm read") {
        RhythmInForce::Steps { declared, steps } => {
            assert_eq!(declared, b"probe".to_vec());
            assert_eq!(steps.len(), 2);
        }
        other => panic!("expected the rhythm's steps, got {other:?}"),
    }
}

#[test]
fn catalog_answers_effective_copies_shadows_byte_order_and_out_of_use() {
    let root = drawer("catalog");
    let store = common::store(&root, b"rhythm");
    module(&root);
    // workspace copies: probe and work in use; parked out of use (skipped)
    plant(&root, b"probe", &probe_ws());
    plant(
        &root,
        b"work",
        &record(
            b"work",
            RecOrigin::Workspace,
            None,
            &[(b"GO", b"workspace go")],
        ),
    );
    let parked = record(
        b"parked",
        RecOrigin::Workspace,
        None,
        &[(b"GO", b"workspace parked")],
    )
    .with_status(RhythmStatus::OutOfUse);
    plant(&root, b"parked", &parked);
    // extension copies: docs-discipline/work is shadowed by the workspace work;
    // alpha and zeta both carry same and solo, alpha wins by extension byte order;
    // zeta's parked shows because the workspace copy is out of use.
    plant(
        &root,
        b"docs-discipline/work",
        &record(
            b"work",
            RecOrigin::Extension,
            Some(b"docs-discipline"),
            &[(b"GO", b"installed go")],
        ),
    );
    plant(
        &root,
        b"docs-discipline/after",
        &record(
            b"after",
            RecOrigin::Extension,
            Some(b"docs-discipline"),
            &[(b"GO", b"after go")],
        ),
    );
    plant(
        &root,
        b"alpha/same",
        &record(
            b"same",
            RecOrigin::Extension,
            Some(b"alpha"),
            &[(b"GO", b"alpha same open")],
        ),
    );
    plant(
        &root,
        b"zeta/same",
        &record(
            b"same",
            RecOrigin::Extension,
            Some(b"zeta"),
            &[(b"GO", b"zeta same open")],
        ),
    );
    plant(
        &root,
        b"alpha/solo",
        &record(
            b"solo",
            RecOrigin::Extension,
            Some(b"alpha"),
            &[(b"GO", b"alpha solo open")],
        ),
    );
    plant(
        &root,
        b"beta/solo",
        &record(
            b"solo",
            RecOrigin::Extension,
            Some(b"beta"),
            &[(b"GO", b"beta solo open")],
        ),
    );
    plant(
        &root,
        b"zeta/parked",
        &record(
            b"parked",
            RecOrigin::Extension,
            Some(b"zeta"),
            &[(b"GO", b"zeta parked open")],
        ),
    );
    let c = catalog(&store).expect("rhythm read");
    let names: Vec<Vec<u8>> = c.rhythms.iter().map(|r| r.name.clone()).collect();
    assert_eq!(
        names,
        vec![
            b"probe".to_vec(),
            b"work".to_vec(),
            b"same".to_vec(),
            b"solo".to_vec(),
            b"after".to_vec(),
            b"parked".to_vec(),
            b"authoring".to_vec(),
        ],
        "workspace names, then extension copies by extension and name, then the builtin"
    );
    let line = |name: &[u8]| {
        c.rhythms
            .iter()
            .find(|r| r.name == name)
            .expect("listed")
            .clone()
    };
    let work = line(b"work");
    assert_eq!(work.origin, RhythmOrigin::Workspace);
    assert!(
        work.extension_copy,
        "workspace work shadows the extension work"
    );
    assert!(!work.builtin_copy);
    assert_eq!(work.use_when, b"the work trigger".to_vec());
    assert!(line(b"probe").defects.is_empty());
    let same = line(b"same");
    assert_eq!(same.origin, RhythmOrigin::Extension);
    assert!(same.extension_copy);
    assert!(!same.builtin_copy);
    let after = line(b"after");
    assert_eq!(after.origin, RhythmOrigin::Extension);
    assert_eq!(after.use_when, b"the after trigger".to_vec());
    let parked_line = line(b"parked");
    assert_eq!(parked_line.origin, RhythmOrigin::Extension);
    assert_eq!(parked_line.use_when, b"the parked trigger".to_vec());
    let authoring = line(b"authoring");
    assert_eq!(authoring.origin, RhythmOrigin::Builtin);
    assert!(!authoring.extension_copy);
    assert!(authoring.builtin_copy);
    // the effective steps follow the same resolution
    match steps(&store, b"same").expect("rhythm read") {
        RhythmAnswer::Steps { steps, .. } => {
            assert_eq!(steps[0].outcome, b"alpha same open".to_vec());
        }
        other => panic!("expected alpha's same, got {other:?}"),
    }
    match steps(&store, b"solo").expect("rhythm read") {
        RhythmAnswer::Steps { steps, .. } => {
            assert_eq!(steps[0].outcome, b"alpha solo open".to_vec());
        }
        other => panic!("expected alpha's solo, got {other:?}"),
    }
    match steps(&store, b"parked").expect("rhythm read") {
        RhythmAnswer::Steps { steps, .. } => {
            assert_eq!(steps[0].outcome, b"zeta parked open".to_vec());
        }
        other => panic!("expected zeta's parked, got {other:?}"),
    }
    match steps(&store, b"work").expect("rhythm read") {
        RhythmAnswer::Steps { steps, .. } => {
            assert_eq!(steps[0].outcome, b"workspace go".to_vec());
        }
        other => panic!("expected the workspace work, got {other:?}"),
    }
}

#[test]
fn an_out_of_use_workspace_copy_is_skipped_and_a_shipped_copy_shows_again() {
    let root = drawer("out-of-use");
    let store = common::store(&root, b"rhythm");
    let parked = record(
        b"work",
        RecOrigin::Workspace,
        None,
        &[(b"GO", b"workspace go")],
    )
    .with_status(RhythmStatus::OutOfUse);
    plant(&root, b"work", &parked);
    plant(
        &root,
        b"alpha/work",
        &record(
            b"work",
            RecOrigin::Extension,
            Some(b"alpha"),
            &[(b"GO", b"alpha go")],
        ),
    );
    plant(
        &root,
        b"zeta/work",
        &record(
            b"work",
            RecOrigin::Extension,
            Some(b"zeta"),
            &[(b"GO", b"zeta go")],
        ),
    );
    match steps(&store, b"work").expect("rhythm read") {
        RhythmAnswer::Steps { steps, .. } => {
            assert_eq!(steps[0].outcome, b"alpha go".to_vec());
        }
        other => panic!("expected alpha's work, got {other:?}"),
    }
    match text(&store, b"work").expect("rhythm read") {
        RhythmText::Text(body) => {
            let shown = String::from_utf8(body).expect("utf8");
            assert!(shown.contains("1. GO: alpha go"));
            assert!(!shown.contains("zeta go"));
        }
        other => panic!("expected show text, got {other:?}"),
    }
    let c = catalog(&store).expect("rhythm read");
    let work = c
        .rhythms
        .iter()
        .find(|r| r.name == b"work")
        .expect("work listed");
    assert_eq!(work.origin, RhythmOrigin::Extension);
    assert!(work.extension_copy);
    assert!(!work.builtin_copy);

    // an out-of-use workspace copy of the builtin name lets the builtin show again
    let root = drawer("out-of-use-builtin");
    let store = common::store(&root, b"rhythm");
    let parked_authoring = record(
        b"authoring",
        RecOrigin::Workspace,
        None,
        &[(b"GO", b"workspace authoring")],
    )
    .with_status(RhythmStatus::OutOfUse);
    plant(&root, b"authoring", &parked_authoring);
    let c = catalog(&store).expect("rhythm read");
    assert_eq!(c.rhythms.len(), 1);
    assert_eq!(c.rhythms[0].origin, RhythmOrigin::Builtin);
    assert!(c.rhythms[0].builtin_copy);
    match steps(&store, b"authoring").expect("rhythm read") {
        RhythmAnswer::Steps { steps, .. } => {
            assert_eq!(steps.len(), 8);
        }
        other => panic!("expected the builtin's steps, got {other:?}"),
    }
}

#[test]
fn an_in_use_workspace_copy_shadows_the_builtin_and_lists_once() {
    let root = drawer("w-shadow-builtin");
    let store = common::store(&root, b"rhythm");
    plant(
        &root,
        b"authoring",
        &record(
            b"authoring",
            RecOrigin::Workspace,
            None,
            &[(b"WHAT", b"the workspace what")],
        ),
    );
    let c = catalog(&store).expect("rhythm read");
    assert_eq!(c.rhythms.len(), 1);
    let line = &c.rhythms[0];
    assert_eq!(line.name, b"authoring".to_vec());
    assert_eq!(line.origin, RhythmOrigin::Workspace);
    assert!(!line.extension_copy);
    assert!(line.builtin_copy);
    match steps(&store, b"authoring").expect("rhythm read") {
        RhythmAnswer::Steps { declared, steps } => {
            assert_eq!(declared, b"authoring".to_vec());
            assert_eq!(steps.len(), 1);
            assert_eq!(steps[0].outcome, b"the workspace what".to_vec());
        }
        other => panic!("expected the workspace authoring, got {other:?}"),
    }
}

#[test]
fn malformed_and_mismatched_records_are_passed_over() {
    let root = drawer("malformed");
    let store = common::store(&root, b"rhythm");
    module(&root);
    plant_raw(&root, b"bad", b"not a record\n");
    // a valid record stored under a key that does not match its origin and name
    let bytes = emit_rhythm_record(&probe_ws()).expect("storable");
    plant_raw(&root, b"other", &bytes);
    assert_eq!(
        steps(&store, b"probe").expect("rhythm read"),
        RhythmAnswer::Missing
    );
    assert_eq!(
        steps(&store, b"bad").expect("rhythm read"),
        RhythmAnswer::Missing
    );
    let c = catalog(&store).expect("rhythm read");
    assert_eq!(c.rhythms.len(), 1);
    assert_eq!(c.rhythms[0].name, b"authoring".to_vec());
}

struct FailingDriver;

impl DriverValue for FailingDriver {
    fn call(&self, call: DriverCall<'_>) -> PosixAnswer {
        let method = call.args.first().cloned().unwrap_or_default();
        let mut stderr = method;
        stderr.extend_from_slice(b": error: driver refused (ERR_STORAGE_READ)\n");
        PosixAnswer {
            rc: 2,
            stdout: Vec::new(),
            stderr,
        }
    }
}

#[test]
fn a_failed_rhythm_read_is_carried_as_its_call_and_storage_line() {
    let root = drawer("failing-driver");
    let (opened, mut edge) = common::opened(&root);
    edge.driver = Some(DriverSeam(Arc::new(FailingDriver)));
    let store = ctx_loop::store::Store::open(&opened, &edge, b"rhythm");
    let want = ReadFailure {
        call: ReadCall::List,
        failed: ReadFailed {
            code: 2,
            line: b"store.list: error: driver refused (ERR_STORAGE_READ)\n".to_vec(),
        },
    };
    assert_eq!(records(&store), Err(want.clone()));
    assert_eq!(text(&store, b"probe"), Err(want.clone()));
    assert_eq!(catalog(&store), Err(want.clone()));
    assert_eq!(present(&store), Err(want.clone()));
    assert_eq!(steps(&store, b"probe"), Err(want.clone()));
    assert_eq!(in_force(&store, Some(b"probe")), Err(want));
    remove_tree(&root);
}
