//! The module data declaration grammar and field validator called directly with bytes: every
//! refusal kind, its line and values, defaults, CRLF, flat and aliased declarations, document
//! rules, and field line naming. No storage, no file, no process.

#![cfg(test)]

use ctx_core::store_rule::{
    check_declaration_fields, parse_declaration, Declaration, DeclarationRefusal, FieldLineRefusal,
};
use ctx_core::store_text::StoreTextKind;

fn parse(src: &[u8], ns: &[u8], aliased: bool) -> Result<Declaration, DeclarationRefusal> {
    parse_declaration(src, b"data", ns, aliased)
}

fn refused(src: &str) -> DeclarationRefusal {
    parse(src.as_bytes(), b"notes", false).unwrap_err()
}

fn refused_bytes(src: &[u8], ns: &[u8], aliased: bool) -> DeclarationRefusal {
    parse(src, ns, aliased).unwrap_err()
}

// DCL-01 [modules-r10]
#[test]
fn defaults_fill_the_ten_lines() {
    let d = parse(b"key: <id>\n", b"notes", false).unwrap();
    assert_eq!(d.namespace, b"notes");
    assert_eq!(d.root, b"notes");
    assert_eq!(d.suffix, b"");
    assert_eq!(d.key, b"<id>");
    assert_eq!(d.fallback, b"");
    assert_eq!(d.form, b"");
    assert_eq!(d.format, b"");
    assert_eq!(d.fields, b"");
    assert_eq!(d.title, b"key");
    assert_eq!(d.snippet, b"line");
    assert!(d.documents.is_empty());
    assert!(d.unsearched.is_empty());
    assert!(d.field_lines.is_empty());

    let flat = parse(b"key: <a>\nfields: a, b\nformat: json\n", b"notes", false).unwrap();
    assert_eq!(
        (
            flat.form.as_slice(),
            flat.format.as_slice(),
            flat.fields.as_slice(),
            flat.title.as_slice()
        ),
        (&b"flat"[..], &b"json"[..], &b"a,b"[..], &b"key"[..])
    );
    let flat_default_format = parse(b"key: <a>\nsearch: flat\n", b"notes", false).unwrap();
    assert_eq!(flat_default_format.format, b"text");
}

// DCL-02 [modules-r10]
#[test]
fn crlf_reads_as_lf_and_last_line_without_lf_reads() {
    let lf = b"# c\nkey: <unit>/<rest...>\nsuffix: .md\nroot: .contexture/units\ndocument: <unit>/state.md state state -\nunsearched: <unit>/x.md\nfield: a: required line\n";
    let crlf: Vec<u8> = String::from_utf8(lf.to_vec())
        .unwrap()
        .replace('\n', "\r\n")
        .into_bytes();
    assert_eq!(parse(lf, b"notes", false), parse(&crlf, b"notes", false));
    let d = parse(lf, b"notes", false).unwrap();
    assert_eq!(d.form, b"documents");
    assert_eq!(d.title, b"head");
    assert_eq!(d.snippet, b"line");
    assert_eq!(
        d.documents,
        vec![b"<unit>/state.md\tstate\tstate\t-".to_vec()]
    );
    assert_eq!(d.unsearched, vec![b"<unit>/x.md".to_vec()]);
    assert_eq!(d.field_lines, vec![(b"a: required line".to_vec(), 7)]);
    assert_eq!(parse(b"key: <a>", b"notes", false).unwrap().key, b"<a>");
}

// DCL-03 [modules-r10]
#[test]
fn flat_aliased_and_document_shapes() {
    let a = parse(b"key: <a>\nroot: x\nfallback_root: y\n", b"alias", true).unwrap();
    assert_eq!(
        (a.root.as_slice(), a.fallback.as_slice()),
        (&b"alias"[..], &b""[..])
    );
    let docs = parse(
        b"key: <a>/<b>\nsuffix: .md\ndocument: <a>/<b> doc item @item\ndocument: <a>/<b> doc document -\nunsearched: <a>/<b>\n",
        b"notes",
        false,
    )
    .unwrap();
    assert_eq!(docs.form, b"documents");
    assert_eq!(docs.title, b"head");
    assert_eq!(
        docs.documents,
        vec![
            b"<a>/<b>\tdoc\titem\t@item".to_vec(),
            b"<a>/<b>\tdoc\tdocument\t-".to_vec()
        ]
    );
    assert_eq!(docs.unsearched, vec![b"<a>/<b>".to_vec()]);
    let fields = parse(
        b"key: <a>\nfields: a, b c\nsearch: flat\nformat: text\ntitle: name\nsnippet: line\n",
        b"notes",
        false,
    )
    .unwrap();
    assert_eq!(fields.fields, b"a,bc");
    assert_eq!(fields.title, b"name");
    assert_eq!(fields.snippet, b"line");
}

