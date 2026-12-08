//! The one doc surface: a doc opened as its lines, its blocks, entries, fields, and keys.
//! The audit and the edit engine read it, and every key spelling the verbs print comes from
//! here, so the address form cannot drift between engines.

/// A document opened as byte lines, as awk reads it: split at `\n`, a final newline ending the
/// last record rather than adding an empty one, an empty file holding no line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Doc {
    /// The lines, without their newlines.
    pub lines: Vec<Vec<u8>>,
}

impl Doc {
    /// Open the stored bytes.
    #[must_use]
    pub fn open(bytes: &[u8]) -> Self {
        let mut lines: Vec<Vec<u8>> = bytes.split(|&b| b == b'\n').map(<[u8]>::to_vec).collect();
        if bytes.last() == Some(&b'\n') || bytes.is_empty() {
            lines.pop();
        }
        Self { lines }
    }

    /// One line by its zero-based position.
    #[must_use]
    pub fn line(&self, at: usize) -> Option<&[u8]> {
        self.lines.get(at).map(Vec::as_slice)
    }

    /// The doc's first line fields, when it opens with `@doc`.
    #[must_use]
    pub fn header(&self) -> Option<Header<'_>> {
        let fields = fields(self.line(0)?);
        if fields.first() != Some(&b"@doc".as_slice()) {
            return None;
        }
        Some(Header {
            kind: fields.get(1).copied().unwrap_or_default(),
            slug: fields.get(2).copied().unwrap_or_default(),
        })
    }
}

/// The first line's `@doc <kind> <slug>` words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Header<'a> {
    /// The doc kind.
    pub kind: &'a [u8],
    /// The doc slug.
    pub slug: &'a [u8],
}

/// A block: a column-0 `@name` header and the lines under it, blanks at its tail trimmed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    /// The name without `@`.
    pub name: Vec<u8>,
    /// The header's second word (a rule's id, empty for most blocks).
    pub id: Vec<u8>,
    /// The header's third word.
    pub third: Vec<u8>,
    /// The header's zero-based line.
    pub start: usize,
    /// The last non-blank line of the block, zero-based.
    pub end: usize,
}

/// Every block of a doc, in order; a line starting with `@` at column 0 opens one, as the
/// edit engine reads it.
#[must_use]
pub fn blocks(doc: &Doc) -> Vec<Block> {
    blocks_lines(&doc.lines)
}

/// Every block of a bare line slice, in order; a line starting with `@` at column 0 opens one.
#[must_use]
pub fn blocks_lines(lines: &[Vec<u8>]) -> Vec<Block> {
    let mut out = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if line.first() != Some(&b'@') {
            continue;
        }
        let words = fields(line);
        out.push(Block {
            name: words.first().map_or_else(Vec::new, |w| w[1..].to_vec()),
            id: words.get(1).map_or_else(Vec::new, |w| w.to_vec()),
            third: words.get(2).map_or_else(Vec::new, |w| w.to_vec()),
            start: i,
            end: i,
        });
    }
    for i in 0..out.len() {
        let next = out.get(i + 1).map_or(lines.len(), |b| b.start);
        let mut end = next.saturating_sub(1);
        if next == 0 {
            end = 0;
        }
        while end > out[i].start && lines.get(end).is_none_or(|l| is_structural_blank(l)) {
            end -= 1;
        }
        out[i].end = end;
    }
    out
}

/// One entry of a list block: lines from `  - ` to the next entry or the block's end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The entry's zero-based first line.
    pub start: usize,
    /// The entry's zero-based last non-blank line.
    pub end: usize,
}

/// A list block's entries: each line at indent 2 opening with `- `.
#[must_use]
pub fn entries(doc: &Doc, block: &Block) -> Vec<Entry> {
    entries_lines(&doc.lines, block)
}

/// A list block's entries over a bare line slice.
#[must_use]
pub fn entries_lines(lines: &[Vec<u8>], block: &Block) -> Vec<Entry> {
    let mut starts = Vec::new();
    for i in block.start + 1..=block.end.min(lines.len().saturating_sub(1)) {
        if lines.get(i).is_some_and(|l| l.starts_with(b"  - ")) {
            starts.push(i);
        }
    }
    let mut out = Vec::with_capacity(starts.len());
    for (k, &start) in starts.iter().enumerate() {
        let next = starts.get(k + 1).copied().unwrap_or(block.end + 1);
        let mut end = next.saturating_sub(1);
        while end > start && lines.get(end).is_none_or(|l| is_structural_blank(l)) {
            end -= 1;
        }
        out.push(Entry { start, end });
    }
    out
}

