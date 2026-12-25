//! The data file grammar: one `field: value` line per field, a line opening with # a
//! comment, LF and CRLF read alike; the effective store fields and the document rules, every
//! refusal worded as the shell data reader words it. The pure grammar and validator live in
//! ctx_core::store_rule::declaration; this module renders today's exact lines.

pub use ctx_core::store_rule::declaration::records;
pub use ctx_core::store_rule::Declaration;
use ctx_core::store_rule::{
    check_declaration_fields, parse_declaration, DeclarationRefusal, FieldLineRefusal,
};

use crate::fields;
use crate::sys::q;

/// What the answer carries beyond the ten lines and the document rules.
#[derive(Debug, Default, Clone, Copy)]
pub struct Want {
    pub fallback: bool,
    pub unsearched: bool,
    pub fields: bool,
}

/// The declaration facts a driver reads for its nature alone: namespace, root, suffix, key
/// pattern, fallback root, and the document/unsearched lines. No grammar check is made; a
/// validated declaration is guaranteed by the front door.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct RawFacts {
    pub ns: Vec<u8>,
    pub root: Vec<u8>,
    pub suffix: Vec<u8>,
    pub keypat: Vec<u8>,
    pub fallback: Vec<u8>,
    pub docs: Vec<u8>,
}

/// Reads the declaration facts of one data file's bytes for the namespace, with the alias rule
/// applied, without validating the grammar or refusing anything.
pub fn raw_facts(content: &[u8], ns: &[u8], aliased: bool, with_unsearched: bool) -> RawFacts {
    let mut root = Vec::new();
    let mut fallback = Vec::new();
    let mut suffix = Vec::new();
    let mut keypat = Vec::new();
    let mut docs: Vec<Vec<u8>> = Vec::new();
    let mut unsearched: Vec<Vec<u8>> = Vec::new();
    for rec in records(content) {
        let line = rec.strip_suffix(b"\r").unwrap_or(rec);
        if line.first() == Some(&b'#') || line.iter().all(|&c| is_space(c)) {
            continue;
        }
        let Some(c) = line.iter().position(|&b| b == b':') else {
            continue;
        };
        let field = trim(&line[..c]);
        let value = trim(&line[c + 1..]);
        match field {
            b"root" => root = value.to_vec(),
            b"fallback_root" => fallback = value.to_vec(),
            b"suffix" => suffix = value.to_vec(),
            b"key" => keypat = value.to_vec(),
            b"document" => {
                let p: Vec<&[u8]> = value
                    .split(|c: &u8| is_space(*c))
                    .filter(|t| !t.is_empty())
                    .collect();
                if p.len() == 4 {
                    docs.push(q(&[p[0], b"\t", p[1], b"\t", p[2], b"\t", p[3]]));
                }
            }
            b"unsearched" if with_unsearched => {
                let p: Vec<&[u8]> = value
                    .split(|c: &u8| is_space(*c))
                    .filter(|t| !t.is_empty())
                    .collect();
                if p.len() == 1 {
                    unsearched.push(q(&[b"@unsearched\t", p[0]]));
                }
            }
            _ => {}
        }
    }
    if aliased || root.is_empty() {
        root = ns.to_vec();
    }
    if aliased {
        fallback.clear();
    }
    if with_unsearched {
        docs.extend(unsearched);
    }
    let mut out = Vec::new();
    for (i, l) in docs.iter().enumerate() {
        if i > 0 {
            out.push(b'\n');
        }
        out.extend_from_slice(l);
    }
    RawFacts {
        ns: ns.to_vec(),
        root,
        suffix,
        keypat,
        fallback,
        docs: out,
    }
}

/// C locale `[[:space:]]`, the shared contract.
pub use crate::text::{is_space, trim};

/// awk's default field split: runs of blanks and tabs, none empty.
pub fn awk_fields(line: &[u8]) -> Vec<&[u8]> {
    line.split(|&c| c == b' ' || c == b'\t')
        .filter(|t| !t.is_empty())
        .collect()
}

