//! The key rule and the key pattern grammar: the namespace token, the key pattern a data file
//! declares, the document rule patterns, and the key, prefix, and pattern checks.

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
        Some(&c) if lower_or_digit(c) => s
            .iter()
            .all(|&c| lower_or_digit(c) || matches!(c, b'.' | b'_' | b'-')),
        _ => false,
    }
}

fn placeholder_name(s: &[u8]) -> bool {
    match s.first() {
        Some(c) if c.is_ascii_alphabetic() => {
            s.iter().all(|&c| c.is_ascii_alphanumeric() || c == b'_')
        }
        _ => false,
    }
}

/// `<name>`: one key segment.
pub fn is_placeholder(seg: &[u8]) -> bool {
    seg.len() >= 3
        && seg[0] == b'<'
        && seg[seg.len() - 1] == b'>'
        && placeholder_name(&seg[1..seg.len() - 1])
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
    !seg.is_empty()
        && seg
            .iter()
            .all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-'))
}

fn pattern_ok(k: &[u8], literals: bool) -> bool {
    if k.is_empty() {
        return false;
    }
    let segs: Vec<&[u8]> = k.split(|&c| c == b'/').collect();
    let n = segs.len();
    segs.iter().enumerate().all(|(i, seg)| {
        (i + 1 == n && is_multi_placeholder(seg))
            || is_placeholder(seg)
            || (literals && literal_ok(seg))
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

/// awk's split(s, p, "/"): no piece for an empty string, else every piece between slashes.
pub fn segments(s: &[u8]) -> Vec<&[u8]> {
    if s.is_empty() {
        return Vec::new();
    }
    s.split(|&c| c == b'/').collect()
}

/// One key segment: a letter or a digit, then letters, digits, dot, underscore, and dash, at
/// most 200 bytes.
pub fn seg_ok(s: &[u8]) -> bool {
    s.len() <= 200
        && match s.first() {
            Some(c) if c.is_ascii_alphanumeric() => s
                .iter()
                .all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-')),
            _ => false,
        }
}

/// The segment ends with the namespace's suffix (an empty suffix ends nothing).
pub fn ends_with_suffix(s: &[u8], sfx: &[u8]) -> bool {
    !sfx.is_empty() && s.ends_with(sfx)
}

/// The key pattern's last segment is a `<name...>` placeholder.
pub fn multi(pat: &[u8]) -> bool {
    segments(pat)
        .last()
        .is_some_and(|s| is_multi_placeholder(s))
}

/// A key against a key or document pattern, both split at their slashes: a `<name>`
/// placeholder takes one non empty segment, a final `<name...>` one or more, a literal segment
/// (a document pattern's) only itself; no pattern admits nothing.
pub fn admits<P: AsRef<[u8]>, K: AsRef<[u8]>>(p: &[P], k: &[K]) -> bool {
    let (m, n) = (p.len(), k.len());
    let Some(last) = p.last() else { return false };
    let multi = is_multi_placeholder(last.as_ref());
    if (multi && n < m) || (!multi && n != m) {
        return false;
    }
    let one = |p: &[u8], k: &[u8]| {
        if is_placeholder(p) {
            !k.is_empty()
        } else {
            p == k
        }
    };
    (0..m - 1).all(|i| one(p[i].as_ref(), k[i].as_ref()))
        && if multi {
            k[m - 1..].iter().all(|s| !s.as_ref().is_empty())
        } else {
            one(last.as_ref(), k[m - 1].as_ref())
        }
}

/// admits over an unsplit pattern and key.
pub fn pattern_admits(pat: &[u8], key: &[u8]) -> bool {
    admits(&segments(pat), &segments(key))
}

/// The key pattern check over an unsplit pattern and key: the named key pattern entry.
pub fn key_pattern_admits(pattern: &[u8], key: &[u8]) -> bool {
    pattern_admits(pattern, key)
}

/// The facts of a namespace's key rule a caller checks a key against: the suffix and the key
/// pattern its data file declares.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct KeyFacts {
    pub suffix: Vec<u8>,
    pub pattern: Vec<u8>,
}

/// The refusal of one key against its namespace's key facts: malformed under the key rule, or
/// the key pattern that does not admit the key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyPatternRefusal {
    Malformed,
    Pattern { pattern: Vec<u8> },
}

/// One key against the key rule first, then its namespace's pattern.
///
/// # Errors
///
/// Returns `Malformed` when the key breaks the key rule (the suffix clause included), or
/// `Pattern` carrying the namespace's pattern when the pattern does not admit the key.
pub fn key_admits(facts: &KeyFacts, key: &[u8]) -> Result<(), KeyPatternRefusal> {
    if !key_ok(key, &facts.suffix, multi(&facts.pattern)) {
        return Err(KeyPatternRefusal::Malformed);
    }
    if !pattern_admits(&facts.pattern, key) {
        return Err(KeyPatternRefusal::Pattern {
            pattern: facts.pattern.clone(),
        });
    }
    Ok(())
}

/// Storage's own declaration area at the top of every module namespace.
pub const RESERVED_DECL: &[u8] = b"_decl";
/// Storage's own trace area at the top of every module namespace.
pub const RESERVED_TRACE: &[u8] = b"_trace";

/// Storage's reserved areas, known to the front door and the driver.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReservedArea {
    Decl,
    Trace,
}