/// One field of a unit: its name and its lines verbatim (a block scalar's body included).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    /// The lower-case field name.
    pub name: Vec<u8>,
    /// The field's lines, the opening line first.
    pub lines: Vec<Vec<u8>>,
}

/// A unit loaded from a doc: a header or map block at indent 2, or a list entry whose head
/// line is `  - <first field>` at indent 4.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unit {
    /// Whether the first line is an entry head.
    pub head: bool,
    /// Whether the head line is a bare item (the schema's `bare` first field).
    pub bare: bool,
    /// The field indent (2 for a map, 4 for an entry).
    pub indent: usize,
    /// The fields, in document order.
    pub fields: Vec<Field>,
    /// Lines before the first field (an entry head's continuation, if any).
    pub pre: Vec<Vec<u8>>,
}

impl Unit {
    /// Load the lines `start..=end` as a unit.
    #[must_use]
    pub fn load(
        doc: &Doc,
        start: usize,
        end: usize,
        indent: usize,
        head: bool,
        bare: Option<&[u8]>,
    ) -> Self {
        Self::load_lines(&doc.lines, start, end, indent, head, bare)
    }

    /// Load the lines `start..=end` of a bare line slice as a unit.
    #[must_use]
    pub fn load_lines(
        lines: &[Vec<u8>],
        start: usize,
        end: usize,
        indent: usize,
        head: bool,
        bare: Option<&[u8]>,
    ) -> Self {
        let mut unit = Self {
            head,
            bare: false,
            indent,
            fields: Vec::new(),
            pre: Vec::new(),
        };
        if lines.is_empty() {
            return unit;
        }
        for i in start..=end.min(lines.len().saturating_sub(1)) {
            let line = lines.get(i).map_or(&b""[..], Vec::as_slice);
            let parsed = if head && i == start {
                field_name(&line[4.min(line.len())..], 0)
            } else {
                field_name(line, indent)
            };
            let head_start = head && i == start;
            let is_bare = head_start && parsed.is_none() && bare.is_some();
            let name = match (parsed, head_start) {
                (Some(name), _) => Some(name),
                (None, true) => bare.map(<[u8]>::to_vec),
                (None, false) => None,
            };
            if let Some(name) = name.filter(|n| !n.is_empty()) {
                if is_bare {
                    unit.bare = true;
                }
                unit.fields.push(Field {
                    name,
                    lines: vec![line.to_vec()],
                });
            } else if let Some(last) = unit.fields.last_mut() {
                last.lines.push(line.to_vec());
            } else {
                unit.pre.push(line.to_vec());
            }
        }
        unit
    }

    /// The position of a named field.
    #[must_use]
    pub fn find(&self, name: &str) -> Option<usize> {
        self.fields.iter().position(|f| f.name == name.as_bytes())
    }

    /// A field's value: a one-line value unquoted, a block scalar's body lines with their
    /// indent removed.
    #[must_use]
    pub fn value(&self, at: usize) -> Vec<u8> {
        let Some(field) = self.fields.get(at) else {
            return Vec::new();
        };
        let first = field.lines.first().map_or(&b""[..], Vec::as_slice);
        let prefix = if self.head && at == 0 { 4 } else { self.indent };
        let rest = first.get(prefix.min(first.len())..).unwrap_or_default();
        // a bare head is the value whole, never a field line, even when its statement holds a
        // colon (the edit engine's unit_value reads it so)
        if self.head && at == 0 && self.bare {
            return unquote(rest).to_vec();
        }
        let Some(colon) = rest.iter().position(|&b| b == b':') else {
            return unquote(rest).to_vec();
        };
        let value = &rest[colon + 1..];
        if value.first() == Some(&b':') {
            let body_indent = if self.indent == 2 { 4 } else { 6 };
            let mut out = Vec::new();
            for (i, line) in field.lines.iter().enumerate().skip(1) {
                if i > 1 {
                    out.push(b'\n');
                }
                let cut = body_indent.min(line.len());
                out.extend_from_slice(&line[cut..]);
            }
            return out;
        }
        let value = value
            .iter()
            .skip_while(|&&b| b == b' ')
            .copied()
            .collect::<Vec<u8>>();
        unquote(&value).to_vec()
    }

    /// The unit's text as read, its fields' lines joined by newlines.
    #[must_use]
    pub fn text(&self) -> Vec<u8> {
        let mut out = self.pre.clone();
        for field in &self.fields {
            out.extend(field.lines.iter().cloned());
        }
        let mut joined = Vec::new();
        for (i, line) in out.iter().enumerate() {
            if i > 0 {
                joined.push(b'\n');
            }
            joined.extend_from_slice(line);
        }
        joined
    }
}

