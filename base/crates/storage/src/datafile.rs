//! The data file grammar: one `field: value` line per field, a line opening with # a
//! comment, LF and CRLF read alike; the effective store fields and the document rules, every
//! refusal worded as the shell data reader words it.

use crate::fields;
use crate::keyrule::{doc_pattern_ok, ends_multi, key_pattern_ok, namespace_ok, SUFFIX_CAP};
use crate::sys::q;

/// One data file's effective declaration: the namespace it serves, the root and fallback it
/// writes and reads, the key and document patterns, and the fields the reader enforces.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Declaration {
    /// The namespace the declaration serves.
    pub namespace: Vec<u8>,
    /// The namespace's primary root under the workspace, where its writes land.
    pub root: Vec<u8>,
    /// The suffix a stored key's file carries after the key.
    pub suffix: Vec<u8>,
    /// The key pattern the data file's key line gives, enforced on every key.
    pub key: Vec<u8>,
    pub form: Vec<u8>,
    pub format: Vec<u8>,
    pub fields: Vec<u8>,
    pub title: Vec<u8>,
    pub snippet: Vec<u8>,
    pub fallback: Vec<u8>,
    /// the document rules, each `<pattern> TAB <section> TAB <entity> TAB <marker>`
    pub documents: Vec<Vec<u8>>,
    /// the unsearched patterns, in declaration order
    pub unsearched: Vec<Vec<u8>>,
    /// the field lines, each with its data file line number
    pub field_lines: Vec<(Vec<u8>, usize)>,
}

/// What the answer carries beyond the ten lines and the document rules.
#[derive(Debug, Default, Clone, Copy)]
pub struct Want {
    pub fallback: bool,
    pub unsearched: bool,
    pub fields: bool,
}

/// C locale `[[:space:]]`, the shared contract.
pub use crate::text::{is_space, trim};

/// C locale [[:cntrl:]]
fn is_cntrl(c: u8) -> bool {
    c < 0x20 || c == 0x7f
}

fn ltrim_space(s: &[u8]) -> &[u8] {
    let a = s.iter().position(|&c| !is_space(c)).unwrap_or(s.len());
    &s[a..]
}

/// awk's split(s, p, /[[:space:]]+/) over a trimmed value.
fn split_space(s: &[u8]) -> Vec<&[u8]> {
    if s.is_empty() {
        return Vec::new();
    }
    s.split(|&c| is_space(c))
        .filter(|t| !t.is_empty())
        .collect()
}

/// The lines of a file as awk reads its records: split at LF, a last line without its LF
/// still a line.
pub fn records(content: &[u8]) -> Vec<&[u8]> {
    if content.is_empty() {
        return Vec::new();
    }
    let body = content.strip_suffix(b"\n").unwrap_or(content);
    body.split(|&c| c == b'\n').collect()
}

/// awk's default field split: runs of blanks and tabs, none empty.
pub fn awk_fields(line: &[u8]) -> Vec<&[u8]> {
    line.split(|&c| c == b' ' || c == b'\t')
        .filter(|t| !t.is_empty())
        .collect()
}

fn root_ok(r: &[u8]) -> bool {
    if r.is_empty() || r == b"." {
        return false;
    }
    if r.first() == Some(&b'/') || r.last() == Some(&b'/') {
        return false;
    }
    if r.iter().any(|&c| is_cntrl(c) || c == b' ' || c == b'\\') {
        return false;
    }
    r.split(|&c| c == b'/')
        .all(|p| !p.is_empty() && p != b"." && p != b"..")
}

fn suffix_ok(s: &[u8]) -> bool {
    if s.is_empty() {
        return true;
    }
    if s == b"." || s == b".." {
        return false;
    }
    !s.iter().any(|&c| c == b'/' || c == b' ' || is_cntrl(c))
}

fn lower_word(s: &[u8]) -> bool {
    match s.first() {
        Some(c) if c.is_ascii_lowercase() => s
            .iter()
            .all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_'),
        _ => false,
    }
}

