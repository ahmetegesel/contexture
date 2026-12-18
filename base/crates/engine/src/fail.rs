//! The engine's one refusal carrier: the exit code the run ends with and the refusal bytes.
//! Each layer words its own line; the bytes stay the contract (the parity tests pin them), and
//! [`Display`](std::fmt::Display) is the lossy, human-facing form.

use ctx_storage::sys::q;

use crate::stream::Output;

/// The refusal a layer hands up: the exit code and the bytes that carry the message. A layer
/// that owns its line stores the framed line it prints; a helper whose caller frames the line
/// stores the message body. [`Fail::print`] writes the bytes as they stand.
#[derive(Clone, Debug)]
pub struct Fail {
    pub rc: i32,
    pub stderr: Vec<u8>,
}

impl Fail {
    /// The carrier over bytes exactly as the receiving layer prints them.
    pub fn new(rc: i32, stderr: Vec<u8>) -> Fail {
        Fail { rc, stderr }
    }

    /// A complete line, its newline added, for a layer that prints it whole.
    pub fn line(rc: i32, line: Vec<u8>) -> Fail {
        Fail::new(rc, q(&[&line, b"\n"]))
    }

    /// The line printed, then the exit it ends the run with.
    pub fn print(self, sink: &mut Output) -> i32 {
        sink.err(&self.stderr);
        self.rc
    }

    /// The old direct-write print the package layer's writer still holds until its sink lane.
    pub fn print_direct(self) -> i32 {
        use std::io::Write;
        let _ = std::io::stderr().write_all(&self.stderr);
        self.rc
    }
}

/// The refusal's message body: one trailing newline removed, an optional `ctx: ` prefix
/// removed, then the text after the first `: error: ` segment where the line carries one. The
/// bytes stay the contract through [`Fail::stderr`]; Display is the lossy reporting form,
/// non-UTF-8 bytes reading as U+FFFD.
impl std::fmt::Display for Fail {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let line = self
            .stderr
            .strip_suffix(b"\n")
            .unwrap_or(self.stderr.as_slice());
        let line = line.strip_prefix(&b"ctx: "[..]).unwrap_or(line);
        let body = line
            .windows(9)
            .position(|w| w == b": error: ")
            .map(|p| &line[p + 9..])
            .unwrap_or(line);
        f.write_str(&String::from_utf8_lossy(body))
    }
}

impl std::error::Error for Fail {}

#[cfg(test)]
mod tests {
    use super::Fail;

    #[test]
    fn a_failure_carries_its_code_and_line_for_display() {
        let f = Fail::line(
            2,
            b"config: error: cannot read the workspace configuration (ERR_STORAGE_READ)".to_vec(),
        );
        assert_eq!(f.rc, 2);
        assert_eq!(
            f.stderr,
            b"config: error: cannot read the workspace configuration (ERR_STORAGE_READ)\n"
        );
        assert_eq!(
            f.to_string(),
            "cannot read the workspace configuration (ERR_STORAGE_READ)"
        );
        let bare = Fail::new(1, b"a message".to_vec());
        assert_eq!(bare.to_string(), "a message");
        let relayed = Fail::new(1, b"ctx: a body\n".to_vec());
        assert_eq!(relayed.to_string(), "a body");
    }

    #[test]
    fn a_failure_keeps_its_bytes_and_displays_them_lossily() {
        let raw = Fail::new(2, b"bad \xff byte".to_vec());
        assert_eq!(raw.stderr, b"bad \xff byte");
        assert_eq!(raw.to_string(), "bad \u{fffd} byte");
        let twice = Fail::new(1, b"a body\n\n".to_vec());
        assert_eq!(twice.to_string(), "a body\n");
        let framed = Fail::new(1, b"ctx: store: error: a body (ERR_X)\n".to_vec());
        assert_eq!(framed.to_string(), "a body (ERR_X)");
    }
}
