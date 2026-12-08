//! The docs corpus extractor: a port of the current TypeScript extractor's
//! markdown grammar, doc ids, evidence heuristics, contract rules, and pitfalls.
//!
//! The oracle is `extractors/docs/extract-docs.ts` of the shell extension; the
//! grammar it reads is the docs module's `doc.grammar`. Every rule here mirrors
//! an oracle rule, quirks included: the parenthetical evidence groups, the
//! first occurrence of an `in` or `at` tail, the one-character quote strip, the
//! slug dedupe suffix, the pitfall id's single doc-slug strip. A later oracle
//! change lands with the parity corpus regenerated, never by hand.
//!
//! Paths are read relative to the project root with `/` separators, the shape
//! the docs read verb materializes: a doc's `file` and unit id are its logical
//! address. The Windows separator question belongs to the extension surface
//! phase; on the host this matches the oracle byte for byte.

use std::collections::HashSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::model::{Doc, DocPitfall, DocRule};

/// What one markdown file parsed into.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ParseResult {
    pub doc: Option<Doc>,
    pub rules: Vec<DocRule>,
    pub pitfalls: Vec<DocPitfall>,
    /// Rules and pitfalls met before the file's first `@doc` line.
    pub unitless: usize,
}

/// A whole docs corpus parsed in file order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DocsExtraction {
    pub docs: Vec<Doc>,
    pub rules: Vec<DocRule>,
    pub pitfalls: Vec<DocPitfall>,
    /// Per file, the skipped entries before the file's first `@doc` line.
    pub unitless: Vec<(String, usize)>,
}

/// A doc file that could not be read; the caller names the failure.
#[derive(Debug)]
pub struct DocsError {
    pub path: PathBuf,
    pub error: io::Error,
}

impl std::fmt::Display for DocsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.path.display(), self.error)
    }
}

impl std::error::Error for DocsError {}

/// Read and parse the named markdown files under `root`, in the given order.
pub fn extract_docs(
    root: &Path,
    files: &[PathBuf],
    docs_root: &str,
) -> Result<DocsExtraction, DocsError> {
    let mut extraction = DocsExtraction::default();
    for file in files {
        let bytes = fs::read(file).map_err(|error| DocsError {
            path: file.clone(),
            error,
        })?;
        let content = String::from_utf8_lossy(&bytes);
        let parsed = parse_doc(&content, file, Some(root), docs_root);
        let relative = crate::extract_ts::relative_path(root, file);
        if parsed.unitless > 0 {
            extraction.unitless.push((relative, parsed.unitless));
        }
        if let Some(doc) = parsed.doc {
            extraction.docs.push(doc);
        }
        extraction.rules.extend(parsed.rules);
        extraction.pitfalls.extend(parsed.pitfalls);
    }
    Ok(extraction)
}

/// The ECMAScript `\s` set the oracle reads. Rust's `is_whitespace` adds
/// U+0085 and omits U+FEFF, so the two disagree on exactly those two
/// characters; the extractor uses this set everywhere the oracle does.
fn is_js_space(c: char) -> bool {
    matches!(
        c,
        '\u{0009}'..='\u{000D}'
            | '\u{0020}'
            | '\u{00A0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200A}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202F}'
            | '\u{205F}'
            | '\u{3000}'
            | '\u{FEFF}'
    )
}

fn js_trim(s: &str) -> &str {
    s.trim_matches(is_js_space)
}

fn js_trim_start(s: &str) -> &str {
    s.trim_start_matches(is_js_space)
}

/// `str.split(/\s+/)` over the ECMAScript whitespace set, empty parts dropped.
fn js_words(s: &str) -> Vec<&str> {
    let mut words = Vec::new();
    let mut start: Option<usize> = None;
    for (index, c) in s.char_indices() {
        if is_js_space(c) {
            if let Some(from) = start.take() {
                words.push(&s[from..index]);
            }
        } else if start.is_none() {
            start = Some(index);
        }
    }
    if let Some(from) = start {
        words.push(&s[from..]);
    }
    words
}

