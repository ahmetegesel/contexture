//! The corpus entities: every line of a doc owned by the entity that carries it, an id keyed
//! entry by its id, a `@rule` by `rule/<category>/<rule-slug>`, another keyed entry by
//! `<block>/<key>`, and every other line by the doc's header entity. The get and search verbs
//! read this view, and the keys are the ones `ctx docs entry` and `query --entry` take, encoded
//! as one shell-safe token.

use std::collections::BTreeMap;

use crate::grammar::Grammar;
use crate::model::{self, Doc, KeySpec};

/// The header entity's reserved key.
pub const HEADER: &[u8] = b"header";

/// One keyed entry's line span.
struct EntrySpan {
    start: usize,
    end: usize,
    block: Vec<u8>,
}

/// A doc read as its entities: the ownership of every line, the encoded keys' spans, the old
/// one-token spellings `get` also answers, and the bare block markers search skips.
#[derive(Debug, Clone)]
pub struct Entities {
    /// The doc's lines.
    pub lines: Vec<Vec<u8>>,
    own: Vec<Vec<u8>>,
    oty: Vec<&'static [u8]>,
    nom: Vec<bool>,
    spans: BTreeMap<Vec<u8>, (usize, usize)>,
    old: BTreeMap<Vec<u8>, Vec<u8>>,
    /// The header's `repo` field, trimmed.
    pub repo: Vec<u8>,
    /// The header's slug, the third word of the `@doc` line.
    pub slug: Vec<u8>,
}

/// What `get` answered for a key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// The header entity's printable lines, in file order.
    Header(Vec<usize>),
    /// One entity's line span.
    Span(usize, usize),
    /// No entity answers that key.
    None,
}

/// One search row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// The installed module name.
    pub module: Vec<u8>,
    /// `<repo>/<slug>` from the doc's header.
    pub container: Vec<u8>,
    /// The entity's type: rule, responsibility, contract, pitfall, caveat, entry, or doc.
    pub ty: &'static [u8],
    /// The entity's encoded key.
    pub id: Vec<u8>,
    /// `<module>#<container>/<id>`.
    pub address: Vec<u8>,
    /// The first matching line, trimmed.
    pub snippet: Vec<u8>,
    /// `ctx <module> get <container>/<id>`.
    pub read: Vec<u8>,
}

/// Every row a query found and the rows the limit shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// How many entities matched, before the limit.
    pub total: usize,
    /// The rows within the limit, in docs then line order.
    pub rows: Vec<Row>,
}

impl Entities {
    /// Read a doc's entities behind the grammar's block shapes and keys.
    #[must_use]
    pub fn parse(bytes: &[u8], grammar: &Grammar) -> Self {
        let lines = Doc::open(bytes).lines;
        let n = lines.len();
        let mut builder = Builder {
            lines: &lines,
            grammar,
            own: vec![b"header".to_vec(); n],
            oty: vec![b"doc"; n],
            nom: vec![false; n],
            spans: BTreeMap::new(),
            old: BTreeMap::new(),
            es: None,
            blk: Vec::new(),
            rk: Vec::new(),
            rst: 0,
            repo: Vec::new(),
            slug: Vec::new(),
        };
        for i in 0..n {
            builder.line(i);
        }
        builder.entry_done();
        builder.rule_done(n);
        let Builder {
            own,
            oty,
            nom,
            spans,
            old,
            repo,
            slug,
            ..
        } = builder;
        Self {
            lines,
            own,
            oty,
            nom,
            spans,
            old,
            repo,
            slug,
        }
    }

    /// The lines of the entity a `get` key addresses, as the shell engine answered it.
    #[must_use]
    pub fn get(&self, want: &[u8]) -> Answer {
        if want == HEADER {
            return self.header();
        }
        let mut key = want.to_vec();
        if !self.spans.contains_key(&key) {
            if let Some(stored) = self.old.get(want) {
                key = stored.clone();
            }
        }
        match self.spans.get(&key) {
            Some(&(start, end)) => Answer::Span(start, end),
            None => Answer::None,
        }
    }

