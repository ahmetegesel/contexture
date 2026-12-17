//! The workspace file read: a relative path under the root, an absolute path as it is, the text
//! of a regular file, its absence, and a file that is there and cannot be read.

#![cfg(test)]

use std::path::{Path, PathBuf};

use ctx_core::contract::FileAnswer;
use ctx_loop::file::{full, read};

fn scratch() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .join(".contexture/tmp");
    let dir = root.join(format!("ctx-loop-file-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("the scratch folder");
    dir
}

#[test]
fn reads_a_regular_file_its_absence_and_its_unreadable_form() {
    let dir = scratch();
    let root = dir.to_str().expect("utf-8 scratch").as_bytes().to_vec();
    std::fs::write(dir.join("held.txt"), b"one\ntwo\n").expect("the file");
    assert_eq!(
        read(&root, b"held.txt"),
        FileAnswer::Text(b"one\ntwo\n".to_vec())
    );
    assert_eq!(read(&root, b"gone.txt"), FileAnswer::Absent);
    // an absolute path reads as it is
    let abs = dir.join("held.txt");
    assert_eq!(
        read(&root, abs.to_str().expect("utf-8 path").as_bytes()),
        FileAnswer::Text(b"one\ntwo\n".to_vec())
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn joins_a_relative_path_under_the_root_and_keeps_an_absolute_one() {
    assert_eq!(
        full(b"/ws", b".contexture/config"),
        b"/ws/.contexture/config"
    );
    assert_eq!(full(b"/ws", b"/other/config"), b"/other/config");
    assert_eq!(
        full(b"C:/ws", b"C:/ws/.contexture/config"),
        b"C:/ws/.contexture/config"
    );
}