/// One stripped quote pair around a scalar, with the oracle's three escapes.
pub fn unquote(s: &str) -> String {
    let trimmed = js_trim(s);
    if trimmed.is_empty() {
        return String::new();
    }
    let bytes = trimmed.as_bytes();
    let quoted = bytes.len() >= 2
        && ((bytes[0] == b'"' && bytes[bytes.len() - 1] == b'"')
            || (bytes[0] == b'\'' && bytes[bytes.len() - 1] == b'\''));
    if !quoted {
        return trimmed.to_string();
    }
    let inner = &trimmed[1..trimmed.len() - 1];
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('"') => out.push('"'),
                Some('\'') => out.push('\''),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// The first sentence, lowercased, with every non `a-z0-9` run dashed.
pub fn slugify(text: &str, max_len: usize) -> String {
    if text.is_empty() {
        return "item".to_string();
    }
    let first = js_trim(text.split([':', ';', '.']).next().unwrap_or(""));
    let base = if first.is_empty() { text } else { first };
    let mut cleaned = String::new();
    let mut dash = false;
    for c in base.to_lowercase().chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            cleaned.push(c);
            dash = false;
        } else if !dash {
            cleaned.push('-');
            dash = true;
        }
    }
    let cleaned = cleaned.trim_matches('-');
    if cleaned.is_empty() {
        return "item".to_string();
    }
    if cleaned.len() > max_len {
        cleaned[..max_len].trim_end_matches('-').to_string()
    } else {
        cleaned.to_string()
    }
}

/// A bracketed, comma separated list of quoted or bare values.
pub fn parse_array(val: &str) -> Vec<String> {
    if val.is_empty() {
        return Vec::new();
    }
    let mut s = js_trim(val);
    if s.starts_with('[') && s.ends_with(']') {
        s = &s[1..s.len() - 1];
    }
    s.split(',')
        .map(|part| unquote(js_trim(part)))
        .filter(|part| !part.is_empty())
        .collect()
}

const EXCLUDED_KEYWORDS: &[&str] = &[
    "import",
    "export",
    "class",
    "const",
    "let",
    "var",
    "from",
    "and",
    "or",
    "in",
    "at",
    "to",
    "over",
    "finds",
    "matches",
    "exits",
    "returns",
    "with",
    "true",
    "false",
    "null",
    "undefined",
    "as",
    "function",
    "new",
    "is",
    "not",
    "for",
    "while",
    "if",
    "else",
    "then",
    "case",
    "switch",
    "default",
    "break",
    "continue",
    "return",
    "throw",
    "try",
    "catch",
    "finally",
    "typeof",
    "instanceof",
    "void",
    "delete",
    "interface",
    "type",
    "enum",
    "implements",
    "public",
    "private",
    "protected",
    "readonly",
    "static",
    "async",
    "await",
    "yield",
    "package",
    "json",
    "npm",
    "run",
    "git",
    "log",
    "test",
    "build",
    "lint",
    "serve",
];

fn is_identifier(s: &str) -> bool {
    if s.is_empty() {
        return false;
    }
    s.split('.').all(|part| {
        let mut chars = part.chars();
        match chars.next() {
            Some(first) if first.is_ascii_alphabetic() || first == '_' || first == '$' => {}
            _ => return false,
        }
        chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
    })
}

fn is_file_path(token: &str) -> bool {
    if token.contains('/') || token.contains('\\') {
        return true;
    }
    let lower = token.to_ascii_lowercase();
    const EXTENSIONS: [&str; 14] = [
        "ts", "tsx", "js", "jsx", "json", "md", "sh", "awk", "css", "html", "yml", "yaml", "plist",
        "template",
    ];
    EXTENSIONS
        .iter()
        .any(|extension| lower.ends_with(&format!(".{extension}")))
}