/// The reserved area a key belongs to when its first segment is `_decl` or `_trace`: the bare
/// area words classify as their area too, and admission still requires a path under it through
/// [`reserved_key_ok`]; `None` for every module key.
pub fn reserved_area(key: &[u8]) -> Option<ReservedArea> {
    if key == RESERVED_DECL || key.starts_with(b"_decl/") {
        return Some(ReservedArea::Decl);
    }
    if key == RESERVED_TRACE || key.starts_with(b"_trace/") {
        return Some(ReservedArea::Trace);
    }
    None
}

/// A decimal version segment: digits only, at least one, and at least 1.
fn version_segment(s: &[u8]) -> bool {
    !s.is_empty()
        && s.iter().all(u8::is_ascii_digit)
        && std::str::from_utf8(s)
            .ok()
            .and_then(|t| t.parse::<u64>().ok())
            .is_some_and(|n| n >= 1)
}

/// The shape of a declaration trace key `_trace/_decl/<declaration path segments>/<version or
/// removed>`: the trace area, then `_decl`, one or more declaration path segments that pass
/// [`seg_ok`], and a closing version or fixed `removed` segment.
fn declaration_trace_shape(p: &[&[u8]]) -> bool {
    p.len() >= 4
        && p[0] == RESERVED_TRACE
        && p[1] == RESERVED_DECL
        && p[2..p.len() - 1].iter().all(|s| seg_ok(s))
        && (p[p.len() - 1] == b"removed" || version_segment(p[p.len() - 1]))
}

/// The segments of a reserved key when its first segment is `_decl` or `_trace`, it has at least
/// two segments, the key fits the 512-byte cap, and every later segment passes [`seg_ok`]; a
/// declaration trace under `_trace/_decl/` must match [`declaration_trace_shape`], so `_decl`
/// appears only as the reserved trace's own second segment and never as an arbitrary segment.
fn reserved_segments(key: &[u8]) -> Option<Vec<&[u8]>> {
    if key.is_empty() || key.len() > 512 {
        return None;
    }
    let p: Vec<&[u8]> = key.split(|&c| c == b'/').collect();
    if p.len() < 2 || (p[0] != RESERVED_DECL && p[0] != RESERVED_TRACE) {
        return None;
    }
    if p[0] == RESERVED_TRACE && p[1] == RESERVED_DECL {
        return declaration_trace_shape(&p).then_some(p);
    }
    p[1..].iter().all(|s| seg_ok(s)).then_some(p)
}

/// Whether a reserved key is well formed: its first segment is `_decl` or `_trace`, it has at
/// least two segments, the key fits the 512-byte cap, and every later segment passes [`seg_ok`].
/// The reserved areas are admitted ahead of the module's pattern, and nothing else.
pub fn reserved_key_ok(key: &[u8]) -> bool {
    reserved_segments(key).is_some()
}

