//! Address mapping and the widened renaming rule: the table 5 section 4 examples, every
//! widening clause (the namespace suffix strip included), caps, counters and case twins, and
//! the old-address normalizer.
#![cfg(test)]

use docs_core::address::{
    doc_record_name, entry_record_name, id_block, member_source_record_name, name_ok,
    normalize_name, normalize_old_address, normalize_segment, rename_name,
    repo_version_record_name, rule_record_name, Renamer, RECORD_NAME_CAP, SEGMENT_CAP,
};
use docs_core::sha256;

#[test]
fn the_table_5_section_4_mapping_examples_hold() {
    assert_eq!(
        doc_record_name("workspace", "operations"),
        "workspace/operations"
    );
    assert_eq!(
        rule_record_name("workspace", "conventions", "rust/tests"),
        "workspace/conventions/rule/rust-tests"
    );
    assert_eq!(
        entry_record_name(
            "workspace",
            "operations",
            "run",
            "Install an extension from a catalog"
        ),
        "workspace/operations/run/Install-an-extension-from-a-catalog"
    );
    assert_eq!(
        entry_record_name("workspace", "system-map", "components", "store module"),
        "workspace/system-map/components/store-module"
    );
    assert_eq!(
        entry_record_name(
            "workspace",
            "docs-module",
            "edges",
            "consumes:the status-prefixed change delta"
        ),
        "workspace/docs-module/edges/consumes-the-status-prefixed-change-delta"
    );
    assert_eq!(
        entry_record_name(
            "workspace",
            "operations",
            "test",
            "Run an extension's tests"
        ),
        "workspace/operations/test/Run-an-extension-s-tests"
    );
    assert_eq!(
        entry_record_name(
            "workspace",
            "system-map",
            "dependency_rules",
            "system-map-d-k7m2q"
        ),
        "workspace/system-map/dependency_rules/system-map-d-k7m2q"
    );
    assert_eq!(
        entry_record_name("workspace", "store", "pitfalls", "store-p1"),
        "workspace/store/pitfalls/store-p1"
    );
    assert_eq!(
        entry_record_name(
            "workspace",
            "system-map",
            "data_flow",
            "ctx engine>storage core"
        ),
        "workspace/system-map/data_flow/ctx-engine-storage-core"
    );
    assert_eq!(
        member_source_record_name("workspace", "family-catalog"),
        "workspace/family-catalog/member_source/member_source"
    );
    assert_eq!(
        repo_version_record_name("workspace"),
        "repo_version/workspace/version"
    );
}

#[test]
fn widened_clauses_cover_leading_dashes_underscores_trailing_dots_and_windows_names() {
    assert_eq!(normalize_segment("-leading"), "xleading");
    assert_eq!(normalize_segment("_leading"), "xleading");
    assert_eq!(normalize_segment("--two"), "x-two");
    assert_eq!(normalize_segment("trailing."), "trailing-");
    assert_eq!(normalize_segment("dot."), "dot-");
    assert_eq!(normalize_segment(""), "x");
    for reserved in [
        "CON", "con", "Prn", "AUX", "nul", "COM1", "com9", "LPT1", "lpt9",
    ] {
        let normalized = normalize_segment(reserved);
        assert_ne!(
            normalized.to_ascii_lowercase(),
            reserved.to_ascii_lowercase(),
            "{reserved}"
        );
        assert!(normalized.contains('-'), "{reserved} -> {normalized}");
    }
    assert_eq!(normalize_segment("com1.txt"), "com1-.txt");
    assert_eq!(normalize_segment("console"), "console");
    assert_eq!(normalize_segment("lpt10"), "lpt10");
    assert_eq!(
        normalize_segment("a b/c>d:e'f#g?h*i%j"),
        "a-b-c-d-e-f-g-h-i-j"
    );
    assert_eq!(normalize_segment("ok.name_1-2"), "ok.name_1-2");
    assert_eq!(normalize_segment("é"), "x-");
}

