//! Ruling one: docs conversion passes over every failing doc, lands it as it stands, and names
//! each piece with what is off and the post-migration docs command; the record audit names the
//! same pieces with the same off and command.
#![cfg(test)]

use std::collections::BTreeMap;

use docs_core::audit;
use docs_core::convert;
use docs_core::grammar::Grammar;

fn grammar() -> Grammar {
    let text = include_str!("../../../../.contexture/extensions/modules/docs/scripts/doc.grammar");
    Grammar::parse(text).expect("grammar")
}

fn items(out: &convert::Conversion, old: &[(String, Vec<u8>)]) -> Vec<(String, Vec<u8>)> {
    let mut items: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    for doc in &out.wires {
        let wire = String::from_utf8_lossy(&doc.wire);
        let mut lines = wire.lines().peekable();
        while let Some(line) = lines.next() {
            if line != "item=record" {
                continue;
            }
            let _container = lines.next().unwrap_or_default();
            let address = lines
                .next()
                .unwrap_or_default()
                .strip_prefix("address=")
                .unwrap_or_default()
                .to_string();
            let mut content = String::new();
            while let Some(next) = lines.peek() {
                if *next == "item=record" {
                    break;
                }
                content.push_str(lines.next().unwrap_or_default());
                content.push('\n');
            }
            content.push_str("_change: \"not_said\"\n_version: \"1\"\n");
            items.insert(address, content.into_bytes());
        }
    }
    for key in &out.untouched {
        if let Some((_, bytes)) = old.iter().find(|(k, _)| k == key) {
            items.insert(key.clone(), bytes.clone());
        }
    }
    items.into_iter().collect()
}

const DUP_BLOCK: &str = "@doc capability dupblock\n  repo: m1\n  description: \"A doc\"\n  sources: [src/**]\n  keywords: [demo]\n\n@see_also\n  - ref: one\n    why: \"one\"\n\n@see_also\n  - ref: two\n    why: \"two\"\n";
const DUP_KEY: &str = "@doc capability dupkey\n  repo: m2\n  description: \"A doc\"\n  sources: [src/**]\n  keywords: [demo]\n\n@dependencies\n  - target: core\n    nature: internal\n    why: \"one\"\n  - target: core\n    nature: internal\n    why: \"two\"\n";
const MISSING: &str = "@doc capability missing\n  repo: m3\n  description: \"A doc\"\n  sources: [src/**]\n  keywords: [demo]\n\n@dependencies\n  - target: core\n    nature: internal\n";
const OUTSIDE: &str = "@doc capability outside\n  repo: m4\n  description: \"A doc\"\n  sources: [src/**]\n  keywords: [demo]\n\n@pitfalls\n  - id: outside-p1\n    summary: \"s\"\n    class: bug\n    severity: urgent\n    trigger: \"t\"\n    consequence: \"c\"\n    evidence: \"sym\"\n";
const WRONG_SHAPE: &str = "@doc capability shape\n  repo: m5\n  description: \"A doc\"\n  sources: [src/**]\n  keywords: [demo]\n\n@dependencies\n  - target: core\n    nature ::\n      internal\n    why: \"ok\"\n";
const HEADER_REPO: &str = "@doc capability headerrepo\n  repo: other\n  description: \"A doc\"\n  sources: [src/**]\n  keywords: [demo]\n";
const UNKNOWN_FIELD: &str = "@doc capability unknownfield\n  repo: m7\n  description: \"A doc\"\n  sources: [src/**]\n  keywords: [demo]\n  bogus: \"kept\"\n\n@dependencies\n  - target: core\n    nature: internal\n    why: \"ok\"\n    flavor: \"extra\"\n";
const NON_DOC: &str = "not a doc\n";
const UNKNOWN_BLOCK_BEFORE: &str = "@doc capability ubefore\n  repo: m9\n  description: \"A doc\"\n  sources: [src/**]\n  keywords: [demo]\n\n@bogus\n  field: value\n\n@dependencies\n  - target: core\n    nature: internal\n    why: \"ok\"\n";
const UNKNOWN_BLOCK_AFTER: &str = "@doc capability uafter\n  repo: m10\n  description: \"A doc\"\n  sources: [src/**]\n  keywords: [demo]\n\n@dependencies\n  - target: core\n    nature: internal\n    why: \"ok\"\n\n@bogus\n  field: value\n";