// DCL-04 [modules-r10]
#[test]
fn refuses_lines_and_unknown_fields() {
    assert_eq!(
        refused("key: <a>\nbogus\n"),
        DeclarationRefusal::NotFieldLine {
            line: 2,
            fname: b"data".to_vec()
        }
    );
    assert_eq!(
        refused("key: <a>\nroot: a\nroot: b\n"),
        DeclarationRefusal::DuplicateField {
            field: b"root".to_vec()
        }
    );
    assert_eq!(
        refused("namespace: x\n"),
        DeclarationRefusal::UnknownNamespaceField
    );
    assert_eq!(
        refused("modes: exact\n"),
        DeclarationRefusal::UnknownModesField
    );
    assert_eq!(
        refused("changes: x\n"),
        DeclarationRefusal::UnknownChangesField
    );
    assert_eq!(
        refused("bogus: x\n"),
        DeclarationRefusal::UnknownField {
            field: b"bogus".to_vec()
        }
    );
    assert_eq!(
        refused(": x\n"),
        DeclarationRefusal::UnknownField {
            field: b"".to_vec()
        }
    );
    assert_eq!(
        refused("key: <a>\nformat: text\nformat: json\n"),
        DeclarationRefusal::DuplicateField {
            field: b"format".to_vec()
        }
    );
    assert_eq!(
        refused("# only a comment\n\n   \n"),
        DeclarationRefusal::NoKeyPattern
    );
    assert_eq!(
        refused("key: <a>\ndocument: a b c\n"),
        DeclarationRefusal::DocumentRuleArity { line: 2 }
    );
    assert_eq!(
        refused("document: a/ b c -\n"),
        DeclarationRefusal::DocumentKeyPattern {
            line: 1,
            pattern: b"a/".to_vec()
        }
    );
    assert_eq!(
        refused("document: a B c -\n"),
        DeclarationRefusal::DocumentSection {
            line: 1,
            section: b"B".to_vec()
        }
    );
    assert_eq!(
        refused("document: a b 1c -\n"),
        DeclarationRefusal::DocumentEntityType {
            line: 1,
            entity: b"1c".to_vec()
        }
    );
    assert_eq!(
        refused("document: a b c @\n"),
        DeclarationRefusal::DocumentHeadMarker {
            line: 1,
            marker: b"@".to_vec()
        }
    );
    assert_eq!(
        refused("unsearched: a b\n"),
        DeclarationRefusal::UnsearchedArity { line: 1 }
    );
    assert_eq!(
        refused("unsearched: a//b\n"),
        DeclarationRefusal::UnsearchedPattern {
            line: 1,
            pattern: b"a//b".to_vec()
        }
    );
    assert_eq!(
        refused("field:   \n"),
        DeclarationRefusal::EmptyFieldLine { line: 1 }
    );
}

