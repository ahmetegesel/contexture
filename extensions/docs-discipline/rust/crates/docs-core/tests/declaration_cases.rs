//! The 25 docs declarations shipped as declaration record files: every file parses, carries
//! its identity, emits back byte for byte, and states the fields table 5 sections 3 and 5.26
//! give it.
#![cfg(test)]

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use docs_core::declarations::{self, CONTENTS};
use docs_core::records::{Decl, FieldShape};

fn declarations_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../../.contexture/extensions/modules/docs/declarations")
}

fn read_file(name: &str) -> Vec<u8> {
    fs::read(declarations_dir().join(name))
        .unwrap_or_else(|e| panic!("read declaration {name}: {e}"))
}

#[test]
fn the_declarations_folder_ships_exactly_the_twenty_five_files() {
    let entries = fs::read_dir(declarations_dir()).expect("declarations dir");
    let names: BTreeSet<String> = entries
        .map(|entry| {
            entry
                .expect("entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    let expected: BTreeSet<String> = CONTENTS.iter().map(|name| (*name).to_string()).collect();
    assert_eq!(names, expected);
    assert_eq!(names.len(), 25);
}

#[test]
fn every_shipped_file_parses_to_its_declaration_and_round_trips() {
    for name in CONTENTS {
        let bytes = read_file(name);
        let decl = Decl::parse(&bytes).unwrap_or_else(|e| panic!("{name}: {e}"));
        let expected_parent = if name == "doc" || name == "repo_version" {
            ""
        } else {
            "doc"
        };
        decl.check_identity("docs", expected_parent, name)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(decl.minting, "given", "{name}");
        assert!(decl.moves.is_empty(), "{name}");
        assert!(!decl.remove_never(), "{name}");
        if name == "pitfalls" {
            assert_eq!(decl.remove, None, "{name}");
        } else {
            assert!(decl.remove_free(), "{name}");
            assert_eq!(decl.remove.as_deref(), Some("free"), "{name}");
        }
        assert!(decl.mechanical.born.is_some(), "{name}");
        assert_eq!(decl.mechanical.version, 1, "{name}");
        assert_eq!(decl.emit(), bytes, "{name}");
        assert_eq!(
            declarations::file_bytes(name).expect("file bytes"),
            bytes,
            "{name}"
        );
        let listed = declarations::by_name(name).expect("by name");
        assert_eq!(listed, decl, "{name}");
    }
}

#[test]
fn the_doc_declaration_matches_table_5_26_field_for_field() {
    let decl = Decl::parse(&read_file("doc")).expect("doc decl");
    let lines: Vec<String> = decl.fields.iter().map(|field| field.render()).collect();
    assert_eq!(
        lines,
        vec![
            "kind: required line one-of capability|structural|cross-cutting|catalog|conventions|architecture|operational|overview".to_string(),
            "slug: required line never".to_string(),
            "repo: required line never".to_string(),
            "role: optional line".to_string(),
            "description: required line".to_string(),
            "sources: optional line list".to_string(),
            "keywords: optional line list".to_string(),
            "upstream: optional line".to_string(),
            "parent: optional line".to_string(),
            "children: optional line list".to_string(),
            "original: optional block never".to_string(),
        ]
    );
    assert_eq!(
        decl.description,
        "a doc of the corpus: its header fields and its piece records"
    );
}

#[test]
fn the_field_sets_cover_every_container_shape() {
    let expected: &[(&str, &[&str])] = &[
        ("member_source", &["pattern", "sources"]),
        (
            "rule",
            &[
                "id",
                "directive",
                "statement",
                "status",
                "prevalence",
                "layer",
                "provenance",
                "scope",
                "exception",
                "caution",
                "enforced_at",
                "evidence",
                "anti",
                "good",
            ],
        ),
        ("responsibilities", &["text", "id"]),
        (
            "contract",
            &["rule", "id", "evidence", "detail", "absence_scope"],
        ),
        ("dependencies", &["target", "nature", "why"]),
        ("edges", &["direction", "via", "key", "detail"]),
        (
            "pitfalls",
            &[
                "id",
                "summary",
                "class",
                "severity",
                "trigger",
                "consequence",
                "evidence",
            ],
        ),
        (
            "patterns",
            &[
                "name",
                "mechanic",
                "where",
                "gotcha",
                "diverges_from_convention",
            ],
        ),
        ("see_also", &["ref", "why"]),
        ("members", &["name", "note", "sources"]),
        (
            "components",
            &[
                "name",
                "repo",
                "kind",
                "stack",
                "responsibilities",
                "sources",
            ],
        ),
        (
            "layers",
            &[
                "name",
                "order",
                "responsibilities",
                "allowed_dependencies",
                "path_patterns",
            ],
        ),
        ("stages", &["stage", "order", "description", "evidence"]),
        (
            "deployables",
            &[
                "name",
                "type",
                "runtime",
                "entrypoint",
                "evidence",
                "detail",
            ],
        ),
        ("data_flow", &["from", "to", "evidence", "detail"]),
        ("dependency_rules", &["rule", "evidence", "detail"]),
        ("run", &["step", "evidence", "detail"]),
        ("build", &["step", "evidence", "detail"]),
        ("test", &["step", "evidence", "detail"]),
        ("debug", &["step", "evidence", "detail"]),
        ("observability", &["step", "evidence", "detail"]),
        ("areas", &["area", "axis", "overview", "points_to"]),
        ("caveats", &["id", "text"]),
        ("repo_version", &["repo", "version"]),
    ];
    for (name, fields) in expected {
        let decl = declarations::by_name(name).expect("declaration");
        let actual: Vec<&str> = decl
            .fields
            .iter()
            .filter(|f| f.name != "original")
            .map(|f| f.name.as_str())
            .collect();
        assert_eq!(actual, *fields, "{name}");
        let original = decl.field("original").expect("original");
        assert!(!original.required, "{name}");
        assert_eq!(original.shape, FieldShape::Block, "{name}");
        assert!(original.never, "{name}");
    }
}

#[test]
fn the_never_markers_follow_the_table_and_no_docs_container_is_never_removed() {
    let expected_never: &[(&str, &[&str])] = &[
        ("doc", &["slug", "repo"]),
        ("rule", &["id"]),
        ("responsibilities", &["id"]),
        ("contract", &["id"]),
        ("dependencies", &["target"]),
        ("edges", &["direction", "key"]),
        ("pitfalls", &["id"]),
        ("patterns", &["name"]),
        ("see_also", &["ref"]),
        ("members", &["name"]),
        ("components", &["name"]),
        ("layers", &["name"]),
        ("stages", &["stage"]),
        ("deployables", &["name"]),
        ("data_flow", &["from", "to"]),
        ("run", &["step"]),
        ("build", &["step"]),
        ("test", &["step"]),
        ("debug", &["step"]),
        ("observability", &["step"]),
        ("areas", &["area"]),
        ("caveats", &["id"]),
        ("repo_version", &["repo"]),
    ];
    for decl in declarations::all() {
        let actual: Vec<&str> = decl
            .fields
            .iter()
            .filter(|f| f.never && f.name != "original")
            .map(|f| f.name.as_str())
            .collect();
        assert!(decl.field("original").is_some_and(|f| f.never));
        let expected = expected_never
            .iter()
            .find(|(name, _)| *name == decl.name)
            .map(|(_, never)| *never)
            .unwrap_or(&[]);
        assert_eq!(actual, expected, "{}", decl.name);
    }
}

#[test]
fn block_and_list_shapes_match_the_grammar_scalars() {
    let shape = |container: &str, field: &str| -> FieldShape {
        declarations::by_name(container)
            .expect("container")
            .field(field)
            .expect("field")
            .shape
    };
    assert_eq!(shape("contract", "detail"), FieldShape::Block);
    for container in ["deployables", "data_flow", "dependency_rules"] {
        assert_eq!(shape(container, "detail"), FieldShape::Block, "{container}");
    }
    for container in ["run", "build", "test", "debug", "observability"] {
        assert_eq!(shape(container, "detail"), FieldShape::Block, "{container}");
        assert_eq!(shape(container, "step"), FieldShape::Line, "{container}");
    }
    assert_eq!(shape("doc", "sources"), FieldShape::List);
    assert_eq!(shape("doc", "children"), FieldShape::List);
    assert_eq!(shape("rule", "enforced_at"), FieldShape::List);
    assert_eq!(shape("layers", "allowed_dependencies"), FieldShape::List);
    assert_eq!(shape("patterns", "where"), FieldShape::List);
    assert_eq!(shape("responsibilities", "text"), FieldShape::Line);
    assert_eq!(shape("rule", "statement"), FieldShape::Line);
}
