//! The marked LF line-endings block, one text for ctx init and ctx migrate: the eight lines
//! between the begin and end markers, seeded once into a workspace's .gitattributes with every
//! other line kept byte for byte, a half block refused, and the block appended last in the file's
//! own line ending.

use ctx_storage::sys::{is_file, lstat, path_of, readable};

const BEGIN: &[u8] = b"# contexture: begin LF line endings";
const END: &[u8] = b"# contexture: end LF line endings";
const ATTRS: [&[u8]; 6] = [
    b".contexture/** text=auto eol=lf",
    b"/AGENTS.md text=auto eol=lf",
    b"/AGENTS.workspace.md text=auto eol=lf",
    b"/AGENTS.local.md text=auto eol=lf",
    b"/CLAUDE.md text=auto eol=lf",
    b"/GEMINI.md text=auto eol=lf",
];

pub(crate) fn lf_block(eol: &[u8]) -> Vec<u8> {
    let mut b = Vec::new();
    b.extend_from_slice(BEGIN);
    b.extend_from_slice(eol);
    for a in ATTRS {
        b.extend_from_slice(a);
        b.extend_from_slice(eol);
    }
    b.extend_from_slice(END);
    b.extend_from_slice(eol);
    b
}

/// The .gitattributes bytes to write, or none when the block is already whole. A half block is a
/// refusal; the other lines stay byte for byte, and the block is appended in the file's own line
/// ending, last, with a separating newline when the file lacks a trailing one.
pub(crate) fn seed_lf(file: &[u8]) -> Result<Option<Vec<u8>>, u8> {
    if lstat(file).is_none() {
        return Ok(Some(lf_block(b"\n")));
    }
    if !is_file(file) {
        return Err(2);
    }
    let Some(content) = readable(file)
        .then(|| std::fs::read(path_of(file)).ok())
        .flatten()
    else {
        return Err(2);
    };
    let mut begin = false;
    let mut end = false;
    for raw in content.split(|&c| c == b'\n') {
        let raw = raw.strip_suffix(b"\r").unwrap_or(raw);
        if raw == BEGIN {
            begin = true;
        } else if raw == END {
            end = true;
        }
    }
    if begin {
        return if end { Ok(None) } else { Err(1) };
    }
    let eol: &[u8] = if content.windows(2).any(|w| w == b"\r\n") {
        b"\r\n"
    } else {
        b"\n"
    };
    let mut out = content;
    if !out.is_empty() && out.last() != Some(&b'\n') {
        out.extend_from_slice(eol);
    }
    out.extend_from_slice(&lf_block(eol));
    Ok(Some(out))
}