#[test]
fn the_namespace_suffix_is_stripped_before_trailing_dot_windows_and_caps() {
    assert_eq!(normalize_segment("docs/testing.md"), "docs-testing");
    assert_eq!(normalize_segment("tests/README.md"), "tests-README");
    assert_eq!(normalize_segment("x.md"), "x");
    assert_eq!(normalize_segment("a.md.md"), "a");
    assert_eq!(normalize_segment("trailing..md"), "trailing-");
    assert_eq!(normalize_segment("docs.md."), "docs.md-");
    assert_eq!(normalize_segment("CON.md"), "CON-");
    assert_eq!(normalize_segment("com1.md"), "com1-");
    assert_eq!(normalize_segment("foo.MD"), "foo.MD");
    assert_eq!(normalize_segment(".md"), "xmd");
    assert_eq!(normalize_segment("..md"), "x");
    let long = format!("{}.md", "a".repeat(300));
    let normalized = normalize_segment(&long);
    assert!(normalized.len() <= SEGMENT_CAP);
    assert!(!normalized.ends_with(".md"));
    let hash = sha256::hex_str(long.as_bytes());
    assert_eq!(
        normalized,
        format!("{}-{}", "a".repeat(SEGMENT_CAP - 13), &hash[..12])
    );
    assert_eq!(
        entry_record_name("workspace", "testing", "see_also", "docs/testing.md"),
        "workspace/testing/see_also/docs-testing"
    );
    assert_eq!(
        entry_record_name("workspace", "testing", "see_also", "tests/README.md"),
        "workspace/testing/see_also/tests-README"
    );
    assert_eq!(doc_record_name("repo.md", "demo.md"), "repo/demo");
    assert!(name_ok("workspace/testing/see_also/docs-testing"));
    assert!(!name_ok("workspace/testing/see_also/docs-testing.md"));
    assert!(!name_ok("foo.md/x"));
    assert!(!name_ok("x.md"));
}

#[test]
fn counters_after_the_suffix_strip_end_with_the_counter_and_never_the_suffix() {
    let record = entry_record_name("workspace", "testing", "see_also", "docs/testing.md");
    assert_eq!(record, "workspace/testing/see_also/docs-testing");
    assert_eq!(
        rename_name(&record, std::slice::from_ref(&record)),
        "workspace/testing/see_also/docs-testing-2"
    );
    let mut renamer = Renamer::new(Vec::new());
    assert_eq!(
        renamer.assign(&entry_record_name(
            "workspace",
            "testing",
            "see_also",
            "docs/testing.md"
        )),
        "workspace/testing/see_also/docs-testing"
    );
    assert_eq!(
        renamer.assign(&entry_record_name(
            "workspace",
            "testing",
            "see_also",
            "docs-testing.md"
        )),
        "workspace/testing/see_also/docs-testing-2"
    );
    let long = format!("{}/{}", "b".repeat(300), "c".repeat(300));
    assert!(rename_name(&long, &[normalize_name(&long)]).len() <= RECORD_NAME_CAP);
    for name in [record, renamer.taken().get(1).cloned().unwrap_or_default()] {
        let trace = format!("_trace/{name}/18446744073709551615");
        assert!(trace.len() <= 512, "trace key is {} bytes", trace.len());
        let parts: Vec<&str> = trace.split('/').collect();
        assert!(
            parts[..parts.len() - 1]
                .iter()
                .all(|part| !part.ends_with(".md")),
            "{trace}"
        );
    }
}

#[test]
fn the_caps_shorten_with_the_twelve_hex_digits_of_the_original_hash() {
    let long_segment = "a".repeat(300);
    let normalized = normalize_segment(&long_segment);
    assert!(normalized.len() <= SEGMENT_CAP);
    let hash = sha256::hex_str(long_segment.as_bytes());
    let short = &hash[..12];
    assert!(normalized.ends_with(&format!("-{short}")), "{normalized}");
    assert_eq!(
        normalized,
        format!("{}-{short}", "a".repeat(SEGMENT_CAP - 13))
    );

    let long_name = format!(
        "{}/{}/{}",
        "b".repeat(300),
        "c".repeat(300),
        "d".repeat(300)
    );
    let normalized_name = normalize_name(&long_name);
    assert!(normalized_name.len() <= RECORD_NAME_CAP);
    let whole_hash = sha256::hex_str(long_name.as_bytes());
    assert!(normalized_name.ends_with(&format!("-{}", &whole_hash[..12])));
    assert!(name_ok(&normalized_name));
    let trace_key = format!("_trace/{normalized_name}/18446744073709551615");
    assert!(
        trace_key.len() <= 512,
        "trace key is {} bytes",
        trace_key.len()
    );

    let mut taken = vec![normalized_name.clone()];
    let second = rename_name(&long_name, &taken);
    assert!(second.len() <= RECORD_NAME_CAP);
    assert!(second.ends_with("-2"));
    taken.push(second.clone());
    assert!(name_ok(&second));
}

