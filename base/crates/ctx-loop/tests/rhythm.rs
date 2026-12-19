//! The rhythm's answer: the loop reads the effective workspace file and the builtin copy, and the
//! core's question is answered with the steps; the catalog, locate, parse, text, in_force, and
//! present rules hold the grammar defects, shadows, origins, copies, skips, and CRLF bytes. No
//! module, no rhythm.

#![cfg(test)]

use ctx_core::contract::{RhythmAnswer, RhythmInForce, RhythmOrigin, RhythmText};
use ctx_loop::rhythm::{
    all, builtin_present, catalog, extension_present, in_force, locate, parse, present, steps,
    text, Origin, Source,
};
use ctx_storage::sys::{is_dir, mkdir_p, path_of, q, remove_tree};

fn scratch(name: &str) -> Vec<u8> {
    let root = q(&[
        env!("CARGO_MANIFEST_DIR").as_bytes(),
        b"/../../../.contexture/tmp/core-tests-lanes-rhythm/loop-",
        name.as_bytes(),
        b"-",
        std::process::id().to_string().as_bytes(),
    ]);
    remove_tree(&root);
    mkdir_p(&root);
    root
}

fn put(path: &[u8], text: &[u8]) {
    if let Some(slash) = path.iter().rposition(|&c| c == b'/') {
        mkdir_p(&path[..slash]);
    }
    std::fs::write(path_of(path), text).expect("the file");
}

fn rel(root: &[u8], path: &[u8]) -> Vec<u8> {
    q(&[root, b"/", path])
}

fn module(root: &[u8]) {
    put(
        &rel(root, b".contexture/modules/rhythm/module"),
        b"# module\n",
    );
}

fn ws(root: &[u8], file: &str, text: &[u8]) {
    let p = q(&[root, b"/.contexture/rhythms/", file.as_bytes()]);
    put(&p, text);
}

fn ext(root: &[u8], file: &str, text: &[u8]) {
    let p = q(&[root, b"/.contexture/extensions/rhythms/", file.as_bytes()]);
    put(&p, text);
}

fn probe_steps() -> Vec<(u64, Vec<u8>, Vec<u8>)> {
    vec![
        (1, b"OPEN".to_vec(), b"open it".to_vec()),
        (2, b"CLOSE".to_vec(), b"close it".to_vec()),
    ]
}

#[test]
fn an_uninstalled_rhythm_module_answers_no_such_rhythm() {
    let root = scratch("absent");
    assert_eq!(steps(&root, b"probe"), RhythmAnswer::Missing);
}

#[test]
fn the_workspace_copy_answers_its_declared_name_and_steps() {
    let root = scratch("workspace");
    module(&root);
    put(
        &q(&[&root, b"/.contexture/modules/rhythm/module"]),
        b"# module\n",
    );
    put(
        &q(&[&root, b"/.contexture/rhythms/probe.md"]),
        b"@rhythm probe\n  use when: a case needs it\n  1. OPEN: open it\n  2. CLOSE: close it\n",
    );
    match steps(&root, b"probe") {
        RhythmAnswer::Steps { declared, steps } => {
            assert_eq!(declared, b"probe".to_vec());
            assert_eq!(
                steps
                    .into_iter()
                    .map(|s| (s.step, s.gate, s.outcome))
                    .collect::<Vec<_>>(),
                probe_steps()
            );
        }
        other => panic!("expected the steps, got {other:?}"),
    }
    assert_eq!(steps(&root, b"nosuch"), RhythmAnswer::Missing);
}

#[test]
fn the_builtin_authoring_rhythm_answers_its_eight_steps() {
    let root = scratch("builtin");
    module(&root);
    match steps(&root, b"authoring") {
        RhythmAnswer::Steps { declared, steps } => {
            assert_eq!(declared, b"authoring".to_vec());
            assert_eq!(steps.len(), 8);
        }
        other => panic!("expected the steps, got {other:?}"),
    }
}

