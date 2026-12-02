//! The engine's two output streams: one writer for a table or a line, and the `ctx:` refusal
//! line. A leaf, so help, the dispatch and the package layer share it without reaching each
//! other.

use std::io::Write;

use ctx_storage::sys::q;

/// The stream a table goes to.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum To {
    Out,
    Err,
}

/// Bytes on the stream; a refused write is passed over, as the shell's printf was.
pub fn put(to: To, b: &[u8]) {
    match to {
        To::Out => {
            if let Ok(mut o) = ctx_storage::sys::stdout_writer() {
                let _ = o.write_all(b);
            }
        }
        To::Err => {
            let _ = std::io::stderr().write_all(b);
        }
    }
}

/// One 'ctx: <text>' line on stderr.
pub fn err(text: &[u8]) {
    put(To::Err, &q(&[b"ctx: ", text, b"\n"]));
}
