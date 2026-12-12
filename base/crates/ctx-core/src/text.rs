//! Bytes and JSON as the record's shell modules wrote them: the space classes and payload
//! escapes, the record's JSON.stringify string form, the block rules, and the base64 a batch
//! action carries. The core keeps its own copy of the half-dozen storage text rules it reads,
//! because its manifest carries no dependency at all: the same bytes as `storage::text`, and
//! the storage library's copy stays the one the storage layer itself reads.

/// C locale `[[:space:]]`.
pub fn space(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

/// Trim the C locale's space class from both ends.
pub fn trim(b: &[u8]) -> &[u8] {
    let s = b.iter().position(|&c| !space(c)).unwrap_or(b.len());
    let e = b.iter().rposition(|&c| !space(c)).map_or(s, |i| i + 1);
    &b[s..e]
}

/// Trim a space and a tab from both ends: the record's one-line field.
pub fn trimb(b: &[u8]) -> &[u8] {
    let s = b
        .iter()
        .position(|&c| c != b' ' && c != b'\t')
        .unwrap_or(b.len());
    let e = b
        .iter()
        .rposition(|&c| c != b' ' && c != b'\t')
        .map_or(s, |i| i + 1);
    &b[s..e]
}

/// The payload escape: a backslash, newline, tab and carriage return written as two bytes.
pub fn escape(s: &[u8]) -> Vec<u8> {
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

/// The payload escape read back; a lone trailing backslash drops, the record's wire reading.
pub fn unescape(s: &[u8]) -> Vec<u8> {
    let mut o = Vec::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        if s[i] == b'\\' {
            i += 1;
            match s.get(i) {
                Some(b'n') => o.push(b'\n'),
                Some(b't') => o.push(b'\t'),
                Some(b'r') => o.push(b'\r'),
                Some(&c) => o.push(c),
                None => {}
            }
        } else {
            o.push(s[i]);
        }
        i += 1;
    }
    o
}

/// The store payload escape read back, its contract: a lone trailing backslash stays, and an
/// escape it does not know keeps its backslash, as the storage library's own reading. The store
/// record grammar's shared home moves with the text rules task; until then the core reads a
/// declaration's handed values with this copy, the same bytes.
pub fn unescape_keep(s: &[u8]) -> Vec<u8> {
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

/// The JSON encoders' three modes, one flag per byte the shell forms spell differently.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JsonEscapes {
    /// 0x08 and 0x0c as the short `\b`, `\f` rather than `\u0008`, `\u000c`.
    pub short_controls: bool,
    /// 0x0d as the short `\r` rather than `\u000d`.
    pub short_carriage: bool,
}

/// `JSON.stringify`: 0x08 and 0x0c as `\b` and `\f`, 0x0d as `\r`.
pub const JSON_STRINGIFY: JsonEscapes = JsonEscapes {
    short_controls: true,
    short_carriage: true,
};

/// record.awk's jesc: 0x08 and 0x0c as `\u0008` and `\u000c`, 0x0d as `\r`.
pub const RECORD_AWK: JsonEscapes = JsonEscapes {
    short_controls: false,
    short_carriage: true,
};

/// A JSON string body without its quotes, in one of the shell encoders' modes.
pub fn jesc_body(s: &[u8], e: JsonEscapes) -> Vec<u8> {
    let mut o = Vec::with_capacity(s.len());
    for &c in s {
        match c {
            b'\\' => o.extend_from_slice(b"\\\\"),
            b'"' => o.extend_from_slice(b"\\\""),
            b'\n' => o.extend_from_slice(b"\\n"),
            b'\t' => o.extend_from_slice(b"\\t"),
            b'\r' => {
                if e.short_carriage {
                    o.extend_from_slice(b"\\r");
                } else {
                    o.extend_from_slice(b"\\u000d");
                }
            }
            8 if e.short_controls => o.extend_from_slice(b"\\b"),
            12 if e.short_controls => o.extend_from_slice(b"\\f"),
            c if (1..32).contains(&c) => o.extend_from_slice(format!("\\u{c:04x}").as_bytes()),
            c => o.push(c),
        }
    }
    o
}

/// The parts joined with no separator.
pub fn q_join(parts: &[&[u8]]) -> Vec<u8> {
    let mut o = Vec::new();
    for p in parts {
        o.extend_from_slice(p);
    }
    o
}

/// Whether every byte is a space or a tab.
pub fn is_blank(b: &[u8]) -> bool {
    b.iter().all(|&c| c == b' ' || c == b'\t')
}

/// The JSON string body of `s` in the JSON.stringify form the record used: \" and \\, the
/// short escapes (0x08 and 0x0c as `\b` and `\f`), \u00XX (lower case) for every other byte
/// below 0x20, every other byte raw. The shell's record.awk jesc spells 0x08 and 0x0c as
/// `\u0008` and `\u000c`; that byte is the store record view's, named at
/// `storage::text::RECORD_AWK` and kept, never merged silently.
pub fn jesc(s: &[u8]) -> Vec<u8> {
    jesc_body(s, JSON_STRINGIFY)
}

pub fn jstr(s: &[u8]) -> Vec<u8> {
    let mut o = vec![b'"'];
    o.extend_from_slice(&jesc(s));
    o.push(b'"');
    o
}

pub fn jstr_opt(s: Option<&[u8]>) -> Vec<u8> {
    match s {
        Some(v) => jstr(v),
        None => b"null".to_vec(),
    }
}

pub fn jbool(b: bool) -> &'static [u8] {
    if b {
        b"true"
    } else {
        b"false"
    }
}

