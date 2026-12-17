//! The text rules the crates share, one definition per contract: the C locale's space classes
//! and the payload, line, JSON and driver escapes. A wire whose shell parser spells a byte
//! differently names the difference at the one mode here, never a second copy. The store
//! grammar reads the record's own escape from this module, and the record's wire reads the
//! JSON.stringify form below.

/// C locale `[[:space:]]`.
pub fn is_space(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
}

/// A blank byte: a space or a tab, the class the configuration grammar and the record's
/// one-line fields trim.
pub fn is_blank_byte(c: u8) -> bool {
    matches!(c, b' ' | b'\t')
}

/// Whether every byte is a space or a tab.
pub fn is_blank(b: &[u8]) -> bool {
    b.iter().all(|&c| c == b' ' || c == b'\t')
}

/// Trim the C locale's space class from both ends.
pub fn trim(b: &[u8]) -> &[u8] {
    let s = b.iter().position(|&c| !is_space(c)).unwrap_or(b.len());
    let e = b.iter().rposition(|&c| !is_space(c)).map_or(s, |i| i + 1);
    &b[s..e]
}

/// Trim a space and a tab from both ends: the configuration value, the rhythm line, and the
/// record's one-line field.
pub fn trim_blank(b: &[u8]) -> &[u8] {
    let s = b.iter().position(|&c| !is_blank_byte(c)).unwrap_or(b.len());
    let e = b
        .iter()
        .rposition(|&c| !is_blank_byte(c))
        .map_or(s, |i| i + 1);
    &b[s..e]
}

/// Trim a space, a tab, a carriage return and a newline from both ends: a line read from a
/// file that may still carry its line ending.
pub fn trim_line(b: &[u8]) -> &[u8] {
    let ws = |c: &u8| matches!(c, b' ' | b'\t' | b'\r' | b'\n');
    let s = b.iter().position(|c| !ws(c)).unwrap_or(b.len());
    let e = b.iter().rposition(|c| !ws(c)).map_or(s, |i| i + 1);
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

/// The payload escape read back with a lone trailing backslash kept: the store record
/// grammar's reading, whose shell reader pushed the byte it could not escape.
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

/// A stage note's escape: a backslash and a newline, so a path stays one line.
pub fn line_escape(s: &[u8]) -> Vec<u8> {
    let mut o = Vec::with_capacity(s.len());
    for &c in s {
        match c {
            b'\\' => o.extend_from_slice(b"\\\\"),
            b'\n' => o.extend_from_slice(b"\\n"),
            _ => o.push(c),
        }
    }
    o
}

/// A stage note's escape read back: `\n` is a newline, any other escaped byte itself.
pub fn line_unescape(s: &[u8]) -> Vec<u8> {
    let mut o = Vec::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        if s[i] == b'\\' && i + 1 < s.len() {
            i += 1;
            o.push(match s[i] {
                b'n' => b'\n',
                c => c,
            });
        } else {
            o.push(s[i]);
        }
        i += 1;
    }
    o
}

/// The two byte choices a JSON string body makes beside the shared quote, backslash, newline
/// and tab. The shell's encoders differ only here:
/// `JSON_STRINGIFY` writes 0x08 and 0x0c as `\b` and `\f` (and 0x0d as `\r`);
/// `RECORD_AWK` keeps the record.awk bytes `\u0008`, `\u000c`, and writes 0x0d as `\r`;
/// `GET_JSON` keeps `\u0008`, `\u000c`, `\u000d`, the get JSON's form. Every other byte agrees.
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

