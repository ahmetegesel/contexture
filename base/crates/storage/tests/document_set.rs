//! The unit declaration's document set read through the storage crate's public datafile and
//! keyrule APIs: the shipped seven unsearched lines and the eleven document rules admit exactly
//! the same unit artifact keys and classify stray, lane scratch, and outside keys alike; a
//! declaration naming the state alone admits state and leaves every other artifact key outside.
//! No storage driver, file read, or process: fixed declarations and key strings.

#![cfg(test)]

use ctx_storage::datafile::{self, Declaration, Want};
use ctx_storage::keyrule::{admits, segments};

const SHIPPED: &str = include_str!("../../../.contexture/modules/unit/data");

const RULES: &str = "root: .contexture/units\n\
fallback_root: .contexture/sessions\n\
suffix: .md\n\
key: <unit>/<path...>\n\
search: documents\n\
document: <unit>/backlog backlog session -\n\
document: <unit>/backlog backlog task @task\n\
document: <unit>/knowledge knowledge session -\n\
document: <unit>/knowledge knowledge finding @finding\n\
document: <unit>/journal journal session -\n\
document: <unit>/journal journal entry @entry\n\
document: <unit>/journal journal session @anchor\n\
document: <unit>/lanes/<lane>/recipe lane_recipe lane -\n\
document: <unit>/lanes/<lane>/journal lane_journal lane -\n\
document: <unit>/lanes/<lane>/journal lane_journal lane_entry @entry\n\
document: <unit>/lanes/<lane>/report lane_report lane -\n\
unsearched: <unit>/state\n";

const STATE_ONLY: &str = "root: .contexture/units\n\
fallback_root: .contexture/sessions\n\
suffix: .md\n\
key: <unit>/<path...>\n\
unsearched: <unit>/state\n";

const ARTIFACTS: [&str; 7] = [
    "u-a/state",
    "u-a/backlog",
    "u-a/knowledge",
    "u-a/journal",
    "u-a/lanes/l1/recipe",
    "u-a/lanes/l1/journal",
    "u-a/lanes/l1/report",
];

const OUTSIDE: [&str; 5] = [
    "u-a/stray",
    "u-a/lanes/l1/scratch.md",
    "u-a/notes/extra",
    "u-a/state/extra",
    "u-a/lanes/l1/other",
];

fn parse(text: &str) -> Declaration {
    datafile::parse(text.as_bytes(), b"data", b"unit", false)
        .unwrap_or_else(|e| panic!("declaration refused: {}", String::from_utf8_lossy(&e)))
}

/// The patterns the posix driver reads from `store-data --with-unsearched`: each document
/// rule's key pattern, then each unsearched line, in declaration order.
fn document_patterns(d: &Declaration) -> Vec<Vec<u8>> {
    let mut out: Vec<Vec<u8>> = Vec::new();
    for rule in &d.documents {
        let pat = rule.split(|&c| c == b'\t').next().unwrap_or_default();
        if !pat.is_empty() {
            out.push(pat.to_vec());
        }
    }
    for u in &d.unsearched {
        out.push(u.clone());
    }
    out
}

fn in_set(d: &Declaration, key: &[u8]) -> bool {
    let ks = segments(key);
    document_patterns(d)
        .iter()
        .any(|p| admits(&segments(p), &ks))
}

// TR-35 [the-record-r-swp02, the-engine-r-lf7vr]
#[test]
fn the_seven_unsearched_lines_and_the_eleven_document_rules_admit_the_same_unit_artifacts() {
    let shipped = parse(SHIPPED);
    assert_eq!(shipped.documents.len(), 0);
    assert_eq!(
        shipped.unsearched,
        vec![
            b"<unit>/state".to_vec(),
            b"<unit>/backlog".to_vec(),
            b"<unit>/knowledge".to_vec(),
            b"<unit>/journal".to_vec(),
            b"<unit>/lanes/<lane>/recipe".to_vec(),
            b"<unit>/lanes/<lane>/journal".to_vec(),
            b"<unit>/lanes/<lane>/report".to_vec(),
        ]
    );
    let rules = parse(RULES);
    assert_eq!(rules.documents.len(), 11);
    assert_eq!(rules.unsearched, vec![b"<unit>/state".to_vec()]);
    for key in ARTIFACTS {
        assert!(
            in_set(&shipped, key.as_bytes()),
            "the shipped declaration admits {key}"
        );
        assert!(
            in_set(&rules, key.as_bytes()),
            "the document rules admit {key}"
        );
    }
    for key in OUTSIDE {
        assert!(
            !in_set(&shipped, key.as_bytes()),
            "the shipped declaration refuses {key}"
        );
        assert!(
            !in_set(&rules, key.as_bytes()),
            "the document rules refuse {key}"
        );
    }
    for key in ARTIFACTS.iter().chain(OUTSIDE.iter()) {
        assert_eq!(
            in_set(&shipped, key.as_bytes()),
            in_set(&rules, key.as_bytes()),
            "{key} is classified alike by the two declarations"
        );
    }
    let wire = datafile::answer(
        &shipped,
        b".contexture/modules/unit/data",
        Want {
            fallback: false,
            unsearched: true,
            fields: false,
        },
    );
    let wire = String::from_utf8(wire).expect("the answer is UTF-8");
    for pattern in &shipped.unsearched {
        let tagged = format!("@unsearched\t{}\n", String::from_utf8_lossy(pattern));
        assert!(
            wire.contains(&tagged),
            "the answer carries {tagged:?} for the driver"
        );
    }
    assert!(!wire.contains("@field\t"));
}

// TR-36 [the-record-r-swp02]
#[test]
fn a_state_only_declaration_admits_only_state_and_leaves_every_other_artifact_outside() {
    let state_only = parse(STATE_ONLY);
    assert_eq!(state_only.documents.len(), 0);
    assert_eq!(state_only.unsearched, vec![b"<unit>/state".to_vec()]);
    assert!(in_set(&state_only, b"u-a/state"));
    assert!(in_set(&state_only, b"u-b/state"));
    for key in &ARTIFACTS[1..] {
        assert!(
            !in_set(&state_only, key.as_bytes()),
            "the state-only declaration leaves {key} outside"
        );
    }
    for key in OUTSIDE {
        assert!(
            !in_set(&state_only, key.as_bytes()),
            "the state-only declaration leaves {key} outside"
        );
    }
    let shipped = parse(SHIPPED);
    for key in ARTIFACTS {
        assert!(
            in_set(&shipped, key.as_bytes()),
            "the shipped declaration admits {key} where the state-only one does not"
        );
    }
}
