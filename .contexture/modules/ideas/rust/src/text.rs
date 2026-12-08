//! Byte helpers the ideas worker shares: the record payload escape, the JSON string escape,
//! the base64 decoder the scan answer carries, the field rules, and host byte conversion.

use std::ffi::OsStr;

/// One byte stream, concatenated, so one message builds without a format string.
pub fn q(parts: &[&[u8]]) -> Vec<u8> {
    let mut out = Vec::new();
    for p in parts {
        out.extend_from_slice(p);
    }
    out
}

/// The record payload escape (backslash, newline, tab, carriage return), also the escape a
/// refusal uses so a value keeps the module's one-line shape.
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

/// The record payload escape read back, a lone trailing backslash kept.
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

/// A JSON string body: backslash, quote, newline, tab, carriage return short, and every other
/// control byte as \u00xx.
pub fn jesc_body(s: &[u8]) -> Vec<u8> {
    let mut o = Vec::with_capacity(s.len());
    for &c in s {
        match c {
            b'\\' => o.extend_from_slice(b"\\\\"),
            b'"' => o.extend_from_slice(b"\\\""),
            b'\n' => o.extend_from_slice(b"\\n"),
            b'\t' => o.extend_from_slice(b"\\t"),
            b'\r' => o.extend_from_slice(b"\\r"),
            c if (1..32).contains(&c) => {
                o.extend_from_slice(b"\\u00");
                o.push(hex_digit(c >> 4));
                o.push(hex_digit(c & 0x0f));
            }
            c => o.push(c),
        }
    }
    o
}

fn hex_digit(n: u8) -> u8 {
    if n < 10 {
        b'0' + n
    } else {
        b'a' + (n - 10)
    }
}

/// A JSON string with its quotes.
pub fn jesc(s: &[u8]) -> Vec<u8> {
    let mut o = Vec::with_capacity(s.len() + 2);
    o.push(b'"');
    o.extend_from_slice(&jesc_body(s));
    o.push(b'"');
    o
}

/// The standard base64 alphabet decoded, padding accepted; an invalid byte refuses.
pub fn b64decode(s: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() / 4 * 3);
    let mut chunk = [0u8; 4];
    let mut n = 0;
    for &c in s {
        if c == b'=' {
            break;
        }
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => return None,
        };
        chunk[n] = v;
        n += 1;
        if n == 4 {
            out.push((chunk[0] << 2) | (chunk[1] >> 4));
            out.push((chunk[1] << 4) | (chunk[2] >> 2));
            out.push((chunk[2] << 6) | chunk[3]);
            n = 0;
        }
    }
    match n {
        0 => {}
        2 => out.push((chunk[0] << 2) | (chunk[1] >> 4)),
        3 => {
            out.push((chunk[0] << 2) | (chunk[1] >> 4));
            out.push((chunk[1] << 4) | (chunk[2] >> 2));
        }
        _ => return None,
    }
    Some(out)
}

/// A real calendar date YYYY-MM-DD: the month 01 to 12 and the day within its month, February
/// 29 only in a leap year.
pub fn date_ok(s: &[u8]) -> bool {
    if s.len() != 10 || s[4] != b'-' || s[7] != b'-' {
        return false;
    }
    let digits = |r: &[u8]| r.iter().all(u8::is_ascii_digit);
    if !digits(&s[0..4]) || !digits(&s[5..7]) || !digits(&s[8..10]) {
        return false;
    }
    let num = |r: &[u8]| r.iter().fold(0u32, |a, &c| a * 10 + u32::from(c - b'0'));
    let (y, m, d) = (num(&s[0..4]), num(&s[5..7]), num(&s[8..10]));
    let mut len = [31u32, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    if y % 4 == 0 && (y % 100 != 0 || y % 400 == 0) {
        len[1] = 29;
    }
    (1..=12).contains(&m) && d >= 1 && d <= len[(m - 1) as usize]
}

/// The slug rule of ids and units: letters, digits, underscore, and dash, starting with a
/// letter or digit.
pub fn word_ok(s: &[u8]) -> bool {
    match s.first() {
        Some(&c) if c.is_ascii_alphanumeric() => s
            .iter()
            .all(|&c| c.is_ascii_alphanumeric() || c == b'_' || c == b'-'),
        _ => false,
    }
}

/// One status of the three, matched as a whole.
pub fn status_ok(s: &[u8]) -> bool {
    s == b"OPEN" || s == b"PICKED" || s == b"DROPPED"
}

/// A value holding nothing but blanks, or nothing at all.
pub fn blank(s: &[u8]) -> bool {
    s.iter().all(|&c| c == b' ' || c == b'\t')
}

/// A value holding no newline and no carriage return.
pub fn one_line(s: &[u8]) -> bool {
    !s.iter().any(|&c| c == b'\n' || c == b'\r')
}

/// The operating system's bytes, the process's argv and environment crossing as bytes.
#[cfg(unix)]
pub fn os_bytes(s: &OsStr) -> Vec<u8> {
    use std::os::unix::ffi::OsStrExt;
    s.as_bytes().to_vec()
}

/// The operating system's bytes: Windows names read through their UTF-8 form.
#[cfg(not(unix))]
pub fn os_bytes(s: &OsStr) -> Vec<u8> {
    s.to_string_lossy().as_bytes().to_vec()
}

/// Bytes as an operating system string, for a spawn's program and arguments.
#[cfg(unix)]
pub fn os_from_bytes(b: &[u8]) -> std::ffi::OsString {
    use std::os::unix::ffi::OsStringExt;
    std::ffi::OsString::from_vec(b.to_vec())
}

/// Bytes as an operating system string: Windows runs the UTF-8 reading.
#[cfg(not(unix))]
pub fn os_from_bytes(b: &[u8]) -> std::ffi::OsString {
    std::ffi::OsString::from(String::from_utf8_lossy(b).into_owned())
}

/// An environment value's bytes; empty when unset.
pub fn env_bytes(key: &str) -> Vec<u8> {
    std::env::var_os(key).map_or_else(Vec::new, |v| os_bytes(&v))
}