// DCL-05 [modules-r10]
#[test]
fn refuses_values() {
    assert_eq!(
        refused_bytes(b"key: <a>\n", b"Bad", false),
        DeclarationRefusal::MalformedNamespace {
            namespace: b"Bad".to_vec()
        }
    );
    for root in ["/abs", "a/../b", "a b", "../outside"] {
        assert_eq!(
            refused(&format!("key: <a>\nroot: {root}\n")),
            DeclarationRefusal::MalformedRoot {
                root: root.as_bytes().to_vec()
            }
        );
    }
    assert_eq!(
        refused("key: <a>\nfallback_root: /abs\n"),
        DeclarationRefusal::MalformedFallbackRoot {
            fallback: b"/abs".to_vec()
        }
    );
    assert_eq!(
        refused("key: <a>\nroot: a\nfallback_root: a\n"),
        DeclarationRefusal::FallbackEqualsRoot {
            fallback: b"a".to_vec()
        }
    );
    assert_eq!(
        refused("key: <a>\nroot: a\nfallback_root: a/b\n"),
        DeclarationRefusal::NestedRoots {
            fallback: b"a/b".to_vec(),
            root: b"a".to_vec()
        }
    );
    assert_eq!(
        refused("key: <a>\nroot: old/new\nfallback_root: old\n"),
        DeclarationRefusal::NestedRoots {
            fallback: b"old".to_vec(),
            root: b"old/new".to_vec()
        }
    );
    assert_eq!(
        refused_bytes(b"fallback_root: legacy\nkey: <u>\n", b"legacy", false),
        DeclarationRefusal::FallbackEqualsRoot {
            fallback: b"legacy".to_vec()
        }
    );
    assert_eq!(
        refused("key: <a>\nsuffix: x/y\n"),
        DeclarationRefusal::MalformedSuffix {
            suffix: b"x/y".to_vec()
        }
    );
    assert_eq!(
        refused("key: a\n"),
        DeclarationRefusal::MalformedKeyPattern { key: b"a".to_vec() }
    );
    let long = "x".repeat(49);
    assert_eq!(
        refused(&format!("key: <a>\nsuffix: {long}\n")),
        DeclarationRefusal::SuffixTooLong {
            line: 2,
            suffix: long.into_bytes()
        }
    );
    assert!(
        parse(
            &format!("key: <a>\nsuffix: {}\n", "x".repeat(48)).into_bytes(),
            b"notes",
            false
        )
        .unwrap()
        .suffix
        .len()
            == 48
    );
    assert_eq!(
        refused("key: <a...>\n"),
        DeclarationRefusal::EmptySuffixWithMulti {
            line: 1,
            key: b"<a...>".to_vec()
        }
    );
}

// DCL-06 [modules-r10]
#[test]
fn refuses_search_forms_formats_fields_title_and_snippet() {
    assert_eq!(
        refused("key: <a>\nsearch: ranked\n"),
        DeclarationRefusal::MalformedSearchForm {
            form: b"ranked".to_vec()
        }
    );
    assert_eq!(
        refused("key: <a>\nsearch: documents\n"),
        DeclarationRefusal::DocumentsWithoutRules
    );
    assert_eq!(
        refused("key: <a>\nsearch: documents\nformat: text\ndocument: <a> b c -\n"),
        DeclarationRefusal::DocumentsWithFormatOrFields
    );
    assert_eq!(
        refused("key: <a>\nsearch: flat\ndocument: <a> b c -\n"),
        DeclarationRefusal::DocumentsRuleWithoutForm
    );
    assert_eq!(
        refused("key: <a>\nformat: yaml\n"),
        DeclarationRefusal::MalformedFormat {
            format: b"yaml".to_vec()
        }
    );
    assert_eq!(
        refused("key: <a>\nfields: a,,b\n"),
        DeclarationRefusal::MalformedFields {
            fields: b"a,,b".to_vec()
        }
    );
    assert_eq!(
        refused("key: <a>\nfields: ,a\n"),
        DeclarationRefusal::MalformedFields {
            fields: b",a".to_vec()
        }
    );
    assert_eq!(
        refused("key: <a>\nfields: a,b/c\n"),
        DeclarationRefusal::MalformedFieldName {
            name: b"b/c".to_vec()
        }
    );
    assert_eq!(
        refused("key: <a>\ntitle: a b\n"),
        DeclarationRefusal::MalformedTitle {
            title: b"a b".to_vec()
        }
    );
    assert_eq!(
        refused("key: <a>\ndocument: <a> s e -\ntitle: line\n"),
        DeclarationRefusal::MalformedDocumentTitle {
            title: b"line".to_vec()
        }
    );
    assert_eq!(
        refused("key: <a>\nsnippet: para\n"),
        DeclarationRefusal::MalformedSnippet {
            snippet: b"para".to_vec()
        }
    );
}

