//! Bytes and JSON as the record's shell modules wrote them: the C locale's space class, the
//! trim and block rules, the one JSON string form, and the base64 a batch action carries.

/// The parts joined with no separator.
pub fn q_join(parts: &[&[u8]]) -> Vec<u8> {
    let mut o = Vec::new();
    for p in parts {
        o.extend_from_slice(p);
    }
    o
}

/// Text of the C locale's [[:space:]] class.
pub fn space(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

pub fn trim(b: &[u8]) -> &[u8] {
    let s = b.iter().position(|&c| !space(c)).unwrap_or(b.len());
    let e = b.iter().rposition(|&c| !space(c)).map_or(s, |i| i + 1);
    &b[s..e]
}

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

pub fn is_blank(b: &[u8]) -> bool {
    b.iter().all(|&c| c == b' ' || c == b'\t')
}

/// The JSON string body of `s` in the JSON.stringify form the record used: \" and \\, the
/// short escapes, \u00XX (lower case) for every other byte below 0x20, every other byte raw.
pub fn jesc(s: &[u8]) -> Vec<u8> {
    let mut o = Vec::with_capacity(s.len());
    for &c in s {
        match c {
            b'\\' => o.extend_from_slice(b"\\\\"),
            b'"' => o.extend_from_slice(b"\\\""),
            b'\n' => o.extend_from_slice(b"\\n"),
            b'\t' => o.extend_from_slice(b"\\t"),
            b'\r' => o.extend_from_slice(b"\\r"),
            8 => o.extend_from_slice(b"\\b"),
            12 => o.extend_from_slice(b"\\f"),
            c if c < 0x20 => o.extend_from_slice(format!("\\u{c:04x}").as_bytes()),
            c => o.push(c),
        }
    }
    o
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

/// The payload escape (backslash, newline, tab, carriage return).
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

/// The payload decode: \n, \t, \r, and any other escaped byte as itself; a lone trailing
/// backslash drops.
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