/// A line's fields as awk's default field splitting reads them: runs of spaces and tabs,
/// leading and trailing ones dropped.
#[must_use]
pub fn fields(line: &[u8]) -> Vec<&[u8]> {
    line.split(|&b| b == b' ' || b == b'\t')
        .filter(|f| !f.is_empty())
        .collect()
}

/// A blank line as awk's `[[:space:]]*` reads it in the C locale.
#[must_use]
pub fn is_blank(line: &[u8]) -> bool {
    line.iter()
        .all(|&b| matches!(b, b' ' | b'\t' | 0x0b | 0x0c | b'\r'))
}

/// A structural blank line as the edit engine's `blank()` reads it: spaces and tabs only, so
/// a block's or entry's tail trims the same lines the shell engine trimmed.
#[must_use]
pub fn is_structural_blank(line: &[u8]) -> bool {
    line.iter().all(|&b| matches!(b, b' ' | b'\t'))
}

/// The leading spaces of a line.
#[must_use]
pub fn indent(line: &[u8]) -> usize {
    line.iter().take_while(|&&b| b == b' ').count()
}

/// The field a line opens at an indent: `name:` or `name ::`, its name lower-case.
#[must_use]
pub fn field_name(line: &[u8], indent: usize) -> Option<Vec<u8>> {
    if indent > line.len() || !line[..indent].iter().all(|&b| b == b' ') {
        return None;
    }
    let rest = &line[indent..];
    let mut n = 0;
    while n < rest.len()
        && (rest[n].is_ascii_lowercase() || rest[n] == b'_' || (n > 0 && rest[n].is_ascii_digit()))
    {
        n += 1;
    }
    if n == 0 || !(rest[0].is_ascii_lowercase() || rest[0] == b'_') {
        return None;
    }
    let mut k = n;
    while k < rest.len() && rest[k] == b' ' {
        k += 1;
    }
    if rest.get(k) != Some(&b':') {
        return None;
    }
    Some(rest[..n].to_vec())
}

/// The key rule every repo, slug, and key segment obeys: a letter or digit, then letters,
/// digits, dot, underscore, dash.
#[must_use]
pub fn key_valid(key: &[u8]) -> bool {
    let Some(&first) = key.first() else {
        return false;
    };
    if !first.is_ascii_alphanumeric() {
        return false;
    }
    key.iter()
        .all(|&b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
}

/// A value's quotes removed when it is a whole quoted string.
#[must_use]
pub fn unquote(value: &[u8]) -> &[u8] {
    if value.len() >= 2 && value.first() == Some(&b'"') && value.last() == Some(&b'"') {
        &value[1..value.len() - 1]
    } else {
        value
    }
}

/// The address form of a key: an ASCII byte outside letters, digits, and `- _ . / : , + @`
/// written `%XX` in uppercase hex; every other byte kept.
#[must_use]
pub fn key_enc(key: &[u8]) -> Vec<u8> {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    let keep = |b: u8| {
        b.is_ascii_alphanumeric()
            || matches!(b, b'-' | b'_' | b'.' | b'/' | b':' | b',' | b'+' | b'@')
    };
    let mut out = Vec::with_capacity(key.len());
    for &b in key {
        if b < 128 && !keep(b) {
            out.push(b'%');
            out.push(HEX[(b >> 4) as usize]);
            out.push(HEX[(b & 0x0f) as usize]);
        } else {
            out.push(b);
        }
    }
    out
}

/// How a block's entries are addressed: by id, a natural field, a `f1+f2` composite, or none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeySpec {
    /// No key: entries are addressed by `#N` only.
    None,
    /// The entry's id field.
    Id,
    /// A natural key from one field.
    Field(Vec<u8>),
    /// A composite key from two fields, joined by `>` (from+to) or `:` (direction+key).
    Pair(Vec<u8>, Vec<u8>),
}

impl KeySpec {
    /// Read the schema's `key=` value.
    #[must_use]
    pub fn parse(spec: &[u8]) -> Self {
        if spec.is_empty() || spec == b"none" {
            return Self::None;
        }
        if spec == b"id" {
            return Self::Id;
        }
        if let Some(at) = spec.iter().position(|&b| b == b'+') {
            return Self::Pair(spec[..at].to_vec(), spec[at + 1..].to_vec());
        }
        Self::Field(spec.to_vec())
    }