// DCL-07 [modules-r10]
#[test]
fn field_lines_name_their_data_file_line_and_kind() {
    let d = parse(
        b"key: <a>\n\nfield: a: required line\n# c\nfield: a: optional line\n",
        b"notes",
        false,
    )
    .unwrap();
    let r = check_declaration_fields(&d).unwrap_err();
    assert_eq!(
        r,
        FieldLineRefusal {
            line: 5,
            kind: StoreTextKind::FieldTwice {
                field: b"a".to_vec()
            }
        }
    );
    let cases: Vec<(&[u8], StoreTextKind)> = vec![
        (b"a optional line", StoreTextKind::DeclarationGrammar),
        (
            b"Status: optional line",
            StoreTextKind::FieldNameShape {
                field: b"Status".to_vec(),
            },
        ),
        (
            b"add-x: optional line",
            StoreTextKind::FieldReserved {
                field: b"add-x".to_vec(),
            },
        ),
        (
            b"status: optional line ",
            StoreTextKind::FieldTrailingBlank {
                field: b"status".to_vec(),
            },
        ),
        (
            b"status: optional  line",
            StoreTextKind::FieldDoubledBlank {
                field: b"status".to_vec(),
            },
        ),
        (
            b"x:optional line",
            StoreTextKind::FieldGrammar {
                field: b"x".to_vec(),
            },
        ),
        (
            b"status: mandatory line",
            StoreTextKind::FieldPresence {
                field: b"status".to_vec(),
                word: b"mandatory".to_vec(),
            },
        ),
        (
            b"status: optional text",
            StoreTextKind::FieldShape {
                field: b"status".to_vec(),
                word: b"text".to_vec(),
            },
        ),
        (
            b"status: optional line one-of",
            StoreTextKind::FieldOneOfEmpty {
                field: b"status".to_vec(),
            },
        ),
        (
            b"status: optional line one-of A||B",
            StoreTextKind::FieldOneOfValueEmpty {
                field: b"status".to_vec(),
                set: b"A||B".to_vec(),
            },
        ),
        (
            b"status: optional line one-of A|B list",
            StoreTextKind::FieldClauseAfterOneOf {
                field: b"status".to_vec(),
                word: b"list".to_vec(),
            },
        ),
        (
            b"status: optional line default",
            StoreTextKind::FieldDefaultEmpty {
                field: b"status".to_vec(),
            },
        ),
        (
            b"status: optional line wide",
            StoreTextKind::FieldUnknownClause {
                field: b"status".to_vec(),
                rest: b"wide".to_vec(),
            },
        ),
        (
            b"note: optional block list",
            StoreTextKind::FieldBlockList {
                field: b"note".to_vec(),
            },
        ),
        (
            b"note: optional block one-of A|B",
            StoreTextKind::FieldBlockOneOf {
                field: b"note".to_vec(),
            },
        ),
        (
            b"note: optional block default x",
            StoreTextKind::FieldBlockDefault {
                field: b"note".to_vec(),
            },
        ),
        (
            b"tags: optional line list default x",
            StoreTextKind::FieldListDefault {
                field: b"tags".to_vec(),
            },
        ),
        (
            b"status: required line default OPEN",
            StoreTextKind::FieldRequiredDefault {
                field: b"status".to_vec(),
            },
        ),
        (
            b"status: optional line one-of A|B default today",
            StoreTextKind::FieldTodayOneOf {
                field: b"status".to_vec(),
            },
        ),
        (
            b"status: optional line one-of A|B default C",
            StoreTextKind::FieldDefaultNotInSet {
                field: b"status".to_vec(),
                default: b"C".to_vec(),
                set: b"A|B".to_vec(),
            },
        ),
    ];
    for (line, expected) in &cases {
        let mut src = b"key: <a>\nfield: ".to_vec();
        src.extend_from_slice(line);
        src.push(b'\n');
        let d = parse(&src, b"n", false).unwrap();
        let r = check_declaration_fields(&d).unwrap_err();
        assert_eq!(r.line, 2, "{:?}", String::from_utf8_lossy(line));
        assert_eq!(&r.kind, expected, "{:?}", String::from_utf8_lossy(line));
    }
    let cr = parse_bytes(b"key: <a>\nfield: a: required\rline\n");
    assert_eq!(
        check_declaration_fields(&cr).unwrap_err(),
        FieldLineRefusal {
            line: 2,
            kind: StoreTextKind::DeclarationCarriageReturn
        }
    );
    let utf = parse_bytes(b"key: <a>\nfield: a: required \xff\n");
    assert_eq!(
        check_declaration_fields(&utf).unwrap_err(),
        FieldLineRefusal {
            line: 2,
            kind: StoreTextKind::DeclarationNotUtf8
        }
    );
    let mut empty = Declaration::default();
    empty.field_lines.push((Vec::new(), 3));
    assert_eq!(
        check_declaration_fields(&empty).unwrap_err(),
        FieldLineRefusal {
            line: 3,
            kind: StoreTextKind::DeclarationEmpty
        }
    );
    let ok = parse(b"key: <a>\nfield: a: required line\n", b"n", false).unwrap();
    assert_eq!(check_declaration_fields(&ok), Ok(()));
    assert_eq!(check_declaration_fields(&Declaration::default()), Ok(()));
}

fn parse_bytes(src: &[u8]) -> Declaration {
    parse(src, b"n", false).unwrap()
}
