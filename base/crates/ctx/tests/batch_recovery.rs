//! The posix driver's recovery of a batch whose writer died mid commit: the next writer of the
//! namespace rolls the stage back from its undo log under the namespace lock, then goes on;
//! a live writer's stage, another namespace's, and a stage holding no native log stay.
#![cfg(unix)]

use std::fs;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

fn workspace(name: &str) -> PathBuf {
    let w = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("batch-recovery").join(name);
    let _ = fs::remove_dir_all(&w);
    for (m, roots) in [("m", "root: data\nfallback_root: old"), ("n", "root: other")] {
        let d = w.join(".contexture/modules").join(m);
        fs::create_dir_all(&d).unwrap();
        fs::write(d.join("data"), format!("{roots}\nsuffix: .md\nkey: <a>/<rest...>\n")).unwrap();
    }
    fs::create_dir_all(w.join(".contexture/tmp")).unwrap();
    w
}

fn driver(w: &Path, args: &[&str], input: &str) -> Output {
    driver_with(w, args, input, &[])
}

fn driver_with(w: &Path, args: &[&str], input: &str, env: &[(&str, &str)]) -> Output {
    let mut c = Command::new(env!("CARGO_BIN_EXE_ctx"));
    c.arg0("driver").args(args).current_dir(w).env_clear().env("PWD", w).env("TMPDIR", w.join(".contexture/tmp"));
    c.envs(env.iter().copied());
    c.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = c.spawn().unwrap();
    std::io::Write::write_all(&mut child.stdin.take().unwrap(), input.as_bytes()).unwrap();
    child.wait_with_output().unwrap()
}

/// A pid no process holds: a child that already ended and was reaped.
fn dead_pid() -> u32 {
    let mut c = Command::new(env!("CARGO_BIN_EXE_ctx")).arg0("none").stderr(Stdio::null()).spawn().unwrap();
    let pid = c.id();
    c.wait().unwrap();
    pid
}

fn put(w: &Path, rel: &str, body: &str) {
    let p = w.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, body).unwrap();
}

/// Every file under the folder with its bytes, and every folder, relative to the workspace.
fn tree(w: &Path, rel: &str) -> Vec<(String, Option<String>)> {
    fn walk(base: &Path, p: &Path, out: &mut Vec<(String, Option<String>)>) {
        let Ok(rd) = fs::read_dir(p) else { return };
        for e in rd {
            let e = e.unwrap();
            let q = e.path();
            let r = q.strip_prefix(base).unwrap().to_string_lossy().into_owned();
            if q.is_dir() {
                out.push((r, None));
                walk(base, &q, out);
            } else {
                out.push((r, Some(fs::read_to_string(&q).unwrap())));
            }
        }
    }
    let mut out = Vec::new();
    walk(w, &w.join(rel), &mut out);
    out.sort();
    out
}

/// A stage as a writer leaves it: its log under the marker, its backups, its staged values.
fn stage(w: &Path, tail: &str, marker: &str, log: &str, files: &[(&str, &str)]) -> PathBuf {
    let s = w.join(".contexture/tmp").join(format!("store-batch.{tail}"));
    fs::create_dir_all(&s).unwrap();
    fs::write(s.join(marker), log).unwrap();
    for (n, body) in files {
        fs::write(s.join(n), body).unwrap();
    }
    s
}

fn head(pid: u32, ns: &str, w: &Path) -> String {
    format!("posix-batch 1 {pid} {ns} {}\n", w.display())
}

const LOG: &str = "d - data/y\np bak.1 data/x/old.md\np - data/y/new.md\nx bak.2 data/x/gone.md\np - data/x/old.md\n";

