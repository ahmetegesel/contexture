//! The conversion's renames, drop counts, failure fix instructions, and wire shape, plus the
//! split's collision counters and case-twin guard.
#![cfg(test)]

use docs_core::address::normalize_old_address;
use docs_core::convert;
use docs_core::grammar::Grammar;
use docs_core::split;

fn grammar() -> Grammar {
    let text = include_str!("../../../../.contexture/extensions/modules/docs/scripts/doc.grammar");
    Grammar::parse(text).expect("grammar")
}

fn keys(doc: &split::SplitDoc) -> Vec<String> {
    doc.pieces.iter().map(|p| p.key.clone()).collect()
}

fn rule_doc(slug: &str, id: &str) -> Vec<u8> {
    format!(
        "@doc conventions {slug}\n  repo: r\n  description: \"Conventions\"\n  sources: [src/**]\n  keywords: [rules]\n\n@rule {id}\n  directive: must\n  statement: \"Test it\"\n  status: followed\n  prevalence: universal\n  layer: repo\n  provenance: ratified\n  evidence: \"sym\"\n"
    )
    .into_bytes()
}

#[test]
fn entry_key_collisions_take_the_lowest_counter_and_list_the_rename() {
    let g = grammar();
    let md = b"@doc capability demo\n  repo: r\n  description: \"A demo\"\n  sources: [src/**]\n  keywords: [demo]\n\n@dependencies\n  - target: a b\n    nature: internal\n    why: \"one\"\n  - target: a-b\n    nature: internal\n    why: \"two\"\n";
    let doc = split::parse_doc("r", "demo", md, &g, &[], None, false).expect("split");
    assert_eq!(
        keys(&doc),
        vec![
            "r/demo/dependencies/a-b".to_string(),
            "r/demo/dependencies/a-b-2".to_string()
        ]
    );
    assert!(doc.renames.contains(&(
        "docs#r/demo/dependencies/a b".to_string(),
        "r/demo/dependencies/a-b".to_string()
    )));
    assert!(doc.renames.contains(&(
        "docs#r/demo/dependencies/a-b".to_string(),
        "r/demo/dependencies/a-b-2".to_string()
    )));
    assert_eq!(
        normalize_old_address("docs#r/demo/dependencies/a b").expect("old"),
        "r/demo/dependencies/a-b"
    );
}

#[test]
fn rule_id_collisions_and_case_twins_take_counters() {
    let g = grammar();
    let md = b"@doc conventions conv\n  repo: r\n  description: \"Conventions\"\n  sources: [src/**]\n  keywords: [rules]\n\n@rule rust/tests\n  directive: must\n  statement: \"Test it\"\n  status: followed\n  prevalence: universal\n  layer: repo\n  provenance: ratified\n  evidence: \"sym\"\n\n@rule rust-tests\n  directive: must\n  statement: \"Also test it\"\n  status: followed\n  prevalence: universal\n  layer: repo\n  provenance: ratified\n  evidence: \"sym2\"\n";
    let doc = split::parse_doc("r", "conv", md, &g, &[], None, false).expect("split");
    assert_eq!(
        keys(&doc),
        vec![
            "r/conv/rule/rust-tests".to_string(),
            "r/conv/rule/rust-tests-2".to_string()
        ]
    );
    assert!(doc.renames.contains(&(
        "docs#r/conv/rule/rust/tests".to_string(),
        "r/conv/rule/rust-tests".to_string()
    )));
    assert!(doc.renames.contains(&(
        "docs#r/conv/rule/rust-tests".to_string(),
        "r/conv/rule/rust-tests-2".to_string()
    )));
    assert_eq!(
        normalize_old_address("docs#r/conv/rule/rust/tests").expect("old"),
        "r/conv/rule/rust-tests"
    );

    let md = b"@doc capability demo\n  repo: r\n  description: \"A demo\"\n  sources: [src/**]\n  keywords: [demo]\n\n@dependencies\n  - target: Store\n    nature: internal\n    why: \"one\"\n  - target: store\n    nature: internal\n    why: \"two\"\n";
    let doc = split::parse_doc("r", "demo", md, &g, &[], None, false).expect("case twin");
    assert_eq!(
        keys(&doc),
        vec![
            "r/demo/dependencies/Store".to_string(),
            "r/demo/dependencies/store-2".to_string()
        ]
    );
}

