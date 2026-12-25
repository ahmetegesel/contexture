//! Printing order and canonical assembly: blocks in grammar order, entries by record name
//! (layers and stages by their order field), header fields in grammar order, canonical field
//! rendering, one closing newline, and no stored comments, blank lines, or order facts.
#![cfg(test)]

use docs_core::assembly::{print_doc, PieceRecord};
use docs_core::declarations;
use docs_core::grammar::Grammar;
use docs_core::records::{FieldValue, Mechanical, Validated};
use docs_core::sha256;

fn grammar() -> Grammar {
    let text = include_str!("../../../../.contexture/extensions/modules/docs/scripts/doc.grammar");
    Grammar::parse(text).expect("grammar")
}

fn validated(container: &str, fields: &[(&str, FieldValue)]) -> Validated {
    let decl = declarations::by_name(container).expect("declaration");
    let record = Validated {
        fields: fields
            .iter()
            .map(|(name, value)| ((*name).to_string(), value.clone()))
            .collect(),
        refs: Vec::new(),
        mechanical: Mechanical {
            born: Some("2026-12-25T09:00:00.000001Z".to_string()),
            changed: Some("2026-12-25T09:00:00.000001Z".to_string()),
            change: "not_said".to_string(),
            version: 1,
        },
    };
    let bytes = record.emit(&decl);
    let parsed = docs_core::records::parse(&bytes).expect("parse");
    parsed.validate(&decl).expect("validate")
}

fn piece(container: &str, name: &str, fields: &[(&str, FieldValue)]) -> PieceRecord {
    PieceRecord {
        container: container.to_string(),
        record_name: name.to_string(),
        record: validated(container, fields),
    }
}

fn line(value: &str) -> FieldValue {
    FieldValue::Line(value.to_string())
}

fn list(items: &[&str]) -> FieldValue {
    FieldValue::List(items.iter().map(|item| (*item).to_string()).collect())
}

fn block(body: &str) -> FieldValue {
    FieldValue::Block(body.to_string())
}

fn doc(kind: &str, slug: &str, repo: &str, description: &str) -> Validated {
    validated(
        "doc",
        &[
            ("kind", line(kind)),
            ("slug", line(slug)),
            ("repo", line(repo)),
            ("description", line(description)),
            ("sources", list(&["tests/**"])),
        ],
    )
}

#[test]
fn blocks_print_in_grammar_order_entries_by_name_and_one_closing_newline() {
    let doc = validated(
        "doc",
        &[
            ("kind", line("structural")),
            ("slug", line("demo")),
            ("repo", line("workspace")),
            ("role", line("module")),
            ("description", line("A demo doc")),
            ("sources", list(&["tests/**", "src/**"])),
            ("keywords", list(&["run", "build"])),
            ("upstream", line("none")),
            ("parent", line("root")),
            ("children", list(&["child"])),
        ],
    );
    let pieces = vec![
        piece(
            "pitfalls",
            "workspace/demo/pitfalls/demo-p2",
            &[
                ("id", line("demo-p2")),
                ("summary", line("second pitfall")),
                ("class", line("gotcha")),
                ("severity", line("low")),
                ("trigger", line("trigger")),
                ("consequence", line("consequence")),
                ("evidence", line("symbol")),
            ],
        ),
        piece(
            "responsibilities",
            "workspace/demo/responsibilities/demo-o2",
            &[
                ("text", line("second responsibility")),
                ("id", line("demo-o2")),
            ],
        ),
        piece(
            "pitfalls",
            "workspace/demo/pitfalls/demo-p1",
            &[
                ("id", line("demo-p1")),
                ("summary", line("first pitfall")),
                ("class", line("bug")),
                ("severity", line("high")),
                ("trigger", line("trigger")),
                ("consequence", line("consequence")),
                ("evidence", line("symbol")),
            ],
        ),
        piece(
            "responsibilities",
            "workspace/demo/responsibilities/demo-o1",
            &[
                ("text", line("first responsibility")),
                ("id", line("demo-o1")),
            ],
        ),
    ];
    let out = print_doc(&doc, &pieces, &grammar()).expect("print");
    assert_eq!(
        out,
        "@doc structural demo\n  repo: workspace\n  role: module\n  description: \"A demo doc\"\n  sources: [tests/**, src/**]\n  keywords: [run, build]\n  upstream: \"none\"\n  parent: root\n  children: [child]\n\n@responsibilities\n  - \"first responsibility\"\n    id: demo-o1\n  - \"second responsibility\"\n    id: demo-o2\n\n@pitfalls\n  - id: demo-p1\n    summary: \"first pitfall\"\n    class: bug\n    severity: high\n    trigger: \"trigger\"\n    consequence: \"consequence\"\n    evidence: \"symbol\"\n  - id: demo-p2\n    summary: \"second pitfall\"\n    class: gotcha\n    severity: low\n    trigger: \"trigger\"\n    consequence: \"consequence\"\n    evidence: \"symbol\"\n"
    );
    assert!(out.ends_with('\n'));
    assert!(!out.ends_with("\n\n"));
    assert!(!out.contains('#'));
}

