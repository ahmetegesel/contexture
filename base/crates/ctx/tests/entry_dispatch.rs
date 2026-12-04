//! The binary's dispatch: an invoked name no placed entry carries refuses with one line naming
//! the entries and rc 2, before any drawer or argument is read.
// clippy reads the file as test code, so the test allowances cover its helper functions
#![cfg(test)]
#![cfg(unix)]

use std::fs;
use std::path::PathBuf;
use std::process::Command;

/// A scratch folder under the crate's target tmp, recreated empty.
fn scratch(name: &str) -> PathBuf {
    let w = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("entry-dispatch")
        .join(name);
    let _ = fs::remove_dir_all(&w);
    fs::create_dir_all(&w).unwrap();
    w
}

#[test]
fn an_unnamed_entry_refuses_naming_the_entries_rc_2() {
    let w = scratch("unnamed");
    let link = w.join("no-such-entry");
    std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_ctx"), &link).unwrap();
    let o = Command::new(&link).current_dir(&w).output().unwrap();
    assert_eq!(o.status.code(), Some(2));
    assert_eq!(
        String::from_utf8_lossy(&o.stderr).into_owned(),
        concat!(
            "ctx: no native entry is named 'no-such-entry' (the entries: ",
            "ctx, store-data, driver, driver-resolver, store-clear, store-move, ",
            "driver-behavior, data)\n"
        )
    );
    assert!(o.stdout.is_empty());
}