/// The evidence heuristic: every identifier the oracle would keep, in its order.
pub fn extract_evidence_symbols(raw: Option<&str>) -> Vec<String> {
    let Some(raw) = raw else {
        return Vec::new();
    };
    let mut symbols: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut add = |symbol: String| {
        if !symbol.is_empty()
            && !EXCLUDED_KEYWORDS.contains(&symbol.as_str())
            && seen.insert(symbol.clone())
        {
            symbols.push(symbol);
        }
    };

    // 1. A parenthetical group whose every part is an identifier is a symbol list.
    let text = js_trim(raw);
    let mut index = 0;
    while let Some(open_rel) = text[index..].find('(') {
        let open = index + open_rel;
        if let Some(close_rel) = text[open + 1..].find(')') {
            let close = open + 1 + close_rel;
            if close > open + 1 {
                let inside = js_trim(&text[open + 1..close]);
                let parts = split_on_comma_ws(inside);
                let cleaned: Vec<String> = parts
                    .iter()
                    .map(|part| strip_one_quote(js_trim(part)))
                    .collect();
                if !cleaned.is_empty() && cleaned.iter().all(|part| is_identifier(part)) {
                    for part in cleaned {
                        add(part);
                    }
                }
                index = close + 1;
                continue;
            }
        }
        index = open + 1;
    }

    // 2. Parenthetical content never reaches the token level.
    let stripped = strip_parentheticals(text);
    for chunk in split_on_semicolon_ws(&stripped) {
        let trimmed = js_trim(chunk);
        if trimmed.is_empty() {
            continue;
        }
        let expr = strip_in_at_tail(trimmed);
        for token in js_words(expr) {
            if is_file_path(token) {
                if token.contains('#') {
                    let symbol = symbol_from_token(token);
                    if let Some(symbol) = symbol {
                        add(symbol);
                    }
                }
                continue;
            }
            if let Some(symbol) = symbol_from_token(token) {
                add(symbol);
            }
        }
    }
    symbols
}

/// `^[`'"]|[`'"]$` with the global replace semantics of the oracle.
fn strip_one_quote(s: &str) -> String {
    let mut out = s;
    if let Some(rest) = out.strip_prefix(|c| c == '`' || c == '\'' || c == '"') {
        out = rest;
    }
    if let Some(rest) = out.strip_suffix(|c| c == '`' || c == '\'' || c == '"') {
        out = rest;
    }
    out.to_string()
}

fn symbol_from_token(token: &str) -> Option<String> {
    let mut sym = js_trim(token).to_string();
    while sym.ends_with(['.', ',', ';', ':', '!', '?']) {
        sym.pop();
    }
    if let Some(rest) = sym.strip_suffix("()") {
        sym = rest.to_string();
    }
    if let Some(rest) = sym.strip_suffix('!') {
        sym = rest.to_string();
    }
    sym = strip_one_quote(&sym);
    if let Some(hash) = sym.rfind('#') {
        sym = sym[hash + 1..].to_string();
    }
    if is_identifier(&sym) && !EXCLUDED_KEYWORDS.contains(&sym.as_str()) {
        Some(sym)
    } else {
        None
    }
}

/// Split on `,` followed by any whitespace, keeping empty parts.
fn split_on_comma_ws(s: &str) -> Vec<&str> {
    split_on_ws_separator(s, ',')
}

/// Split on `;` followed by any whitespace, keeping empty parts.
fn split_on_semicolon_ws(s: &str) -> Vec<&str> {
    split_on_ws_separator(s, ';')
}

fn split_on_ws_separator(s: &str, separator: char) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut chars = s.char_indices().peekable();
    while let Some((index, c)) = chars.next() {
        if c == separator {
            parts.push(&s[start..index]);
            let mut next_start = index + c.len_utf8();
            while let Some(&(after, whitespace)) = chars.peek() {
                if is_js_space(whitespace) {
                    next_start = after + whitespace.len_utf8();
                    chars.next();
                } else {
                    break;
                }
            }
            start = next_start;
        }
    }
    parts.push(&s[start..]);
    parts
}

/// Replace every `\([^)]*\)` with one space, as the oracle's global replace does.
fn strip_parentheticals(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut index = 0;
    while let Some(open_rel) = s[index..].find('(') {
        let open = index + open_rel;
        if let Some(close_rel) = s[open + 1..].find(')') {
            out.push_str(&s[index..open]);
            out.push(' ');
            index = open + 1 + close_rel + 1;
        } else {
            break;
        }
    }
    out.push_str(&s[index..]);
    out
}

/// `^(.+?)\s+(?:in|at)\s+`: the text before the first `in` or `at` tail.
fn strip_in_at_tail(expr: &str) -> &str {
    let mut chars = expr.char_indices().peekable();
    while let Some((index, c)) = chars.next() {
        if !is_js_space(c) || index == 0 {
            continue;
        }
        let mut after = index + c.len_utf8();
        while let Some(&(next, whitespace)) = chars.peek() {
            if is_js_space(whitespace) {
                after = next + whitespace.len_utf8();
                chars.next();
            } else {
                break;
            }
        }
        let rest = &expr[after..];
        let mut rest_chars = rest.chars();
        let word = rest_chars.by_ref().take(2).collect::<String>();
        if (word == "in" || word == "at") && rest_chars.next().is_some_and(is_js_space) {
            return &expr[..index];
        }
    }
    expr
}

