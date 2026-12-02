//! The storage layer's one refusal constructor: the label, the message and the code make one
//! line, and a mover's detail may follow it. Every storage print helper renders this value; the
//! layer's own exit (a tool's scratch cleanup, a driver's finish) stays with that layer.

use crate::sys::q;

/// One refusal line's bytes before they are printed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub rc: i32,
    pub code: Vec<u8>,
    pub message: Vec<u8>,
    /// Bytes after the line, a mover's detail; empty for every other layer.
    pub detail: Vec<u8>,
}

impl Refusal {
    /// `<label>: error: <message> (<code>)` when printed.
    pub fn new(rc: i32, code: &[u8], message: &[u8]) -> Refusal {
        Refusal {
            rc,
            code: code.to_vec(),
            message: message.to_vec(),
            detail: Vec::new(),
        }
    }

    /// The same line, then the detail the mover's own refusal carries.
    pub fn with_detail(rc: i32, code: &[u8], message: &[u8], detail: &[u8]) -> Refusal {
        Refusal {
            rc,
            code: code.to_vec(),
            message: message.to_vec(),
            detail: detail.to_vec(),
        }
    }

    /// The one stderr line under the layer's own label.
    pub fn line(&self, label: &[u8]) -> Vec<u8> {
        let mut o = q(&[
            label,
            b": error: ",
            &self.message,
            b" (",
            &self.code,
            b")\n",
        ]);
        o.extend_from_slice(&self.detail);
        o
    }
}

#[cfg(test)]
mod tests {
    use super::Refusal;

    #[test]
    fn a_refusal_renders_one_line_and_a_detail_after_it() {
        assert_eq!(
            Refusal::new(2, b"ERR_STORAGE_READ", b"cannot read a").line(b"store.get"),
            b"store.get: error: cannot read a (ERR_STORAGE_READ)\n".to_vec()
        );
        assert_eq!(
            Refusal::with_detail(1, b"ERR_X", b"m", b"detail\n").line(b"l"),
            b"l: error: m (ERR_X)\ndetail\n".to_vec()
        );
    }
}
