//! The key rule's pieces: the namespace token and the key pattern grammar a data file
//! declares (the placeholders a key segment takes).

/// The suffix cap: a 200 byte key segment, the suffix, and the write temp's 7 bytes fit a
/// 255 byte file name.
pub const SUFFIX_CAP: usize = 48;

fn lower_or_digit(c: u8) -> bool {
    c.is_ascii_lowercase() || c.is_ascii_digit()
}

/// The namespace token, the module name rule: lowercase letters, digits, dot, underscore,
/// and dash, opening with a letter or a digit.
pub fn namespace_ok(s: &[u8]) -> bool {
    match s.first() {
        Some(&c) if lower_or_digit(c) => s.iter().all(|&c| lower_or_digit(c) || matches!(c, b'.' | b'_' | b'-')),
        _ => false,
    }
}

fn placeholder_name(s: &[u8]) -> bool {
    match s.first() {
        Some(c) if c.is_ascii_alphabetic() => s.iter().all(|&c| c.is_ascii_alphanumeric() || c == b'_'),
        _ => false,
    }
}

/// `<name>`: one key segment.
pub fn is_placeholder(seg: &[u8]) -> bool {
    seg.len() >= 3 && seg[0] == b'<' && seg[seg.len() - 1] == b'>' && placeholder_name(&seg[1..seg.len() - 1])
}

/// `<name...>`: the rest of a key, one or more segments.
pub fn is_multi_placeholder(seg: &[u8]) -> bool {
    seg.len() >= 6
        && seg[0] == b'<'
        && seg.ends_with(b"...>")
        && placeholder_name(&seg[1..seg.len() - 4])
}

/// A literal key segment of a document pattern: letters, digits, dot, underscore, dash.
fn literal_ok(seg: &[u8]) -> bool {
    !seg.is_empty() && seg.iter().all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-'))
}

fn pattern_ok(k: &[u8], literals: bool) -> bool {
    if k.is_empty() {
        return false;
    }
    let segs: Vec<&[u8]> = k.split(|&c| c == b'/').collect();
    let n = segs.len();
    segs.iter().enumerate().all(|(i, seg)| {
        (i + 1 == n && is_multi_placeholder(seg)) || is_placeholder(seg) || (literals && literal_ok(seg))
    })
}

/// A key pattern: a `<name>` placeholder per slash separated segment, the last optionally
/// `<name...>`.
pub fn key_pattern_ok(k: &[u8]) -> bool {
    pattern_ok(k, false)
}

/// A document or unsearched pattern: placeholders as a key pattern, or literal segments.
pub fn doc_pattern_ok(k: &[u8]) -> bool {
    pattern_ok(k, true)
}

/// A key pattern ending in a `<name...>` placeholder, read as the shell's `*'...>'`.
pub fn ends_multi(k: &[u8]) -> bool {
    k.ends_with(b"...>")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn namespace_token() {
        for ok in [&b"unit"[..], b"a", b"0x", b"docs-pro", b"a.b_c-d", b"9"] {
            assert!(namespace_ok(ok), "{:?}", String::from_utf8_lossy(ok));
        }
        for bad in [&b""[..], b"-a", b".a", b"_a", b"Unit", b"a b", b"a/b", b"a\n", b"caf\xc3\xa9"] {
            assert!(!namespace_ok(bad), "{:?}", String::from_utf8_lossy(bad));
        }
    }

    #[test]
    fn placeholders() {
        assert!(is_placeholder(b"<a>"));
        assert!(is_placeholder(b"<unit_1>"));
        assert!(!is_placeholder(b"<1a>"));
        assert!(!is_placeholder(b"<>"));
        assert!(!is_placeholder(b"<a-b>"));
        assert!(!is_placeholder(b"<a...>"));
        assert!(is_multi_placeholder(b"<rest...>"));
        assert!(!is_multi_placeholder(b"<...>"));
        assert!(!is_multi_placeholder(b"<a..>"));
    }

    #[test]
    fn key_patterns() {
        assert!(key_pattern_ok(b"<unit>/<file>"));
        assert!(key_pattern_ok(b"<path...>"));
        assert!(key_pattern_ok(b"<a>/<rest...>"));
        assert!(!key_pattern_ok(b""));
        assert!(!key_pattern_ok(b"<rest...>/<a>"));
        assert!(!key_pattern_ok(b"<a>/"));
        assert!(!key_pattern_ok(b"/<a>"));
        assert!(!key_pattern_ok(b"state/<a>"));
        assert!(doc_pattern_ok(b"<unit>/state.md"));
        assert!(doc_pattern_ok(b"<unit>/lanes/<lane>/<rest...>"));
        assert!(!doc_pattern_ok(b"<unit>/st ate"));
        assert!(!doc_pattern_ok(b"<unit>//x"));
        assert!(ends_multi(b"<a>/<b...>"));
        assert!(!ends_multi(b"<a>/<b>"));
    }
}
