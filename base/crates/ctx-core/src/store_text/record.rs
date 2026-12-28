//! The store record grammar: a line field `name: "value"` in the payload escape, a list one
//! line per item, and a block field `name ::` with its body indented two spaces. The module
//! library's store-fields.awk reads a record this way before it checks a declaration against
//! it, and the store module's record.awk renders one. The rules live here; a malformed record
//! is a kind the renderer turns into today's sentence.

use super::error::{StoreTextError, StoreTextKind};
use crate::contract::ERR_INVALID_ARGUMENT;

/// A refused record is the shared grammar's carrier with its line set and its kind.
pub type Malformed = StoreTextError;

/// A field's shape in a stored record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Line,
    Block,
}

/// One field of a stored record: its name, its shape, the values a line field carries, and a
/// block field's body.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    /// The field's name, as the record's data file spells it.
    pub name: Vec<u8>,
    pub shape: Shape,
    /// The values a line field carries, in read order; empty on a block field.
    pub values: Vec<Vec<u8>>,
    pub body: Vec<u8>,
}

impl Field {
    pub fn line(name: &[u8], values: Vec<Vec<u8>>) -> Field {
        Field {
            name: name.to_vec(),
            shape: Shape::Line,
            values,
            body: Vec::new(),
        }
    }

    pub fn block(name: &[u8], body: Vec<u8>) -> Field {
        Field {
            name: name.to_vec(),
            shape: Shape::Block,
            values: Vec::new(),
            body,
        }
    }
}

/// A stored record's fields in encounter order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Record {
    pub fields: Vec<Field>,
}

fn name_ok(n: &[u8]) -> bool {
    if crate::record_write::mechanical::is_mechanical(n) {
        return true;
    }
    match n.first() {
        Some(c) if c.is_ascii_lowercase() => n
            .iter()
            .all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_' || c == b'-'),
        _ => false,
    }
}

/// The store payload escape, the shared payload contract `storage::text::escape`.
pub fn esc(s: &[u8]) -> Vec<u8> {
    crate::text::escape(s)
}

/// The store payload escape read back; unlike the record wire's reading, a lone trailing
/// backslash is kept, the store record grammar's own contract.
pub fn unesc(s: &[u8]) -> Vec<u8> {
    crate::text::unescape_keep(s)
}

/// The storage library's UTF-8 check (RFC 3629): no overlong form, no surrogate, nothing past
/// U+10FFFF.
pub fn utf8_ok(s: &[u8]) -> bool {
    let mut i = 0;
    while i < s.len() {
        let c = s[i];
        let n = match c {
            0x00..=0x7f => 1,
            0xc2..=0xdf => 2,
            0xe0..=0xef => 3,
            0xf0..=0xf4 => 4,
            _ => return false,
        };
        if i + n > s.len() {
            return false;
        }
        let cp = match n {
            1 => c as u32,
            2 => ((c as u32 & 0x1f) << 6) | (s[i + 1] as u32 & 0x3f),
            3 => {
                ((c as u32 & 0x0f) << 12)
                    | ((s[i + 1] as u32 & 0x3f) << 6)
                    | (s[i + 2] as u32 & 0x3f)
            }
            _ => {
                ((c as u32 & 0x07) << 18)
                    | ((s[i + 1] as u32 & 0x3f) << 12)
                    | ((s[i + 2] as u32 & 0x3f) << 6)
                    | (s[i + 3] as u32 & 0x3f)
            }
        };
        if n > 1 && (!(0x80..=0x10ffff).contains(&cp) || (0xd800..=0xdfff).contains(&cp)) {
            return false;
        }
        for k in 1..n {
            if s[i + k] & 0xc0 != 0x80 {
                return false;
            }
        }
        i += n;
    }
    true
}

fn block_header(line: &[u8]) -> Option<&[u8]> {
    let name = line.strip_suffix(b" ::")?;
    name_ok(name).then_some(name)
}