/// Parses one data file of the namespace through the pure core; `aliased` drops the declared
/// roots. The refusal is the message after `store-data: `.
///
/// # Errors
///
/// Returns the rendered refusal bytes, already shaped for the `store-data: ` prefix: a line
/// that is not a `field: value`, a duplicate field, an unknown field, or a root, key, or
/// format the reader refuses.
pub fn parse(
    content: &[u8],
    fname: &[u8],
    namespace: &[u8],
    aliased: bool,
) -> Result<Declaration, Vec<u8>> {
    parse_declaration(content, fname, namespace, aliased).map_err(|r| render_refusal(&r))
}

/// The field lines checked by the field declaration check through the pure core; a refusal
/// names the data file line, its message reworded as the shell reader rewords the validator's.
///
/// # Errors
///
/// Returns the line-numbered refusal message when a field line is malformed; the bytes are
/// the contract, exactly as the shell reader prints them after `store-data: `.
pub fn check_field_lines(d: &Declaration) -> Result<(), Vec<u8>> {
    check_declaration_fields(d).map_err(|r: FieldLineRefusal| render_field_refusal(&r))
}

/// The rendered field line refusal as the shell reader prints it after `store-data: `.
pub fn render_field_refusal(r: &FieldLineRefusal) -> Vec<u8> {
    let num = r.line.to_string();
    q(&[b"line ", num.as_bytes(), b": ", &field_body(&r.kind)])
}

fn num(n: usize) -> Vec<u8> {
    n.to_string().into_bytes()
}

