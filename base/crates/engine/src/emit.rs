//! The engine's two output streams: one writer for a table or a line, and the `ctx:` refusal
//! line. The package layer's old direct-write path until its sink lane; every other engine
//! module writes through the passed-in sink in `stream.rs`.

use std::io::Write;

use ctx_storage::sys::q;

pub use crate::stream::To;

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

/// One `ctx: <text>` line on stderr.
pub fn err(text: &[u8]) {
    put(To::Err, &q(&[b"ctx: ", text, b"\n"]));
}