// V-d [modules-r20]
#[test]
fn an_absent_workspace_root_answers_the_extension_rhythms_and_builtin() {
    let root = scratch("absent-ws");
    module(&root);
    ext(
        &root,
        "extprobe.md",
        b"@rhythm extprobe\n  use when: the suite needs an extension index line\n  activation: propose\n  1. GO: the gate\n",
    );
    assert!(!is_dir(&q(&[&root, b"/.contexture/rhythms"])));
    let (names, skipped) = all(&root);
    assert_eq!(
        names,
        vec![b"extprobe".to_vec(), b"authoring".to_vec()],
        "the extension rhythm then the builtin authoring rhythm alone"
    );
    assert!(skipped.is_empty());
    let c = catalog(&root);
    assert_eq!(c.rhythms.len(), 2);
    let line = &c.rhythms[0];
    assert_eq!(line.name, b"extprobe".to_vec());
    assert_eq!(line.origin, RhythmOrigin::Extension);
    assert!(line.extension_copy);
    assert!(!line.builtin_copy);
    assert!(line.defects.is_empty());
    assert_eq!(
        line.use_when,
        b"the suite needs an extension index line".to_vec()
    );
    assert_eq!(line.activation, b"propose".to_vec());
    let builtin = &c.rhythms[1];
    assert_eq!(builtin.name, b"authoring".to_vec());
    assert_eq!(builtin.origin, RhythmOrigin::Builtin);
    assert!(!builtin.extension_copy);
    assert!(builtin.builtin_copy);
    assert!(builtin.defects.is_empty());
    assert_eq!(builtin.activation, b"propose".to_vec());
    assert!(builtin
        .use_when
        .starts_with(b"a human wants a new extension"));
    match steps(&root, b"extprobe") {
        RhythmAnswer::Steps { declared, steps } => {
            assert_eq!(declared, b"extprobe".to_vec());
            assert_eq!(steps.len(), 1);
            assert_eq!(steps[0].gate, b"GO".to_vec());
        }
        other => panic!("expected the extension rhythm's steps, got {other:?}"),
    }
    assert_eq!(
        text(&root, b"extprobe"),
        RhythmText::Text(
            b"@rhythm extprobe\n  use when: the suite needs an extension index line\n  activation: propose\n  1. GO: the gate\n"
                .to_vec()
        )
    );
}

// BG1 [modules-r20]
#[test]
fn both_rhythm_roots_absent_catalog_lists_the_builtin_authoring_alone() {
    let root = scratch("both-absent");
    module(&root);
    assert!(!is_dir(&q(&[&root, b"/.contexture/rhythms"])));
    assert!(!is_dir(&q(&[&root, b"/.contexture/extensions/rhythms"])));
    let (names, skipped) = all(&root);
    assert_eq!(names, vec![b"authoring".to_vec()]);
    assert!(skipped.is_empty());
    let c = catalog(&root);
    assert_eq!(c.rhythms.len(), 1);
    let builtin = &c.rhythms[0];
    assert_eq!(builtin.name, b"authoring".to_vec());
    assert_eq!(builtin.origin, RhythmOrigin::Builtin);
    assert!(!builtin.extension_copy);
    assert!(builtin.builtin_copy);
    assert!(builtin.defects.is_empty());
    assert_eq!(
        builtin.use_when,
        b"a human wants a new extension or wants to change one, from a declarations-only idea to a program that ships".to_vec()
    );
    assert_eq!(builtin.activation, b"propose".to_vec());
    assert_eq!(in_force(&root, None), RhythmInForce::Present);
    match in_force(&root, Some(b"authoring")) {
        RhythmInForce::Steps { declared, steps } => {
            assert_eq!(declared, b"authoring".to_vec());
            assert_eq!(steps.len(), 8);
        }
        other => panic!("expected the builtin's steps, got {other:?}"),
    }
}