/// The namespace before the batch, then the batch's every act taken: old.md replaced twice,
/// y/new.md made in a folder the batch made, gone.md deleted.
fn crashed(name: &str, pid: u32, log: &str) -> (PathBuf, Vec<(String, Option<String>)>, PathBuf) {
    let w = workspace(name);
    put(&w, "data/x/old.md", "old\n");
    put(&w, "data/x/gone.md", "gone\n");
    put(&w, "data/k/keep.md", "keep\n");
    let before = tree(&w, "data");
    let s = stage(&w, "AbCd12", "log", &format!("{}{log}", head(pid, "m", &w)), &[("bak.1", "old\n"), ("bak.2", "gone\n")]);
    put(&w, "data/x/old.md", "new again\n");
    put(&w, "data/y/new.md", "new\n");
    fs::remove_file(w.join("data/x/gone.md")).unwrap();
    // the lock the dead writer held
    fs::create_dir_all(w.join(".contexture/tmp/locks/store-m.lock")).unwrap();
    fs::write(w.join(".contexture/tmp/locks/store-m.lock/pid"), format!("{pid}\n")).unwrap();
    (w, before, s)
}

fn plus(before: &[(String, Option<String>)], extra: &[(&str, Option<&str>)]) -> Vec<(String, Option<String>)> {
    let mut v = before.to_vec();
    v.extend(extra.iter().map(|(p, b)| (p.to_string(), b.map(str::to_string))));
    v.sort();
    v
}

