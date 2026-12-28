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
