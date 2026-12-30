//! The record data entry's workspace discovery: CTX_STORE_ROOT names the workspace when set,
//! else the drawer is walked from the working folder, and the argv0 module path names the
//! namespace; the entry reads and writes through the opened storage with no resolver.

#![cfg(test)]

mod support;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn data_binary(root: &Path) -> PathBuf {
    let dir = root.join(".contexture/modules/unit/scripts");
    fs::create_dir_all(&dir).expect("the scripts folder");
    fs::write(
        root.join(".contexture/modules/unit/module"),
        b"# summary: unit\n",
    )
    .expect("the unit module manifest");
    let name = if cfg!(windows) { "data.exe" } else { "data" };
    let dest = dir.join(name);
    let src = support::ctx_binary();
    if fs::hard_link(&src, &dest).is_err() {
        fs::copy(&src, &dest).expect("the data entry copy");
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&dest, fs::Permissions::from_mode(0o755)).expect("the data entry mode");
    }
    dest
}

fn run_data(bin: &Path, cwd: &Path, env_root: Option<&Path>) -> (String, String, i32) {
    let mut c = Command::new(bin);
    c.arg("session.load")
        .arg("u")
        .current_dir(cwd)
        .env("PWD", cwd)
        .env("LC_ALL", "C")
        .env_remove("CTX_STORE_WORKSPACE");
    match env_root {
        Some(root) => c.env("CTX_STORE_ROOT", root),
        None => c.env_remove("CTX_STORE_ROOT"),
    };
    let out = c.output().expect("the data entry runs");
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
        out.status.code().unwrap_or(-1),
    )
}

#[test]
fn the_data_entry_finds_the_workspace_by_store_root_and_by_the_drawer_walk() {
    let root = support::root("data-entry-discovery");
    support::ok(
        &root,
        "session.create",
        "u",
        &[],
        &[
            ("objective", "data entry discovery unit"),
            ("attention", "the fixture"),
        ],
    );
    let expected = support::ok(&root, "session.load", "u", &[], &[]);
    let bin = data_binary(&root);
    let elsewhere = root.join("elsewhere");
    fs::create_dir_all(&elsewhere).expect("the other folder");
    let (out, err, rc) = run_data(&bin, &elsewhere, Some(&root));
    assert_eq!(rc, 0, "store-root rc, stderr: {err}");
    assert_eq!(err, "", "store-root stderr");
    assert_eq!(out, expected, "store-root answer");
    let (out, err, rc) = run_data(&bin, &root, None);
    assert_eq!(rc, 0, "drawer-walk rc, stderr: {err}");
    assert_eq!(err, "", "drawer-walk stderr");
    assert_eq!(out, expected, "drawer-walk answer");
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("source folder") {
        let path = entry.expect("source entry").path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

#[test]
fn the_workspace_discovery_edge_lives_in_the_record_entry_and_not_the_loop() {
    let record_lib = include_str!("../src/lib.rs");
    assert!(record_lib.contains("fn store_root() -> Vec<u8>"));
    assert!(record_lib.contains("env_bytes(\"CTX_STORE_ROOT\")"));
    assert!(record_lib.contains("ctx_storage::drawer::find(&shell_pwd())"));
    assert!(record_lib.contains("ctx_storage::drawer::locate(&shell_pwd())"));
    let mut files = Vec::new();
    rust_files(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../ctx-loop/src"),
        &mut files,
    );
    assert!(files.len() >= 15, "the loop source walk");
    for file in files {
        let src = fs::read_to_string(&file).expect("loop source read");
        for banned in ["env_bytes(", "shell_pwd(", "std::env"] {
            assert!(!src.contains(banned), "{} names {banned}", file.display());
        }
    }
}