// --- PARSER ---

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Block {
    None,
    Doc,
    Contract,
    Rule,
    Pitfalls,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ScalarTarget {
    DocDescription,
    RuleDetail,
    PitfallDetail,
}

#[derive(Debug)]
struct Multiline {
    target: ScalarTarget,
    indent: usize,
    lines: Vec<String>,
}

#[derive(Debug, Clone)]
struct DocHeader {
    kind: String,
    slug: String,
    repo: Option<String>,
    description: Option<String>,
    sources: Vec<String>,
    keywords: Vec<String>,
}

#[derive(Debug, Default)]
struct RuleAccum {
    statement: String,
    evidence_raw: Option<String>,
    detail: Option<String>,
    anti: Option<String>,
    good: Option<String>,
    slug: Option<String>,
}

#[derive(Debug)]
struct PitfallAccum {
    id: String,
    severity: String,
    pitfall_type: String,
    statement: String,
    trigger: Option<String>,
    evidence_raw: Option<String>,
    detail: Option<String>,
}

/// Parse one markdown file against the docs grammar.
pub fn parse_doc(
    content: &str,
    file_path: &Path,
    project_root: Option<&Path>,
    docs_root: &str,
) -> ParseResult {
    let lines = split_lines(content);
    let mut state = Parser {
        lines: &lines,
        file_path,
        project_root,
        docs_root,
        doc_header: None,
        block: Block::None,
        rule: None,
        pitfall: None,
        multiline: None,
        seen_rule_slugs: HashSet::new(),
        rules: Vec::new(),
        pitfalls: Vec::new(),
        unitless: 0,
    };
    state.run();
    let doc = state.doc_header.as_ref().map(|header| Doc {
        id: state.compute_doc_id(header),
        repo: header
            .repo
            .clone()
            .filter(|repo| !repo.is_empty())
            .unwrap_or_else(|| "unknown".to_string()),
        kind: header.kind.clone(),
        summary: header.description.clone().unwrap_or_default(),
        sources: header.sources.clone(),
        keywords: header.keywords.clone(),
        file: state.file_field(),
    });
    ParseResult {
        doc,
        rules: state.rules,
        pitfalls: state.pitfalls,
        unitless: state.unitless,
    }
}

struct Parser<'a> {
    lines: &'a [&'a str],
    file_path: &'a Path,
    project_root: Option<&'a Path>,
    docs_root: &'a str,
    doc_header: Option<DocHeader>,
    block: Block,
    rule: Option<RuleAccum>,
    pitfall: Option<PitfallAccum>,
    multiline: Option<Multiline>,
    seen_rule_slugs: HashSet<String>,
    rules: Vec<DocRule>,
    pitfalls: Vec<DocPitfall>,
    unitless: usize,
}

/// What a line does to an open multiline scalar.
enum ScalarStep {
    None,
    Consumed,
    Flush,
}

impl<'a> Parser<'a> {
    fn run(&mut self) {
        let mut line_index = 0;
        while line_index < self.lines.len() {
            let raw = self.lines[line_index];

            // A multiline scalar collects every line deeper than its key.
            match self.scalar_step(raw) {
                ScalarStep::Consumed => {
                    line_index += 1;
                    continue;
                }
                ScalarStep::Flush => self.flush_scalar(),
                ScalarStep::None => {}
            }

            let trimmed = js_trim(raw);
            if trimmed.is_empty() || trimmed.starts_with('#') {
                line_index += 1;
                continue;
            }

            if !raw.starts_with(' ') && !raw.starts_with('\t') {
                self.flush_scalar();
                self.flush_rule();
                self.flush_pitfall();

                if let Some((kind, slug)) = doc_header_line(raw) {
                    self.block = Block::Doc;
                    self.doc_header = Some(DocHeader {
                        kind,
                        slug,
                        repo: None,
                        description: None,
                        sources: Vec::new(),
                        keywords: Vec::new(),
                    });
                    line_index += 1;
                    continue;
                }
                if let Some(slug) = rule_header_line(raw) {
                    self.block = Block::Rule;
                    self.rule = Some(RuleAccum {
                        slug: Some(slug),
                        ..RuleAccum::default()
                    });
                    line_index += 1;
                    continue;
                }
                if block_header_line(raw, "@contract")
                    || block_header_line(raw, "@dependency_rules")
                {
                    self.block = Block::Contract;
                    line_index += 1;
                    continue;
                }
                if block_header_line(raw, "@pitfalls") {
                    self.block = Block::Pitfalls;
                    line_index += 1;
                    continue;
                }
                if let Some(found) = bracket_pitfall(trimmed, true) {
                    self.block = Block::Pitfalls;
                    self.pitfall = Some(PitfallAccum {
                        id: found.id,
                        severity: found.severity,
                        pitfall_type: found.pitfall_type,
                        statement: found.statement,
                        trigger: None,
                        evidence_raw: None,
                        detail: None,
                    });
                    line_index += 1;
                    continue;
                }
                if raw.starts_with('@') {
                    self.block = Block::Other;
                    line_index += 1;
                    continue;
                }
            }

            match self.block {
                Block::Doc => self.doc_field(raw, trimmed, &mut line_index),
                Block::Contract => self.contract_field(raw, trimmed),
                Block::Rule => self.rule_field(raw, trimmed),
                Block::Pitfalls => self.pitfall_field(raw, trimmed),
                Block::None | Block::Other => {}
            }
            line_index += 1;
        }
        self.flush_scalar();
        self.flush_rule();
        self.flush_pitfall();
    }