/// A record read as store-fields.awk's rec_parse reads it: a malformed line refuses with its
/// number, a field met twice under a different shape refuses.
///
/// # Errors
///
/// Returns the first malformed line as the storage carrier: its `line` set, its code
/// `ERR_INVALID_ARGUMENT`, and either no message or the duplicate-field text;
/// `malformed_message` renders the validator's full text.
pub fn parse(text: &[u8]) -> Result<Record, Malformed> {
    let mut rec = Record::default();
    let mut cur: Option<usize> = None;
    let mut body_lines: Vec<usize> = Vec::new();
    let mut lines = text.split(|&c| c == b'\n').peekable();
    if text.is_empty() {
        return Ok(rec);
    }
    if text.ends_with(b"\n") {
        lines.next_back();
    }
    for (i0, raw) in lines.enumerate() {
        let line = raw.strip_suffix(b"\r").unwrap_or(raw);
        let n = i0 + 1;
        if let Some(k) = cur {
            if line.starts_with(b"  ") {
                let f = &mut rec.fields[k];
                if body_lines[k] > 0 {
                    f.body.push(b'\n');
                }
                f.body.extend_from_slice(&line[2..]);
                body_lines[k] += 1;
                continue;
            }
        }
        cur = None;
        if let Some(name) = block_header(line) {
            if rec.fields.iter().any(|f| f.name == name) {
                return Err(StoreTextError::new(
                    ERR_INVALID_ARGUMENT,
                    StoreTextKind::RecordFieldTwice {
                        line: n,
                        field: name.to_vec(),
                    },
                )
                .at_line(n));
            }
            rec.fields.push(Field::block(name, Vec::new()));
            body_lines.push(0);
            cur = Some(rec.fields.len() - 1);
            continue;
        }
        let Some(p) = find(line, b": \"") else {
            return Err(plain(n));
        };
        if p == 0 || line.len() < p + 3 || line.last() != Some(&b'"') {
            return Err(plain(n));
        }
        let name = &line[..p];
        if !name_ok(name) {
            return Err(plain(n));
        }
        let value = unesc(&line[p + 3..line.len() - 1]);
        match rec.fields.iter().position(|f| f.name == name) {
            Some(k) => {
                if rec.fields[k].shape != Shape::Line {
                    return Err(StoreTextError::new(
                        ERR_INVALID_ARGUMENT,
                        StoreTextKind::RecordFieldTwice {
                            line: n,
                            field: name.to_vec(),
                        },
                    )
                    .at_line(n));
                }
                rec.fields[k].values.push(value);
            }
            None => {
                rec.fields.push(Field::line(name, vec![value]));
                body_lines.push(0);
            }
        }
    }
    Ok(rec)
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

fn plain(n: usize) -> Malformed {
    StoreTextError::new(
        ERR_INVALID_ARGUMENT,
        StoreTextKind::RecordMalformed { line: n },
    )
    .at_line(n)
}

impl Record {
    pub fn field(&self, name: &[u8]) -> Option<&Field> {
        self.fields.iter().find(|f| f.name == name)
    }

    pub fn field_mut(&mut self, name: &[u8]) -> Option<&mut Field> {
        self.fields.iter_mut().find(|f| f.name == name)
    }

    pub fn remove(&mut self, name: &[u8]) {
        self.fields.retain(|f| f.name != name);
    }

    pub fn value(&self, name: &[u8]) -> Vec<u8> {
        match self.field(name) {
            Some(f) if f.shape == Shape::Block => f.body.clone(),
            Some(f) => f.values.first().cloned().unwrap_or_default(),
            None => Vec::new(),
        }
    }

    pub fn values(&self, name: &[u8]) -> Vec<Vec<u8>> {
        self.field(name)
            .map(|f| f.values.clone())
            .unwrap_or_default()
    }

    /// The record emitted with the declared fields first in declaration order, then every
    /// field the declaration does not name in encounter order: store-fields.awk's emit.
    pub fn emit(&self, order: &[Vec<u8>]) -> Vec<u8> {
        let mut out = Vec::new();
        for name in order {
            if let Some(f) = self.field(name) {
                put_field(&mut out, f);
            }
        }
        for f in &self.fields {
            if !order.iter().any(|n| n == &f.name) {
                put_field(&mut out, f);
            }
        }
        out
    }

    /// The record emitted in the shared stored order: the declaration's fields in their order,
    /// then the built-in `ref` lines, then the four mechanical fields in their fixed order. When
    /// the declaration itself declares a `ref` field, its first `ref` value is the declared field
    /// and is emitted at the field's own declaration position, and the later `ref` values are
    /// the built-in reference lines emitted after every declared field.
    pub fn emit_stored(&self, declared: &[Vec<u8>], ref_declared: bool) -> Vec<u8> {
        if !ref_declared {
            let mut order = declared.to_vec();
            if !order.iter().any(|n| n == b"ref") {
                order.push(b"ref".to_vec());
            }
            for name in crate::record_write::mechanical::MECHANICAL {
                if !order.iter().any(|n| n == name) {
                    order.push(name.to_vec());
                }
            }
            return self.emit(&order);
        }
        let mut out = Vec::new();
        for name in declared {
            let Some(f) = self.field(name) else {
                continue;
            };
            if name == b"ref" && f.shape == Shape::Line {
                if let Some(v) = f.values.first() {
                    out.extend_from_slice(b"ref: \"");
                    out.extend_from_slice(&esc(v));
                    out.extend_from_slice(b"\"\n");
                }
            } else {
                put_field(&mut out, f);
            }
        }
        if let Some(f) = self.field(b"ref") {
            if f.shape == Shape::Line {
                for v in f.values.iter().skip(1) {
                    out.extend_from_slice(b"ref: \"");
                    out.extend_from_slice(&esc(v));
                    out.extend_from_slice(b"\"\n");
                }
            }
        }
        for name in crate::record_write::mechanical::MECHANICAL {
            if let Some(f) = self.field(name) {
                put_field(&mut out, f);
            }
        }
        for f in &self.fields {
            if declared.iter().any(|n| n == &f.name)
                || f.name == b"ref"
                || crate::record_write::mechanical::MECHANICAL.contains(&f.name.as_slice())
            {
                continue;
            }
            put_field(&mut out, f);
        }
        out
    }

    /// The record as one JSON object: named fields always lists, a repeated field a list,
    /// every other field a string; a block field its body. record.awk's REC_MODE=json.
    pub fn json(&self, lists: &[Vec<u8>]) -> Vec<u8> {
        let mut out = b"{".to_vec();
        for (i, f) in self.fields.iter().enumerate() {
            if i > 0 {
                out.push(b',');
            }
            out.extend_from_slice(&jesc(&f.name));
            out.push(b':');
            match f.shape {
                Shape::Block => out.extend_from_slice(&jesc(&f.body)),
                Shape::Line if lists.iter().any(|n| n == &f.name) || f.values.len() > 1 => {
                    out.push(b'[');
                    for (j, v) in f.values.iter().enumerate() {
                        if j > 0 {
                            out.push(b',');
                        }
                        out.extend_from_slice(&jesc(v));
                    }
                    out.push(b']');
                }
                Shape::Line => {
                    out.extend_from_slice(&jesc(f.values.first().unwrap_or(&Vec::new())))
                }
            }
        }
        out.push(b'}');
        out
    }

    /// One text line: the id, then each line field and its values, block fields left out.
    pub fn text(&self, id: &[u8]) -> Vec<u8> {
        let mut out = id.to_vec();
        for f in &self.fields {
            if f.shape == Shape::Block {
                continue;
            }
            out.extend_from_slice(b" | ");
            out.extend_from_slice(&f.name);
            out.extend_from_slice(b": ");
            for (i, v) in f.values.iter().enumerate() {
                if i > 0 {
                    out.extend_from_slice(b", ");
                }
                out.extend_from_slice(v);
            }
        }
        out.push(b'\n');
        out
    }

    /// Every filter line `<field> TAB <escaped value>` names a line field holding that value.
    pub fn matches(&self, filters: &[(Vec<u8>, Vec<u8>)]) -> bool {
        filters.iter().all(|(name, want)| {
            self.field(name)
                .is_some_and(|f| f.shape == Shape::Line && f.values.iter().any(|v| v == want))
        })
    }
}

fn put_field(out: &mut Vec<u8>, f: &Field) {
    if f.shape == Shape::Block {
        out.extend_from_slice(&f.name);
        out.extend_from_slice(b" ::\n");
        if f.body.is_empty() {
            return;
        }
        for line in f.body.split(|&c| c == b'\n') {
            out.extend_from_slice(b"  ");
            out.extend_from_slice(line);
            out.push(b'\n');
        }
        return;
    }
    for v in &f.values {
        out.extend_from_slice(&f.name);
        out.extend_from_slice(b": \"");
        out.extend_from_slice(&esc(v));
        out.extend_from_slice(b"\"\n");
    }
}

/// JSON string escaping in record.awk's jesc mode: 0x08 and 0x0c as `\u0008` and `\u000c`
/// (JSON.stringify's `\b` and `\f` are the record artifact view's forms, never this wire's),
/// 0x0d as `\r`, the rest the shared body.
pub fn jesc(v: &[u8]) -> Vec<u8> {
    crate::text::jesc(v, crate::text::RECORD_AWK)
}

/// RFC 4648 base64 with padding, the batch wire's value form.
pub fn b64(v: &[u8]) -> Vec<u8> {
    const C: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut o = Vec::with_capacity(v.len().div_ceil(3) * 4);
    for chunk in v.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        o.push(C[(b[0] >> 2) as usize]);
        o.push(C[(((b[0] & 0x03) << 4) | (b[1] >> 4)) as usize]);
        o.push(if chunk.len() > 1 {
            C[(((b[1] & 0x0f) << 2) | (b[2] >> 6)) as usize]
        } else {
            b'='
        });
        o.push(if chunk.len() > 2 {
            C[(b[2] & 0x3f) as usize]
        } else {
            b'='
        });
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_record_reads_and_writes_back_its_escape() {
        let rec =
            parse(b"what ::\n  a\n  \n  b\nstatus: \"OPEN\"\ntags: \"a\"\ntags: \"b\\\\c\\n\"\n")
                .unwrap();
        assert_eq!(rec.value(b"what"), b"a\n\nb".to_vec());
        assert_eq!(rec.values(b"tags"), vec![b"a".to_vec(), b"b\\c\n".to_vec()]);
        let out = rec.emit(&[b"status".to_vec(), b"what".to_vec()]);
        assert_eq!(
            out,
            b"status: \"OPEN\"\nwhat ::\n  a\n  \n  b\ntags: \"a\"\ntags: \"b\\\\c\\n\"\n"
        );
    }

    #[test]
    fn a_malformed_record_names_its_line() {
        for (text, line) in [
            (b"loose\n".as_slice(), 1usize),
            (b"a: \"x\"\nloose\n", 2),
            (b"a ::\n  x\na: \"y\"\n", 3),
        ] {
            let e = parse(text).unwrap_err();
            assert_eq!(e.line, line);
        }
        assert_eq!(
            parse(b"a ::\n  x\na ::\n  y\n").unwrap_err().kind,
            StoreTextKind::RecordFieldTwice {
                line: 3,
                field: b"a".to_vec()
            }
        );
        assert_eq!(
            parse(b"loose\n").unwrap_err().kind,
            StoreTextKind::RecordMalformed { line: 1 }
        );
    }

    // the CRLF record rule is asserted through the shipped door by
    // tests/unit-verbs/messages' B5-F2 (a CRLF entry reads with LF-only fields and writes LF);
    // this crate keeps the parse and emit edges below.

    #[test]
    fn a_block_body_keeps_a_leading_blank_line_and_an_empty_one_writes_none() {
        let rec = parse(b"a ::\n  \n  x\n").unwrap();
        assert_eq!(rec.value(b"a"), b"\nx".to_vec());
        assert_eq!(rec.emit(&[]), b"a ::\n  \n  x\n");
        let empty = parse(b"a ::\n").unwrap();
        assert_eq!(empty.value(b"a"), Vec::new());
        assert_eq!(empty.emit(&[]), b"a ::\n");
    }

    #[test]
    fn json_and_text_follow_the_store_views() {
        let rec = parse(b"what ::\n  hi\nstatus: \"OPEN\"\ntags: \"a\"\ntags: \"b\"\n").unwrap();
        assert_eq!(
            rec.json(&[b"tags".to_vec()]),
            b"{\"what\":\"hi\",\"status\":\"OPEN\",\"tags\":[\"a\",\"b\"]}".to_vec()
        );
        assert_eq!(
            rec.text(b"one"),
            b"one | status: OPEN | tags: a, b\n".to_vec()
        );
        assert!(rec.matches(&[(b"status".to_vec(), b"OPEN".to_vec())]));
        assert!(!rec.matches(&[(b"status".to_vec(), b"open".to_vec())]));
    }
}
