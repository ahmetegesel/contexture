//! The engine's one refusal line builder: `<label>: error: <message> (<code>)`, or without the
//! code where the layer's line carries none. Each verb family's print helper renders this one
//! shape; its own exit and its own message stay with the verb.

use ctx_storage::sys::q;

/// A refusal line's body, its newline left to the layer's print helper.
pub fn body(label: &[u8], code: Option<&[u8]>, message: &[u8]) -> Vec<u8> {
    let mut o = q(&[label, b": error: ", message]);
    if let Some(code) = code {
        o.extend_from_slice(b" (");
        o.extend_from_slice(code);
        o.push(b')');
    }
    o
}

/// The body with its newline, for a layer that writes stderr directly.
pub fn line(label: &[u8], code: Option<&[u8]>, message: &[u8]) -> Vec<u8> {
    let mut o = body(label, code, message);
    o.push(b'\n');
    o
}

#[cfg(test)]
mod tests {
    use super::{body, line};

    #[test]
    fn a_line_carries_its_code_only_when_given() {
        assert_eq!(
            body(b"ctx _data", None, b"a message"),
            b"ctx _data: error: a message".to_vec()
        );
        assert_eq!(
            line(b"ctx unit", Some(b"ERR_INVALID_ARGUMENT"), b"m"),
            b"ctx unit: error: m (ERR_INVALID_ARGUMENT)\n".to_vec()
        );
    }
}