// LR-37 [modules-r20]
#[test]
fn catalog_answers_origins_copies_shadows_and_skips() {
    let root = scratch("catalog");
    module(&root);
    let probe = b"@rhythm probe\n  use when: the suite needs it\n  activation: propose\n  1. OPEN: open it\n  2. CLOSE: close it\n";
    ws(&root, "probe.md", probe);
    ws(
        &root,
        "work.md",
        b"@rhythm work\n  use when: the workspace work\n  activation: propose\n  1. GO: the workspace go\n",
    );
    ext(
        &root,
        "work.md",
        b"@rhythm elsewhere\n  use when: the installed work\n  activation: banana\n  1. lower: the installed go\n",
    );
    ext(
        &root,
        "extprobe.md",
        b"@rhythm extprobe\n  use when: the extension probe\n  1. GO: the extension go\n",
    );
    ext(
        &root,
        "authoring.md",
        b"@rhythm authoring\n  use when: the installed authoring\n  activation: auto\n  1. WHAT: the installed what\n",
    );
    ws(&root, "plain.md", b"# notes\n  use when: never listed\n");
    ws(
        &root,
        "dotted.flow.md",
        b"@rhythm dotted.flow\n  use when: u\n  1. GO: the gate\n",
    );
    ws(&root, "noise.old.md", b"# no rhythm here\n");
    ext(&root, "quiet.md", b"# no rhythm here either\n");
    ext(
        &root,
        "my flow.md",
        b"@rhythm my flow\n  use when: u\n  1. GO: the gate\n",
    );
    ext(&root, "readme.txt", b"not a rhythm\n");
    let (names, skips) = all(&root);
    assert_eq!(
        names,
        vec![
            b"probe".to_vec(),
            b"work".to_vec(),
            b"authoring".to_vec(),
            b"extprobe".to_vec(),
        ],
        "the workspace's names, then the unshadowed extension names, then the builtin authoring after the roots"
    );
    let skip_pairs = skips;
    assert_eq!(
        skip_pairs,
        vec![
            (&b"badname"[..], b"dotted.flow".to_vec(), Origin::Workspace),
            (&b"skipped"[..], b"plain".to_vec(), Origin::Workspace),
            (&b"badname"[..], b"my flow".to_vec(), Origin::Extension),
            (&b"skipped"[..], b"quiet".to_vec(), Origin::Extension),
        ],
        "a file without an @rhythm line is skipped, a badname holding one warns, and the shadowed extension work is never checked"
    );
    let c = catalog(&root);
    assert_eq!(
        c.rhythms.iter().map(|r| r.name.clone()).collect::<Vec<_>>(),
        vec![
            b"probe".to_vec(),
            b"work".to_vec(),
            b"authoring".to_vec(),
            b"extprobe".to_vec(),
        ]
    );
    let probe_line = &c.rhythms[0];
    assert_eq!(probe_line.origin, RhythmOrigin::Workspace);
    assert!(!probe_line.extension_copy);
    assert!(!probe_line.builtin_copy);
    assert!(probe_line.defects.is_empty());
    assert_eq!(probe_line.use_when, b"the suite needs it".to_vec());
    assert_eq!(probe_line.activation, b"propose".to_vec());

    let work_line = &c.rhythms[1];
    assert_eq!(work_line.origin, RhythmOrigin::Workspace);
    assert!(
        work_line.extension_copy,
        "the workspace copy shadows the extension work"
    );
    assert!(!work_line.builtin_copy);
    assert_eq!(work_line.use_when, b"the workspace work".to_vec());
    assert!(
        work_line.defects.is_empty(),
        "the shadowed extension copy's name and activation defects are never checked: {:?}",
        work_line.defects
    );

    let authoring_line = &c.rhythms[2];
    assert_eq!(authoring_line.origin, RhythmOrigin::Extension);
    assert!(authoring_line.extension_copy);
    assert!(
        authoring_line.builtin_copy,
        "the extension copy shadows the builtin"
    );
    assert_eq!(authoring_line.use_when, b"the installed authoring".to_vec());
    assert_eq!(authoring_line.activation, b"auto".to_vec());
    assert!(authoring_line.defects.is_empty());

    let extprobe_line = &c.rhythms[3];
    assert_eq!(extprobe_line.origin, RhythmOrigin::Extension);
    assert!(extprobe_line.extension_copy);
    assert!(!extprobe_line.builtin_copy);
    assert_eq!(extprobe_line.activation, Vec::<u8>::new());
    assert!(extprobe_line.defects.is_empty());

    let skip_view: Vec<(Vec<u8>, RhythmOrigin, bool)> = c
        .skipped
        .iter()
        .map(|s| (s.name.clone(), s.origin, s.holds_rhythm))
        .collect();
    assert_eq!(
        skip_view,
        vec![
            (b"dotted.flow".to_vec(), RhythmOrigin::Workspace, true),
            (b"plain".to_vec(), RhythmOrigin::Workspace, false),
            (b"my flow".to_vec(), RhythmOrigin::Extension, true),
            (b"quiet".to_vec(), RhythmOrigin::Extension, false),
        ]
    );
    assert!(
        !c.skipped.iter().any(|s| s.name == b"work".to_vec()),
        "the shadowed extension work is passed over in silence"
    );
}

