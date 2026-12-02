//! The run module's builtin filters: the three stream functions the binary carries in place of
//! the module's awk files, each with the directive bytes its file declared. The selection reads
//! the command and signature patterns here, so a drawer holding no run filter answers diff, list,
//! and log in process, and the notices keep the names diff.awk, list.awk, and log.awk.

mod diff;
mod list;
mod log;

pub struct Stream {
    /// The file name the selection notice, --stats, and --filter name it by.
    pub name: &'static [u8],
    /// `# command:`: the command identity the filter claims.
    pub command: &'static [u8],
    /// `# match:`: the stream signature the filter claims over the first 40 lines.
    pub signature: &'static [u8],
    /// `# default`: the filter no signature claims.
    pub default: bool,
    /// `# format-only:`: a reduction without a notice is layout, not lost content.
    pub format_only: bool,
    /// The clean stream to the output bytes the awk file wrote, its trailing newlines removed.
    pub reduce: fn(&[u8]) -> Vec<u8>,
}

static STREAMS: &[Stream] = &[
    Stream {
        name: b"diff.awk",
        command: b"^git (diff|show)( |$)",
        signature: b"^(diff --git |index [0-9a-fA-F]+\\.\\.|@@ -)",
        default: false,
        format_only: true,
        reduce: diff::reduce,
    },
    Stream {
        name: b"list.awk",
        command: b"^ls( |$)",
        signature: b"^(total [0-9]+|[-dcbpls][-rwxStTsST]{9}[@+]?[ \\t]+[0-9]+)",
        default: false,
        format_only: true,
        reduce: list::reduce,
    },
    Stream {
        name: b"log.awk",
        command: b"",
        signature: b"",
        default: true,
        format_only: false,
        reduce: log::reduce,
    },
];

pub fn streams() -> &'static [Stream] {
    STREAMS
}

/// A filter by its file name or its bare name, as `--filter` takes both.
pub fn find(name: &[u8]) -> Option<&'static Stream> {
    STREAMS
        .iter()
        .find(|s| s.name == name || s.name.strip_suffix(b".awk") == Some(name))
}

pub fn fallback() -> Option<&'static Stream> {
    STREAMS.iter().find(|s| s.default)
}

/// The bytes `printf '%s\n' "$value"` hands an awk filter read as lines: a value with no
/// newline is one line, empty included.
pub(super) fn lines(value: &[u8]) -> Vec<&[u8]> {
    value.split(|&c| c == b'\n').collect()
}

/// The lines as the filter's stdout read through a command substitution: joined by newlines,
/// no trailing newline (an empty last line is one the command substitution would strip).
pub(super) fn join<T: AsRef<[u8]>>(lines: &[T]) -> Vec<u8> {
    let mut o = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if i > 0 {
            o.push(b'\n');
        }
        o.extend_from_slice(line.as_ref());
    }
    while o.last() == Some(&b'\n') {
        o.pop();
    }
    o
}