    /// The header's printable lines: every line the header owns in file order, a bare block
    /// marker only when its block carries a header line of its own, trailing blanks left out.
    fn header(&self) -> Answer {
        let n = self.lines.len();
        let mut print = vec![false; n];
        let mut last: Option<usize> = None;
        for (i, own) in self.own.iter().enumerate() {
            if own != b"header" {
                continue;
            }
            let mut printable = true;
            if self.nom[i] {
                printable = false;
                let mut w = i + 1;
                while w < n && !self.lines[w].starts_with(b"@") {
                    if self.own[w] == b"header" && !blank(&self.lines[w]) {
                        printable = true;
                        break;
                    }
                    w += 1;
                }
            }
            if printable {
                print[i] = true;
                if !blank(&self.lines[i]) {
                    last = Some(i);
                }
            }
        }
        match last {
            Some(last) => Answer::Header((0..=last).filter(|&i| print[i]).collect()),
            None => Answer::None,
        }
    }
}

/// Search the docs for one exact term, one row per matching entity.
#[must_use]
pub fn search(
    docs: &[(Vec<u8>, Vec<u8>)],
    grammar: &Grammar,
    query: &[u8],
    ty: &[u8],
    limit: usize,
    module: &[u8],
) -> Found {
    let needle = ascii_lower(query);
    let mut found = Found {
        total: 0,
        rows: Vec::new(),
    };
    for (_, bytes) in docs {
        let entities = Entities::parse(bytes, grammar);
        let mut seen: Vec<Vec<u8>> = Vec::new();
        for i in 0..entities.lines.len() {
            let line = &entities.lines[i];
            if entities.nom[i] || line.first() == Some(&b'#') {
                continue;
            }
            if !contains_ascii_lower(line, &needle) {
                continue;
            }
            let id = &entities.own[i];
            if seen.contains(id) {
                continue;
            }
            if !ty.is_empty() && entities.oty[i] != ty {
                continue;
            }
            seen.push(id.clone());
            found.total += 1;
            if found.rows.len() >= limit {
                continue;
            }
            let mut container = entities.repo.clone();
            container.push(b'/');
            container.extend_from_slice(&entities.slug);
            let mut address = module.to_vec();
            address.push(b'#');
            address.extend_from_slice(&container);
            address.push(b'/');
            address.extend_from_slice(id);
            let mut read = b"ctx ".to_vec();
            read.extend_from_slice(module);
            read.extend_from_slice(b" get ");
            read.extend_from_slice(&container);
            read.push(b'/');
            read.extend_from_slice(id);
            found.rows.push(Row {
                module: module.to_vec(),
                container,
                ty: entities.oty[i],
                id: id.clone(),
                address,
                snippet: trim(line),
                read,
            });
        }
    }
    found
}

/// The text form of a search answer.
#[must_use]
pub fn render_text(found: &Found, query: &[u8], module: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(module);
    out.extend_from_slice(b" search \"");
    out.extend_from_slice(query);
    out.extend_from_slice(b"\": ");
    out.extend_from_slice(found.total.to_string().as_bytes());
    out.extend_from_slice(if found.total == 1 {
        &b" match"[..]
    } else {
        &b" matches"[..]
    });
    if found.total > 0 {
        out.extend_from_slice(b", ");
        out.extend_from_slice(found.rows.len().to_string().as_bytes());
        out.extend_from_slice(b" shown");
    }
    out.push(b'\n');
    for row in &found.rows {
        out.extend_from_slice(b"  ");
        out.extend_from_slice(row.ty);
        out.push(b' ');
        out.extend_from_slice(&row.address);
        out.extend_from_slice(b": ");
        out.extend_from_slice(&row.snippet);
        out.push(b'\n');
    }
    if !found.rows.is_empty() {
        out.extend_from_slice(b"read one: ctx ");
        out.extend_from_slice(module);
        out.extend_from_slice(b" get <repo>/<slug>/<key> (the address after ");
        out.extend_from_slice(module);
        out.extend_from_slice(b"#)\n");
    }
    out
}

/// The JSON form of a search answer: `{query, mode, total, rows}`, the row keys in order.
#[must_use]
pub fn render_json(found: &Found, query: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(b"{\"query\":");
    out.extend_from_slice(&jstr(query));
    out.extend_from_slice(b",\"mode\":\"exact\",\"total\":");
    out.extend_from_slice(found.total.to_string().as_bytes());
    out.extend_from_slice(b",\"rows\":[");
    for (i, row) in found.rows.iter().enumerate() {
        if i > 0 {
            out.push(b',');
        }
        out.extend_from_slice(b"{\"module\":");
        out.extend_from_slice(&jstr(&row.module));
        out.extend_from_slice(b",\"container\":");
        out.extend_from_slice(&jstr(&row.container));
        out.extend_from_slice(b",\"type\":");
        out.extend_from_slice(&jstr(row.ty));
        out.extend_from_slice(b",\"id\":");
        out.extend_from_slice(&jstr(&row.id));
        out.extend_from_slice(b",\"address\":");
        out.extend_from_slice(&jstr(&row.address));
        out.extend_from_slice(b",\"snippet\":");
        out.extend_from_slice(&jstr(&row.snippet));
        out.extend_from_slice(b",\"read\":");
        out.extend_from_slice(&jstr(&row.read));
        out.push(b'}');
    }
    out.extend_from_slice(b"]}\n");
    out
}

