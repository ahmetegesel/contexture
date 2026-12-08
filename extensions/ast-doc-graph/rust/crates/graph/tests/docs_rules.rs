//! The docs extractor's rules, pinned case by case against the oracle's own
//! answers: the scalar helpers, the evidence heuristics, the id forms, the slug
//! dedupe, the pitfall id strip, the unitless skip, and the CRLF read.
//!
//! Every expected value here was read from the current TypeScript extractor
//! (the probe in the phase 2 lane journal), never hand-guessed.

use std::path::Path;

use graph::{extract_evidence_symbols, parse_array, parse_doc, slugify, unquote};

fn parse(content: &str, root: &str, file: &str, docs_root: &str) -> graph::ParseResult {
    parse_doc(
        content,
        &Path::new(root).join(file),
        Some(Path::new(root)),
        docs_root,
    )
}

#[test]
fn unquote_strips_one_quote_pair_and_its_escapes() {
    let cases = [
        ("\"quoted\"", "quoted"),
        ("'single'", "single"),
        ("  bare  ", "bare"),
        ("\"esc \\\"inner\\\"\"", "esc \"inner\""),
        ("\"\"", ""),
        ("'a\\\\b'", "a\\b"),
        ("\"a\\\\\\\"b\"", "a\\\"b"),
        ("'unbalanced", "'unbalanced"),
        ("\"x\"y\"", "x\"y"),
    ];
    for (raw, want) in cases {
        assert_eq!(unquote(raw), want, "unquote {raw:?}");
    }
}

#[test]
fn slugify_reads_the_first_sentence_and_bounds_the_slug() {
    let cases = [
        ("Record the phase: then more", "record-the-phase"),
        ("", "item"),
        ("!!!", "item"),
        ("A.B;C:D", "a"),
        ("Mixed_Case and spaces", "mixed-case-and-spaces"),
    ];
    for (text, want) in cases {
        assert_eq!(slugify(text, 40), want, "slugify {text:?}");
    }
    assert_eq!(slugify(&"x".repeat(60), 40), "x".repeat(40));
}

#[test]
fn parse_array_splits_on_commas_without_respecting_quotes() {
    assert_eq!(parse_array("[a/**, \"b c\", , 'd']"), ["a/**", "b c", "d"]);
    assert_eq!(parse_array(""), Vec::<String>::new());
    assert_eq!(parse_array("a, b"), ["a", "b"]);
    assert_eq!(parse_array("[one, two]"), ["one", "two"]);
    assert_eq!(parse_array("['a,b', c]"), ["'a", "b'", "c"]);
}

#[test]
fn evidence_keeps_identifiers_and_qnames_in_the_oracles_order() {
    let cases: [(&str, &[&str]); 25] = [
        (
            "alpha, beta; gamma (a, b)",
            &["a", "b", "alpha", "beta", "gamma"],
        ),
        ("foo in path/to.ts", &["foo"]),
        ("foo at path/to.ts and bar", &["foo"]),
        ("src/x.ts#Qualified.name", &["Qualified.name"]),
        ("a#b#c", &["c"]),
        ("`quoted`'q'\"d\"", &[]),
        ("call()! bang", &["call", "bang"]),
        ("class export const mu", &["mu"]),
        ("(alpha, `beta`, \"gamma\")", &["alpha", "beta", "gamma"]),
        ("x (a-b, c)", &["x"]),
        ("x in", &["x"]),
        ("x at", &["x"]),
        ("foo, bar()", &["foo", "bar"]),
        ("src/x.ts", &[]),
        ("obj.prop", &["obj.prop"]),
        ("a..b", &[]),
        (".hidden", &[]),
        ("x $y _z", &["x", "$y", "_z"]),
        ("(one, two) three; four", &["one", "two", "three", "four"]),
        ("a (b) c", &["b", "a", "c"]),
        ("alpha\u{a0}in\u{a0}src/x.ts", &["alpha"]),
        ("one,\u{a0}two", &["one", "two"]),
        ("alpha\u{2003}at\u{2003}src/x.ts", &["alpha"]),
        // JS \s omits U+0085, so the token stays one and names no symbol.
        ("alpha\u{85}beta", &[]),
        // JS \s includes U+FEFF, so the token splits into two symbols.
        ("alpha\u{feff}beta", &["alpha", "beta"]),
    ];
    for (raw, want) in cases {
        assert_eq!(
            extract_evidence_symbols(Some(raw)),
            want,
            "evidence {raw:?}"
        );
    }
    assert_eq!(extract_evidence_symbols(None), Vec::<String>::new());
    assert_eq!(extract_evidence_symbols(Some("")), Vec::<String>::new());
}

