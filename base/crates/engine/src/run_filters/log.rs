//! log.awk as a stream function: the timestamp-aware log deduplication, byte for byte.

use super::{join, lines};

struct Reduce {
    prev_raw: Vec<u8>,
    prev_norm: Vec<u8>,
    count: usize,
    out: Vec<Vec<u8>>,
    out_bytes: usize,
}

impl Reduce {
    fn emit(&mut self, line: &[u8]) {
        self.out_bytes += line.len() + 1;
        self.out.push(line.to_vec());
    }

    fn flush(&mut self) {
        if self.count == 0 {
            return;
        }
        if self.count == 1 {
            let raw = std::mem::take(&mut self.prev_raw);
            self.emit(&raw);
        } else {
            let mut line = format!("[repeated {} times] ", self.count).into_bytes();
            line.extend_from_slice(&self.prev_raw);
            self.emit(&line);
        }
        self.count = 0;
        self.prev_raw.clear();
        self.prev_norm.clear();
    }

    fn process(&mut self, line: &[u8]) {
        let norm = strip_timestamp(line);
        if !norm.is_empty() && norm == self.prev_norm {
            self.count += 1;
        } else {
            self.flush();
            self.prev_raw = line.to_vec();
            self.prev_norm = norm.to_vec();
            self.count = 1;
        }
    }
}

fn digits(s: &[u8], at: usize, n: usize) -> bool {
    s.get(at..)
        .is_some_and(|w| w.len() >= n && w[..n].iter().all(u8::is_ascii_digit))
}

fn date(s: &[u8], at: usize) -> bool {
    digits(s, at, 4)
        && s.get(at + 4) == Some(&b'-')
        && digits(s, at + 5, 2)
        && s.get(at + 7) == Some(&b'-')
        && digits(s, at + 8, 2)
}

fn blanks(s: &[u8], at: usize) -> usize {
    let mut i = at;
    while matches!(s.get(i), Some(&b' ') | Some(&b'\t')) {
        i += 1;
    }
    i
}

/// `(\.[0-9]+)?`: a dot with no digit after it stays in the value.
fn fraction(s: &[u8], at: usize) -> usize {
    if s.get(at) != Some(&b'.') {
        return at;
    }
    let mut i = at + 1;
    while s.get(i).is_some_and(u8::is_ascii_digit) {
        i += 1;
    }
    if i == at + 1 {
        at
    } else {
        i
    }
}

/// `(Z|[+-][0-9][0-9]:?[0-9][0-9])?`: a value that does not match leaves the sign in place.
fn zone(s: &[u8], at: usize) -> usize {
    match s.get(at) {
        Some(&b'Z') => at + 1,
        Some(&b'+') | Some(&b'-') => {
            if s.get(at + 3) == Some(&b':') && digits(s, at + 4, 2) {
                at + 6
            } else if digits(s, at + 1, 4) {
                at + 5
            } else {
                at
            }
        }
        _ => at,
    }
}

/// `^[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9][T ][0-9][0-9]:[0-9][0-9]:[0-9][0-9]...`.
fn iso(s: &[u8]) -> Option<usize> {
    if !date(s, 0) || !matches!(s.get(10), Some(&b'T') | Some(&b' ')) {
        return None;
    }
    if !(digits(s, 11, 2)
        && s.get(13) == Some(&b':')
        && digits(s, 14, 2)
        && s.get(16) == Some(&b':')
        && digits(s, 17, 2))
    {
        return None;
    }
    let i = zone(s, fraction(s, 19));
    Some(blanks(s, i))
}

/// `^[0-9][0-9]:[0-9][0-9]:[0-9][0-9](\.[0-9]+)?[ \t]*`.
fn time_only(s: &[u8]) -> Option<usize> {
    if !(digits(s, 0, 2)
        && s.get(2) == Some(&b':')
        && digits(s, 3, 2)
        && s.get(5) == Some(&b':')
        && digits(s, 6, 2))
    {
        return None;
    }
    let i = fraction(s, 8);
    Some(blanks(s, i))
}

/// `^\[[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9][^]]*\][ \t]*`.
fn bracket_date(s: &[u8]) -> Option<usize> {
    if s.first() != Some(&b'[') || !date(s, 1) {
        return None;
    }
    let close = s.iter().position(|&c| c == b']')?;
    Some(blanks(s, close + 1))
}

