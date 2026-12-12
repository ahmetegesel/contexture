//! The workspace file read the configuration family lacks: the file's text, its absence, or the
//! file that is there and cannot be read. The path is relative to the workspace root the store
//! carries; an absolute path is read as it is. Nothing here composes a sentence: the core names
//! the fault from the answer.

use ctx_core::contract::FileAnswer;
use ctx_storage::sys::{is_file, path_of, q, readable};

/// The file at a workspace-relative path: its text, absent when there is no regular file, or
/// unreadable when the file is there and cannot be opened.
pub fn read(root: &[u8], path: &[u8]) -> FileAnswer {
    let full = full(root, path);
    if !is_file(&full) {
        return FileAnswer::Absent;
    }
    if !readable(&full) {
        return FileAnswer::Unreadable;
    }
    match std::fs::read(path_of(&full)) {
        Ok(b) => FileAnswer::Text(b),
        Err(_) => FileAnswer::Unreadable,
    }
}

/// The path a workspace-relative name reads at: an absolute name as it is, a relative one under
/// the root.
pub fn full(root: &[u8], path: &[u8]) -> Vec<u8> {
    if absolute(path) {
        path.to_vec()
    } else {
        q(&[root, b"/", path])
    }
}

fn absolute(p: &[u8]) -> bool {
    p.first() == Some(&b'/') || (p.len() > 2 && p[1] == b':' && matches!(p[2], b'/' | b'\\'))
}