/// One key against the key rule for a caller that says whether its path admits the reserved
/// areas: the shared logic's record path passes `reserved = true` and may reach a valid key under
/// `_decl/` or `_trace/`, ahead of `seg_ok` and the namespace's pattern while keeping the 512-byte
/// cap and non-empty segments; every other caller passes `reserved = false` and keeps the strict
/// key rule and pattern unchanged, so no module can mint a leading underscore segment.
///
/// # Errors
///
/// As [`key_admits`]; a reserved key breaking its cap or holding an empty segment answers
/// `Malformed`.
pub fn key_admits_for(
    facts: &KeyFacts,
    key: &[u8],
    reserved: bool,
) -> Result<(), KeyPatternRefusal> {
    if reserved && reserved_area(key).is_some() {
        let multi = multi(&facts.pattern);
        let ok = reserved_segments(key).is_some_and(|p| {
            let n = p.len();
            p[..n - 1]
                .iter()
                .skip(1)
                .all(|seg| !(multi && ends_with_suffix(seg, &facts.suffix)))
        });
        return if ok {
            Ok(())
        } else {
            Err(KeyPatternRefusal::Malformed)
        };
    }
    key_admits(facts, key)
}

/// A key: one or more segments, at most 512 bytes; with multi no segment but the last ends
/// with the suffix, so no key's folder is another key's file.
pub fn key_ok(s: &[u8], sfx: &[u8], multi: bool) -> bool {
    if s.is_empty() || s.len() > 512 {
        return false;
    }
    let p = segments(s);
    let n = p.len();
    p.iter()
        .enumerate()
        .all(|(i, seg)| seg_ok(seg) && !(multi && i + 1 < n && ends_with_suffix(seg, sfx)))
}

/// A listing prefix: whole segments, then a part of one or a slash.
pub fn list_prefix_ok(s: &[u8], sfx: &[u8], multi: bool) -> bool {
    if s.is_empty() || s.len() > 512 {
        return false;
    }
    let p = segments(s);
    let n = p.len();
    p[..n - 1]
        .iter()
        .all(|seg| seg_ok(seg) && !(multi && ends_with_suffix(seg, sfx)))
        && (p[n - 1].is_empty() || seg_ok(p[n - 1]))
}

/// One listing prefix against the key rule for a caller that says whether its path admits the
/// reserved areas: the shared logic's record path passes `reserved = true` and may list a valid
/// prefix under `_decl/` or `_trace/` while keeping the 512-byte cap and segment shape; every
/// other caller passes `reserved = false` and keeps the strict prefix rule unchanged, so no
/// module can list a leading underscore area. A declaration trace prefix under `_trace/_decl/`
/// is admitted with `_decl` only as that reserved second segment.
pub fn list_prefix_ok_for(s: &[u8], sfx: &[u8], multi: bool, reserved: bool) -> bool {
    if !reserved || reserved_area(s).is_none() {
        return list_prefix_ok(s, sfx, multi);
    }
    if s.is_empty() || s.len() > 512 {
        return false;
    }
    let p = segments(s);
    let n = p.len();
    if n < 2 || (p[0] != RESERVED_DECL && p[0] != RESERVED_TRACE) {
        return false;
    }
    p[1..n - 1].iter().enumerate().all(|(i, seg)| {
        let index = i + 1;
        if index == 1 && p[0] == RESERVED_TRACE && *seg == RESERVED_DECL {
            n >= 3
        } else {
            seg_ok(seg) && !(multi && ends_with_suffix(seg, sfx))
        }
    }) && (p[n - 1].is_empty() || seg_ok(p[n - 1]))
}

/// A whole segment prefix ending in a slash.
pub fn whole_prefix_ok(s: &[u8], sfx: &[u8], multi: bool) -> bool {
    if s.len() < 2 || s.len() > 512 || s.last() != Some(&b'/') {
        return false;
    }
    segments(&s[..s.len() - 1])
        .iter()
        .all(|seg| seg_ok(seg) && !(multi && ends_with_suffix(seg, sfx)))
}