    fn scalar_step(&mut self, raw: &str) -> ScalarStep {
        let Some(indent) = self.multiline.as_ref().map(|scalar| scalar.indent) else {
            return ScalarStep::None;
        };
        let trimmed = js_trim(raw);
        if trimmed.is_empty() {
            if let Some(scalar) = self.multiline.as_mut() {
                scalar.lines.push(String::new());
            }
            return ScalarStep::Consumed;
        }
        if leading_indent(raw) > indent {
            if let Some(scalar) = self.multiline.as_mut() {
                scalar.lines.push(trimmed.to_string());
            }
            return ScalarStep::Consumed;
        }
        ScalarStep::Flush
    }

    fn doc_field(&mut self, raw: &str, trimmed: &str, line_index: &mut usize) {
        let Some(header) = self.doc_header.as_mut() else {
            return;
        };
        if let Some(value) = field_value(trimmed, "repo") {
            header.repo = Some(unquote(value));
            return;
        }
        if field_value(trimmed, "role").is_some() {
            return;
        }
        if scalar_key(trimmed, "description") {
            self.multiline = Some(Multiline {
                target: ScalarTarget::DocDescription,
                indent: leading_indent(raw),
                lines: Vec::new(),
            });
            return;
        }
        if let Some(value) =
            field_value(trimmed, "description").or_else(|| field_value(trimmed, "summary"))
        {
            header.description = Some(unquote(value));
            return;
        }
        if let Some(value) = field_value(trimmed, "sources") {
            let value = continue_bracket(value, self.lines, line_index);
            header.sources = parse_array(&value);
            return;
        }
        if let Some(value) = field_value(trimmed, "keywords") {
            let value = continue_bracket(value, self.lines, line_index);
            header.keywords = parse_array(&value);
        }
    }

    fn contract_field(&mut self, raw: &str, trimmed: &str) {
        if let Some(value) = item_field(trimmed, "rule") {
            self.flush_scalar();
            self.flush_rule();
            self.rule = Some(RuleAccum {
                statement: unquote(value),
                ..RuleAccum::default()
            });
            return;
        }
        let Some(rule) = self.rule.as_mut() else {
            return;
        };
        if let Some(value) = field_value(trimmed, "evidence") {
            rule.evidence_raw = Some(unquote(value));
            return;
        }
        if scalar_key(trimmed, "detail") {
            self.multiline = Some(Multiline {
                target: ScalarTarget::RuleDetail,
                indent: leading_indent(raw),
                lines: Vec::new(),
            });
            return;
        }
        if let Some(value) = field_value(trimmed, "detail") {
            rule.detail = Some(unquote(value));
            return;
        }
        if let Some(value) = field_value(trimmed, "anti") {
            rule.anti = Some(unquote(value));
            return;
        }
        if let Some(value) = field_value(trimmed, "good") {
            rule.good = Some(unquote(value));
        }
    }

