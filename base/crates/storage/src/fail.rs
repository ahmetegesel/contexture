//! The storage layer's one refusal carrier: the exit code, the contract code, the message and
//! the optional detail make one line under the printing layer's own label, and the fields and
//! record readers' line refusals are the same carrier with their line set. Every storage print
//! helper renders this value; the layer's own exit (a tool's scratch cleanup, a driver's finish)
//! stays with that layer. A lock's step outcome is not a refusal and stays in [`crate::lockdir`].

use crate::sys::q;

/// The contract's `ERR_*` code, owned so a code relayed from a driver's line is as valid as a
/// static one.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Code(Vec<u8>);

impl Code {
    /// The code's bytes, as the contract line prints them.
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
}

impl std::fmt::Display for Code {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&String::from_utf8_lossy(&self.0))
    }
}

impl From<&str> for Code {
    fn from(s: &str) -> Code {
        Code(s.as_bytes().to_vec())
    }
}

impl From<&[u8]> for Code {
    fn from(b: &[u8]) -> Code {
        Code(b.to_vec())
    }
}

impl From<Vec<u8>> for Code {
    fn from(b: Vec<u8>) -> Code {
        Code(b)
    }
}

impl From<&Vec<u8>> for Code {
    fn from(b: &Vec<u8>) -> Code {
        Code(b.clone())
    }
}

impl<const N: usize> From<&[u8; N]> for Code {
    fn from(b: &[u8; N]) -> Code {
        Code(b.to_vec())
    }
}

/// One refusal: the exit code, the message bytes and the code the contract prints, with the
/// 1 based line a declaration or record parse stopped at and the mover's detail.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub rc: i32,
    pub code: Code,
    pub message: Vec<u8>,
    /// Bytes after the line, a mover's detail; empty for every other layer.
    pub detail: Vec<u8>,
    /// The 1 based line a declaration or a record parse refused; 0 when no line applies.
    pub line: usize,
}

impl Refusal {
    /// `<label>: error: <message> (<code>)` when printed.
    pub fn new(rc: i32, code: impl Into<Code>, message: &[u8]) -> Refusal {
        Refusal {
            rc,
            code: code.into(),
            message: message.to_vec(),
            detail: Vec::new(),
            line: 0,
        }
    }

    /// The same line, then the detail the mover's own refusal carries.
    pub fn with_detail(rc: i32, code: impl Into<Code>, message: &[u8], detail: &[u8]) -> Refusal {
        Refusal {
            rc,
            code: code.into(),
            message: message.to_vec(),
            detail: detail.to_vec(),
            line: 0,
        }
    }

    /// The carrier with the 1 based line a declaration or a record parse stopped at.
    pub fn at_line(mut self, line: usize) -> Refusal {
        self.line = line;
        self
    }

    /// The one stderr line under the layer's own label.
    pub fn render(&self, label: &[u8]) -> Vec<u8> {
        let mut o = q(&[
            label,
            b": error: ",
            &self.message,
            b" (",
            self.code.as_bytes(),
            b")\n",
        ]);
        o.extend_from_slice(&self.detail);
        o
    }
}

impl std::fmt::Display for Refusal {
    /// The contract line's body, `<message> (<code>)`, without the layer's label or newline;
    /// [`Refusal::render`] renders the byte-exact stderr line.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} ({})",
            String::from_utf8_lossy(&self.message),
            self.code
        )
    }
}

impl std::error::Error for Refusal {}

#[cfg(test)]
mod tests {
    use super::Refusal;

    #[test]
    fn a_refusal_renders_one_line_and_a_detail_after_it() {
        assert_eq!(
            Refusal::new(2, "ERR_STORAGE_READ", b"cannot read a").render(b"store.get"),
            b"store.get: error: cannot read a (ERR_STORAGE_READ)\n".to_vec()
        );
        assert_eq!(
            Refusal::with_detail(1, "ERR_X", b"m", b"detail\n").render(b"l"),
            b"l: error: m (ERR_X)\ndetail\n".to_vec()
        );
    }

    #[test]
    fn a_refusal_displays_its_message_and_code_as_a_std_error() {
        let r = Refusal::new(2, "ERR_STORAGE_READ", b"cannot read a");
        assert_eq!(r.to_string(), "cannot read a (ERR_STORAGE_READ)");
        let e: &dyn std::error::Error = &r;
        assert_eq!(e.to_string(), "cannot read a (ERR_STORAGE_READ)");
        assert!(e.source().is_none());
        assert_eq!(Refusal::new(1, "ERR_X", b"").at_line(7).line, 7);
    }

    #[test]
    fn a_refusal_keeps_non_utf8_message_bytes_in_render_and_is_lossy_in_display() {
        let r = Refusal::new(2, "ERR_STORAGE_READ", b"bad \xff byte");
        assert_eq!(
            r.render(b"store.get"),
            b"store.get: error: bad \xff byte (ERR_STORAGE_READ)\n".to_vec()
        );
        assert_eq!(r.to_string(), "bad \u{fffd} byte (ERR_STORAGE_READ)");
    }

    #[test]
    fn a_refusal_carries_a_relayed_code_as_the_same_token() {
        let r = Refusal::new(1, &b"ERR_X"[..], b"m");
        assert_eq!(r.code.as_bytes(), b"ERR_X");
        assert_eq!(r.render(b"l"), b"l: error: m (ERR_X)\n".to_vec());
    }
}