#[test]
fn the_doc_id_is_the_path_under_the_docs_root_when_nested_else_repo_and_slug() {
    let body = "@doc structural alpha\n  repo: r\n  description: \"d\"\n";
    let nested = parse(body, "/root", "docs/repo/alpha.md", "docs");
    assert_eq!(nested.doc.expect("a doc").id, "doc:repo:alpha");
    let flat = parse(body, "/root", "docs/alpha.md", "docs");
    assert_eq!(flat.doc.expect("a doc").id, "doc:r:alpha");
    let guides = parse(body, "/root", "guides/repo/alpha.md", "guides");
    assert_eq!(guides.doc.expect("a doc").id, "doc:repo:alpha");
    let wrong_root = parse(body, "/root", "guides/repo/alpha.md", "docs");
    assert_eq!(wrong_root.doc.expect("a doc").id, "doc:guides:repo:alpha");
    let mut no_root = parse_doc(body, Path::new("docs/alpha.md"), None, "docs");
    assert_eq!(no_root.doc.take().expect("a doc").id, "doc:r:alpha");
}

#[test]
fn an_empty_or_absent_repo_reads_unknown() {
    let flat = parse(
        "@doc overview flat\n  repo: \"\"\n  description: \"d\"\n",
        "/root",
        "docs/flat.md",
        "docs",
    );
    assert_eq!(flat.doc.expect("a doc").repo, "unknown");
    let absent = parse(
        "@doc overview absent\n  description: \"d\"\n",
        "/root",
        "docs/absent.md",
        "docs",
    );
    assert_eq!(absent.doc.expect("a doc").repo, "unknown");
}

#[test]
fn entries_before_the_first_doc_line_are_skipped_and_counted() {
    let result = parse(
        [
            "@contract",
            "  - rule: \"A rule before any doc line\"",
            "    evidence: \"earlyRule\"",
            "",
            "! [high/bug] leftover-p1: A bang pitfall before any doc line",
            "",
            "@pitfalls",
            "  - id: leftover-p2",
            "    summary: \"A quoted pitfall before any doc line\"",
            "",
            "@doc structural alpha",
            "  repo: w",
            "  description: \"alpha\"",
            "",
            "@contract",
            "  - rule: \"Alpha holds\"",
            "    evidence: \"alphaWork\"",
        ]
        .join("\n")
        .as_str(),
        "/root",
        "docs/alpha.md",
        "docs",
    );
    assert_eq!(result.unitless, 3);
    assert_eq!(
        result
            .rules
            .iter()
            .map(|rule| rule.statement.as_str())
            .collect::<Vec<_>>(),
        ["Alpha holds"]
    );
    assert!(result.pitfalls.is_empty());
}

#[test]
fn a_rule_without_a_statement_is_dropped_without_counting() {
    let result = parse(
        [
            "@contract",
            "  - rule: \"A rule before the doc\"",
            "    evidence: \"lost\"",
            "",
            "@doc structural alpha",
            "  repo: w",
            "  description: \"alpha\"",
            "@contract",
            "  - rule:",
            "  - rule: \"A kept rule\"",
            "    evidence: \"kept\"",
        ]
        .join("\n")
        .as_str(),
        "/root",
        "docs/alpha.md",
        "docs",
    );
    assert_eq!(result.unitless, 1);
    assert_eq!(result.rules.len(), 1);
    assert_eq!(result.rules[0].statement, "A kept rule");
}