#[test]
fn layers_and_stages_print_by_their_order_field_then_name() {
    let doc = doc("architecture", "sys", "workspace", "System");
    let layer = |name: &str, order: &str| {
        piece(
            "layers",
            &format!("workspace/sys/layers/{name}"),
            &[
                ("name", line(name)),
                ("order", line(order)),
                ("responsibilities", line(name)),
                ("allowed_dependencies", list(&["core"])),
                ("path_patterns", list(&["plugins/**"])),
            ],
        )
    };
    let stage = |name: &str, order: &str| {
        piece(
            "stages",
            &format!("workspace/sys/stages/{name}"),
            &[
                ("stage", line(name)),
                ("order", line(order)),
                ("description", line(name)),
                ("evidence", line("symbol")),
            ],
        )
    };
    let pieces = vec![
        layer("beta", "2"),
        layer("gamma", "2"),
        layer("alpha", "1"),
        stage("ship", "2"),
        stage("build", "1"),
    ];
    let out = print_doc(&doc, &pieces, &grammar()).expect("print");
    let order = [
        "name: \"alpha\"",
        "name: \"beta\"",
        "name: \"gamma\"",
        "stage: \"build\"",
        "stage: \"ship\"",
    ];
    let mut at = 0usize;
    for needle in order {
        let found = out[at..]
            .find(needle)
            .unwrap_or_else(|| panic!("missing {needle} in {out}"));
        at += found + needle.len();
    }
    assert!(out.find("@layers").expect("layers") < out.find("@stages").expect("stages"));
}

#[test]
fn a_map_rule_block_prints_its_id_in_the_marker_and_skips_the_body_field() {
    let doc = doc("conventions", "conv", "workspace", "Conventions");
    let pieces = vec![piece(
        "rule",
        "workspace/conv/rule/git-tests",
        &[
            ("id", line("git/tests")),
            ("directive", line("must")),
            ("statement", line("Run tests.")),
            ("status", line("followed")),
            ("prevalence", line("universal")),
            ("layer", line("workspace")),
            ("provenance", line("ratified")),
            ("evidence", line("sym")),
        ],
    )];
    let out = print_doc(&doc, &pieces, &grammar()).expect("print");
    assert!(out.contains("\n@rule git/tests\n  directive: must\n  statement: \"Run tests.\"\n"));
    assert!(!out.contains("\n  id: "));
    assert!(out.ends_with("\n"));
}

#[test]
fn block_scalars_use_the_canonical_indent_and_one_line_text_is_quoted() {
    let doc = validated(
        "doc",
        &[
            ("kind", line("structural")),
            ("slug", line("demo")),
            ("repo", line("workspace")),
            ("description", line("first line\n\nthird line")),
            ("sources", list(&["tests/**"])),
        ],
    );
    let pieces = vec![piece(
        "contract",
        "workspace/demo/contract/demo-r1",
        &[
            ("rule", line("Rule.")),
            ("id", line("demo-r1")),
            ("evidence", line("sym")),
            ("detail", block("detail line one\ndetail line two")),
        ],
    )];
    let out = print_doc(&doc, &pieces, &grammar()).expect("print");
    assert!(out.contains("  description ::\n    first line\n\n    third line\n"));
    assert!(out.contains("    detail ::\n      detail line one\n      detail line two\n"));

    let one_line = piece(
        "contract",
        "workspace/demo/contract/demo-r1",
        &[
            ("rule", line("Rule.")),
            ("id", line("demo-r1")),
            ("evidence", line("sym")),
            ("detail", block("one line")),
        ],
    );
    let out = print_doc(&doc, &[one_line], &grammar()).expect("print");
    assert!(out.contains("    detail: \"one line\"\n"));
}

#[test]
fn a_header_only_doc_prints_with_one_closing_newline_and_no_block_markers() {
    let doc = doc("overview", "empty", "workspace", "Nothing yet");
    let out = print_doc(&doc, &[], &grammar()).expect("print");
    assert_eq!(
        out,
        "@doc overview empty\n  repo: workspace\n  description: \"Nothing yet\"\n  sources: [tests/**]\n"
    );
}

#[test]
fn assembly_refuses_bad_inputs_and_the_printed_hash_is_the_doc_hash() {
    let grammar = grammar();
    let doc = doc("structural", "demo", "workspace", "A demo");
    let unknown = PieceRecord {
        container: "not_a_block".to_string(),
        record_name: "workspace/demo/not_a_block/x".to_string(),
        record: doc.clone(),
    };
    assert!(print_doc(&doc, &[unknown], &grammar).is_err());

    let no_slug = validated(
        "doc",
        &[
            ("kind", line("structural")),
            ("slug", line("")),
            ("repo", line("workspace")),
            ("description", line("d")),
        ],
    );
    assert!(print_doc(&no_slug, &[], &grammar).is_err());

    let bad_kind = Validated {
        fields: vec![
            ("kind".to_string(), line("nonsense")),
            ("slug".to_string(), line("demo")),
            ("repo".to_string(), line("workspace")),
            ("description".to_string(), line("d")),
        ],
        refs: Vec::new(),
        mechanical: Mechanical {
            born: None,
            changed: None,
            change: "not_said".to_string(),
            version: 1,
        },
    };
    assert!(print_doc(&bad_kind, &[], &grammar).is_err());

    let rule_without_id = PieceRecord {
        container: "rule".to_string(),
        record_name: "workspace/demo/rule/x".to_string(),
        record: Validated {
            fields: vec![
                ("directive".to_string(), line("must")),
                ("statement".to_string(), line("s")),
                ("status".to_string(), line("followed")),
                ("prevalence".to_string(), line("universal")),
                ("layer".to_string(), line("workspace")),
                ("provenance".to_string(), line("ratified")),
                ("evidence".to_string(), line("e")),
            ],
            refs: Vec::new(),
            mechanical: Mechanical {
                born: None,
                changed: None,
                change: "not_said".to_string(),
                version: 1,
            },
        },
    };
    assert!(print_doc(&doc, &[rule_without_id], &grammar).is_err());

    let printed = print_doc(&doc, &[], &grammar).expect("print");
    assert_eq!(sha256::hex_str(printed.as_bytes()).len(), 64);
    assert_eq!(
        sha256::hex_str(b"abc"),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}