#[test]
fn the_next_put_rolls_a_dead_writers_batch_back_then_lands() {
    let (w, before, s) = crashed("dead-put", dead_pid(), LOG);
    let o = driver(&w, &["store.put", "m", "z/q"], "q\n");
    assert_eq!(o.status.code(), Some(0), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(o.stderr.is_empty(), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(tree(&w, "data"), plus(&before, &[("data/z", None), ("data/z/q.md", Some("q\n"))]));
    assert!(!s.exists(), "the stage is removed");
    assert!(!w.join(".contexture/tmp/locks/store-m.lock").exists(), "no lock is left");
}

#[test]
fn every_writer_rolls_it_back_first() {
    for (name, args, input) in [
        ("dead-delete", vec!["store.delete", "m", "k/keep"], ""),
        ("dead-batch", vec!["store.batch", "m"], "action=put\nkey=k/b\nvalue_b64=Yg==\n"),
        ("dead-sweep", vec!["storage.sweep", "m", "--delete"], ""),
    ] {
        let (w, before, s) = crashed(name, dead_pid(), LOG);
        let o = driver(&w, &args, input);
        assert_eq!(o.status.code(), Some(0), "{name}: {}", String::from_utf8_lossy(&o.stderr));
        let after = tree(&w, "data");
        let want = match name {
            "dead-delete" => before.iter().filter(|(p, _)| p != "data/k/keep.md" && p != "data/k").cloned().collect(),
            "dead-batch" => plus(&before, &[("data/k/b.md", Some("b"))]),
            _ => before.clone(),
        };
        assert_eq!(after, want, "{name}");
        assert!(!s.exists(), "{name}: the stage is removed");
    }
    let (w, before, s) = crashed("dead-promote", dead_pid(), LOG);
    put(&w, "old/p/a.md", "a\n");
    let o = driver(&w, &["store.promote", "m", "p/"], "");
    assert_eq!(o.status.code(), Some(0), "promote: {}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(tree(&w, "data"), plus(&before, &[("data/p", None), ("data/p/a.md", Some("a\n"))]));
    assert!(!s.exists() && !w.join("old").exists(), "promote: the stage is removed, the emptied fallback root too");
}

#[test]
fn a_torn_last_record_rolls_back_only_what_the_records_name() {
    let w = workspace("torn");
    put(&w, "data/x/old.md", "old\n");
    let s = stage(&w, "Torn01", "log", &format!("{}p bak.1 data/x/old.md\np - data/y/n", head(dead_pid(), "m", &w)), &[("bak.1", "old\n")]);
    put(&w, "data/x/old.md", "new\n");
    put(&w, "data/y/n.md", "kept\n");
    let o = driver(&w, &["store.put", "m", "z/q"], "q\n");
    assert_eq!(o.status.code(), Some(0), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(fs::read_to_string(w.join("data/x/old.md")).unwrap(), "old\n");
    assert_eq!(fs::read_to_string(w.join("data/y/n.md")).unwrap(), "kept\n", "a torn record names nothing");
    assert!(!s.exists());
}

#[test]
fn a_committed_batch_keeps_its_values_and_finishes_its_prune() {
    let w = workspace("done");
    put(&w, "data/x/old.md", "new\n");
    put(&w, "data/k/keep.md", "keep\n");
    fs::create_dir_all(w.join("data/e/f")).unwrap();
    let s = stage(&w, "Done01", "done", &format!("{}p bak.1 data/x/old.md\nx bak.2 data/e/f/gone.md\n", head(dead_pid(), "m", &w)), &[("bak.1", "old\n"), ("bak.2", "gone\n")]);
    let o = driver(&w, &["store.put", "m", "z/q"], "q\n");
    assert_eq!(o.status.code(), Some(0), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(fs::read_to_string(w.join("data/x/old.md")).unwrap(), "new\n");
    assert!(!w.join("data/e").exists(), "the delete's emptied folders are pruned");
    assert!(!s.exists());
}

#[test]
fn a_live_writers_stage_another_namespaces_and_a_foreign_folder_stay() {
    let (w, _, _) = crashed("live", std::process::id(), LOG);
    let live_tree = tree(&w, "data");
    let other = stage(&w, "Other1", "log", &format!("{}p - other/a/b.md\n", head(dead_pid(), "n", &w)), &[]);
    let elsewhere = stage(&w, "Elsew1", "log", &format!("posix-batch 1 {} m /another/workspace\np - data/k/keep.md\n", dead_pid()), &[]);
    let foreign = stage(&w, "Shell1", "undo", "data/k/keep.md\n", &[("man", "1\n")]);
    fs::remove_dir_all(w.join(".contexture/tmp/locks")).unwrap();
    let o = driver(&w, &["store.put", "m", "z/q"], "q\n");
    assert_eq!(o.status.code(), Some(0), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(tree(&w, "data"), plus(&live_tree, &[("data/z", None), ("data/z/q.md", Some("q\n"))]), "a live writer's batch is never rolled back");
    for s in ["AbCd12", "Other1", "Elsew1", "Shell1"] {
        assert!(w.join(".contexture/tmp").join(format!("store-batch.{s}")).is_dir(), "{s} stays");
    }
    assert!(other.join("log").is_file() && elsewhere.join("log").is_file() && foreign.join("undo").is_file());
}

#[test]
fn a_stage_that_cannot_be_rolled_back_stays_and_refuses_the_write() {
    use std::os::unix::fs::PermissionsExt;
    let (w, _, s) = crashed("stuck", dead_pid(), LOG);
    fs::set_permissions(w.join("data/x"), fs::Permissions::from_mode(0o500)).unwrap();
    let o = driver(&w, &["store.put", "m", "z/q"], "q\n");
    fs::set_permissions(w.join("data/x"), fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(o.status.code(), Some(2));
    assert_eq!(String::from_utf8_lossy(&o.stderr), "store.put: error: the batch a dead writer left in namespace 'm' cannot be rolled back (ERR_STORAGE_WRITE)\n");
    assert!(s.join("log").is_file(), "the stage keeps its log for the next writer");
    assert!(!w.join("data/z").exists(), "nothing of the refused write lands");
    let o = driver(&w, &["store.put", "m", "z/q"], "q\n");
    assert_eq!(o.status.code(), Some(0), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(fs::read_to_string(w.join("data/x/old.md")).unwrap(), "old\n");
    assert!(!s.exists());
}

#[test]
fn a_data_read_settles_a_dead_writers_batch_first() {
    for (name, args, input) in [
        ("read-get", vec!["store.get", "m", "x/old"], ""),
        ("read-list", vec!["store.list", "m"], ""),
        ("read-scan", vec!["store.scan", "m"], ""),
        ("read-search", vec!["store.search", "m", "exact", "10"], "query=old\n"),
    ] {
        let (w, before, s) = crashed(name, dead_pid(), LOG);
        let o = driver(&w, &args, input);
        assert_eq!(o.status.code(), Some(0), "{name}: {}", String::from_utf8_lossy(&o.stderr));
        assert_eq!(tree(&w, "data"), before, "{name}");
        assert!(!s.exists(), "{name}: the stage is removed");
        assert!(!w.join(".contexture/tmp/locks/store-m.lock").exists(), "{name}: no lock is left");
    }
}

#[test]
fn a_read_leaves_the_batch_to_a_live_lock_holder_and_the_probes_write_nothing() {
    let (w, _, s) = crashed("read-held", dead_pid(), LOG);
    let partial = tree(&w, "data");
    fs::write(w.join(".contexture/tmp/locks/store-m.lock/pid"), format!("{}\n", std::process::id())).unwrap();
    let o = driver(&w, &["store.get", "m", "x/old"], "");
    assert_eq!(o.status.code(), Some(0), "{}", String::from_utf8_lossy(&o.stderr));
    assert_eq!(tree(&w, "data"), partial, "the live holder settles it once it wins");
    assert!(s.join("log").is_file());
    fs::remove_dir_all(w.join(".contexture/tmp/locks")).unwrap();
    for args in [vec!["storage.health", "m"], vec!["storage.leftovers", "m"], vec!["storage.sweep", "m", "--dry-run"]] {
        let o = driver(&w, &args, "");
        assert_eq!(o.status.code(), Some(0), "{args:?}: {}", String::from_utf8_lossy(&o.stderr));
        assert_eq!(tree(&w, "data"), partial, "{args:?} writes nothing");
        assert!(s.join("log").is_file(), "{args:?} leaves the stage");
    }
}

#[test]
fn a_data_read_in_help_mode_settles_nothing() {
    for args in [vec!["store.get", "m", "x/old"], vec!["store.list", "m"], vec!["store.scan", "m"]] {
        let (w, _, s) = crashed("read-help", dead_pid(), LOG);
        let partial = tree(&w, "data");
        let o = driver_with(&w, &args, "", &[("CTX_HELP", "1")]);
        assert_eq!(o.status.code(), Some(0), "{args:?}: {}", String::from_utf8_lossy(&o.stderr));
        assert_eq!(tree(&w, "data"), partial, "{args:?}: help writes nothing");
        assert!(s.join("log").is_file(), "{args:?}: the stage stays");
        assert!(w.join(".contexture/tmp/locks/store-m.lock/pid").is_file(), "{args:?}: the dead writer's lock stays");
    }
}

#[test]
fn a_stage_written_under_another_spelling_of_the_workspace_is_this_workspaces() {
    let (w, before, s) = crashed("spelled", dead_pid(), LOG);
    let link = w.with_file_name("spelled-link");
    let _ = fs::remove_file(&link);
    std::os::unix::fs::symlink(&w, &link).unwrap();
    let o = driver(&link, &["store.put", "m", "x/old"], "later\n");
    assert_eq!(o.status.code(), Some(0), "{}", String::from_utf8_lossy(&o.stderr));
    assert!(!s.exists(), "the call under the link's spelling settles the stage");
    let o = driver(&w, &["store.put", "m", "z/q"], "q\n");
    assert_eq!(o.status.code(), Some(0), "{}", String::from_utf8_lossy(&o.stderr));
    let want: Vec<_> = plus(&before, &[("data/z", None), ("data/z/q.md", Some("q\n"))]).into_iter().map(|(p, b)| if p == "data/x/old.md" { (p, Some("later\n".into())) } else { (p, b) }).collect();
    assert_eq!(tree(&w, "data"), want, "no rollback runs over the later write");
    fs::remove_file(&link).unwrap();
}

#[test]
fn a_data_read_makes_no_scratch_folder_to_look_for_a_stage() {
    let w = workspace("read-no-scratch");
    put(&w, "data/x/old.md", "old\n");
    fs::remove_dir_all(w.join(".contexture/tmp")).unwrap();
    for args in [vec!["store.get", "m", "x/old"], vec!["store.list", "m"], vec!["store.scan", "m"]] {
        let o = driver(&w, &args, "");
        assert_eq!(o.status.code(), Some(0), "{args:?}: {}", String::from_utf8_lossy(&o.stderr));
        assert!(!w.join(".contexture/tmp").exists(), "{args:?} made the drawer's scratch folder");
    }
}