// LR-38 [modules-r20]
#[test]
fn the_builtin_authoring_lists_after_both_roots_and_is_shadowed_by_either_copy() {
    let root = scratch("builtin-order");
    module(&root);
    ws(
        &root,
        "alpha.md",
        b"@rhythm alpha\n  use when: a\n  1. GO: x\n",
    );
    ext(
        &root,
        "beta.md",
        b"@rhythm beta\n  use when: b\n  1. GO: x\n",
    );
    let (names, _) = all(&root);
    assert_eq!(
        names,
        vec![b"alpha".to_vec(), b"beta".to_vec(), b"authoring".to_vec()],
        "the builtin authoring rhythm lists after both roots"
    );
    let c = catalog(&root);
    assert_eq!(c.rhythms.len(), 3);
    assert_eq!(c.rhythms[0].origin, RhythmOrigin::Workspace);
    assert_eq!(c.rhythms[1].origin, RhythmOrigin::Extension);
    let builtin = &c.rhythms[2];
    assert_eq!(builtin.name, b"authoring".to_vec());
    assert_eq!(builtin.origin, RhythmOrigin::Builtin);
    assert!(!builtin.extension_copy);
    assert!(builtin.builtin_copy);
    assert!(builtin.defects.is_empty());
    let text = match text(&root, b"authoring") {
        RhythmText::Text(body) => body,
        other => panic!("expected the builtin's text, got {other:?}"),
    };
    assert!(text.starts_with(b"@rhythm authoring\n"));
    assert!(String::from_utf8_lossy(&text).contains("  8. REFRESH:"));
    match steps(&root, b"authoring") {
        RhythmAnswer::Steps { declared, steps } => {
            assert_eq!(declared, b"authoring".to_vec());
            assert_eq!(steps.len(), 8);
            assert_eq!(steps[0].step, 1);
            assert_eq!(steps[0].gate, b"WHAT".to_vec());
        }
        other => panic!("expected the builtin's steps, got {other:?}"),
    }

    // a workspace copy shadows the builtin: the builtin line is not listed a second time
    let root = scratch("builtin-ws-shadow");
    module(&root);
    ws(
        &root,
        "authoring.md",
        b"@rhythm authoring\n  use when: the workspace replaces the builtin flow\n  1. WHAT: the workspace what\n",
    );
    let (names, skipped) = all(&root);
    assert_eq!(names, vec![b"authoring".to_vec()]);
    assert!(skipped.is_empty());
    let c = catalog(&root);
    assert_eq!(c.rhythms.len(), 1);
    let line = &c.rhythms[0];
    assert_eq!(line.origin, RhythmOrigin::Workspace);
    assert!(!line.extension_copy);
    assert!(line.builtin_copy);
    assert_eq!(
        line.use_when,
        b"the workspace replaces the builtin flow".to_vec()
    );
    match steps(&root, b"authoring") {
        RhythmAnswer::Steps { declared, steps } => {
            assert_eq!(declared, b"authoring".to_vec());
            assert_eq!(steps.len(), 1);
            assert_eq!(steps[0].outcome, b"the workspace what".to_vec());
        }
        other => panic!("expected the workspace authoring's steps, got {other:?}"),
    }

    // an extension copy alone shadows the builtin and is the effective copy
    let root = scratch("builtin-ext-shadow");
    module(&root);
    ext(
        &root,
        "authoring.md",
        b"@rhythm authoring\n  use when: the installed replaces the builtin flow\n  1. WHAT: the installed what\n",
    );
    let (names, skipped) = all(&root);
    assert_eq!(names, vec![b"authoring".to_vec()]);
    assert!(skipped.is_empty());
    let c = catalog(&root);
    assert_eq!(c.rhythms.len(), 1);
    let line = &c.rhythms[0];
    assert_eq!(line.origin, RhythmOrigin::Extension);
    assert!(line.extension_copy);
    assert!(line.builtin_copy);
    assert_eq!(
        line.use_when,
        b"the installed replaces the builtin flow".to_vec()
    );
}