/// `^\[[0-9][0-9]:[0-9][0-9]:[0-9][0-9][^]]*\][ \t]*`.
fn bracket_time(s: &[u8]) -> Option<usize> {
    if s.first() != Some(&b'[')
        || !(digits(s, 1, 2)
            && s.get(3) == Some(&b':')
            && digits(s, 4, 2)
            && s.get(6) == Some(&b':')
            && digits(s, 7, 2))
    {
        return None;
    }
    let close = s.iter().position(|&c| c == b']')?;
    Some(blanks(s, close + 1))
}

fn strip(s: &[u8], f: fn(&[u8]) -> Option<usize>) -> &[u8] {
    match f(s) {
        Some(i) => &s[i..],
        None => s,
    }
}

fn strip_timestamp(s: &[u8]) -> &[u8] {
    let s = strip(s, iso);
    let s = strip(s, time_only);
    let s = strip(s, bracket_date);
    strip(s, bracket_time)
}

pub(super) fn reduce(clean: &[u8]) -> Vec<u8> {
    if clean.is_empty() {
        return Vec::new();
    }
    let raw = lines(clean);
    let raw_bytes: usize = raw.iter().map(|l| l.len() + 1).sum();
    let mut r = Reduce {
        prev_raw: Vec::new(),
        prev_norm: Vec::new(),
        count: 0,
        out: Vec::new(),
        out_bytes: 0,
    };
    for line in &raw {
        r.process(line);
    }
    r.flush();
    if r.out.is_empty() || r.out_bytes > raw_bytes {
        return join(&raw);
    }
    join(&r.out)
}

#[cfg(test)]
mod tests {
    use super::reduce;

    fn text(v: &[u8]) -> String {
        String::from_utf8(v.to_vec()).unwrap()
    }

    #[test]
    fn a_run_of_timestamps_collapses_to_the_first_raw_line() {
        let stream = b"2026-09-21T10:00:00Z connection reset\n2026-09-21T10:00:01Z connection reset\n2026-09-21T10:00:02Z connection reset\n2026-09-21T10:00:03Z done";
        assert_eq!(
            text(&reduce(stream)),
            "[repeated 3 times] 2026-09-21T10:00:00Z connection reset\n2026-09-21T10:00:03Z done"
        );
    }

    #[test]
    fn every_timestamp_form_the_shell_reads_normalizes_alike() {
        for (a, b) in [
            (
                "2026-09-21 10:00:00.250+03:00 connection reset, retrying",
                "2026-09-21 10:00:01+0300 connection reset, retrying",
            ),
            (
                "10:00:00 connection reset, retrying",
                "10:00:01.5 connection reset, retrying",
            ),
            (
                "[2026-09-21T10:00:00Z] connection reset, retrying",
                "[2026-09-21 10:00:01] connection reset, retrying",
            ),
            (
                "[10:00:00] connection reset, retrying",
                "[10:00:01.250] connection reset, retrying",
            ),
        ] {
            let stream = format!("{a}\n{b}");
            assert_eq!(
                text(&reduce(stream.as_bytes())),
                format!("[repeated 2 times] {a}"),
                "{a} / {b}"
            );
        }
    }

    #[test]
    fn a_line_that_leaves_no_value_never_collapses() {
        let stream = b"10:00:00\n10:00:01";
        assert_eq!(reduce(stream), stream);
    }

    #[test]
    fn a_tiny_two_line_run_falls_back_to_the_raw_stream() {
        let stream = b"x\nx";
        assert_eq!(reduce(stream), stream);
        let longer = b"same line here and there\nsame line here and there";
        assert_eq!(
            text(&reduce(longer)),
            "[repeated 2 times] same line here and there"
        );
    }

    #[test]
    fn distinct_lines_keep_their_bytes_and_count() {
        let stream = b"a b c\na b d\na b c";
        assert_eq!(reduce(stream), stream);
    }

    #[test]
    fn a_malformed_zone_stays_in_the_value() {
        let stream = b"2026-09-21T10:00:00+1 one\n2026-09-21T10:00:01+1 one";
        assert_eq!(
            text(&reduce(stream)),
            "[repeated 2 times] 2026-09-21T10:00:00+1 one"
        );
    }
}
