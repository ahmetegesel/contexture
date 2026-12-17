//! The configuration file's reader grammar over bytes: the records, one line's shape, and one
//! value's unquoting, as the workspace configuration's shared reader takes them. The rules are
//! pure data; the caller owns every refusal and every byte it prints.

use crate::text::{is_blank_byte, trim_blank};

/// The text's records: split at newlines, a last record without one still read.
pub fn records(b: &[u8]) -> Vec<&[u8]> {
    let mut v: Vec<&[u8]> = b.split(|&c| c == b'\n').collect();
    if v.last().is_some_and(|l| l.is_empty()) {
        v.pop();
    }
    v
}

/// A line's leading blanks trimmed.
pub fn trim_start(s: &[u8]) -> &[u8] {
    let i = s.iter().position(|c| !is_blank_byte(*c)).unwrap_or(s.len());
    &s[i..]
}

/// A line's trailing blanks trimmed.
pub fn trim_end(s: &[u8]) -> &[u8] {
    let i = s
        .iter()
        .rposition(|c| !is_blank_byte(*c))
        .map_or(0, |i| i + 1);
    &s[..i]
}

/// One configuration line as the grammar reads it.
pub enum Line<'a> {
    /// A blank or comment line.
    Skip,
    /// A line holding no colon or equals sign.
    Malformed,
    /// The key, trimmed, and the text after its separator.
    Entry(&'a [u8], &'a [u8]),
}

/// One configuration line split at its first colon or equals sign: the trimmed key and the
/// value text, or a malformed line's shape. A trailing carriage return is read away first.
pub fn line(raw: &[u8]) -> Line<'_> {
    let l = raw.strip_suffix(b"\r").unwrap_or(raw);
    let lead = trim_start(l);
    if lead.is_empty() || lead[0] == b'#' {
        return Line::Skip;
    }
    match l.iter().position(|&c| c == b':' || c == b'=') {
        Some(sep) => Line::Entry(trim_blank(&l[..sep]), &l[sep + 1..]),
        None => Line::Malformed,
    }
}

/// One configuration value, unquoted (cut at its first hash, right trimmed) or quoted (a double
/// quoted value takes its escaped quote and backslash; only blanks or a comment may follow the
/// closing quote); none when a quote is malformed.
pub fn parse_val(rv: &[u8]) -> Option<Vec<u8>> {
    let rv = trim_start(rv);
    let Some(&q0) = rv.first() else {
        return Some(Vec::new());
    };
    if q0 == b'"' || q0 == b'\'' {
        let mut out = Vec::new();
        let mut i = 1;
        while i < rv.len() {
            let c = rv[i];
            if q0 == b'"' && c == b'\\' && i + 1 < rv.len() && matches!(rv[i + 1], b'"' | b'\\') {
                out.push(rv[i + 1]);
                i += 2;
                continue;
            }
            if c == q0 {
                let rest = trim_start(&rv[i + 1..]);
                return (rest.is_empty() || rest[0] == b'#').then_some(out);
            }
            out.push(c);
            i += 1;
        }
        return None;
    }
    let cut = rv.iter().position(|&c| c == b'#').unwrap_or(rv.len());
    Some(trim_end(&rv[..cut]).to_vec())
}

/// The blank separated fields of a line, the install records' own split.
pub fn fields(line: &[u8]) -> Vec<&[u8]> {
    line.split(|&c| c == b' ' || c == b'\t')
        .filter(|t| !t.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{fields, line, parse_val, records, Line};

    #[test]
    fn reads_records_and_lines_as_the_shared_reader() {
        assert_eq!(records(b"a: 1\nb: 2\n"), vec![&b"a: 1"[..], b"b: 2"]);
        assert_eq!(records(b"a: 1\nb: 2"), vec![&b"a: 1"[..], b"b: 2"]);
        assert!(matches!(line(b"  # x"), Line::Skip));
        assert!(matches!(line(b""), Line::Skip));
        assert!(matches!(line(b"no separator"), Line::Malformed));
        match line(b" key = value\r") {
            Line::Entry(k, v) => {
                assert_eq!(k, b"key");
                assert_eq!(v, b" value");
            }
            _ => panic!("expected an entry"),
        }
        assert_eq!(fields(b" a\tb  c "), vec![&b"a"[..], b"b", b"c"]);
    }

    #[test]
    fn unquotes_values_as_the_shared_reader() {
        assert_eq!(parse_val(b" plain # cut"), Some(b"plain".to_vec()));
        assert_eq!(
            parse_val(b"\"a \\\"q\\\" b\" # c"),
            Some(b"a \"q\" b".to_vec())
        );
        assert_eq!(parse_val(b"'single'"), Some(b"single".to_vec()));
        assert_eq!(parse_val(b"\"open"), None);
        assert_eq!(parse_val(b"\"closed\" tail"), None);
        assert_eq!(parse_val(b""), Some(Vec::new()));
    }
}
