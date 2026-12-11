//! The rhythm's answer: the loop reads the effective workspace file and the builtin copy, and the
//! core's question is answered with the steps; no module, no rhythm.

#![cfg(test)]

use ctx_core::contract::RhythmAnswer;
use ctx_storage::sys::{mkdir_p, path_of, q, remove_tree};

fn scratch(name: &str) -> Vec<u8> {
    let root = q(&[
        env!("CARGO_MANIFEST_DIR").as_bytes(),
        b"/../../../.contexture/tmp/entries-record/rhythm-",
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

#[test]
fn an_uninstalled_rhythm_module_answers_no_such_rhythm() {
    let root = scratch("absent");
    assert_eq!(
        ctx_loop::rhythm::steps(&root, b"probe"),
        RhythmAnswer::Missing
    );
}

#[test]
fn the_workspace_copy_answers_its_declared_name_and_steps() {
    let root = scratch("workspace");
    put(
        &q(&[&root, b"/.contexture/modules/rhythm/module"]),
        b"# module\n",
    );
    put(
        &q(&[&root, b"/.contexture/rhythms/probe.md"]),
        b"@rhythm probe\n  use when: a case needs it\n  1. OPEN: open it\n  2. CLOSE: close it\n",
    );
    match ctx_loop::rhythm::steps(&root, b"probe") {
        RhythmAnswer::Steps { declared, steps } => {
            assert_eq!(declared, b"probe".to_vec());
            let pairs: Vec<(u64, Vec<u8>, Vec<u8>)> = steps
                .into_iter()
                .map(|s| (s.step, s.gate, s.outcome))
                .collect();
            assert_eq!(
                pairs,
                vec![
                    (1, b"OPEN".to_vec(), b"open it".to_vec()),
                    (2, b"CLOSE".to_vec(), b"close it".to_vec())
                ]
            );
        }
        other => panic!("expected the steps, got {other:?}"),
    }
    assert_eq!(
        ctx_loop::rhythm::steps(&root, b"nosuch"),
        RhythmAnswer::Missing
    );
}

#[test]
fn the_builtin_authoring_rhythm_answers_its_eight_steps() {
    let root = scratch("builtin");
    put(
        &q(&[&root, b"/.contexture/modules/rhythm/module"]),
        b"# module\n",
    );
    match ctx_loop::rhythm::steps(&root, b"authoring") {
        RhythmAnswer::Steps { declared, steps } => {
            assert_eq!(declared, b"authoring".to_vec());
            assert_eq!(steps.len(), 8);
        }
        other => panic!("expected the steps, got {other:?}"),
    }
}