fn corpus() -> Vec<(String, Vec<u8>)> {
    vec![
        ("m1/dupblock".to_string(), DUP_BLOCK.as_bytes().to_vec()),
        ("m2/dupkey".to_string(), DUP_KEY.as_bytes().to_vec()),
        ("m3/missing".to_string(), MISSING.as_bytes().to_vec()),
        ("m4/outside".to_string(), OUTSIDE.as_bytes().to_vec()),
        ("m5/shape".to_string(), WRONG_SHAPE.as_bytes().to_vec()),
        ("m6/headerrepo".to_string(), HEADER_REPO.as_bytes().to_vec()),
        (
            "m7/unknownfield".to_string(),
            UNKNOWN_FIELD.as_bytes().to_vec(),
        ),
        ("m8/notes".to_string(), NON_DOC.as_bytes().to_vec()),
    ]
}

fn has_issue(issues: &[docs_core::records::Issue], what_part: &str, fix_part: &str) -> bool {
    issues
        .iter()
        .any(|issue| issue.what.contains(what_part) && issue.fix.contains(fix_part))
}

#[test]
fn conversion_passes_all_eight_and_names_each_with_a_docs_command() {
    let g = grammar();
    let old = corpus();
    let out = convert::convert(&g, &old);
    assert_eq!(out.wires.len(), 7, "{:?}", out.issues);
    assert_eq!(out.untouched, vec!["m8/notes".to_string()]);
    for issue in &out.issues {
        assert!(!issue.fix.contains("edit the old doc"), "{}", issue.fix);
        assert!(!issue.fix.contains("ctx migrate again"), "{}", issue.fix);
    }
    assert!(has_issue(
        &out.issues,
        "duplicate block name '@see_also' merged",
        "ctx docs remove m1 dupblock --reason=\"fix duplicate block @see_also\" && ctx docs write m1 dupblock"
    ));
    assert!(has_issue(
        &out.issues,
        "duplicate key 'core' in container 'dependencies' appears twice",
        "ctx docs write m2 dupkey --replace --reason=\"fix duplicate key core\""
    ));
    assert!(out
        .renames
        .iter()
        .any(|(old, new)| old == "docs#m2/dupkey/dependencies/core"
            && new == "m2/dupkey/dependencies/core-2"));
    assert!(has_issue(
        &out.issues,
        "required field 'why' is missing in container 'dependencies'",
        "ctx docs entry m3 missing dependencies core --why=restored"
    ));
    assert!(has_issue(
        &out.issues,
        "field 'severity' value 'urgent' is outside one-of low|medium|high|critical",
        "ctx docs pitfall m4 outside outside-p1 --severity=low"
    ));
    assert!(has_issue(
        &out.issues,
        "field 'nature' is stored as a block, declared line",
        "ctx docs entry m5 shape dependencies core --nature=internal"
    ));
    assert!(has_issue(
        &out.issues,
        "the header names repo 'other', the address names 'm6'; kept the address",
        "ctx docs remove m6 headerrepo --reason=\"fix header repo\" && ctx docs write m6 headerrepo"
    ));
    assert!(has_issue(
        &out.issues,
        "field 'bogus' is not in the grammar; kept as original text",
        "ctx docs remove m7 unknownfield --reason=\"drop the unknown field bogus\" && ctx docs write m7 unknownfield"
    ));
    assert!(has_issue(
        &out.issues,
        "field 'flavor' is not in the grammar; kept as original text",
        "ctx docs remove m7 unknownfield --reason=\"drop the unknown field flavor\" && ctx docs write m7 unknownfield"
    ));
    assert!(out
        .issues
        .iter()
        .any(|issue| issue.piece == "docs#m8/notes"
            && issue.what.contains("not a doc; left in place")));
}