fn marker_ok(s: &[u8]) -> bool {
    if s == b"-" {
        return true;
    }
    s.len() >= 2
        && s[0] == b'@'
        && s[1].is_ascii_alphabetic()
        && s[2..]
            .iter()
            .all(|&c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-')
}

fn name_token(s: &[u8]) -> bool {
    !s.is_empty()
        && s.iter()
            .all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b'-'))
}

/// Parses one data file of the namespace; `aliased` drops the declared roots (the install
/// record names the module under an alias). The refusal is the message after `store-data: `.
///
/// # Errors
///
/// Returns the refusal message bytes, already shaped for the `store-data: ` prefix: a line
/// that is not a `field: value`, a duplicate field, an unknown field, or a root, key, or
/// format the reader refuses.
pub fn parse(
    content: &[u8],
    fname: &[u8],
    namespace: &[u8],
    aliased: bool,
) -> Result<Declaration, Vec<u8>> {
    let mut d = Declaration::default();
    let (mut seen_root, mut seen_fb, mut seen_suffix, mut seen_key) = (false, false, false, false);
    let (mut seen_search, mut seen_format, mut seen_fields, mut seen_title, mut seen_snippet) =
        (false, false, false, false, false);
    let mut search: Vec<u8> = Vec::new();
    let (mut suffix_line, mut key_line) = (0usize, 0usize);
    let mut doc_count = 0usize;

    for (i, rec) in records(content).iter().enumerate() {
        let lineno = i + 1;
        let ln = lineno.to_string();
        let ln = ln.as_bytes();
        let line = rec.strip_suffix(b"\r").unwrap_or(rec);
        if line.first() == Some(&b'#') {
            continue;
        }
        if line.iter().all(|&c| is_space(c)) {
            continue;
        }
        let Some(c) = line.iter().position(|&b| b == b':') else {
            return Err(q(&[
                b"line ",
                ln,
                b" of ",
                fname,
                b" is not a 'field: value' line",
            ]));
        };
        let field = trim(&line[..c]);
        let value = trim(&line[c + 1..]);
        let dup = |name: &[u8]| -> Result<Declaration, Vec<u8>> {
            Err(q(&[b"duplicate field '", name, b"' in the data file"]))
        };
        match field {
            b"namespace" => {
                return Err(b"unknown field 'namespace' in the data file: the namespace is the module folder's name, so remove the namespace line".to_vec())
            }
            b"root" => {
                if seen_root {
                    return dup(field);
                }
                seen_root = true;
                d.root = value.to_vec();
            }
            b"fallback_root" => {
                if seen_fb {
                    return dup(field);
                }
                seen_fb = true;
                d.fallback = value.to_vec();
            }
            b"suffix" => {
                if seen_suffix {
                    return dup(field);
                }
                seen_suffix = true;
                d.suffix = value.to_vec();
                suffix_line = lineno;
            }
            b"key" => {
                if seen_key {
                    return dup(field);
                }
                seen_key = true;
                d.key = value.to_vec();
                key_line = lineno;
            }
            b"changes" => {
                return Err(b"unknown field 'changes' in the data file: the change log left the storage contract, so remove the changes line".to_vec())
            }
            b"search" => {
                if seen_search {
                    return dup(field);
                }
                seen_search = true;
                search = value.to_vec();
            }
            b"format" => {
                if seen_format {
                    return dup(field);
                }
                seen_format = true;
                d.format = value.to_vec();
            }
            b"fields" => {
                if seen_fields {
                    return dup(field);
                }
                seen_fields = true;
                d.fields = value.to_vec();
            }
            b"title" => {
                if seen_title {
                    return dup(field);
                }
                seen_title = true;
                d.title = value.to_vec();
            }
            b"snippet" => {
                if seen_snippet {
                    return dup(field);
                }
                seen_snippet = true;
                d.snippet = value.to_vec();
            }
            b"modes" => {
                return Err(b"unknown field 'modes' in the data file: the search modes are the configured driver's registry, so remove the modes line".to_vec())
            }
            b"document" => {
                doc_count += 1;
                let p = split_space(value);
                if p.len() != 4 {
                    return Err(q(&[b"line ", ln, b": a document rule takes the key pattern, the section, the entity type, and the head marker (or -)"]));
                }
                if !doc_pattern_ok(p[0]) {
                    return Err(q(&[b"line ", ln, b": malformed document key pattern '", p[0], b"'"]));
                }
                if !lower_word(p[1]) {
                    return Err(q(&[b"line ", ln, b": malformed document section '", p[1], b"'"]));
                }
                if !lower_word(p[2]) {
                    return Err(q(&[b"line ", ln, b": malformed document entity type '", p[2], b"'"]));
                }
                if !marker_ok(p[3]) {
                    return Err(q(&[b"line ", ln, b": malformed document head marker '", p[3], b"'"]));
                }
                d.documents.push(q(&[p[0], b"\t", p[1], b"\t", p[2], b"\t", p[3]]));
            }
            b"unsearched" => {
                let p = split_space(value);
                if p.len() != 1 {
                    return Err(q(&[b"line ", ln, b": an unsearched line takes one key pattern"]));
                }
                if !doc_pattern_ok(p[0]) {
                    return Err(q(&[b"line ", ln, b": malformed unsearched key pattern '", p[0], b"'"]));
                }
                d.unsearched.push(p[0].to_vec());
            }
            b"field" => {
                let v = ltrim_space(&line[c + 1..]);
                if v.is_empty() {
                    return Err(q(&[b"line ", ln, b": the field line is empty"]));
                }
                d.field_lines.push((v.to_vec(), lineno));
            }
            _ => return Err(q(&[b"unknown field '", field, b"' in the data file"])),
        }
    }

    d.namespace = namespace.to_vec();
    if !seen_key {
        return Err(b"the data file declares no key pattern".to_vec());
    }
    if !seen_root {
        d.root = namespace.to_vec();
    }
    if !namespace_ok(namespace) {
        return Err(q(&[b"malformed namespace '", namespace, b"'"]));
    }
    if !root_ok(&d.root) {
        return Err(q(&[
            b"malformed root '",
            &d.root,
            b"' (a workspace-relative folder inside the workspace)",
        ]));
    }
    if seen_fb {
        let (fb, root) = (&d.fallback, &d.root);
        if !root_ok(fb) {
            return Err(q(&[
                b"malformed fallback root '",
                fb,
                b"' (a workspace-relative folder inside the workspace)",
            ]));
        }
        if fb == root {
            return Err(q(&[b"the fallback root '", fb, b"' equals the root"]));
        }
        if fb.starts_with(&q(&[root, b"/"])) || root.starts_with(&q(&[fb, b"/"])) {
            return Err(q(&[
                b"the fallback root '",
                fb,
                b"' and the root '",
                root,
                b"' are nested",
            ]));
        }
    }
    if aliased {
        d.root = namespace.to_vec();
        d.fallback.clear();
    }
    if !suffix_ok(&d.suffix) {
        return Err(q(&[b"malformed suffix '", &d.suffix, b"'"]));
    }
    if !key_pattern_ok(&d.key) {
        return Err(q(&[
            b"malformed key pattern '",
            &d.key,
            b"' (a <name> placeholder per slash-separated segment, the last optionally <name...>)",
        ]));
    }
    if d.suffix.len() > SUFFIX_CAP {
        let ln = suffix_line.to_string();
        return Err(q(&[
            b"line ",
            ln.as_bytes(),
            b": the suffix '",
            &d.suffix,
            b"' is longer than 48 bytes (a 200 byte key segment, the suffix, and the write temp's 7 bytes fit a 255 byte file name)",
        ]));
    }
    if d.suffix.is_empty() && ends_multi(&d.key) {
        let ln = key_line.to_string();
        return Err(q(&[
            b"line ",
            ln.as_bytes(),
            b": the key pattern '",
            &d.key,
            b"' ends in a <name...> placeholder while the suffix is empty, so one key could be another key's folder (declare a suffix, or a fixed depth pattern)",
        ]));
    }

    let documents = doc_count > 0;
    let form: &[u8] = if seen_search {
        if search != b"flat" && search != b"documents" {
            return Err(q(&[
                b"malformed search form '",
                &search,
                b"' (flat or documents)",
            ]));
        }
        &search
    } else if documents || seen_format || seen_fields || seen_title || seen_snippet {
        if documents {
            b"documents"
        } else {
            b"flat"
        }
    } else {
        b""
    };
    let form = form.to_vec();
    if form == b"documents" && !documents {
        return Err(b"the document-set search form takes at least one document rule".to_vec());
    }
    if form == b"documents" && (seen_format || seen_fields) {
        return Err(b"the document-set search form takes no format or fields".to_vec());
    }
    if form != b"documents" && documents {
        return Err(b"a document rule needs the document-set search form".to_vec());
    }

    if d.format.is_empty() {
        if form == b"flat" {
            d.format = b"text".to_vec();
        }
    } else if d.format == b"text" || d.format == b"json" {
        if form != b"flat" {
            return Err(b"format is a flat-form field".to_vec());
        }
    } else {
        return Err(q(&[b"malformed format '", &d.format, b"' (text or json)"]));
    }

    if form != b"flat" && seen_fields {
        return Err(b"fields is a flat-form field".to_vec());
    }
    if seen_fields {
        d.fields.retain(|&c| !is_space(c));
        let f = &d.fields;
        if f.is_empty()
            || f.first() == Some(&b',')
            || f.last() == Some(&b',')
            || crate::sys::find(f, b",,").is_some()
        {
            return Err(q(&[b"malformed fields '", f, b"'"]));
        }
        for p in f.split(|&c| c == b',') {
            if !name_token(p) {
                return Err(q(&[b"malformed field name '", p, b"'"]));
            }
        }
    }

    if seen_title {
        if form == b"documents" {
            if d.title != b"head" && d.title != b"key" {
                return Err(q(&[
                    b"malformed document title '",
                    &d.title,
                    b"' (head or key)",
                ]));
            }
        } else if !name_token(&d.title) {
            return Err(q(&[b"malformed title '", &d.title, b"'"]));
        }
    } else {
        d.title = if form == b"documents" {
            b"head".to_vec()
        } else {
            b"key".to_vec()
        };
    }

    if seen_snippet && d.snippet != b"line" {
        return Err(q(&[b"malformed snippet '", &d.snippet, b"' (line)"]));
    }
    if !seen_snippet {
        d.snippet = b"line".to_vec();
    }
    d.form = form;
    Ok(d)
}