    fn rule_field(&mut self, raw: &str, trimmed: &str) {
        let indent = leading_indent(raw);
        let Some(rule) = self.rule.as_mut() else {
            return;
        };
        if let Some(value) = field_value(trimmed, "statement") {
            rule.statement = unquote(value);
            return;
        }
        if let Some(value) = field_value(trimmed, "evidence") {
            rule.evidence_raw = Some(unquote(value));
            return;
        }
        if scalar_key(trimmed, "detail") {
            self.multiline = Some(Multiline {
                target: ScalarTarget::RuleDetail,
                indent,
                lines: Vec::new(),
            });
            return;
        }
        if let Some(value) =
            field_value(trimmed, "caution").or_else(|| field_value(trimmed, "detail"))
        {
            rule.detail = Some(unquote(value));
            return;
        }
        if let Some(value) = field_value(trimmed, "anti") {
            rule.anti = Some(unquote(value));
            return;
        }
        if let Some(value) = field_value(trimmed, "good") {
            rule.good = Some(unquote(value));
        }
    }

    fn pitfall_field(&mut self, raw: &str, trimmed: &str) {
        let indent = leading_indent(raw);
        if let Some(value) = item_field(trimmed, "id") {
            self.flush_scalar();
            self.flush_pitfall();
            self.pitfall = Some(PitfallAccum {
                id: unquote(value),
                severity: "medium".to_string(),
                pitfall_type: "gotcha".to_string(),
                statement: String::new(),
                trigger: None,
                evidence_raw: None,
                detail: None,
            });
            return;
        }
        if let Some(found) = bracket_pitfall(trimmed, false) {
            self.flush_scalar();
            self.flush_pitfall();
            self.pitfall = Some(PitfallAccum {
                id: found.id,
                severity: found.severity,
                pitfall_type: found.pitfall_type,
                statement: found.statement,
                trigger: None,
                evidence_raw: None,
                detail: None,
            });
            return;
        }
        let Some(pitfall) = self.pitfall.as_mut() else {
            return;
        };
        if let Some(value) =
            field_value(trimmed, "summary").or_else(|| field_value(trimmed, "statement"))
        {
            pitfall.statement = unquote(value);
            return;
        }
        if let Some(value) = field_value(trimmed, "class").or_else(|| field_value(trimmed, "type"))
        {
            pitfall.pitfall_type = unquote(value);
            return;
        }
        if let Some(value) = field_value(trimmed, "severity") {
            pitfall.severity = unquote(value);
            return;
        }
        if let Some(value) = field_value(trimmed, "trigger") {
            pitfall.trigger = Some(unquote(value));
            return;
        }
        if let Some(value) = field_value(trimmed, "evidence") {
            pitfall.evidence_raw = Some(unquote(value));
            return;
        }
        if scalar_key(trimmed, "consequence") || scalar_key(trimmed, "detail") {
            self.multiline = Some(Multiline {
                target: ScalarTarget::PitfallDetail,
                indent,
                lines: Vec::new(),
            });
            return;
        }
        if let Some(value) =
            field_value(trimmed, "consequence").or_else(|| field_value(trimmed, "detail"))
        {
            pitfall.detail = Some(unquote(value));
        }
    }

    fn flush_scalar(&mut self) {
        let Some(scalar) = self.multiline.take() else {
            return;
        };
        let joined = js_trim(&scalar.lines.join("\n")).to_string();
        match scalar.target {
            ScalarTarget::DocDescription => {
                if let Some(header) = self.doc_header.as_mut() {
                    header.description = Some(joined);
                }
            }
            ScalarTarget::RuleDetail => {
                if let Some(rule) = self.rule.as_mut() {
                    rule.detail = Some(joined);
                }
            }
            ScalarTarget::PitfallDetail => {
                if let Some(pitfall) = self.pitfall.as_mut() {
                    pitfall.detail = Some(joined);
                }
            }
        }
    }

    fn flush_rule(&mut self) {
        let Some(rule) = self.rule.take() else {
            return;
        };
        if rule.statement.is_empty() {
            return;
        }
        let Some(header) = self.doc_header.as_ref() else {
            self.unitless += 1;
            return;
        };
        let doc_id = self.compute_doc_id(header);
        let doc_slug = header.slug.clone();
        let mut rule_slug = rule
            .slug
            .clone()
            .unwrap_or_else(|| slugify(&rule.statement, 40));
        if self.seen_rule_slugs.contains(&rule_slug) {
            let mut counter = 2;
            while self
                .seen_rule_slugs
                .contains(&format!("{rule_slug}-{counter}"))
            {
                counter += 1;
            }
            rule_slug = format!("{rule_slug}-{counter}");
        }
        self.seen_rule_slugs.insert(rule_slug.clone());
        self.rules.push(DocRule {
            id: format!("rule:{doc_slug}:{rule_slug}"),
            doc_id,
            statement: rule.statement,
            evidence_symbols: extract_evidence_symbols(rule.evidence_raw.as_deref()),
            evidence_raw: rule.evidence_raw,
            detail: rule.detail,
            anti: rule.anti,
            good: rule.good,
        });
    }