#[test]
fn parse_reports_each_grammar_defect_once_and_crlf_reads_alike() {
    let valid = b"@rhythm probe\n  use when: the suite needs it\n  activation: auto\n  1. OPEN: open it\n  2. CLOSE: close it\n";
    let p = parse(valid, b"probe");
    assert_eq!(p.declared, b"probe".to_vec());
    assert_eq!(p.use_when, b"the suite needs it".to_vec());
    assert_eq!(p.activation, b"auto".to_vec());
    assert_eq!(p.steps, probe_steps());
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    assert!(p.has_use && p.has_activation);

    let crlf: Vec<u8> = String::from_utf8_lossy(valid)
        .replace('\n', "\r\n")
        .into_bytes();
    let c = parse(&crlf, b"probe");
    assert_eq!(c.declared, p.declared);
    assert_eq!(c.use_when, p.use_when);
    assert_eq!(c.activation, p.activation);
    assert_eq!(c.steps, p.steps);
    assert!(c.defects.is_empty());
    // a CRLF file is found as holding a rhythm and parses alike through the roots
    let root = scratch("crlf-file");
    module(&root);
    put(&q(&[&root, b"/.contexture/rhythms/probe.md"]), &crlf);
    match steps(&root, b"probe") {
        RhythmAnswer::Steps { declared, steps } => {
            assert_eq!(declared, b"probe".to_vec());
            assert_eq!(
                steps
                    .into_iter()
                    .map(|s| (s.step, s.gate, s.outcome))
                    .collect::<Vec<_>>(),
                probe_steps()
            );
        }
        other => panic!("expected the CRLF rhythm's steps, got {other:?}"),
    }
    assert_eq!(catalog(&root).rhythms[0].name, b"probe".to_vec());
    assert_eq!(text(&root, b"probe"), RhythmText::Text(crlf));

    // no use when line
    let p = parse(
        b"@rhythm probe\n  activation: propose\n  1. GO: x\n",
        b"probe",
    );
    assert_eq!(p.defects, vec![b"no use when line".to_vec()]);
    // activation other than propose or auto
    let p = parse(
        b"@rhythm probe\n  use when: u\n  activation: banana\n  1. GO: x\n",
        b"probe",
    );
    assert_eq!(
        p.defects,
        vec![b"activation 'banana' is neither propose nor auto, read as propose".to_vec()]
    );
    assert_eq!(p.activation, b"banana".to_vec());
    // @rhythm name mismatch
    let p = parse(b"@rhythm other\n  use when: u\n  1. GO: x\n", b"probe");
    assert_eq!(p.declared, b"other".to_vec());
    assert_eq!(p.defects, vec![b"its @rhythm line names 'other'".to_vec()]);
    // no @rhythm line at all
    let p = parse(b"# notes\n  use when: u\n  1. GO: x\n", b"probe");
    assert_eq!(p.declared, Vec::<u8>::new());
    assert_eq!(p.defects, vec![b"its @rhythm line names ''".to_vec()]);
    // break in 1 to N order
    let p = parse(
        b"@rhythm probe\n  use when: u\n  1. GO: x\n  3. END: y\n",
        b"probe",
    );
    assert_eq!(
        p.defects,
        vec![b"the steps break their 1 to N order at step 3".to_vec()]
    );
    // a gate outside the grammar is counted once and never also a gap
    let p = parse(
        b"@rhythm probe\n  use when: u\n  1. GO: x\n  3. lower: y\n",
        b"probe",
    );
    assert_eq!(
        p.defects,
        vec![b"step 3 gate 'lower' is outside the stamp grammar".to_vec()],
        "one defect, the gate, and no order break too"
    );
    let p = parse(b"@rhythm probe\n  use when: u\n  1. lower: x\n", b"probe");
    assert_eq!(
        p.defects,
        vec![b"step 1 gate 'lower' is outside the stamp grammar".to_vec()]
    );
    // no step line
    let p = parse(b"@rhythm probe\n  use when: u\n", b"probe");
    assert_eq!(p.defects, vec![b"no step line".to_vec()]);
    // a missing activation reads propose with no warning
    let p = parse(b"@rhythm probe\n  use when: u\n  1. GO: x\n", b"probe");
    assert!(p.defects.is_empty(), "{:?}", p.defects);
    assert!(!p.has_activation);
    assert_eq!(p.activation, Vec::<u8>::new());
}