#[test]
fn collisions_take_the_lowest_free_counter_and_case_twins_count_as_taken() {
    assert_eq!(rename_name("fresh", &[]), "fresh");
    assert_eq!(rename_name("store", &["store".to_string()]), "store-2");
    assert_eq!(
        rename_name("store", &["store".to_string(), "store-2".to_string()]),
        "store-3"
    );
    assert_eq!(
        rename_name("store", &["store".to_string(), "store-3".to_string()]),
        "store-2"
    );
    assert_eq!(rename_name("store", &["Store".to_string()]), "store-2");
    assert_eq!(rename_name("Store", &["store".to_string()]), "Store-2");

    let mut renamer = Renamer::new(vec!["alpha".to_string()]);
    assert_eq!(renamer.assign("ALPHA"), "ALPHA-2");
    assert_eq!(renamer.assign("alpha"), "alpha-3");
    assert_eq!(renamer.assign("alpha"), "alpha-4");
    assert_eq!(renamer.taken().len(), 4);
}

#[test]
fn name_ok_accepts_only_admitted_names() {
    assert!(name_ok("workspace/operations"));
    assert!(name_ok("workspace/operations/run/Install-an-extension"));
    assert!(!name_ok("-bad/x"));
    assert!(!name_ok("bad./x"));
    assert!(!name_ok("x/CON"));
    assert!(!name_ok("x//y"));
    assert!(!name_ok(""));
    assert!(!name_ok(&"a".repeat(RECORD_NAME_CAP + 1)));
}

#[test]
fn old_addresses_resolve_through_the_same_normalizer() {
    let cases = [
        ("docs#workspace/operations", "workspace/operations"),
        ("workspace/operations", "workspace/operations"),
        ("docs/workspace/operations.md", "workspace/operations"),
        (
            "docs#workspace/conventions/rule/rust/tests",
            "workspace/conventions/rule/rust-tests",
        ),
        (
            "docs#workspace/operations/run/Install an extension from a catalog",
            "workspace/operations/run/Install-an-extension-from-a-catalog",
        ),
        (
            "docs#workspace/operations/run/Install%20an%20extension%20from%20a%20catalog",
            "workspace/operations/run/Install-an-extension-from-a-catalog",
        ),
        (
            "docs#workspace/system-map/components/store%20module",
            "workspace/system-map/components/store-module",
        ),
        (
            "docs#workspace/docs-module/edges/consumes:the%20status-prefixed%20change%20delta",
            "workspace/docs-module/edges/consumes-the-status-prefixed-change-delta",
        ),
        (
            "docs#workspace/operations/test/Run an extension's tests",
            "workspace/operations/test/Run-an-extension-s-tests",
        ),
        (
            "docs#workspace/system-map/dependency_rules/system-map-d-k7m2q",
            "workspace/system-map/dependency_rules/system-map-d-k7m2q",
        ),
        (
            "docs#workspace/store/store-p1",
            "workspace/store/pitfalls/store-p1",
        ),
        (
            "docs#workspace/docs-module/docs-module-o1",
            "workspace/docs-module/responsibilities/docs-module-o1",
        ),
        (
            "docs#workspace/store/store-r1",
            "workspace/store/contract/store-r1",
        ),
        (
            "docs#workspace/demo/demo-c1",
            "workspace/demo/caveats/demo-c1",
        ),
        (
            "docs#workspace/testing/see_also/docs/testing.md",
            "workspace/testing/see_also/docs-testing",
        ),
        (
            "workspace/testing/see_also/docs/testing.md",
            "workspace/testing/see_also/docs-testing",
        ),
        (
            "docs#workspace/testing/see_also/docs%2Ftesting.md",
            "workspace/testing/see_also/docs-testing",
        ),
        (
            "docs#workspace/testing/see_also/docs-testing.md",
            "workspace/testing/see_also/docs-testing",
        ),
        (
            "docs#workspace/testing/see_also/docs-testing",
            "workspace/testing/see_also/docs-testing",
        ),
        (
            "docs#workspace/family-catalog/member_source/member_source",
            "workspace/family-catalog/member_source/member_source",
        ),
        (
            "repo_version/workspace/version",
            "repo_version/workspace/version",
        ),
    ];
    for (old, expected) in cases {
        assert_eq!(normalize_old_address(old).expect(old), expected, "{old}");
    }
    assert_eq!(
        normalize_old_address("docs#-bad/repo--name").expect("renamed doc"),
        doc_record_name("-bad", "repo--name")
    );
    assert_eq!(id_block("store-p1"), Some("pitfalls"));
    assert_eq!(id_block("docs-module-o1"), Some("responsibilities"));
    assert_eq!(id_block("store-r12"), Some("contract"));
    assert_eq!(id_block("store-r-abc12"), Some("contract"));
    assert_eq!(id_block("store-x1"), None);
    for bad in [
        "",
        "docs#workspace/store/header",
        "docs#workspace/store/pitfalls/",
        "docs#workspace/store/unknownblock/abc",
        "singleword",
    ] {
        assert!(normalize_old_address(bad).is_err(), "should refuse {bad:?}");
    }
}