/// The rendered declaration refusal as the shell reader prints it after `store-data: `.
pub fn render_refusal(r: &DeclarationRefusal) -> Vec<u8> {
    use DeclarationRefusal as D;
    match r {
        D::NotFieldLine { line, fname } => {
            let n = num(*line);
            q(&[b"line ", &n, b" of ", fname, b" is not a 'field: value' line"])
        }
        D::DuplicateField { field } => q(&[b"duplicate field '", field, b"' in the data file"]),
        D::UnknownNamespaceField => b"unknown field 'namespace' in the data file: the namespace is the module folder's name, so remove the namespace line".to_vec(),
        D::UnknownChangesField => b"unknown field 'changes' in the data file: the change log left the storage contract, so remove the changes line".to_vec(),
        D::UnknownModesField => b"unknown field 'modes' in the data file: the search modes are the configured driver's registry, so remove the modes line".to_vec(),
        D::UnknownField { field } => q(&[b"unknown field '", field, b"' in the data file"]),
        D::DocumentRuleArity { line } => {
            let n = num(*line);
            q(&[b"line ", &n, b": a document rule takes the key pattern, the section, the entity type, and the head marker (or -)"])
        }
        D::DocumentKeyPattern { line, pattern } => {
            let n = num(*line);
            q(&[b"line ", &n, b": malformed document key pattern '", pattern, b"'"])
        }
        D::DocumentSection { line, section } => {
            let n = num(*line);
            q(&[b"line ", &n, b": malformed document section '", section, b"'"])
        }
        D::DocumentEntityType { line, entity } => {
            let n = num(*line);
            q(&[b"line ", &n, b": malformed document entity type '", entity, b"'"])
        }
        D::DocumentHeadMarker { line, marker } => {
            let n = num(*line);
            q(&[b"line ", &n, b": malformed document head marker '", marker, b"'"])
        }
        D::UnsearchedArity { line } => {
            let n = num(*line);
            q(&[b"line ", &n, b": an unsearched line takes one key pattern"])
        }
        D::UnsearchedPattern { line, pattern } => {
            let n = num(*line);
            q(&[b"line ", &n, b": malformed unsearched key pattern '", pattern, b"'"])
        }
        D::EmptyFieldLine { line } => {
            let n = num(*line);
            q(&[b"line ", &n, b": the field line is empty"])
        }
        D::NoKeyPattern => b"the data file declares no key pattern".to_vec(),
        D::MalformedNamespace { namespace } => q(&[b"malformed namespace '", namespace, b"'"]),
        D::MalformedRoot { root } => q(&[
            b"malformed root '",
            root,
            b"' (a workspace-relative folder inside the workspace)",
        ]),
        D::MalformedFallbackRoot { fallback } => q(&[
            b"malformed fallback root '",
            fallback,
            b"' (a workspace-relative folder inside the workspace)",
        ]),
        D::FallbackEqualsRoot { fallback } => {
            q(&[b"the fallback root '", fallback, b"' equals the root"])
        }
        D::NestedRoots { fallback, root } => q(&[
            b"the fallback root '",
            fallback,
            b"' and the root '",
            root,
            b"' are nested",
        ]),
        D::MalformedSuffix { suffix } => q(&[b"malformed suffix '", suffix, b"'"]),
        D::MalformedKeyPattern { key } => q(&[
            b"malformed key pattern '",
            key,
            b"' (a <name> placeholder per slash-separated segment, the last optionally <name...>)",
        ]),
        D::SuffixTooLong { line, suffix } => {
            let n = num(*line);
            q(&[
                b"line ",
                &n,
                b": the suffix '",
                suffix,
                b"' is longer than 48 bytes (a 200 byte key segment, the suffix, and the write temp's 7 bytes fit a 255 byte file name)",
            ])
        }
        D::EmptySuffixWithMulti { line, key } => {
            let n = num(*line);
            q(&[
                b"line ",
                &n,
                b": the key pattern '",
                key,
                b"' ends in a <name...> placeholder while the suffix is empty, so one key could be another key's folder (declare a suffix, or a fixed depth pattern)",
            ])
        }
        D::MalformedSearchForm { form } => {
            q(&[b"malformed search form '", form, b"' (flat or documents)"])
        }
        D::DocumentsWithoutRules => {
            b"the document-set search form takes at least one document rule".to_vec()
        }
        D::DocumentsWithFormatOrFields => {
            b"the document-set search form takes no format or fields".to_vec()
        }
        D::DocumentsRuleWithoutForm => {
            b"a document rule needs the document-set search form".to_vec()
        }
        D::FormatIsFlatField => b"format is a flat-form field".to_vec(),
        D::MalformedFormat { format } => {
            q(&[b"malformed format '", format, b"' (text or json)"])
        }
        D::FieldsIsFlatField => b"fields is a flat-form field".to_vec(),
        D::MalformedFields { fields } => q(&[b"malformed fields '", fields, b"'"]),
        D::MalformedFieldName { name } => q(&[b"malformed field name '", name, b"'"]),
        D::MalformedDocumentTitle { title } => {
            q(&[b"malformed document title '", title, b"' (head or key)"])
        }
        D::MalformedTitle { title } => q(&[b"malformed title '", title, b"'"]),
        D::MalformedSnippet { snippet } => {
            q(&[b"malformed snippet '", snippet, b"' (line)"])
        }
    }
}

