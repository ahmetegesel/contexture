//! list.awk as a stream function: the directory listing compaction, byte for byte.

use super::{join, lines};

const MAX_ENTRIES: usize = 40;

struct Reduce {
    header: Vec<u8>,
    section: Vec<Vec<u8>>,
    modes: Vec<u8>,
    out: Vec<Vec<u8>>,
    out_bytes: usize,
}

impl Reduce {
    fn emit(&mut self, line: &[u8]) {
        self.out_bytes += line.len() + 1;
        self.out.push(line.to_vec());
    }

    fn flush(&mut self) {
        if self.section.is_empty() {
            return;
        }
        let header = std::mem::take(&mut self.header);
        if !header.is_empty() {
            self.emit(&header);
        }
        let section = std::mem::take(&mut self.section);
        let modes = std::mem::take(&mut self.modes);
        if section.len() <= MAX_ENTRIES {
            for line in &section {
                self.emit(line);
            }
        } else {
            let limit = MAX_ENTRIES - 5;
            for line in section.iter().take(limit) {
                self.emit(line);
            }
            let mut files = 0;
            let mut dirs = 0;
            for mode in modes.iter().skip(limit) {
                if *mode == b'd' {
                    dirs += 1;
                } else {
                    files += 1;
                }
            }
            let elided = section.len() - limit;
            let notice = format!(
                "  ... ({elided} additional entries collapsed: {files} files, {dirs} dirs)"
            );
            self.emit(notice.as_bytes());
        }
    }

    fn process(&mut self, line: &[u8]) {
        if line.iter().all(|&c| c == b' ' || c == b'\t') {
            return;
        }
        if line.len() >= 2 && line.ends_with(b":") {
            self.flush();
            self.header = line.to_vec();
            return;
        }
        if total_line(line) {
            return;
        }
        if mode_line(line) {
            let fields: Vec<&[u8]> = line
                .split(|&c| c == b' ' || c == b'\t')
                .filter(|f| !f.is_empty())
                .collect();
            if fields.len() < 9 {
                return;
            }
            let mode = fields[0][0];
            let mut name = fields[8].to_vec();
            for field in &fields[9..] {
                name.push(b' ');
                name.extend_from_slice(field);
            }
            if name == b"." || name == b".." {
                return;
            }
            if mode == b'd' && !name.ends_with(b"/") {
                name.push(b'/');
            }
            let size = format_size(fields[4]);
            let tag: &[u8] = match mode {
                b'd' => b"[dir] ",
                b'l' => b"[link]",
                b'-' => b"[file]",
                _ => b"[dev] ",
            };
            let mut formatted = Vec::with_capacity(tag.len() + size.len() + name.len() + 3);
            formatted.extend_from_slice(tag);
            formatted.push(b' ');
            formatted.extend_from_slice(&size);
            formatted.resize(formatted.len() + 7usize.saturating_sub(size.len()), b' ');
            formatted.push(b' ');
            formatted.extend_from_slice(&name);
            self.section.push(formatted);
            self.modes.push(mode);
            return;
        }
        self.flush();
        self.emit(line);
    }
}

/// `^total [0-9]+`: the block count line, dropped.
fn total_line(line: &[u8]) -> bool {
    line.strip_prefix(b"total ")
        .and_then(|r| r.first())
        .is_some_and(u8::is_ascii_digit)
}

/// `^[-dcbpls][-rwxStTsST]{9}[@+]?[ \t]+[0-9]+`: a long listing entry.
fn mode_line(line: &[u8]) -> bool {
    let Some(&first) = line.first() else {
        return false;
    };
    if !b"-dcbpls".contains(&first) || line.len() < 10 {
        return false;
    }
    if !line[1..10].iter().all(|c| b"-rwxStTs".contains(c)) {
        return false;
    }
    let mut i = 10;
    if matches!(line.get(i), Some(&b'@') | Some(&b'+')) {
        i += 1;
    }
    let blanks = i;
    while matches!(line.get(i), Some(&b' ') | Some(&b'\t')) {
        i += 1;
    }
    i > blanks && line.get(i).is_some_and(u8::is_ascii_digit)
}

