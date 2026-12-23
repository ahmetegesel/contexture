//! The product file driver reads no environment value for its name or its place: with
//! CTX_DRIVER_NAME and CTX_DRIVER_PLACE set to other values, `ctx unit bootstrap` and
//! `ctx unit list` answer and store exactly as with them unset, with no folder placed inside or
//! outside the workspace.
#![cfg(test)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("the fixture folder");
    for entry in fs::read_dir(from).expect("the source folder") {
        let entry = entry.expect("the source entry");
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), &target).expect("the copied fixture file");
        }
    }
}

/// Places one entry of the built program beside the workspace's tools, as the build places it.
fn place_tool(ws: &Path, rel: &str) {
    let suffix = if cfg!(windows) { ".exe" } else { "" };
    let dest = ws.join(".contexture").join(format!("{rel}{suffix}"));
    fs::create_dir_all(dest.parent().expect("the tool folder")).expect("the tool folder");
    let tmp = dest.with_file_name(format!(
        ".{}.tmp.{}",
        dest.file_name().expect("the tool name").to_string_lossy(),
        std::process::id()
    ));
    fs::copy(env!("CARGO_BIN_EXE_ctx"), &tmp).expect("the placed tool copy");
    #[cfg(windows)]
    {
        let _ = fs::remove_file(&dest);
    }
    fs::rename(&tmp, &dest).expect("the placed tool rename");
}

/// A fresh workspace holding the modules and the placed tools the unit verbs start.
fn workspace(case: &str) -> (PathBuf, PathBuf) {
    let holder = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("driver-environment")
        .join(case);
    let _ = fs::remove_dir_all(&holder);
    let ws = holder.join("ws");
    let drawer = ws.join(".contexture");
    fs::create_dir_all(&drawer).expect("the workspace drawer");
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.contexture/modules");
    copy_tree(&src, &drawer.join("modules"));
    fs::write(drawer.join("config"), "record.format: 1\n").expect("the workspace config");
    fs::create_dir_all(drawer.join("tmp")).expect("the workspace scratch");
    for rel in [
        "storage/scripts/driver-resolver",
        "storage/scripts/store-data",
        "storage/drivers/posix/driver",
        "modules/unit/scripts/data",
    ] {
        place_tool(&ws, rel);
    }
    (holder, ws)
}

fn run(ws: &Path, args: &[&str], env: &[(&str, &str)]) -> Output {
    let mut c = Command::new(env!("CARGO_BIN_EXE_ctx"));
    c.args(args)
        .current_dir(ws)
        .env_clear()
        .env("PWD", ws)
        .env("TMPDIR", ws.join(".contexture/tmp"))
        .env("CTX_CEILING_DIRECTORIES", ws)
        .env("LC_ALL", "C")
        .envs(env.iter().copied())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    c.output().expect("the ctx run")
}

/// Every file the record stored under the workspace, its relative path and bytes; the copied
/// tools and the scratch folder are the fixture's own, not the record's.
fn stored_files(ws: &Path) -> Vec<(String, Vec<u8>)> {
    fn walk(base: &Path, p: &Path, out: &mut Vec<(String, Vec<u8>)>) {
        let Ok(rd) = fs::read_dir(p) else { return };
        for entry in rd {
            let entry = entry.expect("the stored entry");
            let q = entry.path();
            let rel = q
                .strip_prefix(base)
                .expect("the stored path")
                .to_string_lossy()
                .replace('\\', "/");
            if q.is_dir() {
                walk(base, &q, out);
            } else if !rel.starts_with(".contexture/tmp/")
                && !rel.starts_with(".contexture/storage/")
                && !rel.starts_with(".contexture/modules/unit/scripts/")
            {
                out.push((rel, fs::read(&q).expect("the stored file")));
            }
        }
    }
    let mut out = Vec::new();
    walk(ws, ws, &mut out);
    out.sort();
    out
}

type Readings = (
    (Option<i32>, Vec<u8>, Vec<u8>),
    (Option<i32>, Vec<u8>, Vec<u8>),
);

fn probe(case: &str, env: &[(&str, &str)]) -> (PathBuf, PathBuf, Readings, Vec<(String, Vec<u8>)>) {
    let (holder, ws) = workspace(case);
    let bootstrap = run(
        &ws,
        &["unit", "bootstrap", "probe", "probe the driver environment"],
        env,
    );
    let list = run(&ws, &["unit", "list"], env);
    let readings = (
        (bootstrap.status.code(), bootstrap.stdout, bootstrap.stderr),
        (list.status.code(), list.stdout, list.stderr),
    );
    let files = stored_files(&ws);
    (holder, ws, readings, files)
}

#[test]
fn the_driver_entry_reads_no_environment_value_for_its_name_or_place() {
    let (base_holder, base_ws, expected_readings, expected_files) = probe("unset", &[]);
    let ((base_rc, _, base_err), (list_rc, list_out, list_err)) = &expected_readings;
    assert_eq!(
        *base_rc,
        Some(0),
        "bootstrap stderr: {}",
        String::from_utf8_lossy(base_err)
    );
    assert_eq!(
        *list_rc,
        Some(0),
        "list stderr: {}",
        String::from_utf8_lossy(list_err)
    );
    assert!(
        String::from_utf8_lossy(list_out).contains("probe"),
        "list output names the bootstrapped unit: {}",
        String::from_utf8_lossy(list_out)
    );
    assert!(
        !expected_files.is_empty(),
        "bootstrap stores the unit's files"
    );
    let _ = fs::remove_dir_all(&base_holder);
    let _ = base_ws;

    for (case, env, outside) in [
        (
            "place-elsewhere",
            &[("CTX_DRIVER_PLACE", "elsewhere")][..],
            "elsewhere",
        ),
        (
            "place-parent",
            &[("CTX_DRIVER_PLACE", "../out")][..],
            "../out",
        ),
        ("name-other", &[("CTX_DRIVER_NAME", "other")][..], ""),
    ] {
        let (holder, _ws, readings, files) = probe(case, env);
        assert_eq!(readings, expected_readings, "{case}");
        assert_eq!(files, expected_files, "{case}");
        if outside == "elsewhere" {
            assert!(
                !holder.join("ws/elsewhere").exists(),
                "{case}: no place folder is made inside the workspace"
            );
        }
        if outside == "../out" {
            assert!(
                !holder.join("out").exists(),
                "{case}: no folder is made outside the workspace"
            );
        }
        let _ = fs::remove_dir_all(&holder);
    }
}