    fn flush_pitfall(&mut self) {
        let Some(pitfall) = self.pitfall.take() else {
            return;
        };
        if pitfall.statement.is_empty() {
            return;
        }
        let Some(header) = self.doc_header.as_ref() else {
            self.unitless += 1;
            return;
        };
        let doc_id = self.compute_doc_id(header);
        let doc_slug = header.slug.clone();
        let raw_id = js_trim(&pitfall.id)
            .strip_prefix("pitfall:")
            .unwrap_or(js_trim(&pitfall.id))
            .to_string();
        let mut pit_slug = raw_id.clone();
        if let Some(rest) = strip_doc_slug_prefix(&doc_slug, &raw_id) {
            pit_slug = rest.to_string();
        }
        if pit_slug.is_empty() {
            pit_slug = raw_id;
        }
        self.pitfalls.push(DocPitfall {
            id: format!("pitfall:{doc_slug}:{pit_slug}"),
            doc_id,
            severity: if pitfall.severity.is_empty() {
                "medium".to_string()
            } else {
                pitfall.severity
            },
            pitfall_type: if pitfall.pitfall_type.is_empty() {
                "gotcha".to_string()
            } else {
                pitfall.pitfall_type
            },
            statement: pitfall.statement,
            trigger: pitfall.trigger,
            evidence_symbols: extract_evidence_symbols(pitfall.evidence_raw.as_deref()),
            evidence_raw: pitfall.evidence_raw,
            detail: pitfall.detail,
        });
    }

    fn compute_doc_id(&self, header: &DocHeader) -> String {
        if self.project_root.is_some() {
            let file = self.file_field();
            let mut clean = strip_md_suffix(&file).to_string();
            let prefix = docs_prefix(self.docs_root);
            if !prefix.is_empty() {
                if let Some(rest) = clean.strip_prefix(prefix.as_str()) {
                    clean = rest.to_string();
                }
            }
            if clean.contains('/') {
                return format!("doc:{}", clean.replace('/', ":"));
            }
        }
        let repo = header
            .repo
            .clone()
            .filter(|repo| !repo.is_empty())
            .unwrap_or_else(|| "unknown".to_string());
        format!("doc:{repo}:{}", header.slug)
    }

    fn file_field(&self) -> String {
        match self.project_root {
            Some(root) => crate::extract_ts::relative_path(root, self.file_path),
            None => self.file_path.to_string_lossy().to_string(),
        }
    }
}

/// The oracle's `^${docSlug}[-:]?` pitfall prefix: the doc slug is compiled as
/// a regex, so a `.` in it matches any one character (the one regex
/// metacharacter the docs key rule lets into a slug), and the optional `-` or
/// `:` after the prefix is consumed. JS `.` never matches a line terminator.
fn strip_doc_slug_prefix<'a>(doc_slug: &str, id: &'a str) -> Option<&'a str> {
    let mut chars = id.char_indices();
    let mut end = 0;
    for slug_char in doc_slug.chars() {
        let (index, id_char) = chars.next()?;
        if slug_char == '.' {
            if matches!(id_char, '\n' | '\r' | '\u{2028}' | '\u{2029}') {
                return None;
            }
        } else if slug_char != id_char {
            return None;
        }
        end = index + id_char.len_utf8();
    }
    let rest = &id[end..];
    Some(
        rest.strip_prefix('-')
            .or_else(|| rest.strip_prefix(':'))
            .unwrap_or(rest),
    )
}

fn split_lines(content: &str) -> Vec<&str> {
    let mut lines = Vec::new();
    let mut rest = content;
    loop {
        match rest.find('\n') {
            Some(position) => {
                let line = &rest[..position];
                lines.push(line.strip_suffix('\r').unwrap_or(line));
                rest = &rest[position + 1..];
            }
            None => {
                lines.push(rest);
                break;
            }
        }
    }
    lines
}

fn leading_indent(line: &str) -> usize {
    line.chars().take_while(|c| is_js_space(*c)).count()
}