/// The awk engine's JSON string: backslash, quote, tab, and carriage return escaped, the rest
/// kept byte for byte.
#[must_use]
pub fn jstr(text: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len() + 2);
    out.push(b'"');
    for &b in text {
        match b {
            b'\\' => out.extend_from_slice(b"\\\\"),
            b'"' => out.extend_from_slice(b"\\\""),
            b'\t' => out.extend_from_slice(b"\\t"),
            b'\r' => out.extend_from_slice(b"\\r"),
            other => out.push(other),
        }
    }
    out.push(b'"');
    out
}

struct Builder<'a> {
    lines: &'a [Vec<u8>],
    grammar: &'a Grammar,
    own: Vec<Vec<u8>>,
    oty: Vec<&'static [u8]>,
    nom: Vec<bool>,
    spans: BTreeMap<Vec<u8>, (usize, usize)>,
    old: BTreeMap<Vec<u8>, Vec<u8>>,
    es: Option<EntrySpan>,
    blk: Vec<u8>,
    rk: Vec<u8>,
    rst: usize,
    repo: Vec<u8>,
    slug: Vec<u8>,
}

impl Builder<'_> {
    fn line(&mut self, i: usize) {
        let line = &self.lines[i];
        if line.starts_with(b"@doc") && line.get(4).is_some_and(|b| *b == b' ' || *b == b'\t') {
            self.entry_done();
            self.blk = b"@doc".to_vec();
            let words = model::fields(line);
            if words.len() >= 3 {
                self.slug = words[2].to_vec();
            }
            return;
        }
        if line.starts_with(b"@rule") && line.get(5).is_some_and(|b| *b == b' ' || *b == b'\t') {
            self.entry_done();
            if self.blk == b"rule" {
                self.span(i.saturating_sub(1));
            }
            self.blk = b"rule".to_vec();
            let words = model::fields(line);
            let id = words.get(1).copied().unwrap_or_default();
            let mut natural = b"rule/".to_vec();
            natural.extend_from_slice(id);
            self.rk = model::key_enc(&natural);
            let rk = self.rk.clone();
            self.old_spelling(&natural, &rk);
            self.own[i] = rk;
            self.oty[i] = b"rule";
            self.rst = i;
            return;
        }
        if line.first() == Some(&b'@')
            && line
                .get(1)
                .is_some_and(|b| b.is_ascii_alphabetic() || *b == b'_')
        {
            self.entry_done();
            if self.blk == b"rule" {
                self.span(i.saturating_sub(1));
            }
            let mut name = line[1..].to_vec();
            if let Some(at) = name.iter().position(|&b| b == b' ' || b == b'\t') {
                name.truncate(at);
            }
            self.blk = name;
            self.nom[i] = bare_marker(line);
        }
        if self.blk == b"@doc" {
            if self.repo.is_empty() && line.starts_with(b"  repo:") {
                self.repo = trim(&line[7..]);
            }
            return;
        }
        if self.blk == b"rule" {
            self.own[i] = self.rk.clone();
            self.oty[i] = b"rule";
            return;
        }
        if shape(self.grammar, &self.blk) == Some(b"list") {
            if line.starts_with(b"  - ") {
                self.entry_done();
                self.es = Some(EntrySpan {
                    start: i,
                    end: i,
                    block: self.blk.clone(),
                });
            } else if let Some(span) = self.es.as_mut() {
                span.end = i;
            }
        }
    }

    fn entry_done(&mut self) {
        let Some(span) = self.es.take() else {
            return;
        };
        let Some(spec) = key_spec(self.grammar, &span.block) else {
            return;
        };
        if spec.is_empty() || spec == b"none" {
            return;
        }
        let value = bare_key(self.lines, span.start, span.end, spec);
        if value.is_empty() {
            return;
        }
        let (key, ty): (Vec<u8>, &'static [u8]) = if spec == b"id" {
            (value, etype(&span.block))
        } else {
            let mut key = span.block.clone();
            key.push(b'/');
            key.extend_from_slice(&value);
            (key, b"entry")
        };
        self.own_key(key, ty, span.start, span.end);
    }

    fn own_key(&mut self, key: Vec<u8>, ty: &'static [u8], start: usize, end: usize) {
        let encoded = model::key_enc(&key);
        if encoded
            .iter()
            .any(|&b| matches!(b, b' ' | b'\t' | b'"') || is_control(b))
        {
            return;
        }
        for i in start..=end {
            self.own[i] = encoded.clone();
            self.oty[i] = ty;
        }
        self.span_of(&encoded, start, end);
        self.old_spelling(&key, &encoded);
    }

    /// Close the open `@rule` block at `end`, the line before the marker that ended it.
    fn span(&mut self, end: usize) {
        if !self.rk.is_empty() {
            let rk = self.rk.clone();
            let rst = self.rst;
            self.span_of(&rk, rst, end);
        }
    }

    fn rule_done(&mut self, n: usize) {
        if self.blk == b"rule" && n > 0 && !self.rk.is_empty() {
            let rk = self.rk.clone();
            let rst = self.rst;
            self.span_of(&rk, rst, n.saturating_sub(1));
        }
    }

    fn span_of(&mut self, key: &[u8], start: usize, end: usize) {
        let mut end = end;
        while end > start && blank(&self.lines[end]) {
            end -= 1;
        }
        self.spans.entry(key.to_vec()).or_insert((start, end));
    }

    fn old_spelling(&mut self, key: &[u8], encoded: &[u8]) {
        if encoded == key
            || key
                .iter()
                .any(|&b| matches!(b, b' ' | b'\t' | b'"' | b'%') || is_control(b))
            || self.old.contains_key(key)
        {
            return;
        }
        self.old.insert(key.to_vec(), encoded.to_vec());
    }
}