#[test]
fn repeated_rule_statements_take_the_next_numbered_slug() {
    let result = parse(
        [
            "@doc structural alpha",
            "  repo: r",
            "  description: \"d\"",
            "",
            "@contract",
            "  - rule: \"Same statement\"",
            "    evidence: \"one\"",
            "  - rule: \"Same statement\"",
            "    evidence: \"two\"",
            "",
            "@rule cat/same-statement",
            "  statement: \"Same statement\"",
            "  evidence: \"three\"",
        ]
        .join("\n")
        .as_str(),
        "/root",
        "docs/repo/alpha.md",
        "docs",
    );
    assert_eq!(
        result
            .rules
            .iter()
            .map(|rule| rule.id.as_str())
            .collect::<Vec<_>>(),
        [
            "rule:alpha:same-statement",
            "rule:alpha:same-statement-2",
            "rule:alpha:cat-same-statement",
        ]
    );
}

#[test]
fn the_rule_header_slug_replaces_slashes_and_skips_the_id_line() {
    let result = parse(
        [
            "@doc structural eg",
            "  repo: workspace",
            "  description: \"d\"",
            "",
            "@contract",
            "  - rule: \"The numbered rule holds\"",
            "    id: eg-r2",
            "    evidence: \"numberedSym\"",
            "  - rule: \"The opaque rule holds\"",
            "    id: eg-r-k3x9m",
            "    evidence: \"opaqueSym\"",
        ]
        .join("\n")
        .as_str(),
        "/root",
        "docs/workspace/eg.md",
        "docs",
    );
    assert_eq!(
        result
            .rules
            .iter()
            .map(|rule| (
                rule.id.as_str(),
                rule.statement.as_str(),
                rule.evidence_symbols.clone()
            ))
            .collect::<Vec<_>>(),
        [
            (
                "rule:eg:the-numbered-rule-holds",
                "The numbered rule holds",
                vec!["numberedSym".to_string()]
            ),
            (
                "rule:eg:the-opaque-rule-holds",
                "The opaque rule holds",
                vec!["opaqueSym".to_string()]
            ),
        ]
    );
}

#[test]
fn pitfall_ids_strip_the_doc_slug_once_and_default_severity_and_type() {
    let result = parse(
        [
            "@doc structural beta",
            "  repo: r",
            "  description: \"d\"",
            "",
            "@pitfalls",
            "  - id: beta-p1",
            "    summary: \"s\"",
            "  - id: beta",
            "    summary: \"t\"",
            "  - id: pitfall:beta-p-abc12",
            "    summary: \"u\"",
            "    class: bug",
            "    severity: critical",
            "  - id: custom-p1",
            "    summary: \"v\"",
            "  ! [high/bug] zz: zed",
            "    evidence: \"ev\"",
        ]
        .join("\n")
        .as_str(),
        "/root",
        "docs/repo/beta.md",
        "docs",
    );
    assert_eq!(
        result
            .pitfalls
            .iter()
            .map(|pitfall| (
                pitfall.id.as_str(),
                pitfall.severity.as_str(),
                pitfall.pitfall_type.as_str(),
                pitfall.statement.as_str(),
            ))
            .collect::<Vec<_>>(),
        [
            ("pitfall:beta:p1", "medium", "gotcha", "s"),
            ("pitfall:beta:beta", "medium", "gotcha", "t"),
            ("pitfall:beta:p-abc12", "critical", "bug", "u"),
            ("pitfall:beta:custom-p1", "medium", "gotcha", "v"),
            ("pitfall:beta:zz", "high", "bug", "zed"),
        ]
    );
    assert_eq!(result.pitfalls[4].evidence_symbols, vec!["ev".to_string()]);
}

