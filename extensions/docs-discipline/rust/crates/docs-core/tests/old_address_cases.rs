//! Direct cases of old address resolution over loaded docs: colliding renamed keys resolve by
//! each record's shown key field, never by the first record's counterless name.
#![cfg(test)]

use docs_core::address::{normalize_old_address, parse_old_address, OldAddress};
use docs_core::corpus::{resolve_old_in_docs, select_removed, GetDoc, Removed, StoredDoc};
use docs_core::grammar::Grammar;
use docs_core::split;

fn grammar() -> Grammar {
    let text = include_str!("../../../../.contexture/extensions/modules/docs/scripts/doc.grammar");
    Grammar::parse(text).expect("grammar")
}

fn colliding_doc() -> StoredDoc {
    let g = grammar();
    let md = b"@doc capability demo\n  repo: r\n  description: \"A demo\"\n  sources: [src/**]\n  keywords: [demo]\n\n@dependencies\n  - target: a b\n    nature: internal\n    why: \"one\"\n  - target: a-b\n    nature: internal\n    why: \"two\"\n";
    let doc = split::parse_doc("r", "demo", md, &g, &[], None, false).expect("split");
    StoredDoc {
        key: doc.doc_key.clone(),
        repo: "r".to_string(),
        slug: "demo".to_string(),
        record: doc.record,
        pieces: doc.pieces,
        markdown: md.to_vec(),
    }
}

#[test]
fn see_also_md_refs_resolve_old_addresses_to_the_stripped_record_and_an_old_name_still_reads() {
    let g = grammar();
    let md = b"@doc capability demo\n  repo: r\n  description: \"A demo\"\n  sources: [src/**]\n  keywords: [demo]\n\n@see_also\n  - ref: docs/testing.md\n    why: \"one\"\n  - ref: tests/README.md\n    why: \"two\"\n";
    let doc = split::parse_doc("r", "demo", md, &g, &[], None, false).expect("split");
    let keys: Vec<&str> = doc.pieces.iter().map(|p| p.key.as_str()).collect();
    assert_eq!(
        keys,
        vec![
            "r/demo/see_also/docs-testing",
            "r/demo/see_also/tests-README"
        ]
    );
    let docs = vec![StoredDoc {
        key: doc.doc_key.clone(),
        repo: "r".to_string(),
        slug: "demo".to_string(),
        record: doc.record,
        pieces: doc.pieces,
        markdown: md.to_vec(),
    }];
    for address in [
        "docs#r/demo/see_also/docs/testing.md",
        "r/demo/see_also/docs/testing.md",
        "docs#r/demo/see_also/docs%2Ftesting.md",
    ] {
        assert_eq!(
            resolve_old_in_docs(&docs, &g, address).as_deref(),
            Some("r/demo/see_also/docs-testing"),
            "{address}"
        );
        assert_eq!(
            normalize_old_address(address).expect(address),
            "r/demo/see_also/docs-testing",
            "{address}"
        );
    }
    assert_eq!(
        resolve_old_in_docs(&docs, &g, "docs#r/demo/see_also/tests/README.md").as_deref(),
        Some("r/demo/see_also/tests-README")
    );
    for normalized_form in [
        "docs#r/demo/see_also/docs-testing.md",
        "docs#r/demo/see_also/docs-testing",
    ] {
        assert_eq!(
            resolve_old_in_docs(&docs, &g, normalized_form).as_deref(),
            Some("r/demo/see_also/docs-testing"),
            "{normalized_form}"
        );
    }
    // A record migrated before the suffix strip keeps its old name and its shown ref field; the
    // old address still reads it through the shown key remainder, never by the normalized name.
    let mut old_docs = docs;
    if let Some(piece) = old_docs.first_mut().and_then(|doc| doc.pieces.first_mut()) {
        piece.key = "r/demo/see_also/docs-testing.md".to_string();
    }
    assert_eq!(
        resolve_old_in_docs(&old_docs, &g, "docs#r/demo/see_also/docs/testing.md").as_deref(),
        Some("r/demo/see_also/docs-testing.md")
    );
    assert_eq!(
        resolve_old_in_docs(&old_docs, &g, "docs#r/demo/see_also/docs-testing.md").as_deref(),
        Some("r/demo/see_also/docs-testing.md")
    );
    assert_eq!(
        normalize_old_address("docs#r/demo/see_also/docs/testing.md").expect("normalized"),
        "r/demo/see_also/docs-testing"
    );
}

