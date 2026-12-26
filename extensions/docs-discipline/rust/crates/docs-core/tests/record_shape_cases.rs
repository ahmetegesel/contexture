#![cfg(test)]

use docs_core::assembly::{self, PieceRecord};
use docs_core::convert;
use docs_core::grammar::Grammar;
use docs_core::records;
use docs_core::split;

fn grammar() -> Grammar {
    let text = include_str!("../../../../.contexture/extensions/modules/docs/scripts/doc.grammar");
    Grammar::parse(text).expect("grammar")
}

#[test]
fn one_doc_splits_to_records_and_prints_in_grammar_order_entries_by_name() {
    let g = grammar();
    let md = b"@doc capability demo\n  repo: r\n  description: \"A demo\"\n  sources: [src/**]\n  keywords: [demo]\n\n@responsibilities\n  - \"Zeta owns the end\"\n\n@responsibilities\n  - \"Alpha owns the start\"\n";
    // duplicate list block name refuses
    let err = split::parse_doc("r", "demo", md, &g, &[], None, false).expect_err("duplicate");
    assert!(err.contains("duplicate block name"), "{err}");
    let md = b"@doc capability demo\n  repo: r\n  description: \"A demo\"\n  sources: [src/**]\n  keywords: [demo]\n\n@responsibilities\n  - \"Zeta owns the end\"\n    id: resp-z\n  - \"Alpha owns the start\"\n    id: resp-a\n\n@contract\n  - rule: \"B rule\"\n    id: rule-b\n    evidence: \"bSym\"\n  - rule: \"A rule\"\n    id: rule-a\n    evidence: \"aSym\"\n";
    let doc = split::parse_doc("r", "demo", md, &g, &[], Some("7"), false).expect("split");
    let pieces: Vec<PieceRecord> = doc
        .pieces
        .iter()
        .map(|p| PieceRecord {
            container: p.container.clone(),
            record_name: p.key.clone(),
            record: p.record.clone(),
        })
        .collect();
    let printed = assembly::print_doc(&doc.record, &pieces, &g).expect("print");
    assert!(
        printed.contains("@contract\n  - rule: \"A rule\""),
        "printed:\n{printed}"
    );
    let a = printed.find("A rule").expect("A");
    let b = printed.find("B rule").expect("B");
    assert!(a < b);
    let alpha = printed.find("Alpha owns the start").expect("alpha");
    let zeta = printed.find("Zeta owns the end").expect("zeta");
    assert!(alpha < zeta);
    assert!(printed.ends_with('\n') && !printed.ends_with("\n\n"));
}

#[test]
fn a_keyless_entry_keeps_its_generated_record_name_across_an_edit() {
    let g = grammar();
    let md = b"@doc architecture demo\n  repo: r\n  description: \"A demo\"\n  sources: [src/**]\n  keywords: [demo]\n\n@dependency_rules\n  - rule: \"The engine depends on no module\"\n    evidence: \"module_dir\"\n    detail ::\n      A detail.\n";
    let first = split::parse_doc("r", "demo", md, &g, &[], None, true).expect("split");
    let key = first
        .pieces
        .iter()
        .find(|p| p.container == "dependency_rules")
        .map(|p| p.key.clone())
        .expect("piece");
    let edited = b"@doc architecture demo\n  repo: r\n  description: \"A demo\"\n  sources: [src/**]\n  keywords: [demo]\n\n@dependency_rules\n  - rule: \"The engine depends on no module at all\"\n    evidence: \"module_dir\"\n    detail ::\n      A detail.\n";
    let second =
        split::parse_doc("r", "demo", edited, &g, &first.pieces, None, true).expect("split2");
    let key2 = second
        .pieces
        .iter()
        .find(|p| p.container == "dependency_rules")
        .map(|p| p.key.clone())
        .expect("piece2");
    assert_eq!(key, key2);
}

#[test]
fn conversion_counts_every_piece_and_emits_one_wire_per_doc() {
    let g = grammar();
    let items = vec![
        (
            "r/conventions".to_string(),
            b"@doc conventions conventions\n  repo: r\n  description: \"Conventions\"\n  sources: [src/**]\n  keywords: [rules]\n\n# a comment\n@rule rust/tests\n  directive: must\n  statement: \"Test it\"\n  status: followed\n  prevalence: universal\n  layer: repo\n  provenance: ratified\n  evidence: \"sym\"\n".to_vec(),
        ),
        (
            "r/notes".to_string(),
            b"not a doc\n".to_vec(),
        ),
    ];
    let out = convert::convert(&g, &items);
    assert!(
        out.issues
            .iter()
            .all(|issue| issue.what.contains("not a doc")),
        "{:?}",
        out.issues
    );
    assert_eq!(out.wires.len(), 1);
    assert_eq!(out.counts.of("doc"), 1);
    assert_eq!(out.counts.of("rule"), 1);
    assert_eq!(out.counts.of("repo_version"), 1);
    assert!(out.counts.comments >= 1);
    assert_eq!(out.untouched, vec!["r/notes".to_string()]);
    assert!(out
        .renames
        .iter()
        .any(|(old, new)| old.contains("rust/tests") && new.ends_with("rust-tests")));
    let wire = String::from_utf8_lossy(&out.wires[0].wire);
    assert!(wire.contains("container=doc"));
    assert!(wire.contains("container=doc/rule"));
    assert!(wire.contains("container=repo_version"));
    // a converted record validates against its declaration
    let rule_decl = docs_core::declarations::by_name("rule").expect("rule decl");
    let record = rules_record();
    assert!(records::parse(record.as_bytes())
        .expect("parse")
        .validate(&rule_decl)
        .is_ok());
}

fn rules_record() -> String {
    "id: \"rust/tests\"\ndirective: \"must\"\nstatement: \"Test it\"\nstatus: \"followed\"\nprevalence: \"universal\"\nlayer: \"repo\"\nprovenance: \"ratified\"\nevidence: \"sym\"\n_change: \"not_said\"\n_version: \"1\"\n".to_string()
}