/// The declaration grammar's words for one failure, before the data file line is put around it.
/// The store verbs' renderer holds the same sentence; `refusal`'s store-grammar test reads this
/// function against it kind by kind, so the program's reworded line cannot drift from the one
/// renderer.
pub fn field_body(kind: &ctx_core::store_text::StoreTextKind) -> Vec<u8> {
    use ctx_core::store_text::StoreTextKind as K;
    const GRAMMAR: &[u8] =
        b"a field line is <name>: <required|optional> <line|block> [list] [one-of <A|B|...>] [default <value>]";
    match kind {
        K::DeclarationCarriageReturn => b"the field line holds a carriage return".to_vec(),
        K::DeclarationNotUtf8 => b"the field line is not valid UTF-8".to_vec(),
        K::DeclarationEmpty => b"the field line is empty".to_vec(),
        K::DeclarationGrammar => GRAMMAR.to_vec(),
        K::FieldNameShape { field } => field_body_of(
            field,
            b"a field name is lowercase letters, digits, underscore, and dash, starting with a letter",
        ),
        K::FieldReserved { field } => field_body_of(
            field,
            &q(&[b"the name is reserved (", &reserved_words(), b")"]),
        ),
        K::FieldTwice { field } => field_body_of(field, b"declared twice"),
        K::FieldTrailingBlank { field } => field_body_of(field, b"the line ends with a blank"),
        K::FieldDoubledBlank { field } => field_body_of(field, b"the line holds a doubled blank"),
        K::FieldGrammar { field } => field_body_of(field, GRAMMAR),
        K::FieldPresence { field, word } => field_body_of(
            field,
            &q(&[
                b"the presence clause is required or optional, not '",
                word,
                b"'",
            ]),
        ),
        K::FieldShape { field, word } => field_body_of(
            field,
            &q(&[b"the shape clause is line or block, not '", word, b"'"]),
        ),
        K::FieldOneOfEmpty { field } => field_body_of(field, b"the one-of clause names no value"),
        K::FieldOneOfValueEmpty { field, set } => field_body_of(
            field,
            &q(&[b"the one-of set '", set, b"' holds an empty value"]),
        ),
        K::FieldClauseAfterOneOf { field, word } => field_body_of(
            field,
            &q(&[
                b"a clause after one-of ('",
                word,
                b"'): only a default may follow the one-of set",
            ]),
        ),
        K::FieldDefaultEmpty { field } => {
            field_body_of(field, b"the default clause takes a value")
        }
        K::FieldUnknownClause { field, rest } => field_body_of(
            field,
            &q(&[b"unknown clause '", rest, b"' (", GRAMMAR, b")"]),
        ),
        K::FieldBlockList { field } => field_body_of(
            field,
            b"a block field cannot be a list (no write form adds a block item)",
        ),
        K::FieldBlockOneOf { field } => field_body_of(field, b"a block field takes no one-of set"),
        K::FieldBlockDefault { field } => field_body_of(field, b"a block field takes no default"),
        K::FieldListDefault { field } => field_body_of(field, b"a list field takes no default"),
        K::FieldRequiredDefault { field } => field_body_of(
            field,
            b"a required field takes no default (a default fills an absent optional field)",
        ),
        K::FieldTodayOneOf { field } => {
            field_body_of(field, b"a today default cannot satisfy a one-of set")
        }
        K::FieldDefaultNotInSet {
            field,
            default,
            set,
        } => field_body_of(field, &q(&[b"the default '", default, b"' is not one of ", set])),
        _ => Vec::new(),
    }
}

fn field_body_of(field: &[u8], message: &[u8]) -> Vec<u8> {
    q(&[b"field '", field, b"': ", message])
}

fn reserved_words() -> Vec<u8> {
    let mut parts: Vec<Vec<u8>> = fields::RESERVED
        .iter()
        .map(|r| r.as_bytes().to_vec())
        .collect();
    for p in fields::RESERVED_PREFIXES {
        let mut part = b"any name starting with ".to_vec();
        part.extend_from_slice(p.as_bytes());
        parts.push(part);
    }
    let mut s = Vec::new();
    let mut first = true;
    for part in parts {
        if !first {
            s.extend_from_slice(b", ");
        }
        first = false;
        s.extend_from_slice(&part);
    }
    s
}