#[test]
fn colliding_old_entry_addresses_resolve_by_shown_key_field() {
    let docs = vec![colliding_doc()];
    let g = grammar();
    assert_eq!(
        resolve_old_in_docs(&docs, &g, "docs#r/demo/dependencies/a b").as_deref(),
        Some("r/demo/dependencies/a-b")
    );
    assert_eq!(
        resolve_old_in_docs(&docs, &g, "docs#r/demo/dependencies/a%20b").as_deref(),
        Some("r/demo/dependencies/a-b")
    );
    assert_eq!(
        resolve_old_in_docs(&docs, &g, "docs#r/demo/dependencies/a-b").as_deref(),
        Some("r/demo/dependencies/a-b-2")
    );
    assert_eq!(
        resolve_old_in_docs(&docs, &g, "docs#r/demo/dependencies/missing"),
        None
    );
    assert_eq!(
        resolve_old_in_docs(&docs, &g, "docs#r/demo").as_deref(),
        Some("r/demo")
    );
    // the pure normalizer alone gives both keys the first record's name, which is why the
    // resolver reads the stored records
    assert_eq!(
        normalize_old_address("docs#r/demo/dependencies/a-b").expect("normalized"),
        "r/demo/dependencies/a-b"
    );
}

#[test]
fn removed_old_entry_candidates_answer_only_a_sole_removed_record() {
    let removed = |key: &str, why: &str| {
        GetDoc::Removed(Removed {
            key: key.to_string(),
            why: why.to_string(),
            at: "2026-12-26T00:00:00.000000Z".to_string(),
        })
    };
    let present = || GetDoc::Doc(b"target: x\n".to_vec());
    let sole = vec![
        ("r/demo/dependencies/a-b".to_string(), present()),
        (
            "r/demo/dependencies/a-b-2".to_string(),
            removed("r/demo/dependencies/a-b-2", "gone"),
        ),
    ];
    assert_eq!(
        select_removed(&sole).map(|r| (r.key, r.why)),
        Some(("r/demo/dependencies/a-b-2".to_string(), "gone".to_string()))
    );
    let none = vec![("r/demo/dependencies/a-b".to_string(), present())];
    assert!(select_removed(&none).is_none());
    let ambiguous = vec![
        (
            "r/demo/dependencies/a-b".to_string(),
            removed("r/demo/dependencies/a-b", "first"),
        ),
        (
            "r/demo/dependencies/a-b-2".to_string(),
            removed("r/demo/dependencies/a-b-2", "second"),
        ),
    ];
    assert!(select_removed(&ambiguous).is_none());
}

#[test]
fn old_doc_addresses_parse_into_shown_parts() {
    assert_eq!(
        parse_old_address("docs#r/demo").expect("doc"),
        OldAddress::Doc {
            repo: "r".to_string(),
            slug: "demo".to_string(),
        }
    );
    assert_eq!(
        parse_old_address("docs#r/demo/dependencies/a%20b").expect("entry"),
        OldAddress::Entry {
            repo: "r".to_string(),
            slug: "demo".to_string(),
            container: "dependencies".to_string(),
            key: "a b".to_string(),
        }
    );
    assert_eq!(
        parse_old_address("docs#workspace/store/store-p1").expect("id"),
        OldAddress::Entry {
            repo: "workspace".to_string(),
            slug: "store".to_string(),
            container: "pitfalls".to_string(),
            key: "store-p1".to_string(),
        }
    );
    assert_eq!(
        parse_old_address("docs#workspace/conventions/rule/rust/tests").expect("rule"),
        OldAddress::Entry {
            repo: "workspace".to_string(),
            slug: "conventions".to_string(),
            container: "rule".to_string(),
            key: "rust/tests".to_string(),
        }
    );
    assert!(parse_old_address("docs#workspace/store/header").is_err());
}