/// `format_size`: a byte count as B, K, M, or G, a value that is not all digits kept as read.
fn format_size(bytes: &[u8]) -> Vec<u8> {
    if bytes.is_empty() || !bytes.iter().all(u8::is_ascii_digit) {
        return bytes.to_vec();
    }
    let cells = std::str::from_utf8(bytes).ok();
    let num: f64 = cells.and_then(|s| s.parse().ok()).unwrap_or(0.0);
    if num < 1024.0 {
        format!("{}B", num as u64).into_bytes()
    } else if num < 1_048_576.0 {
        format!("{:.1}K", num / 1024.0).into_bytes()
    } else if num < 1_073_741_824.0 {
        format!("{:.1}M", num / 1_048_576.0).into_bytes()
    } else {
        format!("{:.1}G", num / 1_073_741_824.0).into_bytes()
    }
}

pub(super) fn reduce(clean: &[u8]) -> Vec<u8> {
    if clean.is_empty() {
        return Vec::new();
    }
    let raw = lines(clean);
    let raw_bytes: usize = raw.iter().map(|l| l.len() + 1).sum();
    let mut r = Reduce {
        header: Vec::new(),
        section: Vec::new(),
        modes: Vec::new(),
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
    fn a_listing_becomes_typed_entries_with_padded_sizes() {
        let stream = b"total 47\ndrwxr-xr-x 2 u g 96 Jan 1 00:00 src\n-rw-r--r-- 1 u g 100 Jan 1 00:00 a.txt\nlrwxr-xr-x 1 u g 5 Jan 1 00:00 link -> a.txt\n";
        let out = text(&reduce(stream));
        assert_eq!(
            out,
            "[dir]  96B     src/\n[file] 100B    a.txt\n[link] 5B      link -> a.txt"
        );
    }

    #[test]
    fn sizes_switch_at_the_shell_boundaries() {
        let entry = |n: &str| format!("-rw-r--r-- 1 u g {n} Jan 1 00:00 x");
        let size = |n: &str| {
            text(&reduce(entry(n).as_bytes()))
                .split(' ')
                .nth(1)
                .unwrap()
                .to_string()
        };
        assert_eq!(size("0"), "0B");
        assert_eq!(size("1023"), "1023B");
        assert_eq!(size("1024"), "1.0K");
        assert_eq!(size("1536"), "1.5K");
        assert_eq!(size("1048575"), "1024.0K");
        assert_eq!(size("1048576"), "1.0M");
        assert_eq!(size("1610612736"), "1.5G");
        assert_eq!(size("?"), "?");
    }

    #[test]
    fn a_section_over_forty_shows_thirty_five_and_names_the_rest() {
        let mut lines_out = vec!["total 4".to_string()];
        for i in 1..=45 {
            lines_out.push(format!("-rw-r--r-- 1 u g {i} Jan 1 00:00 f{i}"));
        }
        let stream = lines_out.join("\n");
        let out = text(&reduce(stream.as_bytes()));
        assert_eq!(out.lines().count(), 36);
        assert!(out.contains("  ... (10 additional entries collapsed: 10 files, 0 dirs)"));
        let forty = lines_out[..41].join("\n");
        assert!(!text(&reduce(forty.as_bytes())).contains("collapsed"));
    }

    #[test]
    fn a_listing_that_reduces_to_nothing_keeps_the_raw_stream() {
        let only_dots =
            b"total 2\ndrwxr-xr-x 2 u g 96 Jan 1 00:00 .\ndrwxr-xr-x 2 u g 96 Jan 1 00:00 ..";
        assert_eq!(reduce(only_dots), only_dots);
        let header = b"dir:";
        assert_eq!(reduce(header), header);
    }

    #[test]
    fn nonmatching_lines_flush_the_section_and_keep_their_bytes() {
        let stream =
            b"src:\n-rw-r--r-- 1 u g 10 Jan 1 00:00 a\nls: nope: No such file or directory\n";
        let out = text(&reduce(stream));
        assert_eq!(
            out,
            "src:\n[file] 10B     a\nls: nope: No such file or directory"
        );
    }
}
