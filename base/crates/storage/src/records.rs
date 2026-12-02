//! The store record grammar: a line field `name: "value"` in the payload escape, a list one
//! line per item, and a block field `name ::` with its body indented two spaces. The module
//! library's store-fields.awk reads a record this way before it checks a declaration against
//! it, and the store module's record.awk renders one.

/// A refused record: the 1 based line and the validator's message.
#[derive(Debug, PartialEq, Eq)]
pub struct Malformed {
    pub line: usize,
    pub message: Vec<u8>,
}

/// A field's shape in a stored record.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Line,
    Block,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    pub name: Vec<u8>,
    pub shape: Shape,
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
    match n.first() {
        Some(c) if c.is_ascii_lowercase() => n
            .iter()
            .all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_' || c == b'-'),
        _ => false,
    }
}

/// The store payload escape: a backslash, newline, tab, and carriage return are written as
/// two characters each.
pub fn esc(s: &[u8]) -> Vec<u8> {
    let mut o = Vec::with_capacity(s.len());
    for &c in s {
        match c {
            b'\\' => o.extend_from_slice(b"\\\\"),
            b'\n' => o.extend_from_slice(b"\\n"),
            b'\t' => o.extend_from_slice(b"\\t"),
            b'\r' => o.extend_from_slice(b"\\r"),
            c => o.push(c),
        }
    }
    o
}

/// The store payload escape read back.
pub fn unesc(s: &[u8]) -> Vec<u8> {
    let mut o = Vec::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        if s[i] == b'\\' && i + 1 < s.len() {
            match s[i + 1] {
                b'\\' => {
                    o.push(b'\\');
                    i += 2;
                    continue;
                }
                b'n' => {
                    o.push(b'\n');
                    i += 2;
                    continue;
                }
                b't' => {
                    o.push(b'\t');
                    i += 2;
                    continue;
                }
                b'r' => {
                    o.push(b'\r');
                    i += 2;
                    continue;
                }
                _ => {}
            }
        }
        o.push(s[i]);
        i += 1;
    }
    o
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
                return Err(Malformed {
                    line: n,
                    message: twice(name),
                });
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
                    return Err(Malformed {
                        line: n,
                        message: twice(name),
                    });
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

fn twice(name: &[u8]) -> Vec<u8> {
    let mut m = b"field '".to_vec();
    m.extend_from_slice(name);
    m.extend_from_slice(b"' appears twice");
    m
}

fn plain(n: usize) -> Malformed {
    Malformed {
        line: n,
        message: Vec::new(),
    }
}

/// The validator's malformed line message, its own prefix aside.
pub fn malformed_message(m: &Malformed) -> Vec<u8> {
    let at = format!("the record is malformed at line {}: ", m.line);
    let mut o = at.into_bytes();
    if m.message.is_empty() {
        o.truncate(o.len() - 2);
    } else {
        o.extend_from_slice(&m.message);
    }
    o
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

/// JSON string escaping, record.awk's jesc: the quote, the backslash, a newline, tab, and
/// carriage return as their short escapes and the other control bytes as \u00xx.
pub fn jesc(v: &[u8]) -> Vec<u8> {
    let mut o = Vec::with_capacity(v.len() + 2);
    o.push(b'"');
    for &c in v {
        match c {
            b'\\' => o.extend_from_slice(b"\\\\"),
            b'"' => o.extend_from_slice(b"\\\""),
            b'\n' => o.extend_from_slice(b"\\n"),
            b'\t' => o.extend_from_slice(b"\\t"),
            b'\r' => o.extend_from_slice(b"\\r"),
            c if (1..32).contains(&c) => o.extend_from_slice(format!("\\u{:04x}", c).as_bytes()),
            c => o.push(c),
        }
    }
    o.push(b'"');
    o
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
            parse(b"a ::\n  x\na ::\n  y\n").unwrap_err().message,
            b"field 'a' appears twice".to_vec()
        );
        assert_eq!(
            malformed_message(&plain(2)),
            b"the record is malformed at line 2".to_vec()
        );
    }

    #[test]
    fn a_record_of_crlf_lines_reads_as_its_lf_twin_and_writes_lf() {
        let lf = b"what ::\n  a\n  b\nstatus: \"OPEN\"\nf: \"x\"\n";
        let crlf = b"what ::\r\n  a\r\n  b\r\nstatus: \"OPEN\"\r\nf: \"x\"\r\n";
        let a = parse(lf).unwrap();
        let b = parse(crlf).unwrap();
        assert_eq!(a.emit(&[b"what".to_vec(), b"status".to_vec()]), lf.to_vec());
        assert_eq!(b.emit(&[b"what".to_vec(), b"status".to_vec()]), lf.to_vec());
        assert_eq!(b.value(b"what"), b"a\nb".to_vec());
        assert_eq!(b.value(b"f"), b"x".to_vec());
    }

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