#[test]
fn record_audit_names_the_same_pieces_with_the_same_off_and_command() {
    let g = grammar();
    let old = corpus();
    let out = convert::convert(&g, &old);
    let records = items(&out, &old);
    let selected: Vec<String> = vec![
        "m1/dupblock".to_string(),
        "m2/dupkey".to_string(),
        "m3/missing".to_string(),
        "m4/outside".to_string(),
        "m5/shape".to_string(),
        "m6/headerrepo".to_string(),
        "m7/unknownfield".to_string(),
        "m8/notes".to_string(),
    ];
    let report = audit::audit_records(&g, &selected, &records);
    let text = String::from_utf8_lossy(&report.stderr);
    assert_eq!(report.rc, 1, "{text}");
    for part in [
        "duplicate block name '@see_also' merged: one block holds both blocks' entries",
        "ctx docs remove m1 dupblock --reason=\"fix duplicate block @see_also\" && ctx docs write m1 dupblock",
        "duplicate key 'core' in container 'dependencies' appears twice",
        "ctx docs write m2 dupkey --replace --reason=\"fix duplicate key core\"",
        "required field 'why' is missing in container 'dependencies'",
        "ctx docs entry m3 missing dependencies core --why=restored",
        "field 'severity' value 'urgent' is outside one-of low|medium|high|critical",
        "ctx docs pitfall m4 outside outside-p1 --severity=low",
        "field 'nature' is stored as a block, declared line",
        "ctx docs entry m5 shape dependencies core --nature=internal",
        "the header names repo 'other', the address names 'm6'; kept the address",
        "ctx docs remove m6 headerrepo --reason=\"fix header repo\" && ctx docs write m6 headerrepo",
        "field 'bogus' is not in the grammar; kept as original text",
        "field 'flavor' is not in the grammar; kept as original text",
        "ctx docs remove m7 unknownfield --reason=\"drop the unknown field bogus\" && ctx docs write m7 unknownfield",
        "docs#m8/notes: file under the corpus root is not a doc; left in place",
    ] {
        assert!(text.contains(part), "missing '{part}' in:\n{text}");
    }
}

fn assert_unknown_block_once(grammar: &Grammar, repo: &str, slug: &str, md: &str) {
    let old = vec![(format!("{repo}/{slug}"), md.as_bytes().to_vec())];
    let out = convert::convert(grammar, &old);
    assert_eq!(out.wires.len(), 1, "{:?}", out.issues);
    let wire = String::from_utf8_lossy(&out.wires[0].wire);
    assert_eq!(wire.matches("@bogus").count(), 1, "{wire}");
    assert_eq!(wire.matches("field: value").count(), 1, "{wire}");
    assert!(has_issue(
        &out.issues,
        "block '@bogus' is not in the grammar; kept as original text",
        "drop the unknown block"
    ));
    assert!(has_issue(
        &out.issues,
        "field 'field' is not in the grammar; kept as original text",
        "drop the unknown field field"
    ));
    let records = items(&out, &old);
    let selected = vec![format!("{repo}/{slug}")];
    let report = audit::audit_records(grammar, &selected, &records);
    let text = String::from_utf8_lossy(&report.stderr);
    let audit_lines: Vec<String> = text
        .lines()
        .filter(|line| !line.starts_with("docs-audit: FAILED"))
        .map(str::to_string)
        .collect();
    let conversion_lines: Vec<String> = out.issues.iter().map(|issue| issue.line()).collect();
    assert_eq!(audit_lines, conversion_lines, "{text}");
}