/// The answer: the ten lines (namespace, root, suffix, key pattern, the data file, the
/// search form, format, fields, title, snippet), the fallback root when asked, the document
/// rules, then the asked tagged families.
pub fn answer(d: &Declaration, path: &[u8], want: Want) -> Vec<u8> {
    let mut out = Vec::new();
    let lines: [&[u8]; 10] = [
        &d.namespace,
        &d.root,
        &d.suffix,
        &d.key,
        path,
        &d.form,
        &d.format,
        &d.fields,
        &d.title,
        &d.snippet,
    ];
    for l in lines {
        out.extend_from_slice(l);
        out.push(b'\n');
    }
    if want.fallback {
        out.extend_from_slice(&d.fallback);
        out.push(b'\n');
    }
    for r in &d.documents {
        out.extend_from_slice(r);
        out.push(b'\n');
    }
    if want.unsearched {
        for u in &d.unsearched {
            out.extend_from_slice(b"@unsearched\t");
            out.extend_from_slice(u);
            out.push(b'\n');
        }
    }
    if want.fields {
        for (f, _) in &d.field_lines {
            out.extend_from_slice(b"@field\t");
            out.extend_from_slice(f);
            out.push(b'\n');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(src: &str) -> Declaration {
        parse(src.as_bytes(), b"data", b"notes", false).unwrap()
    }

    fn refused(src: &str) -> String {
        String::from_utf8(parse(src.as_bytes(), b"data", b"notes", false).unwrap_err()).unwrap()
    }

    fn refused_ns(src: &str, ns: &str) -> String {
        String::from_utf8(parse(src.as_bytes(), b"data", ns.as_bytes(), false).unwrap_err())
            .unwrap()
    }

    #[test]
    fn defaults_fill_the_ten_lines() {
        let d = ok("key: <id>\n");
        let a = answer(&d, b"/ws/.contexture/modules/notes/data", Want::default());
        assert_eq!(
            a,
            b"notes\nnotes\n\n<id>\n/ws/.contexture/modules/notes/data\n\n\n\nkey\nline\n"
        );
    }

    #[test]
    fn crlf_reads_as_lf() {
        let lf = "# c\nkey: <unit>/<rest...>\nsuffix: .md\nroot: .contexture/units\ndocument: <unit>/state.md state state -\nunsearched: <unit>/x.md\nfield: a: required line\n";
        let crlf = lf.replace('\n', "\r\n");
        assert_eq!(ok(lf), ok(&crlf));
        let want = Want {
            fallback: true,
            unsearched: true,
            fields: true,
        };
        assert_eq!(answer(&ok(lf), b"p", want), answer(&ok(&crlf), b"p", want));
        assert_eq!(
            answer(&ok(lf), b"p", want),
            b"notes\n.contexture/units\n.md\n<unit>/<rest...>\np\ndocuments\n\n\nhead\nline\n\n<unit>/state.md\tstate\tstate\t-\n@unsearched\t<unit>/x.md\n@field\ta: required line\n"
        );
    }

    #[test]
    fn a_last_line_without_lf_still_reads() {
        assert_eq!(ok("key: <a>").key, b"<a>");
        assert_eq!(records(b"a\n\nb"), vec![&b"a"[..], b"", b"b"]);
    }

    #[test]
    fn refuses_lines() {
        assert_eq!(
            refused("key: <a>\nbogus\n"),
            "line 2 of data is not a 'field: value' line"
        );
        assert_eq!(
            refused("key: <a>\nroot: a\nroot: b\n"),
            "duplicate field 'root' in the data file"
        );
        assert_eq!(refused("namespace: x\n"), "unknown field 'namespace' in the data file: the namespace is the module folder's name, so remove the namespace line");
        assert_eq!(refused("modes: exact\n"), "unknown field 'modes' in the data file: the search modes are the configured driver's registry, so remove the modes line");
        assert_eq!(refused("changes: x\n"), "unknown field 'changes' in the data file: the change log left the storage contract, so remove the changes line");
        assert_eq!(
            refused("bogus: x\n"),
            "unknown field 'bogus' in the data file"
        );
        assert_eq!(refused(": x\n"), "unknown field '' in the data file");
        assert_eq!(
            refused("key: <a>\nformat: text\nformat: json\n"),
            "duplicate field 'format' in the data file"
        );
        assert_eq!(
            refused("key: <a>\nsearch: documents\nformat: text\ndocument: <a> b c -\n"),
            "the document-set search form takes no format or fields"
        );
        assert_eq!(refused("key: <a...>/<b>\n"), "malformed key pattern '<a...>/<b>' (a <name> placeholder per slash-separated segment, the last optionally <name...>)");
        assert_eq!(refused("key: <a>\ndocument: a b c\n"), "line 2: a document rule takes the key pattern, the section, the entity type, and the head marker (or -)");
        assert_eq!(
            refused("document: a/ b c -\n"),
            "line 1: malformed document key pattern 'a/'"
        );
        assert_eq!(
            refused("document: a B c -\n"),
            "line 1: malformed document section 'B'"
        );
        assert_eq!(
            refused("document: a b 1c -\n"),
            "line 1: malformed document entity type '1c'"
        );
        assert_eq!(
            refused("document: a b c @\n"),
            "line 1: malformed document head marker '@'"
        );
        assert_eq!(
            refused("unsearched: a b\n"),
            "line 1: an unsearched line takes one key pattern"
        );
        assert_eq!(
            refused("unsearched: a//b\n"),
            "line 1: malformed unsearched key pattern 'a//b'"
        );
        assert_eq!(refused("field:   \n"), "line 1: the field line is empty");
        assert_eq!(
            refused("# only a comment\n\n   \n"),
            "the data file declares no key pattern"
        );
    }

    #[test]
    fn refuses_values() {
        assert_eq!(
            refused("key: <a>\nroot: /abs\n"),
            "malformed root '/abs' (a workspace-relative folder inside the workspace)"
        );
        assert_eq!(
            refused("key: <a>\nroot: a/../b\n"),
            "malformed root 'a/../b' (a workspace-relative folder inside the workspace)"
        );
        assert_eq!(
            refused("key: <a>\nroot: a b\n"),
            "malformed root 'a b' (a workspace-relative folder inside the workspace)"
        );
        assert_eq!(
            refused("key: <a>\nroot: ../outside\n"),
            "malformed root '../outside' (a workspace-relative folder inside the workspace)"
        );
        assert_eq!(
            refused("key: <a>\nroot: a\nfallback_root: a\n"),
            "the fallback root 'a' equals the root"
        );
        assert_eq!(
            refused("key: <a>\nroot: a\nfallback_root: a/b\n"),
            "the fallback root 'a/b' and the root 'a' are nested"
        );
        assert_eq!(
            refused("key: <a>\nroot: old/new\nfallback_root: old\n"),
            "the fallback root 'old' and the root 'old/new' are nested"
        );
        assert_eq!(
            refused_ns("fallback_root: legacy\nkey: <u>\n", "legacy"),
            "the fallback root 'legacy' equals the root"
        );
        assert_eq!(refused("key: <a>\nsuffix: x/y\n"), "malformed suffix 'x/y'");
        assert_eq!(refused("key: a\n"), "malformed key pattern 'a' (a <name> placeholder per slash-separated segment, the last optionally <name...>)");
        let long = "x".repeat(49);
        assert_eq!(
            refused(&format!("key: <a>\nsuffix: {long}\n")),
            format!("line 2: the suffix '{long}' is longer than 48 bytes (a 200 byte key segment, the suffix, and the write temp's 7 bytes fit a 255 byte file name)")
        );
        assert!(
            ok(&format!("key: <a>\nsuffix: {}\n", "x".repeat(48)))
                .suffix
                .len()
                == 48
        );
        assert_eq!(
            refused("key: <a...>\n"),
            "line 1: the key pattern '<a...>' ends in a <name...> placeholder while the suffix is empty, so one key could be another key's folder (declare a suffix, or a fixed depth pattern)"
        );
        assert_eq!(
            refused("key: <a>\nsearch: ranked\n"),
            "malformed search form 'ranked' (flat or documents)"
        );
        assert_eq!(
            refused("key: <a>\nsearch: documents\n"),
            "the document-set search form takes at least one document rule"
        );
        assert_eq!(
            refused("key: <a>\nsearch: documents\ndocument: <a> s e -\nformat: json\n"),
            "the document-set search form takes no format or fields"
        );
        assert_eq!(
            refused("key: <a>\nsearch: flat\ndocument: <a> s e -\n"),
            "a document rule needs the document-set search form"
        );
        assert_eq!(
            refused("key: <a>\nformat: yaml\n"),
            "malformed format 'yaml' (text or json)"
        );
        assert_eq!(
            refused("key: <a>\nfields: a,,b\n"),
            "malformed fields 'a,,b'"
        );
        assert_eq!(ok("key: <a>\nfields: a, b c\n").fields, b"a,bc");
        assert_eq!(refused("key: <a>\nfields: ,a\n"), "malformed fields ',a'");
        assert_eq!(
            refused("key: <a>\nfields: a,b/c\n"),
            "malformed field name 'b/c'"
        );
        assert_eq!(refused("key: <a>\ntitle: a b\n"), "malformed title 'a b'");
        assert_eq!(
            refused("key: <a>\ndocument: <a> s e -\ntitle: line\n"),
            "malformed document title 'line' (head or key)"
        );
        assert_eq!(
            refused("key: <a>\nsnippet: para\n"),
            "malformed snippet 'para' (line)"
        );
    }

    #[test]
    fn flat_and_aliased() {
        let d = ok("key: <a>\nfields: a, b\nformat: json\n");
        assert_eq!(
            (
                d.form.as_slice(),
                d.format.as_slice(),
                d.fields.as_slice(),
                d.title.as_slice()
            ),
            (&b"flat"[..], &b"json"[..], &b"a,b"[..], &b"key"[..])
        );
        let a = parse(
            b"key: <a>\nroot: x\nfallback_root: y\n",
            b"data",
            b"alias",
            true,
        )
        .unwrap();
        assert_eq!(
            (a.root.as_slice(), a.fallback.as_slice()),
            (&b"alias"[..], &b""[..])
        );
    }

    #[test]
    fn field_lines_name_their_data_file_line() {
        let d = ok("key: <a>\n\nfield: a: required line\n# c\nfield: a: optional line\n");
        assert_eq!(
            String::from_utf8(check_field_lines(&d).unwrap_err()).unwrap(),
            "line 5: field 'a': declared twice"
        );
        for (src, message) in [
            (
                "key: <a>\nfield: status: mandatory line\n",
                "line 2: field 'status': the presence clause is required or optional, not 'mandatory'",
            ),
            (
                "key: <a>\nfield: status: optional line wide\n",
                "line 2: field 'status': unknown clause 'wide' (a field line is <name>: <required|optional> <line|block> [list] [one-of <A|B|...>] [default <value>])",
            ),
            (
                "key: <a>\nfield: add-tag: optional line\n",
                "line 2: field 'add-tag': the name is reserved (any name starting with add-, any name starting with remove-)",
            ),
            (
                "key: <a>\nfield: remove-tag: optional line\n",
                "line 2: field 'remove-tag': the name is reserved (any name starting with add-, any name starting with remove-)",
            ),
            (
                "key: <a>\nfield: status: optional line \n",
                "line 2: field 'status': the line ends with a blank",
            ),
            (
                "key: <a>\nfield: status: optional  line\n",
                "line 2: field 'status': the line holds a doubled blank",
            ),
            (
                "key: <a>\nfield: status: optional line one-of A|B list\n",
                "line 2: field 'status': a clause after one-of ('list'): only a default may follow the one-of set",
            ),
            (
                "key: <a>\nfield: Status: optional line\n",
                "line 2: field 'Status': a field name is lowercase letters, digits, underscore, and dash, starting with a letter",
            ),
            (
                "key: <a>\nfield: status optional line\n",
                "line 2: a field line is <name>: <required|optional> <line|block> [list] [one-of <A|B|...>] [default <value>]",
            ),
        ] {
            let d = ok(src);
            assert_eq!(
                String::from_utf8(check_field_lines(&d).unwrap_err()).unwrap(),
                message,
                "{src}"
            );
        }
        let d = ok("key: <a>\nfield: :x\n");
        assert_eq!(
            String::from_utf8(check_field_lines(&d).unwrap_err()).unwrap(),
            "line 2: a field line is <name>: <required|optional> <line|block> [list] [one-of <A|B|...>] [default <value>]"
        );
        let d = parse(
            b"key: <a>\nfield: a: required\rline\n",
            b"data",
            b"n",
            false,
        )
        .unwrap();
        assert_eq!(
            String::from_utf8(check_field_lines(&d).unwrap_err()).unwrap(),
            "line 2: the field line holds a carriage return"
        );
        let d = parse(b"key: <a>\nfield: a: required \xff\n", b"data", b"n", false).unwrap();
        assert_eq!(
            String::from_utf8(check_field_lines(&d).unwrap_err()).unwrap(),
            "line 2: the field line is not valid UTF-8"
        );
        assert!(check_field_lines(&ok("key: <a>\nfield: a: required line\n")).is_ok());
    }
}