#[test]
fn exact_duplicate_input_keys_still_refuse() {
    let g = grammar();
    let md = b"@doc capability demo\n  repo: r\n  description: \"A demo\"\n  sources: [src/**]\n  keywords: [demo]\n\n@dependencies\n  - target: same\n    nature: internal\n    why: \"one\"\n  - target: same\n    nature: internal\n    why: \"two\"\n";
    let err = split::parse_doc("r", "demo", md, &g, &[], None, false).expect_err("duplicate");
    assert!(err.contains("appears twice"), "{err}");
}

#[test]
fn conversion_renames_colliding_docs_across_one_repo_in_store_order() {
    let g = grammar();
    let items = vec![
        (
            "r/-bad".to_string(),
            b"@doc capability -bad\n  repo: r\n  description: \"Bad slug\"\n  sources: [src/**]\n  keywords: [bad]\n"
                .to_vec(),
        ),
        (
            "r/xbad".to_string(),
            b"@doc capability xbad\n  repo: r\n  description: \"Plain slug\"\n  sources: [src/**]\n  keywords: [plain]\n"
                .to_vec(),
        ),
    ];
    let out = convert::convert(&g, &items);
    assert!(out.issues.is_empty(), "{:?}", out.issues);
    assert_eq!(out.wires.len(), 2);
    let first = String::from_utf8_lossy(&out.wires[0].wire);
    let second = String::from_utf8_lossy(&out.wires[1].wire);
    assert!(first.contains("address=r/xbad\n"), "{first}");
    assert!(second.contains("address=r/xbad-2\n"), "{second}");
    assert!(out
        .renames
        .contains(&("r/-bad".to_string(), "r/xbad".to_string())));
    assert!(out
        .renames
        .contains(&("r/xbad".to_string(), "r/xbad-2".to_string())));
    assert!(!first.contains("\n_born:"));
    assert!(!first.contains("\n_changed:"));
    assert!(!first.contains("\n_change:"));
    assert!(!first.contains("\n_version:"));
    assert!(!second.contains("\n_born:"));
    assert!(!second.contains("\n_change:"));
    assert!(!second.contains("\n_version:"));
}

#[test]
fn converted_wires_carry_no_mechanical_fields() {
    let g = grammar();
    let md = b"@doc capability demo\n  repo: r\n  description: \"A demo\"\n  sources: [src/**]\n  keywords: [demo]\n\n@dependencies\n  - target: a b\n    nature: internal\n    why: \"one\"\n  - target: a-b\n    nature: internal\n    why: \"two\"\n";
    let items = vec![("r/demo".to_string(), md.to_vec())];
    let out = convert::convert(&g, &items);
    assert!(out.issues.is_empty(), "{:?}", out.issues);
    assert_eq!(out.wires.len(), 1);
    let wire = String::from_utf8_lossy(&out.wires[0].wire);
    for field in ["\n_born:", "\n_changed:", "\n_change:", "\n_version:"] {
        assert!(!wire.contains(field), "wire carries {field}:\n{wire}");
    }
    assert!(
        !wire.contains(".000000Z"),
        "wire carries a timestamp:\n{wire}"
    );
    assert!(wire.contains("address=r/demo\n"));
    assert!(wire.contains("address=r/demo/dependencies/a-b\n"));
    assert!(wire.contains("address=r/demo/dependencies/a-b-2\n"));
    assert!(wire.contains("address=repo_version/r/version\n"));
    assert!(wire.contains("target: \"a b\"\n"));
    assert!(wire.contains("target: \"a-b\"\n"));
}