#[test]
fn an_unknown_block_before_or_after_a_known_block_enters_original_once_and_naming_matches_the_audit(
) {
    let g = grammar();
    assert_unknown_block_once(&g, "m9", "ubefore", UNKNOWN_BLOCK_BEFORE);
    assert_unknown_block_once(&g, "m10", "uafter", UNKNOWN_BLOCK_AFTER);
}

#[test]
fn record_audit_names_a_nested_non_doc_file_left_in_place() {
    let g = grammar();
    let items = vec![("zz/sub/notes".to_string(), NON_DOC.as_bytes().to_vec())];
    let selected = vec!["zz/sub/notes".to_string()];
    let report = audit::audit_records(&g, &selected, &items);
    let text = String::from_utf8_lossy(&report.stderr);
    assert_eq!(report.rc, 1, "{text}");
    assert!(
        text.contains("docs#zz/sub/notes: file under the corpus root is not a doc; left in place"),
        "{text}"
    );
    assert!(
        text.contains("docs-audit: FAILED with 1 error(s)"),
        "{text}"
    );
}

#[test]
fn duplicate_rule_ids_and_ids_across_docs_take_the_lowest_counter_and_are_named() {
    let g = grammar();
    let rule = |slug: &str, id: &str| {
        format!(
            "@doc conventions {slug}\n  repo: rr\n  description: \"Conventions\"\n  sources: [src/**]\n  keywords: [rules]\n\n@rule {id}\n  directive: must\n  statement: \"Test it\"\n  status: followed\n  prevalence: universal\n  layer: repo\n  provenance: ratified\n  evidence: \"sym\"\n"
        )
        .into_bytes()
    };
    let pit = |slug: &str| {
        format!(
            "@doc structural {slug}\n  repo: rr\n  description: \"A doc\"\n  sources: [src/**]\n  keywords: [demo]\n\n@pitfalls\n  - id: shared-p1\n    summary: \"s\"\n    class: bug\n    severity: low\n    trigger: \"t\"\n    consequence: \"c\"\n    evidence: \"sym\"\n"
        )
        .into_bytes()
    };
    let old = vec![
        ("rr/one".to_string(), rule("one", "rust/tests")),
        ("rr/two".to_string(), rule("two", "rust/tests")),
        ("rr/pone".to_string(), pit("pone")),
        ("rr/ptwo".to_string(), pit("ptwo")),
    ];
    let out = convert::convert(&g, &old);
    assert_eq!(out.wires.len(), 4, "{:?}", out.issues);
    assert!(out.renames.iter().any(
        |(old, new)| old == "docs#rr/two/rule/rust/tests" && new == "rr/two/rule/rust-tests-2"
    ));
    assert!(out
        .renames
        .iter()
        .any(|(old, new)| old == "docs#rr/ptwo/pitfalls/shared-p1"
            && new == "rr/ptwo/pitfalls/shared-p1-2"));
    assert!(has_issue(
        &out.issues,
        "duplicate rule id 'rust/tests' appears twice in repo 'rr'",
        "ctx docs write rr two --replace --reason=\"fix duplicate rule id rust/tests\""
    ));
    assert!(has_issue(
        &out.issues,
        "duplicate id 'shared-p1' appears twice in repo 'rr'",
        "ctx docs write rr ptwo --replace --reason=\"fix duplicate id shared-p1\""
    ));
    let records = items(&out, &old);
    let selected: Vec<String> = old.iter().map(|(k, _)| k.clone()).collect();
    let report = audit::audit_records(&g, &selected, &records);
    let text = String::from_utf8_lossy(&report.stderr);
    assert_eq!(report.rc, 1, "{text}");
    assert!(
        text.contains("duplicate rule id 'rust/tests' appears twice in repo 'rr'"),
        "{text}"
    );
    assert!(
        text.contains("duplicate id 'shared-p1' appears twice in repo 'rr'"),
        "{text}"
    );
}
