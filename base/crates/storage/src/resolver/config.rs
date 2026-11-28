//! The configured driver's name read from the drawer's configuration in config-lib's file
//! grammar (cfg_get_file), never by sourcing config-lib: the workspace configuration, then the
//! legacy storage configuration, each by storage.driver then the legacy session.storage.driver,
//! the first non empty value winning.

use crate::sys::{is_file, path_of, q, readable};

const BLANK: &[u8] = b" \t";

fn trim_start(s: &[u8]) -> &[u8] {
    let i = s.iter().position(|c| !BLANK.contains(c)).unwrap_or(s.len());
    &s[i..]
}

fn trim_end(s: &[u8]) -> &[u8] {
    let i = s.iter().rposition(|c| !BLANK.contains(c)).map_or(0, |i| i + 1);
    &s[..i]
}

/// cfg_parse_val: one value, unquoted (cut at its first #, right trimmed) or quoted (a double
/// quoted value takes \" and \\ escapes; only blanks or a comment may follow the closing
/// quote); none when a quote is malformed.
fn parse_val(rv: &[u8]) -> Option<Vec<u8>> {
    let rv = trim_start(rv);
    let Some(&q0) = rv.first() else { return Some(Vec::new()) };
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

/// cfg_get_file <file> <key>: the first non empty value of the exact key; none when the file
/// is absent, unreadable, holds a NUL byte, is not UTF-8, the key is absent or empty, or a
/// line of the key holds a malformed quoted value.
pub fn cfg_get_file(file: &[u8], key: &[u8]) -> Option<Vec<u8>> {
    if !is_file(file) || !readable(file) {
        return None;
    }
    let content = std::fs::read(path_of(file)).ok()?;
    if content.contains(&0) || std::str::from_utf8(&content).is_err() {
        return None;
    }
    for raw in content.split(|&c| c == b'\n') {
        let line = raw.strip_suffix(b"\r").unwrap_or(raw);
        let lead = trim_start(line);
        if lead.is_empty() || lead[0] == b'#' {
            continue;
        }
        let Some(sep) = line.iter().position(|&c| c == b':' || c == b'=') else { continue };
        if trim_end(trim_start(&line[..sep])) != key {
            continue;
        }
        let v = parse_val(&line[sep + 1..])?;
        if !v.is_empty() {
            return Some(v);
        }
    }
    None
}

/// read_conf_driver: storage.driver, then session.storage.driver, from the drawer's config,
/// then from its storage.conf.
pub fn read_conf_driver(ctx: &[u8]) -> Option<Vec<u8>> {
    for name in [&b"/config"[..], b"/storage.conf"] {
        let file = q(&[ctx, name]);
        if !is_file(&file) {
            continue;
        }
        for key in [&b"storage.driver"[..], b"session.storage.driver"] {
            if let Some(v) = cfg_get_file(&file, key) {
                return Some(v);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::parse_val;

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
    }
}