/// The get JSON's jesc: 0x08, 0x0c and 0x0d as their `\u00xx` forms.
pub const GET_JSON: JsonEscapes = JsonEscapes {
    short_controls: false,
    short_carriage: false,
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

/// A JSON string with its quotes.
pub fn jesc(s: &[u8], e: JsonEscapes) -> Vec<u8> {
    let mut o = Vec::with_capacity(s.len() + 2);
    o.push(b'"');
    o.extend_from_slice(&jesc_body(s, e));
    o.push(b'"');
    o
}

/// The driver protocol's JSON string body, the shell driver's `escape_json`: one trailing
/// newline is dropped (the last line ends it), a backslash, quote, CR, tab and LF go to two
/// bytes, and every other byte, controls included, stays raw. The three JSON modes above never
/// share it; this is the driver wire's one definition.
pub fn driver_esc(s: &[u8]) -> Vec<u8> {
    let body = s.strip_suffix(b"\n").unwrap_or(s);
    let mut o = Vec::with_capacity(body.len());
    for &c in body {
        match c {
            b'\\' => o.extend_from_slice(b"\\\\"),
            b'"' => o.extend_from_slice(b"\\\""),
            b'\r' => o.extend_from_slice(b"\\r"),
            b'\t' => o.extend_from_slice(b"\\t"),
            b'\n' => o.extend_from_slice(b"\\n"),
            c => o.push(c),
        }
    }
    o
}

/// The C locale's space class, the record model's spelling of [`is_space`].
pub fn space(c: u8) -> bool {
    is_space(c)
}

/// Trim a space and a tab from both ends, the record's one-line field spelling of
/// [`trim_blank`].
pub fn trimb(b: &[u8]) -> &[u8] {
    trim_blank(b)
}

/// The parts joined with no separator.
pub fn q_join(parts: &[&[u8]]) -> Vec<u8> {
    let mut o = Vec::new();
    for p in parts {
        o.extend_from_slice(p);
    }
    o
}

/// A JSON string in the JSON.stringify form the record used.
pub fn jstr(s: &[u8]) -> Vec<u8> {
    jesc(s, JSON_STRINGIFY)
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
    use super::{
        driver_esc, escape, jesc, line_escape, line_unescape, trim, trim_blank, trim_line,
        unescape, unescape_keep, GET_JSON, JSON_STRINGIFY, RECORD_AWK,
    };

    #[test]
    fn the_three_space_classes_keep_their_own_bytes() {
        assert_eq!(trim(b" \t\nx\r\x0b\x0cy "), b"x\r\x0b\x0cy".as_slice());
        assert_eq!(trim_blank(b" \tx\t "), b"x".as_slice());
        assert_eq!(trim_blank(b"\nx\n"), b"\nx\n".as_slice());
        assert_eq!(trim_line(b" \r\nx\t\r\n"), b"x".as_slice());
        assert_eq!(trim_line(b"\nx\n"), b"x".as_slice());
    }

    #[test]
    fn a_lone_trailing_backslash_reads_two_ways() {
        assert_eq!(unescape(b"a\\"), b"a".to_vec());
        assert_eq!(unescape_keep(b"a\\"), b"a\\".to_vec());
        assert_eq!(escape(b"a\\b\nc\td\re"), b"a\\\\b\\nc\\td\\re".to_vec());
        assert_eq!(unescape(b"a\\\\b\\nc\\td\\re"), b"a\\b\nc\td\re".to_vec());
    }

    #[test]
    fn a_stage_note_escapes_its_newline_alone() {
        assert_eq!(line_escape(b"a\\b\nc\td"), b"a\\\\b\\nc\td".to_vec());
        assert_eq!(line_unescape(b"a\\\\b\\nc\\td"), b"a\\b\nctd".to_vec());
    }

    #[test]
    fn the_json_modes_differ_only_on_the_named_bytes() {
        assert_eq!(
            jesc(b"a\\\"\n\t\r\x08\x0c\x01\x7f", JSON_STRINGIFY),
            b"\"a\\\\\\\"\\n\\t\\r\\b\\f\\u0001\x7f\"".to_vec()
        );
        assert_eq!(
            jesc(b"a\\\"\n\t\r\x08\x0c\x01\x7f", RECORD_AWK),
            b"\"a\\\\\\\"\\n\\t\\r\\u0008\\u000c\\u0001\x7f\"".to_vec()
        );
        assert_eq!(
            jesc(b"a\\\"\n\t\r\x08\x0c\x01\x7f", GET_JSON),
            b"\"a\\\\\\\"\\n\\t\\u000d\\u0008\\u000c\\u0001\x7f\"".to_vec()
        );
    }

    #[test]
    fn the_driver_json_body_drops_one_trailing_newline_and_keeps_controls_raw() {
        assert_eq!(
            driver_esc(b"a\\b\"c\rd\te\nf\n"),
            b"a\\\\b\\\"c\\rd\\te\\nf".to_vec()
        );
        assert_eq!(
            driver_esc(b"\x08\x0c\x01\x7f"),
            b"\x08\x0c\x01\x7f".to_vec()
        );
        assert_eq!(driver_esc(b"\n"), b"".to_vec());
        assert_eq!(driver_esc(b""), b"".to_vec());
    }
}