    /// The key an entry answers to, from its loaded unit.
    #[must_use]
    pub fn value(&self, unit: &Unit) -> Vec<u8> {
        match self {
            Self::None => Vec::new(),
            Self::Id => unit.find("id").map_or_else(Vec::new, |at| unit.value(at)),
            Self::Field(name) => field_value(unit, name),
            Self::Pair(a, b) => {
                let sep = if a == b"from" { b'>' } else { b':' };
                let mut out = field_value(unit, a);
                out.push(sep);
                out.extend(field_value(unit, b));
                out
            }
        }
    }
}

fn field_value(unit: &Unit, name: &[u8]) -> Vec<u8> {
    unit.fields
        .iter()
        .position(|f| f.name == name)
        .map_or_else(Vec::new, |at| unit.value(at))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DOC: &[u8] = b"@doc capability order-flow\n  repo: demo\n  description: \"x\"\n\n@contract\n  - rule: \"A\"\n    evidence: \"sym\"\n  - rule: \"B\"\n    id: order-flow-r1\n    evidence: \"sym2\"\n\n@pitfalls\n  - id: order-flow-p1\n    summary: \"s\"\n    class: bug\n";

    #[test]
    fn a_doc_opens_as_its_byte_lines() {
        assert_eq!(Doc::open(b"").lines.len(), 0);
        assert_eq!(Doc::open(b"a").lines, vec![b"a".to_vec()]);
        assert_eq!(Doc::open(b"a\n").lines, vec![b"a".to_vec()]);
        assert_eq!(Doc::open(b"a\n\n").lines, vec![b"a".to_vec(), Vec::new()]);
        assert_eq!(Doc::open(b"\n").lines, vec![Vec::new()]);
    }

    #[test]
    fn blocks_entries_and_fields_read_the_doc() {
        let doc = Doc::open(DOC);
        assert_eq!(doc.header().expect("header").kind, b"capability");
        let blocks = blocks(&doc);
        assert_eq!(blocks.len(), 3);
        assert_eq!(blocks[1].name, b"contract");
        assert_eq!(blocks[1].start, 4);
        assert_eq!(blocks[1].end, 9);
        let entries = entries(&doc, &blocks[1]);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].start, 5);
        assert_eq!(entries[0].end, 6);
        let unit = Unit::load(
            &doc,
            entries[0].start,
            entries[0].end,
            4,
            true,
            Some(b"rule"),
        );
        assert_eq!(unit.value(unit.find("rule").expect("rule")), b"A");
        assert_eq!(unit.value(unit.find("evidence").expect("evidence")), b"sym");
        let unit = Unit::load(
            &doc,
            entries[1].start,
            entries[1].end,
            4,
            true,
            Some(b"rule"),
        );
        assert_eq!(unit.value(unit.find("id").expect("id")), b"order-flow-r1");
    }

    #[test]
    fn field_names_follow_the_indent() {
        assert_eq!(field_name(b"  repo: x", 2).as_deref(), Some(&b"repo"[..]));
        assert_eq!(
            field_name(b"  detail ::", 2).as_deref(),
            Some(&b"detail"[..])
        );
        assert_eq!(field_name(b" repo: x", 2), None);
        assert_eq!(field_name(b"  Repo: x", 2), None);
        assert_eq!(field_name(b"  - id: x", 2), None);
    }

    #[test]
    fn keys_are_validated_unquoted_and_encoded() {
        assert!(key_valid(b"demo-orders"));
        assert!(key_valid(b"a.b_c-d"));
        assert!(!key_valid(b"-a"));
        assert!(!key_valid(b"a b"));
        assert_eq!(unquote(b"\"x\""), b"x");
        assert_eq!(unquote(b"\"x"), b"\"x");
        assert_eq!(key_enc(b"a b/c?d"), b"a%20b/c%3Fd");
        assert_eq!(key_enc("türkçe".as_bytes()), "türkçe".as_bytes());
    }

    #[test]
    fn key_specs_read_natural_and_composite_keys() {
        let doc =
            Doc::open(b"@doc structural x\n  repo: r\n\n@data_flow\n  - from: a\n    to: b\n");
        let block = &blocks(&doc)[1];
        let entry = &entries(&doc, block)[0];
        let unit = Unit::load(&doc, entry.start, entry.end, 4, true, Some(b"from"));
        assert_eq!(KeySpec::parse(b"from+to").value(&unit), b"a>b");
        assert_eq!(KeySpec::parse(b"direction+key").value(&unit), b":");
        assert_eq!(KeySpec::parse(b"none").value(&unit), b"");
    }
}
