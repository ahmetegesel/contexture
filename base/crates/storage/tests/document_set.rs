//! The unit declaration's data file read through the storage crate's public datafile and
//! keyrule APIs: the shipped declaration names its record root, fallback, suffix and record key
//! pattern `<unit...>` with no old document or unsearched rules, while a declaration naming the
//! state alone still admits state and leaves every other artifact key outside its document set.
//! No storage driver, file read, or process: fixed declarations and key strings.

#![cfg(test)]

use ctx_storage::datafile::{self, Declaration, Want};
use ctx_storage::keyrule::{admits, segments};

const SHIPPED: &str = include_str!("../../../.contexture/modules/unit/data");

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
fn the_shipped_unit_declaration_carries_no_old_document_or_unsearched_rules() {
    let shipped = parse(SHIPPED);
    assert_eq!(shipped.root, b".contexture/units");
    assert_eq!(shipped.fallback, b".contexture/sessions");
    assert_eq!(shipped.suffix, b".md");
    assert_eq!(shipped.key, b"<unit...>");
    assert_eq!(shipped.documents.len(), 0);
    assert!(shipped.unsearched.is_empty());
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
    assert!(!wire.contains("@unsearched\t"));
    assert!(!wire.contains("@field\t"));
    // The key pattern admits both the old document keys and the new record keys.
    for key in ARTIFACTS
        .iter()
        .chain(["u-a/scope/one", "u-a/finding/TWO", "u-a/lane/l1/journal/e1"].iter())
    {
        assert!(
            ctx_storage::keyrule::pattern_admits(&shipped.key, key.as_bytes()),
            "the shipped key pattern admits {key}"
        );
    }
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
    assert!(shipped.documents.is_empty() && shipped.unsearched.is_empty());
}
