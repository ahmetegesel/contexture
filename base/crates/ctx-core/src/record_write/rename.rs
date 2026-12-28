//! The one renaming rule for record names storage refuses, in the core and pure: a refused
//! character becomes a dash; a leading dash or underscore becomes `x`; a trailing dot becomes a
//! dash; a Windows reserved base name gets a trailing dash; each segment is capped at 200 bytes
//! and the whole record name at 484 bytes so its trace key fits the 512-byte key cap, shortened
//! as prefix, dash, and the first 12 hex digits of sha256(original); a taken name takes the lowest
//! free counter (`-2`, `-3`, ...) with the plain name first and case-fold twins counting as taken;
//! an already valid free name returns unchanged. The same rule applies to asked names.

use crate::sha256;

/// The whole record-name cap: 512-byte key cap less `_trace/` (7) and the longest version suffix
/// `/18446744073709551615` (21) leaves 484.
pub const RECORD_NAME_CAP: usize = 484;
/// The per-segment cap.
pub const SEGMENT_CAP: usize = 200;
/// The short hash's length in hex characters.
const SHORT_HASH: usize = 12;

fn allowed(c: u8) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-')
}

fn windows_reserved_base(base: &[u8]) -> bool {
    let lower: Vec<u8> = base.iter().map(|c| c.to_ascii_lowercase()).collect();
    if matches!(lower.as_slice(), b"con" | b"prn" | b"aux" | b"nul") {
        return true;
    }
    if lower.len() == 4 && (lower.starts_with(b"com") || lower.starts_with(b"lpt")) {
        return lower[3].is_ascii_digit();
    }
    false
}

fn base_before_dot(seg: &[u8]) -> &[u8] {
    seg.iter()
        .position(|&c| c == b'.')
        .map_or(seg, |i| &seg[..i])
}

fn short_hash(original: &[u8]) -> Vec<u8> {
    let mut hex = sha256::hex(original);
    hex.truncate(SHORT_HASH);
    hex
}

/// `prefix + "-" + 12 hex of sha256(original)`, at most `max` bytes. The prefix comes from
/// `source`; a prefix that would end in a slash loses the slash so no segment is left empty.
fn shorten(original: &[u8], source: &[u8], max: usize) -> Vec<u8> {
    let hash = short_hash(original);
    let tail = 1 + hash.len();
    if max <= tail {
        return source[..source.len().min(max)].to_vec();
    }
    let mut head = source[..source.len().min(max - tail)].to_vec();
    while head.last() == Some(&b'/') {
        head.pop();
    }
    let mut out = head;
    out.push(b'-');
    out.extend_from_slice(&hash);
    out
}

fn normalize_segment(seg: &[u8]) -> Vec<u8> {
    let original = seg;
    let mut out: Vec<u8> = seg
        .iter()
        .map(|&c| if allowed(c) { c } else { b'-' })
        .collect();
    if out.is_empty() {
        out.push(b'x');
    }
    if !out[0].is_ascii_alphanumeric() {
        out[0] = b'x';
    }
    if out.last() == Some(&b'.') {
        if let Some(last) = out.last_mut() {
            *last = b'-';
        }
    }
    let base_len = base_before_dot(&out).len();
    if windows_reserved_base(&out[..base_len]) {
        out.insert(base_len, b'-');
    }
    if out.len() > SEGMENT_CAP {
        out = shorten(original, &out, SEGMENT_CAP);
    }
    out
}

/// Normalize one asked record name to a name storage admits, applying every clause and the two
/// caps, without collision handling.
pub fn normalize_name(asked: &[u8]) -> Vec<u8> {
    let segs: Vec<&[u8]> = asked.split(|&c| c == b'/').collect();
    let parts: Vec<Vec<u8>> = segs.iter().map(|s| normalize_segment(s)).collect();
    let joined: Vec<u8> = parts.join(&b'/');
    if joined.len() > RECORD_NAME_CAP {
        shorten(asked, &joined, RECORD_NAME_CAP)
    } else {
        joined
    }
}

fn base_ok(seg: &[u8]) -> bool {
    !seg.is_empty()
        && seg.len() <= SEGMENT_CAP
        && seg.first().is_some_and(|c| c.is_ascii_alphanumeric())
        && seg
            .iter()
            .all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-'))
        && seg.last() != Some(&b'.')
        && !windows_reserved_base(base_before_dot(seg))
}

/// Whether a name storage admits as written under the renaming rule's own clauses (no segment
/// starts outside letters and digits, no trailing dot, no Windows reserved base, both caps held).
pub fn name_ok(name: &[u8]) -> bool {
    !name.is_empty() && name.len() <= RECORD_NAME_CAP && name.split(|&c| c == b'/').all(base_ok)
}

fn fold(name: &[u8]) -> Vec<u8> {
    name.iter().map(|c| c.to_ascii_lowercase()).collect()
}

fn taken(taken: &[Vec<u8>], candidate: &[u8]) -> bool {
    let c = fold(candidate);
    taken.iter().any(|t| fold(t) == c)
}

/// The candidate with a counter suffix fitted under the segment and whole-name caps.
fn counter_candidate(asked: &[u8], suffix: &[u8]) -> Vec<u8> {
    let segs_in: Vec<&[u8]> = asked.split(|&c| c == b'/').collect();
    let mut parts: Vec<Vec<u8>> = segs_in.iter().map(|s| normalize_segment(s)).collect();
    let max_last = SEGMENT_CAP.saturating_sub(suffix.len());
    if let Some(last) = parts.last_mut() {
        if last.len() > max_last {
            let original_last = segs_in.last().copied().unwrap_or(&[]);
            *last = shorten(original_last, last, max_last);
        }
    }
    let mut joined = parts.join(&b'/');
    let max_total = RECORD_NAME_CAP.saturating_sub(suffix.len());
    if joined.len() > max_total {
        joined = shorten(asked, &joined, max_total);
    }
    joined.extend_from_slice(suffix);
    joined
}

/// The name to store for an asked name given the names already taken: the normalized asked name
/// when it is free (case-fold twins count as taken), otherwise the same name with the lowest free
/// counter `-2`, `-3`, ... fitted under the caps.
pub fn rename_name(asked: &[u8], taken_names: &[Vec<u8>]) -> Vec<u8> {
    let base = normalize_name(asked);
    if !taken(taken_names, &base) {
        return base;
    }
    let mut n: u64 = 2;
    loop {
        let suffix = format!("-{}", n);
        let cand = counter_candidate(asked, suffix.as_bytes());
        if !taken(taken_names, &cand) {
            return cand;
        }
        n += 1;
    }
}