#[test]
fn locate_and_text_choose_the_workspace_extension_then_builtin_copy() {
    let root = scratch("locate");
    module(&root);
    assert!(locate(&root, b"probe").is_none());
    assert_eq!(text(&root, b"probe"), RhythmText::Missing);
    match locate(&root, b"authoring") {
        Some((Source::Builtin(body), Origin::Builtin, false)) => {
            assert!(body.starts_with(b"@rhythm authoring\n"));
        }
        _ => panic!("expected the builtin authoring copy"),
    }
    let builtin_text = match text(&root, b"authoring") {
        RhythmText::Text(body) => body,
        other => panic!("expected the builtin's text, got {other:?}"),
    };
    assert!(builtin_text.starts_with(b"@rhythm authoring\n"));

    let ws_body = b"@rhythm probe\n  use when: the workspace probe\n  activation: propose\n  1. OPEN: ws open\n";
    let ext_body = b"@rhythm probe\n  use when: the extension probe\n  activation: auto\n  1. OPEN: ext open\n";
    ws(&root, "probe.md", ws_body);
    ext(&root, "probe.md", ext_body);
    assert!(extension_present(&root, b"probe"));
    assert!(builtin_present(b"authoring"));
    assert!(!builtin_present(b"probe"));
    match locate(&root, b"probe") {
        Some((Source::File(path), Origin::Workspace, true)) => {
            assert_eq!(path, q(&[&root, b"/.contexture/rhythms/probe.md"]));
        }
        _ => panic!("expected the workspace copy shadowing the extension"),
    }
    assert_eq!(text(&root, b"probe"), RhythmText::Text(ws_body.to_vec()));
    match steps(&root, b"probe") {
        RhythmAnswer::Steps { declared, steps } => {
            assert_eq!(declared, b"probe".to_vec());
            assert_eq!(steps[0].outcome, b"ws open".to_vec());
        }
        other => panic!("expected the workspace steps, got {other:?}"),
    }

    // a workspace file holding no @rhythm line is not effective: the extension copy is
    ws(&root, "probe.md", b"# notes only\n");
    match locate(&root, b"probe") {
        Some((Source::File(path), Origin::Extension, false)) => {
            assert_eq!(
                path,
                q(&[&root, b"/.contexture/extensions/rhythms/probe.md"])
            );
        }
        _ => panic!("expected the extension copy alone"),
    }
    assert_eq!(text(&root, b"probe"), RhythmText::Text(ext_body.to_vec()));
    match steps(&root, b"probe") {
        RhythmAnswer::Steps { declared, steps } => {
            assert_eq!(declared, b"probe".to_vec());
            assert_eq!(steps[0].outcome, b"ext open".to_vec());
        }
        other => panic!("expected the extension steps, got {other:?}"),
    }

    // a CRLF extension file is read as its bytes and parsed alike
    let ext_crlf: Vec<u8> = String::from_utf8_lossy(ext_body)
        .replace('\n', "\r\n")
        .into_bytes();
    ext(&root, "probe.md", &ext_crlf);
    assert_eq!(text(&root, b"probe"), RhythmText::Text(ext_crlf));
    match steps(&root, b"probe") {
        RhythmAnswer::Steps { declared, steps } => {
            assert_eq!(declared, b"probe".to_vec());
            assert_eq!(steps[0].gate, b"OPEN".to_vec());
            assert_eq!(steps[0].outcome, b"ext open".to_vec());
        }
        other => panic!("expected the CRLF extension steps, got {other:?}"),
    }
}

#[test]
fn present_probes_the_workspace_and_base_module_paths_and_in_force_answers_its_presence() {
    let root = scratch("present");
    assert!(!present(&root));
    assert_eq!(in_force(&root, None), RhythmInForce::Absent);
    assert_eq!(in_force(&root, Some(b"probe")), RhythmInForce::Absent);
    assert_eq!(steps(&root, b"probe"), RhythmAnswer::Missing);
    assert_eq!(text(&root, b"probe"), RhythmText::Missing);

    // the base mirror module marker is enough for presence
    put(
        &rel(&root, b"base/.contexture/modules/rhythm/module"),
        b"# module\n",
    );
    assert!(present(&root));
    assert_eq!(in_force(&root, None), RhythmInForce::Present);
    assert_eq!(in_force(&root, Some(b"probe")), RhythmInForce::Missing);

    // the workspace module marker too, with the rhythm file answering steps
    let root = scratch("present-ws");
    module(&root);
    assert!(present(&root));
    assert_eq!(in_force(&root, None), RhythmInForce::Present);
    assert_eq!(in_force(&root, Some(b"probe")), RhythmInForce::Missing);
    ws(
        &root,
        "probe.md",
        b"@rhythm probe\n  use when: u\n  1. OPEN: open it\n  2. CLOSE: close it\n",
    );
    match in_force(&root, Some(b"probe")) {
        RhythmInForce::Steps { declared, steps } => {
            assert_eq!(declared, b"probe".to_vec());
            assert_eq!(
                steps
                    .into_iter()
                    .map(|s| (s.step, s.gate, s.outcome))
                    .collect::<Vec<_>>(),
                probe_steps()
            );
        }
        other => panic!("expected the rhythm's steps, got {other:?}"),
    }
}