/// nb(v): a block value without its trailing whitespace-only lines; a one-line value keeps its
/// blanks.
pub fn nb(v: &[u8]) -> Vec<u8> {
    if v.is_empty() {
        return Vec::new();
    }
    let t = v
        .iter()
        .rposition(|&c| !(c == b' ' || c == b'\t' || c == b'\n'))
        .map_or(0, |i| i + 1);
    if t == 0 {
        return Vec::new();
    }
    let rest = &v[t..];
    match rest.iter().position(|&c| c == b'\n') {
        Some(p) => v[..t + p].to_vec(),
        None => v.to_vec(),
    }
}

/// The standard base64 with its padding, as the store's batch payload carries a value.
pub fn b64(b: &[u8]) -> Vec<u8> {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut o = Vec::with_capacity(b.len().div_ceil(3) * 4);
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16
            | (*c.get(1).unwrap_or(&0) as u32) << 8
            | *c.get(2).unwrap_or(&0) as u32;
        o.push(T[(n >> 18) as usize & 63]);
        o.push(T[(n >> 12) as usize & 63]);
        o.push(if c.len() > 1 {
            T[(n >> 6) as usize & 63]
        } else {
            b'='
        });
        o.push(if c.len() > 2 {
            T[n as usize & 63]
        } else {
            b'='
        });
    }
    o
}

/// A line of an artifact: its bytes without the newline, and whether a legacy carriage return
/// stood before it.
#[derive(Clone, Debug)]
pub struct Line {
    pub body: Vec<u8>,
    pub cr: bool,
}

/// The lines a store value holds, read as the record's awk read them: split at newlines, a
/// last line without one still read, and `eofnl` whether the value ended with a newline.
pub fn lines_of(b: &[u8]) -> (Vec<Line>, bool) {
    let mut lines = Vec::new();
    if b.is_empty() {
        return (lines, true);
    }
    let mut start = 0;
    for i in 0..b.len() {
        if b[i] == b'\n' {
            push_line(&mut lines, &b[start..i]);
            start = i + 1;
        }
    }
    if start < b.len() {
        push_line(&mut lines, &b[start..]);
        return (lines, false);
    }
    (lines, true)
}

fn push_line(lines: &mut Vec<Line>, raw: &[u8]) {
    match raw.split_last() {
        Some((&b'\r', body)) => lines.push(Line {
            body: body.to_vec(),
            cr: true,
        }),
        _ => lines.push(Line {
            body: raw.to_vec(),
            cr: false,
        }),
    }
}

/// The stored bytes of lines `a..=b` (1-based), each newline terminated, the file's last line
/// only when the file ends with one.
pub fn text_of(lines: &[Line], eofnl: bool, a: usize, b: usize) -> Vec<u8> {
    let mut o = Vec::new();
    if a == 0 || b == 0 || a > b {
        return o;
    }
    for (i, l) in lines.iter().enumerate() {
        let n = i + 1;
        if n < a || n > b {
            continue;
        }
        o.extend_from_slice(&l.body);
        if l.cr {
            o.push(b'\r');
        }
        if n < lines.len() || eofnl {
            o.push(b'\n');
        }
    }
    o
}

/// The whole value's bytes.
pub fn value_of(lines: &[Line], eofnl: bool) -> Vec<u8> {
    let mut o = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        o.extend_from_slice(&l.body);
        if l.cr {
            o.push(b'\r');
        }
        if i + 1 < lines.len() || eofnl {
            o.push(b'\n');
        }
    }
    o
}

/// Split a rendered text at its newlines, a trailing newline ending it.
pub fn split_text(s: &[u8]) -> Vec<&[u8]> {
    let mut v: Vec<&[u8]> = s.split(|&c| c == b'\n').collect();
    if v.last().is_some_and(|l| l.is_empty()) {
        v.pop();
    }
    v
}

#[cfg(test)]
mod tests {
    use super::{b64, jesc, nb, unescape};

    #[test]
    fn json_and_payload_bytes() {
        assert_eq!(
            jesc(b"a\\b\"c\n\t\r\x01"),
            b"a\\\\b\\\"c\\n\\t\\r\\u0001".to_vec()
        );
        assert_eq!(unescape(b"a\\nb\\t\\\\c"), b"a\nb\t\\c".to_vec());
        assert_eq!(nb(b"abc  "), b"abc  ".to_vec());
        assert_eq!(nb(b"abc\n  \n"), b"abc".to_vec());
        assert_eq!(b64(b"hello"), b"aGVsbG8=".to_vec());
    }
}