#[test]
fn conversion_counts_each_drop_kind_exactly() {
    let g = grammar();
    let md = b"@doc capability demo\n  repo: r\n  description: \"A demo\"\n  sources: [src/**,docs/**]\n  keywords: [demo]\n\n# a comment\n@see_also\n  - ref: zeta\n    why: \"z\"\n  - ref: alpha\n    why: \"a\"\n\n@responsibilities\n  - \"Zeta owns\"\n    id: demo-o-z\n  - \"Alpha owns\"\n    id: demo-o-a\n\n@contract\n\n@dependencies\n  - target: core\n    nature: \"internal\"\n    why: \"needed\"\n";
    let items = vec![("r/demo".to_string(), md.to_vec())];
    let out = convert::convert(&g, &items);
    assert!(out.issues.is_empty(), "{:?}", out.issues);
    assert_eq!(out.counts.comments, 1);
    assert_eq!(out.counts.blank_lines, 4);
    assert_eq!(out.counts.bare_markers, 1);
    assert_eq!(out.counts.author_order, 3);
    assert_eq!(out.counts.non_canonical, 2);
}

#[test]
fn conversion_passes_over_failing_docs_and_names_issues_with_docs_commands() {
    let g = grammar();
    let items = vec![
        ("r/one".to_string(), rule_doc("one", "rust/tests")),
        ("r/two".to_string(), rule_doc("two", "rust/tests")),
    ];
    let out = convert::convert(&g, &items);
    assert!(out
        .issues
        .iter()
        .any(|issue| issue.what == "duplicate rule id 'rust/tests' appears twice in repo 'r'"));
    assert!(out.issues.iter().any(|issue| issue
        .fix
        .contains("ctx docs write r two --replace --reason=\"fix duplicate rule id rust/tests\"")));
    for issue in &out.issues {
        assert!(!issue.fix.contains("edit the old doc"), "{}", issue.fix);
        assert!(!issue.fix.contains("ctx migrate again"), "{}", issue.fix);
    }
    assert_eq!(out.wires.len(), 2);

    let dup_block = b"@doc capability demo\n  repo: r\n  description: \"A demo\"\n  sources: [src/**]\n  keywords: [demo]\n\n@see_also\n  - ref: one\n    why: \"one\"\n\n@see_also\n  - ref: two\n    why: \"two\"\n";
    let out = convert::convert(&g, &[("r/demo".to_string(), dup_block.to_vec())]);
    assert!(out.issues.iter().any(|issue| issue
        .what
        .contains("duplicate block name '@see_also' merged")));
    assert_eq!(out.wires.len(), 1);
    let wire = String::from_utf8_lossy(&out.wires[0].wire);
    assert!(wire.contains("original ::\n  @see_also\n"), "{wire}");

    let audit_bad = b"@doc capability demo\n  repo: r\n  description: \"A demo\"\n  sources: [src/**]\n  keywords: [demo]\n\n@pitfalls\n  - id: demo-p1\n    summary: \"s\"\n    class: bug\n    severity: urgent\n    trigger: \"t\"\n    consequence: \"c\"\n    evidence: \"sym\"\n";
    let out = convert::convert(&g, &[("r/demo".to_string(), audit_bad.to_vec())]);
    assert!(out.issues.iter().any(|issue| issue
        .what
        .contains("field 'severity' value 'urgent' is outside one-of")));
    assert!(out.issues.iter().any(|issue| issue
        .fix
        .contains("ctx docs pitfall r demo demo-p1 --severity=low")));
    assert_eq!(out.wires.len(), 1);
}

#[test]
fn malformed_and_non_doc_old_files_no_longer_stop_conversion() {
    let g = grammar();
    let non_doc = vec![("r/notes".to_string(), b"not a doc\n".to_vec())];
    let out = convert::convert(&g, &non_doc);
    assert!(out.wires.is_empty());
    assert_eq!(out.untouched, vec!["r/notes".to_string()]);
    assert!(out
        .issues
        .iter()
        .any(|issue| issue.piece == "docs#r/notes"
            && issue.what.contains("not a doc; left in place")));
    for issue in &out.issues {
        assert!(!issue.fix.contains("edit the old doc"));
    }
}