/// The oracle's doc id strips a `.md` suffix in any case, then the docs root.
fn strip_md_suffix(path: &str) -> &str {
    let lower = path.to_ascii_lowercase();
    if lower.ends_with(".md") {
        &path[..path.len() - 3]
    } else {
        path
    }
}

fn docs_prefix(docs_root: &str) -> String {
    let root = docs_root.trim_end_matches('/');
    if root.is_empty() {
        String::new()
    } else {
        format!("{root}/")
    }
}

fn split_first_token(s: &str) -> Option<(&str, &str)> {
    let s = js_trim_start(s);
    if s.is_empty() {
        return None;
    }
    let end = s
        .char_indices()
        .find(|(_, c)| is_js_space(*c))
        .map_or(s.len(), |(index, _)| index);
    Some((&s[..end], &s[end..]))
}

fn doc_header_line(raw: &str) -> Option<(String, String)> {
    let rest = raw.strip_prefix("@doc")?;
    if !rest.chars().next().is_some_and(is_js_space) {
        return None;
    }
    let (kind, tail) = split_first_token(rest)?;
    let (slug, _) = split_first_token(tail)?;
    Some((kind.to_string(), slug.to_string()))
}

fn rule_header_line(raw: &str) -> Option<String> {
    let rest = raw.strip_prefix("@rule")?;
    if !rest.chars().next().is_some_and(is_js_space) {
        return None;
    }
    let (slug, _) = split_first_token(rest)?;
    Some(slug.replace('/', "-"))
}

fn block_header_line(raw: &str, name: &str) -> bool {
    match raw.strip_prefix(name) {
        Some(rest) => match rest.chars().next() {
            Some(c) => !(c.is_ascii_alphanumeric() || c == '_'),
            None => true,
        },
        None => false,
    }
}

/// `field: value` on a trimmed line, with at least one value character.
fn field_value<'a>(trimmed: &'a str, key: &str) -> Option<&'a str> {
    let rest = trimmed.strip_prefix(key)?;
    let rest = rest.strip_prefix(':')?;
    let value = js_trim_start(rest);
    if value.is_empty() {
        None
    } else {
        Some(value)
    }
}

/// `- key: value` on a trimmed line, the contract rule and pitfall item form.
fn item_field<'a>(trimmed: &'a str, key: &str) -> Option<&'a str> {
    let rest = trimmed.strip_prefix('-')?;
    let rest = js_trim_start(rest);
    field_value(rest, key)
}

/// `key` then optional whitespace then `::`.
fn scalar_key(trimmed: &str, key: &str) -> bool {
    let Some(rest) = trimmed.strip_prefix(key) else {
        return false;
    };
    js_trim_start(rest).starts_with("::")
}

/// A `[`-opened list continued across lines until its first `]`.
fn continue_bracket(value: &str, lines: &[&str], line_index: &mut usize) -> String {
    let mut value = value.to_string();
    if value.starts_with('[') && !value.ends_with(']') {
        while *line_index + 1 < lines.len() && !value.contains(']') {
            *line_index += 1;
            value.push(' ');
            value.push_str(js_trim(lines[*line_index]));
        }
    }
    value
}

struct BracketPitfall {
    severity: String,
    pitfall_type: String,
    id: String,
    statement: String,
}

/// `!? [severity/type] id: statement` at the head of a pitfall entry.
fn bracket_pitfall(line: &str, require_bang: bool) -> Option<BracketPitfall> {
    let mut rest = line;
    match rest.strip_prefix('!') {
        Some(after) => rest = after,
        None if require_bang => return None,
        None => {}
    }
    let rest = js_trim_start(rest);
    let rest = rest.strip_prefix('[')?;
    let slash = rest.find('/')?;
    if slash == 0 {
        return None;
    }
    let severity = js_trim(&rest[..slash]).to_string();
    let rest = &rest[slash + 1..];
    let close = rest.find(']')?;
    if close == 0 {
        return None;
    }
    let pitfall_type = js_trim(&rest[..close]).to_string();
    let rest = js_trim_start(&rest[close + 1..]);
    let colon = rest.find(':')?;
    if colon == 0 {
        return None;
    }
    let id = js_trim(&rest[..colon]).to_string();
    let statement = unquote(js_trim(&rest[colon + 1..]));
    Some(BracketPitfall {
        severity,
        pitfall_type,
        id,
        statement,
    })
}