fn shape<'g>(grammar: &'g Grammar, block: &[u8]) -> Option<&'g [u8]> {
    grammar
        .blocks
        .iter()
        .find(|b| b.name == block)
        .map(|b| b.shape.as_slice())
}

fn key_spec<'g>(grammar: &'g Grammar, block: &[u8]) -> Option<&'g [u8]> {
    grammar
        .blocks
        .iter()
        .find(|b| b.name == block)
        .map(|b| b.key.as_slice())
}

fn etype(block: &[u8]) -> &'static [u8] {
    match block {
        b"responsibilities" => b"responsibility",
        b"contract" => b"contract",
        b"pitfalls" => b"pitfall",
        b"caveats" => b"caveat",
        _ => b"entry",
    }
}

/// The bare key of one entry, the value `ctx docs entry` and `query --entry` address it by:
/// `KeySpec::value` over the entry's fields, read as the edit engine reads a key (leading
/// blanks and the outer quotes dropped, every other byte kept). The entity engine prefixes it
/// with the block for every non-id key.
pub(crate) fn bare_key(lines: &[Vec<u8>], start: usize, end: usize, spec: &[u8]) -> Vec<u8> {
    fn value(lines: &[Vec<u8>], start: usize, end: usize, name: &[u8]) -> Vec<u8> {
        for i in start..=end {
            let mut prefix = if i == start {
                b"  - ".to_vec()
            } else {
                b"    ".to_vec()
            };
            prefix.extend_from_slice(name);
            prefix.push(b':');
            let Some(rest) = lines.get(i).and_then(|l| l.strip_prefix(prefix.as_slice())) else {
                continue;
            };
            let mut at = 0;
            while rest.get(at) == Some(&b' ') {
                at += 1;
            }
            return model::unquote(&rest[at..]).to_vec();
        }
        Vec::new()
    }
    match KeySpec::parse(spec) {
        KeySpec::None => Vec::new(),
        KeySpec::Id => value(lines, start, end, b"id"),
        KeySpec::Field(field) => value(lines, start, end, &field),
        KeySpec::Pair(first, second) => {
            let a = value(lines, start, end, &first);
            let b = value(lines, start, end, &second);
            if a.is_empty() || b.is_empty() {
                return Vec::new();
            }
            let mut out = a;
            out.push(if first == b"from" { b'>' } else { b':' });
            out.extend_from_slice(&b);
            out
        }
    }
}