#[test]
fn the_oracles_whitespace_set_trims_feff_but_keeps_nel() {
    let feff = parse(
        "@doc overview feff\n  repo: r\n  description: \u{feff}flat\n",
        "/root",
        "docs/repo/feff.md",
        "docs",
    );
    assert_eq!(feff.doc.expect("a doc").summary, "flat");
    let nel = parse(
        "@doc overview nel\n  repo: r\n  description: \u{85}flat\n",
        "/root",
        "docs/repo/nel.md",
        "docs",
    );
    assert_eq!(nel.doc.expect("a doc").summary, "\u{85}flat");
}

#[test]
fn a_dotted_doc_slug_strips_like_the_oracles_prefix_regex() {
    let result = parse(
        [
            "@doc structural a.b",
            "  repo: r",
            "  description: \"d\"",
            "",
            "@pitfalls",
            "  - id: axb-p1",
            "    summary: \"A wildcard prefix\"",
            "  - id: a.b-p2",
            "    summary: \"A literal prefix\"",
        ]
        .join("\n")
        .as_str(),
        "/root",
        "docs/repo/alpha.md",
        "docs",
    );
    assert_eq!(
        result
            .pitfalls
            .iter()
            .map(|pitfall| pitfall.id.as_str())
            .collect::<Vec<_>>(),
        ["pitfall:a.b:p1", "pitfall:a.b:p2"]
    );
}

#[test]
fn a_multiline_scalar_stops_at_its_key_indent_and_trims_its_edges() {
    let result = parse(
        [
            "@doc structural beta",
            "  repo: r",
            "  description ::// x",
            "    line one",
            "",
            "    line two",
            "  sources: [a,",
            "   b]",
            "",
            "@contract",
            "  - rule: \"A rule\"",
            "    evidence: \"x\"",
        ]
        .join("\n")
        .as_str(),
        "/root",
        "docs/repo/beta.md",
        "docs",
    );
    let doc = result.doc.expect("a doc");
    assert_eq!(doc.summary, "line one\n\nline two");
    assert_eq!(doc.sources, ["a", "b"]);
}

#[test]
fn a_rule_block_keeps_caution_as_flat_detail_and_ignores_a_missing_statement() {
    let result = parse(
        [
            "@doc overview guided",
            "  repo: g",
            "  summary: \"s\"",
            "",
            "@rule a/b",
            "  evidence: \"noStatement\"",
            "@rule a/b",
            "  statement: \"Two remains: here\"",
            "  caution: \"cap\"",
        ]
        .join("\n")
        .as_str(),
        "/root",
        "guides/repo/guided.md",
        "guides",
    );
    assert_eq!(result.rules.len(), 1);
    let rule = &result.rules[0];
    assert_eq!(rule.id, "rule:guided:a-b");
    assert_eq!(rule.statement, "Two remains: here");
    assert_eq!(rule.detail.as_deref(), Some("cap"));
    assert_eq!(rule.doc_id, "doc:repo:guided");
}

#[test]
fn a_crlf_source_reads_the_same_as_lf() {
    let lf = "@doc structural crlf\n  repo: r\n  description: \"d\"\n\n@contract\n  - rule: \"A rule\"\n    evidence: \"x\"\n";
    let crlf = lf.replace('\n', "\r\n");
    let lf_result = parse(lf, "/root", "docs/repo/crlf.md", "docs");
    let crlf_result = parse(&crlf, "/root", "docs/repo/crlf.md", "docs");
    assert_eq!(lf_result, crlf_result);
    assert_eq!(crlf_result.rules.len(), 1);
}

#[test]
fn a_non_contract_block_never_emits_a_rule() {
    let result = parse(
        [
            "@doc overview flat",
            "  repo: r",
            "  description: \"d\"",
            "",
            "@refs",
            "  - rule: \"Not a contract\"",
            "    evidence: \"nope\"",
            "@responsibilities",
            "  - \"A responsibility item never becomes a rule\"",
            "    id: flat-o-abc12",
        ]
        .join("\n")
        .as_str(),
        "/root",
        "docs/flat.md",
        "docs",
    );
    assert!(result.rules.is_empty());
    assert!(result.pitfalls.is_empty());
    assert_eq!(result.unitless, 0);
}
