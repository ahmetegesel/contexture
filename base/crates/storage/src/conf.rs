//! The workspace configuration's file grammar, the one reader the resolver and the engine's
//! configuration owner share: a carriage return before a line's end read away, blank and
//! comment lines skipped, the key before the first colon or equals sign, a value unquoted (cut
//! at its first #, right trimmed) or quoted, and the first non empty value of a key winning.

use crate::sys::{is_file, path_of, q, readable};

pub const READ: &[u8] =
    b"config: error: cannot read the workspace configuration (ERR_STORAGE_READ)";
pub const NUL: &[u8] =
    b"config: error: the workspace configuration contains a NUL byte (ERR_STORAGE_READ)";
pub const UTF8: &[u8] =
    b"config: error: the workspace configuration is not valid UTF-8 (ERR_STORAGE_READ)";

/// A line's leading blanks trimmed: the shared space and tab contract.
pub fn trim_start(s: &[u8]) -> &[u8] {
    let i = s
        .iter()
        .position(|c| !crate::text::is_blank_byte(*c))
        .unwrap_or(s.len());
    &s[i..]
}

/// A line's trailing blanks trimmed: the shared space and tab contract.
pub fn trim_end(s: &[u8]) -> &[u8] {
    let i = s
        .iter()
        .rposition(|c| !crate::text::is_blank_byte(*c))
        .map_or(0, |i| i + 1);
    &s[..i]
}

/// The configuration value's trim: a space and a tab, the shared blank contract.
pub fn trim(s: &[u8]) -> &[u8] {
    crate::text::trim_blank(s)
}

/// cfg_parse_val: one value, unquoted (cut at its first #, right trimmed) or quoted (a double
/// quoted value takes \" and \\ escapes; only blanks or a comment may follow the closing
/// quote); none when a quote is malformed.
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

/// awk's records of a text: split at newlines, a last record without one still read.
pub fn records(b: &[u8]) -> Vec<&[u8]> {
    let mut v: Vec<&[u8]> = b.split(|&c| c == b'\n').collect();
    if v.last().is_some_and(|l| l.is_empty()) {
        v.pop();
    }
    v
}

/// One line of the configuration as the grammar reads it.
pub enum Line<'a> {
    /// a blank or comment line
    Skip,
    /// a line holding no colon or equals sign
    Malformed,
    /// the key, trimmed, and the text after its separator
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
        Some(sep) => Line::Entry(trim(&l[..sep]), &l[sep + 1..]),
        None => Line::Malformed,
    }
}

/// The text a reader takes: none for no regular file, else its bytes, or the refusal line of an
/// unreadable file, a NUL byte, or bytes that are not UTF-8.
///
/// # Errors
///
/// `Some(Err(..))` carries the refusal line bytes: the file is unreadable, holds a NUL byte, or
/// is not UTF-8; `None` means there is no regular file to read.
pub fn text(file: &[u8]) -> Option<Result<Vec<u8>, &'static [u8]>> {
    if !is_file(file) {
        return None;
    }
    if !readable(file) {
        return Some(Err(READ));
    }
    let Ok(b) = std::fs::read(path_of(file)) else {
        return Some(Err(READ));
    };
    if b.contains(&0) {
        return Some(Err(NUL));
    }
    if std::str::from_utf8(&b).is_err() {
        return Some(Err(UTF8));
    }
    Some(Ok(b))
}

/// cfg_get_file `<file>` `<key>`: the first non empty value of the exact key, none when the file is
/// no regular file or holds no such value; the refusal line of an unreadable file, a NUL byte,
/// bytes that are not UTF-8, or a malformed quoted value on a line of the key.
///
/// # Errors
///
/// Returns the refusal line bytes when the file cannot be read as text or the key's quoted
/// value is malformed; absence answers `Ok(None)`.
pub fn get_file(file: &[u8], key: &[u8]) -> Result<Option<Vec<u8>>, Vec<u8>> {
    let content = match text(file) {
        None => return Ok(None),
        Some(Err(e)) => return Err(e.to_vec()),
        Some(Ok(c)) => c,
    };
    for (i, raw) in records(&content).into_iter().enumerate() {
        let Line::Entry(k, rest) = line(raw) else {
            continue;
        };
        if k != key {
            continue;
        }
        let Some(v) = parse_val(rest) else {
            let n = (i + 1).to_string();
            return Err(q(&[
                b"config: error: malformed quoted value for key '",
                k,
                b"' at line ",
                n.as_bytes(),
                b" (ERR_INVALID_ARGUMENT)",
            ]));
        };
        if !v.is_empty() {
            return Ok(Some(v));
        }
    }
    Ok(None)
}

/// cfg_effective_driver less its default: storage.driver, then session.storage.driver, from the
/// drawer's config, then from its legacy storage.conf, a file that cannot be read passed over.
pub fn driver(ctx: &[u8]) -> Option<Vec<u8>> {
    for name in [&b"/config"[..], b"/storage.conf"] {
        let file = q(&[ctx, name]);
        for key in [&b"storage.driver"[..], b"session.storage.driver"] {
            if let Ok(Some(v)) = get_file(&file, key) {
                return Some(v);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{line, parse_val, records, Line};

    fn v(s: &str) -> Option<String> {
        parse_val(s.as_bytes()).map(|v| String::from_utf8(v).unwrap())
    }

    #[test]
    fn values_as_config_lib_reads_them() {
        assert_eq!(v(" posix "), Some("posix".into()));
        assert_eq!(v("posix # a comment"), Some("posix".into()));
        assert_eq!(v("\t'four'   # quoted"), Some("four".into()));
        assert_eq!(v(r#""a \"b\" \\ c\d""#), Some(r#"a "b" \ c\d"#.into()));
        assert_eq!(v(r#""""#), Some(String::new()));
        assert_eq!(v(""), Some(String::new()));
        assert_eq!(v("a#b"), Some("a".into()));
        assert_eq!(v("'a' b"), None);
        assert_eq!(v("\"open"), None);
        assert_eq!(v(r#""ends \""#), None);
        assert_eq!(v("'x'#c"), Some("x".into()));
        assert_eq!(v("b\r"), Some("b\r".into()));
    }

    #[test]
    fn lines_and_records_as_awk_reads_them() {
        assert!(matches!(line(b"  # c\r"), Line::Skip));
        assert!(matches!(line(b" \t"), Line::Skip));
        assert!(matches!(line(b"\r"), Line::Skip));
        assert!(matches!(line(b"word"), Line::Malformed));
        assert!(matches!(line(b"\r\r"), Line::Malformed));
        let Line::Entry(k, r) = line(b" a.b = c:d\r") else {
            panic!()
        };
        assert_eq!((k, r), (&b"a.b"[..], &b" c:d"[..]));
        assert_eq!(records(b"a\nb"), vec![&b"a"[..], b"b"]);
        assert_eq!(records(b"a\n\n"), vec![&b"a"[..], b""]);
        assert!(records(b"").is_empty());
    }
}