/// Whether a line is a bare block marker, `@name` with only spaces and tabs after it.
fn bare_marker(line: &[u8]) -> bool {
    let Some(rest) = line.strip_prefix(b"@") else {
        return false;
    };
    let mut end = rest.len();
    while end > 0 && (rest[end - 1] == b' ' || rest[end - 1] == b'\t') {
        end -= 1;
    }
    let name = &rest[..end];
    !name.is_empty() && name.iter().all(|&b| b.is_ascii_alphabetic() || b == b'_')
}

/// A line of spaces and tabs only, the awk engine's blank test for trailing spans.
fn blank(line: &[u8]) -> bool {
    line.iter().all(|&b| b == b' ' || b == b'\t')
}

fn trim(line: &[u8]) -> Vec<u8> {
    let mut start = 0;
    let mut end = line.len();
    while start < end && (line[start] == b' ' || line[start] == b'\t') {
        start += 1;
    }
    while end > start && (line[end - 1] == b' ' || line[end - 1] == b'\t') {
        end -= 1;
    }
    line[start..end].to_vec()
}

fn is_control(b: u8) -> bool {
    b < 0x20 || b == 0x7f
}

fn ascii_lower(text: &[u8]) -> Vec<u8> {
    text.iter().map(u8::to_ascii_lowercase).collect()
}

/// Whether the lowered line holds the lowered needle (an empty needle matches, as `index` did).
fn contains_ascii_lower(line: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() {
        return true;
    }
    let mut at = 0;
    while at + needle.len() <= line.len() {
        if line[at..at + needle.len()]
            .iter()
            .zip(needle)
            .all(|(a, b)| a.to_ascii_lowercase() == *b)
        {
            return true;
        }
        at += 1;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grammar::Grammar;

    fn grammar() -> Grammar {
        let text = std::fs::read_to_string(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../.contexture/extensions/modules/docs/scripts/doc.grammar"
        ))
        .expect("grammar");
        Grammar::parse(&text).expect("schema")
    }

    const DOC: &[u8] = b"@doc capability keys\n  repo: ekeys\n  description: \"d\"\n\n@contract\n  - rule: \"A\"\n    evidence: \"s\"\n  - rule: \"B\"\n    id: keys-r1\n    evidence: \"s2\"\n\n@pitfalls\n  - id: keys-p1\n    summary: \"p\"\n    class: bug\n    severity: high\n    trigger: \"t\"\n    consequence: \"c\"\n    evidence: \"e\"\n";

    #[test]
    fn get_answers_the_header_the_ids_and_the_encoded_keys() {
        let doc = Entities::parse(DOC, &grammar());
        assert_eq!(
            doc.get(b"header"),
            Answer::Header(vec![0, 1, 2, 3, 4, 5, 6])
        );
        assert_eq!(doc.get(b"keys-r1"), Answer::Span(7, 9));
        assert_eq!(doc.get(b"keys-p1"), Answer::Span(12, 18));
        assert_eq!(doc.get(b"nope"), Answer::None);
    }

    #[test]
    fn search_rows_carry_the_header_and_the_encoded_key() {
        let docs = vec![(b"ekeys/keys".to_vec(), DOC.to_vec())];
        let found = search(&docs, &grammar(), b"p", b"", 20, b"docs");
        assert!(found.total >= 1);
        let pit = found
            .rows
            .iter()
            .find(|r| r.id == b"keys-p1")
            .expect("pitfall row");
        assert_eq!(pit.ty, b"pitfall");
        assert_eq!(pit.address, b"docs#ekeys/keys/keys-p1");
        assert_eq!(pit.read, b"ctx docs get ekeys/keys/keys-p1");
    }

    #[test]
    fn a_bare_marker_is_no_row_and_a_comment_line_never_matches() {
        let doc = b"@doc capability m\n  repo: r\n  description: \"contains #mark\"\n\n@contract\n  # contains needle\n  - rule: \"needle\"\n    evidence: \"x\"\n";
        let entities = Entities::parse(doc, &grammar());
        assert_eq!(
            entities.get(b"header"),
            Answer::Header(vec![0, 1, 2, 3, 4, 5, 6, 7])
        );
        let docs = vec![(b"r/m".to_vec(), doc.to_vec())];
        let found = search(&docs, &grammar(), b"needle", b"", 20, b"docs");
        assert_eq!(found.total, 1);
    }
}