/// The field lines checked by the field declaration check; a refusal names the data file
/// line, its message reworded as the shell reader rewords the validator's. The core holds the
/// rules and the kind; this program holds the reworded line its reader prints, and a test in the
/// record crate pins it to the one renderer's sentence for every kind.
///
/// # Errors
///
/// Returns the line-numbered refusal message when a field line is malformed; the bytes are
/// the contract, exactly as the shell reader prints them after `store-data: `.
pub fn check_field_lines(d: &Declaration) -> Result<(), Vec<u8>> {
    if d.field_lines.is_empty() {
        return Ok(());
    }
    let lines: Vec<&[u8]> = d.field_lines.iter().map(|(l, _)| l.as_slice()).collect();
    let Err(r) = fields::decl_check(&lines) else {
        return Ok(());
    };
    let num = d.field_lines[r.line - 1].1.to_string();
    Err(q(&[b"line ", num.as_bytes(), b": ", &field_body(&r.kind)]))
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
    let mut s = fields::RESERVED.join(", ").into_bytes();
    for p in fields::RESERVED_PREFIXES {
        s.extend_from_slice(b", any name starting with ");
        s.extend_from_slice(p.as_bytes());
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
                "key: <a>\nfield: json: optional line\n",
                "line 2: field 'json': the name is reserved (json, limit, type, mode, container, id, ref, unset, stdin, any name starting with add-, any name starting with remove-)",
            ),
            (
                "key: <a>\nfield: add-tag: optional line\n",
                "line 2: field 'add-tag': the name is reserved (json, limit, type, mode, container, id, ref, unset, stdin, any name starting with add-, any name starting with remove-)",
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
