//! The posix driver's recovery of a batch whose writer died mid commit: the next writer of the
//! namespace rolls the stage back from its undo log under the namespace lock, then goes on;
//! a live writer's stage holding its header alone, another namespace's, and a stage holding no
//! native log stay; a stage holding records under a live pid refuses the write and stays.
// clippy reads the file as test code, so the test allowances cover its helper functions
#![cfg(test)]
#![cfg(any(unix, windows))]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
#[cfg(windows)]
use std::sync::atomic::{AtomicUsize, Ordering};
#[cfg(windows)]
use std::time::Duration;

#[cfg(windows)]
static NEXT: AtomicUsize = AtomicUsize::new(0);

/// The entry named as the shell names it: a copy of this binary under that name on Windows,
/// where arg0 cannot name an entry.
#[cfg(unix)]
fn entry(name: &str) -> Command {
    use std::os::unix::process::CommandExt;
    let mut c = Command::new(env!("CARGO_BIN_EXE_ctx"));
    c.arg0(name);
    c
}

#[cfg(windows)]
fn entry(name: &str) -> Command {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("batch-recovery-bin");
    fs::create_dir_all(&dir).unwrap();
    let exe = dir.join(format!("{name}.exe"));
    if !exe.exists() {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let tmp = dir.join(format!(".{name}.tmp.{}.{n}", std::process::id()));
        fs::copy(env!("CARGO_BIN_EXE_ctx"), &tmp).unwrap();
        if fs::rename(&tmp, &exe).is_err() {
            let _ = fs::remove_file(&tmp);
        }
    }
    Command::new(exe)
}

fn workspace(name: &str) -> PathBuf {
    let w = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("batch-recovery")
        .join(name);
    let _ = fs::remove_dir_all(&w);
    for (m, roots) in [
        ("m", "root: data\nfallback_root: old"),
        ("n", "root: other"),
    ] {
        let d = w.join(".contexture/modules").join(m);
        fs::create_dir_all(&d).unwrap();
        fs::write(
            d.join("data"),
            format!("{roots}\nsuffix: .md\nkey: <a>/<rest...>\n"),
        )
        .unwrap();
    }
    fs::create_dir_all(w.join(".contexture/tmp")).unwrap();
    fs::write(w.join(".contexture/config"), "record.format: 1\n").unwrap();
    w
}

fn driver(w: &Path, args: &[&str], input: &str) -> Output {
    driver_with(w, args, input, &[])
}

fn driver_with(w: &Path, args: &[&str], input: &str, env: &[(&str, &str)]) -> Output {
    let mut c = entry("driver");
    c.args(args)
        .current_dir(w)
        .env_clear()
        .env("PWD", w)
        .env("TMPDIR", w.join(".contexture/tmp"));
    c.envs(env.iter().copied());
    c.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = c.spawn().unwrap();
    // a refused call may end before it reads its payload, so a closed pipe here is the refusal's,
    // never the test's
    match std::io::Write::write_all(&mut child.stdin.take().unwrap(), input.as_bytes()) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::BrokenPipe => {}
        Err(e) => panic!("cannot write the driver's payload: {e}"),
    }
    child.wait_with_output().unwrap()
}

/// A pid no process holds: a child that already ended and was reaped.
fn dead_pid() -> u32 {
    let mut c = entry("none").stderr(Stdio::null()).spawn().unwrap();
    let pid = c.id();
    c.wait().unwrap();
    pid
}

/// A live process the test ends at will: a batch of a workspace of its own, held reading its
/// payload; its end refuses the empty payload and leaves nothing behind.
fn held(name: &str) -> Child {
    let w = workspace(name);
    let mut c = entry("driver");
    c.args(["store.batch", "m"])
        .current_dir(&w)
        .env_clear()
        .env("PWD", &w)
        .env("TMPDIR", w.join(".contexture/tmp"));
    c.stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    c.spawn().unwrap()
}

fn end(mut c: Child) {
    drop(c.stdin.take());
    c.wait().unwrap();
}

fn refusal(fname: &str, pid: u32) -> String {
    format!("{fname}: error: the namespace 'm' holds a batch whose writer pid {pid} is live but holds no lock, so it is left as it is; retry once that process ends (ERR_STORAGE_LOCKED)\n")
}

/// The batch stages of the drawer's scratch folder, by name.
fn stage_names(w: &Path) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(w.join(".contexture/tmp"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with("store-batch."))
        .collect();
    v.sort();
    v
}

fn put(w: &Path, rel: &str, body: &str) {
    let p = w.join(rel);
    fs::create_dir_all(p.parent().unwrap()).unwrap();
    fs::write(p, body).unwrap();
}

/// Whether a mode can deny this test's writer: root and some ACLs write a 0o555 folder
/// anyway, so the mode is a precondition, not an assumption, and a runner the mode cannot
/// deny skips the case instead of reading a false red.
#[cfg(unix)]
fn mode_denies_writes(dir: &Path) -> bool {
    let probe = dir.join(".mode-probe");
    match fs::write(&probe, b"") {
        Ok(()) => {
            let _ = fs::remove_file(&probe);
            false
        }
        Err(_) => true,
    }
}

/// Every file under the folder with its bytes, and every folder, relative to the workspace.
fn tree(w: &Path, rel: &str) -> Vec<(String, Option<String>)> {
    fn walk(base: &Path, p: &Path, out: &mut Vec<(String, Option<String>)>) {
        let Ok(rd) = fs::read_dir(p) else { return };
        for e in rd {
            let e = e.unwrap();
            let q = e.path();
            let r = q
                .strip_prefix(base)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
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
    let s = w
        .join(".contexture/tmp")
        .join(format!("store-batch.{tail}"));
    fs::create_dir_all(&s).unwrap();
    fs::write(s.join(marker), log).unwrap();
    for (n, body) in files {
        fs::write(s.join(n), body).unwrap();
    }
    s
}

fn head(pid: u32, ns: &str, w: &Path) -> String {
    format!(
        "posix-batch 1 {pid} {ns} {}\n",
        String::from_utf8_lossy(&ctx_storage::sys::os_bytes(w.as_os_str()))
    )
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
    let s = stage(
        &w,
        "AbCd12",
        "log",
        &format!("{}{log}", head(pid, "m", &w)),
        &[("bak.1", "old\n"), ("bak.2", "gone\n")],
    );
    put(&w, "data/x/old.md", "new again\n");
    put(&w, "data/y/new.md", "new\n");
    fs::remove_file(w.join("data/x/gone.md")).unwrap();
    // the lock the dead writer held
    fs::create_dir_all(w.join(".contexture/tmp/locks/store-m.lock")).unwrap();
    fs::write(
        w.join(".contexture/tmp/locks/store-m.lock/pid"),
        format!("{pid}\n"),
    )
    .unwrap();
    (w, before, s)
}

fn plus(
    before: &[(String, Option<String>)],
    extra: &[(&str, Option<&str>)],
) -> Vec<(String, Option<String>)> {
    let mut v = before.to_vec();
    v.extend(
        extra
            .iter()
            .map(|(p, b)| (p.to_string(), b.map(str::to_string))),
    );
    v.sort();
    v
}

#[test]
fn the_next_put_rolls_a_dead_writers_batch_back_then_lands() {
    let (w, before, s) = crashed("dead-put", dead_pid(), LOG);
    let o = driver(&w, &["store.put", "m", "z/q"], "q\n");
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert!(
        o.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert_eq!(
        tree(&w, "data"),
        plus(&before, &[("data/z", None), ("data/z/q.md", Some("q\n"))])
    );
    assert!(!s.exists(), "the stage is removed");
    assert!(
        !w.join(".contexture/tmp/locks/store-m.lock").exists(),
        "no lock is left"
    );
}

#[test]
fn every_writer_rolls_it_back_first() {
    for (name, args, input) in [
        ("dead-delete", vec!["store.delete", "m", "k/keep"], ""),
        (
            "dead-batch",
            vec!["store.batch", "m"],
            "action=put\nkey=k/b\nvalue_b64=Yg==\n",
        ),
        ("dead-sweep", vec!["storage.sweep", "m", "--delete"], ""),
    ] {
        let (w, before, s) = crashed(name, dead_pid(), LOG);
        let o = driver(&w, &args, input);
        assert_eq!(
            o.status.code(),
            Some(0),
            "{name}: {}",
            String::from_utf8_lossy(&o.stderr)
        );
        let after = tree(&w, "data");
        let want = match name {
            "dead-delete" => before
                .iter()
                .filter(|(p, _)| p != "data/k/keep.md" && p != "data/k")
                .cloned()
                .collect(),
            "dead-batch" => plus(&before, &[("data/k/b.md", Some("b"))]),
            _ => before.clone(),
        };
        assert_eq!(after, want, "{name}");
        assert!(!s.exists(), "{name}: the stage is removed");
    }
    let (w, before, s) = crashed("dead-promote", dead_pid(), LOG);
    put(&w, "old/p/a.md", "a\n");
    let o = driver(&w, &["store.promote", "m", "p/"], "");
    assert_eq!(
        o.status.code(),
        Some(0),
        "promote: {}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert_eq!(
        tree(&w, "data"),
        plus(&before, &[("data/p", None), ("data/p/a.md", Some("a\n"))])
    );
    assert!(
        !s.exists() && !w.join("old").exists(),
        "promote: the stage is removed, the emptied fallback root too"
    );
}

#[test]
fn a_torn_last_record_rolls_back_only_what_the_records_name() {
    let w = workspace("torn");
    put(&w, "data/x/old.md", "old\n");
    let s = stage(
        &w,
        "Torn01",
        "log",
        &format!(
            "{}p bak.1 data/x/old.md\np - data/y/n",
            head(dead_pid(), "m", &w)
        ),
        &[("bak.1", "old\n")],
    );
    put(&w, "data/x/old.md", "new\n");
    put(&w, "data/y/n.md", "kept\n");
    let o = driver(&w, &["store.put", "m", "z/q"], "q\n");
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert_eq!(
        fs::read_to_string(w.join("data/x/old.md")).unwrap(),
        "old\n"
    );
    assert_eq!(
        fs::read_to_string(w.join("data/y/n.md")).unwrap(),
        "kept\n",
        "a torn record names nothing"
    );
    assert!(!s.exists());
}

#[test]
fn a_committed_batch_keeps_its_values_and_finishes_its_prune() {
    let w = workspace("done");
    put(&w, "data/x/old.md", "new\n");
    put(&w, "data/k/keep.md", "keep\n");
    fs::create_dir_all(w.join("data/e/f")).unwrap();
    let s = stage(
        &w,
        "Done01",
        "done",
        &format!(
            "{}p bak.1 data/x/old.md\nx bak.2 data/e/f/gone.md\n",
            head(dead_pid(), "m", &w)
        ),
        &[("bak.1", "old\n"), ("bak.2", "gone\n")],
    );
    let o = driver(&w, &["store.put", "m", "z/q"], "q\n");
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert_eq!(
        fs::read_to_string(w.join("data/x/old.md")).unwrap(),
        "new\n"
    );
    assert!(
        !w.join("data/e").exists(),
        "the delete's emptied folders are pruned"
    );
    assert!(!s.exists());
}

#[test]
fn a_live_writers_stage_another_namespaces_and_a_foreign_folder_stay() {
    let w = workspace("live");
    put(&w, "data/x/old.md", "old\n");
    put(&w, "data/k/keep.md", "keep\n");
    let before = tree(&w, "data");
    // a live writer still staging, or waiting for the lock: its log holds the header alone
    let live = stage(
        &w,
        "AbCd12",
        "log",
        &head(std::process::id(), "m", &w),
        &[("val.1", "staged\n")],
    );
    let live_stage = tree(&w, ".contexture/tmp/store-batch.AbCd12");
    let other = stage(
        &w,
        "Other1",
        "log",
        &format!("{}p - other/a/b.md\n", head(dead_pid(), "n", &w)),
        &[],
    );
    let elsewhere = stage(
        &w,
        "Elsew1",
        "log",
        &format!(
            "posix-batch 1 {} m /another/workspace\np - data/k/keep.md\n",
            dead_pid()
        ),
        &[],
    );
    let foreign = stage(&w, "Shell1", "undo", "data/k/keep.md\n", &[("man", "1\n")]);
    let o = driver(&w, &["store.put", "m", "z/q"], "q\n");
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert_eq!(
        tree(&w, "data"),
        plus(&before, &[("data/z", None), ("data/z/q.md", Some("q\n"))])
    );
    assert_eq!(
        tree(&w, ".contexture/tmp/store-batch.AbCd12"),
        live_stage,
        "a live writer's stage is never touched"
    );
    for s in ["AbCd12", "Other1", "Elsew1", "Shell1"] {
        assert!(
            w.join(".contexture/tmp")
                .join(format!("store-batch.{s}"))
                .is_dir(),
            "{s} stays"
        );
    }
    assert!(
        live.join("log").is_file()
            && other.join("log").is_file()
            && elsewhere.join("log").is_file()
            && foreign.join("undo").is_file()
    );
}

#[test]
fn a_stage_holding_records_under_a_live_pid_refuses_the_write_until_that_process_ends() {
    // a dead writer's stage whose pid a live process took, the lock gone meanwhile
    let live = held("pid-holder");
    let pid = live.id();
    let (w, before, s) = crashed("pid-reused", pid, LOG);
    fs::remove_dir_all(w.join(".contexture/tmp/locks")).unwrap();
    let (partial, staged) = (
        tree(&w, "data"),
        tree(&w, ".contexture/tmp/store-batch.AbCd12"),
    );
    let o = driver(&w, &["store.put", "m", "z/q"], "q\n");
    assert_eq!(
        o.status.code(),
        Some(2),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&o.stderr),
        refusal("store.put", pid)
    );
    assert_eq!(
        tree(&w, "data"),
        partial,
        "nothing lands over the batch and nothing of it is rolled back"
    );
    assert_eq!(
        tree(&w, ".contexture/tmp/store-batch.AbCd12"),
        staged,
        "the stage is left as it is"
    );
    assert!(
        !w.join(".contexture/tmp/locks/store-m.lock").exists(),
        "the refusal gives the lock back"
    );
    end(live);
    let o = driver(&w, &["store.put", "m", "z/q"], "q\n");
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert_eq!(
        tree(&w, "data"),
        plus(&before, &[("data/z", None), ("data/z/q.md", Some("q\n"))]),
        "the batch settled, then the put landed"
    );
    assert!(!s.exists(), "the stage is removed");
    assert!(
        !w.join(".contexture/tmp/locks/store-m.lock").exists(),
        "no lock is left"
    );
}

#[test]
fn a_done_or_gone_stage_under_a_live_pid_refuses_too_and_a_refused_batch_leaves_no_stage_of_its_own(
) {
    for (marker, args, input) in [
        ("done", vec!["store.put", "m", "z/q"], "q\n"),
        (
            "gone",
            vec!["store.batch", "m"],
            "action=put\nkey=z/q\nvalue_b64=cQ==\n",
        ),
    ] {
        let w = workspace(&format!("pid-{marker}"));
        put(&w, "data/x/old.md", "new\n");
        stage(
            &w,
            "Mark01",
            marker,
            &format!(
                "{}p bak.1 data/x/old.md\n",
                head(std::process::id(), "m", &w)
            ),
            &[("bak.1", "old\n")],
        );
        let (data, staged) = (
            tree(&w, "data"),
            tree(&w, ".contexture/tmp/store-batch.Mark01"),
        );
        let o = driver(&w, &args, input);
        assert_eq!(
            o.status.code(),
            Some(2),
            "{marker}: {}",
            String::from_utf8_lossy(&o.stderr)
        );
        assert_eq!(
            String::from_utf8_lossy(&o.stderr),
            refusal(args[0], std::process::id()),
            "{marker}"
        );
        assert_eq!(tree(&w, "data"), data, "{marker}: nothing lands");
        assert_eq!(
            tree(&w, ".contexture/tmp/store-batch.Mark01"),
            staged,
            "{marker}: the stage is left as it is"
        );
        assert_eq!(
            stage_names(&w),
            ["store-batch.Mark01"],
            "{marker}: the call leaves no stage of its own"
        );
        assert!(
            !w.join(".contexture/tmp/locks/store-m.lock").exists(),
            "{marker}: no lock is left"
        );
    }
}

#[cfg(unix)]
#[test]
fn a_stage_that_cannot_be_rolled_back_stays_and_refuses_the_write() {
    use std::os::unix::fs::PermissionsExt;
    let (w, _, s) = crashed("stuck", dead_pid(), LOG);
    let x = w.join("data/x");
    fs::set_permissions(&x, fs::Permissions::from_mode(0o500)).unwrap();
    if !mode_denies_writes(&x) {
        fs::set_permissions(&x, fs::Permissions::from_mode(0o700)).unwrap();
        return;
    }
    let o = driver(&w, &["store.put", "m", "z/q"], "q\n");
    fs::set_permissions(&x, fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(o.status.code(), Some(2));
    assert_eq!(String::from_utf8_lossy(&o.stderr), "store.put: error: the batch a dead writer left in namespace 'm' cannot be rolled back (ERR_STORAGE_WRITE)\nstore.batch: error: the batch in namespace 'm' could not be rolled back; its lock and stage stay held and the next change there tries again (ERR_STORAGE_WRITE)\n");
    assert!(
        s.join("log").is_file(),
        "the stage keeps its log for the next writer"
    );
    assert!(
        !w.join("data/z").exists(),
        "nothing of the refused write lands"
    );
    let o = driver(&w, &["store.put", "m", "z/q"], "q\n");
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert_eq!(
        fs::read_to_string(w.join("data/x/old.md")).unwrap(),
        "old\n"
    );
    assert!(!s.exists());
}

#[test]
fn a_data_read_settles_a_dead_writers_batch_first() {
    for (name, args, input) in [
        ("read-get", vec!["store.get", "m", "x/old"], ""),
        ("read-list", vec!["store.list", "m"], ""),
        ("read-scan", vec!["store.scan", "m"], ""),
    ] {
        let (w, before, s) = crashed(name, dead_pid(), LOG);
        let o = driver(&w, &args, input);
        assert_eq!(
            o.status.code(),
            Some(0),
            "{name}: {}",
            String::from_utf8_lossy(&o.stderr)
        );
        assert_eq!(tree(&w, "data"), before, "{name}");
        assert!(!s.exists(), "{name}: the stage is removed");
        assert!(
            !w.join(".contexture/tmp/locks/store-m.lock").exists(),
            "{name}: no lock is left"
        );
    }
}

#[test]
fn a_read_leaves_the_batch_to_a_live_lock_holder_and_the_probes_write_nothing() {
    let (w, _, s) = crashed("read-held", dead_pid(), LOG);
    let partial = tree(&w, "data");
    fs::write(
        w.join(".contexture/tmp/locks/store-m.lock/pid"),
        format!("{}\n", std::process::id()),
    )
    .unwrap();
    let o = driver(&w, &["store.get", "m", "x/old"], "");
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert_eq!(
        tree(&w, "data"),
        partial,
        "the live holder settles it once it wins"
    );
    assert!(s.join("log").is_file());
    fs::remove_dir_all(w.join(".contexture/tmp/locks")).unwrap();
    for args in [
        vec!["storage.health", "m"],
        vec!["storage.leftovers", "m"],
        vec!["storage.sweep", "m", "--dry-run"],
    ] {
        let o = driver(&w, &args, "");
        assert_eq!(
            o.status.code(),
            Some(0),
            "{args:?}: {}",
            String::from_utf8_lossy(&o.stderr)
        );
        assert_eq!(tree(&w, "data"), partial, "{args:?} writes nothing");
        assert!(s.join("log").is_file(), "{args:?} leaves the stage");
    }
}

#[test]
fn a_data_read_in_help_mode_settles_nothing() {
    for args in [
        vec!["store.get", "m", "x/old"],
        vec!["store.list", "m"],
        vec!["store.scan", "m"],
    ] {
        let (w, _, s) = crashed("read-help", dead_pid(), LOG);
        let partial = tree(&w, "data");
        let o = driver_with(&w, &args, "", &[("CTX_HELP", "1")]);
        assert_eq!(
            o.status.code(),
            Some(0),
            "{args:?}: {}",
            String::from_utf8_lossy(&o.stderr)
        );
        assert_eq!(tree(&w, "data"), partial, "{args:?}: help writes nothing");
        assert!(s.join("log").is_file(), "{args:?}: the stage stays");
        assert!(
            w.join(".contexture/tmp/locks/store-m.lock/pid").is_file(),
            "{args:?}: the dead writer's lock stays"
        );
    }
}

#[cfg(unix)]
#[test]
fn a_stage_written_under_another_spelling_of_the_workspace_is_this_workspaces() {
    let (w, before, s) = crashed("spelled", dead_pid(), LOG);
    let link = w.with_file_name("spelled-link");
    let _ = fs::remove_file(&link);
    std::os::unix::fs::symlink(&w, &link).unwrap();
    let o = driver(&link, &["store.put", "m", "x/old"], "later\n");
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert!(
        !s.exists(),
        "the call under the link's spelling settles the stage"
    );
    let o = driver(&w, &["store.put", "m", "z/q"], "q\n");
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let want: Vec<_> = plus(&before, &[("data/z", None), ("data/z/q.md", Some("q\n"))])
        .into_iter()
        .map(|(p, b)| {
            if p == "data/x/old.md" {
                (p, Some("later\n".into()))
            } else {
                (p, b)
            }
        })
        .collect();
    assert_eq!(
        tree(&w, "data"),
        want,
        "no rollback runs over the later write"
    );
    fs::remove_file(&link).unwrap();
}

#[test]
fn a_data_read_makes_no_scratch_folder_to_look_for_a_stage() {
    let w = workspace("read-no-scratch");
    put(&w, "data/x/old.md", "old\n");
    fs::remove_dir_all(w.join(".contexture/tmp")).unwrap();
    for args in [
        vec!["store.get", "m", "x/old"],
        vec!["store.list", "m"],
        vec!["store.scan", "m"],
    ] {
        let o = driver(&w, &args, "");
        assert_eq!(
            o.status.code(),
            Some(0),
            "{args:?}: {}",
            String::from_utf8_lossy(&o.stderr)
        );
        assert!(
            !w.join(".contexture/tmp").exists(),
            "{args:?} made the drawer's scratch folder"
        );
    }
}

/// The stage's log rewritten under a live pid that took the dead writer's number, the stage
/// folder's own time left where it was.
#[cfg(windows)]
fn restage(w: &Path, stage: &Path, pid: u32) {
    fs::write(stage.join("log"), format!("{}{}", head(pid, "m", w), LOG)).unwrap();
}

#[cfg(windows)]
#[test]
fn a_stage_naming_a_process_created_within_the_slack_is_left_live() {
    let (w, before, s) = crashed("stage-slack", dead_pid(), LOG);
    fs::remove_dir_all(w.join(".contexture/tmp/locks")).unwrap();
    std::thread::sleep(Duration::from_millis(1200));
    let live = held("stage-slack-live");
    restage(&w, &s, live.id());
    let partial = tree(&w, "data");
    let o = driver(&w, &["store.put", "m", "z/q"], "q\n");
    assert_eq!(
        o.status.code(),
        Some(2),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&o.stderr),
        refusal("store.put", live.id())
    );
    assert_eq!(
        tree(&w, "data"),
        partial,
        "nothing lands and nothing rolls back"
    );
    assert!(s.join("log").is_file(), "the stage stays");
    end(live);
    let o = driver(&w, &["store.put", "m", "z/q"], "q\n");
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert_eq!(
        tree(&w, "data"),
        plus(&before, &[("data/z", None), ("data/z/q.md", Some("q\n"))]),
        "the stage settled once the pid was dead"
    );
    assert!(!s.exists());
}

#[cfg(windows)]
#[test]
fn a_stage_naming_a_process_created_after_its_file_by_the_slack_is_settled() {
    let (w, before, s) = crashed("stage-reused", dead_pid(), LOG);
    fs::remove_dir_all(w.join(".contexture/tmp/locks")).unwrap();
    std::thread::sleep(Duration::from_secs(6));
    let live = held("stage-reused-live");
    restage(&w, &s, live.id());
    let o = driver(&w, &["store.put", "m", "z/q"], "q\n");
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert_eq!(
        tree(&w, "data"),
        plus(&before, &[("data/z", None), ("data/z/q.md", Some("q\n"))]),
        "the reused pid's stage rolled back"
    );
    assert!(!s.exists());
    end(live);
}

/// A put through the driver under test, asserting it landed.
fn put_key(w: &Path, key: &str, value: &str) {
    let o = driver(w, &["store.put", "m", key], value);
    assert_eq!(
        o.status.code(),
        Some(0),
        "{key}: {}",
        String::from_utf8_lossy(&o.stderr)
    );
}

/// A delete through the driver under test, asserting it landed.
fn delete_key(w: &Path, key: &str) {
    let o = driver(w, &["store.delete", "m", key], "");
    assert_eq!(
        o.status.code(),
        Some(0),
        "{key}: {}",
        String::from_utf8_lossy(&o.stderr)
    );
}

#[test]
fn a_delete_prunes_the_folders_it_empties_and_never_the_root() {
    let w = workspace("prune-single");
    for (key, value) in [("c/a", "a\n"), ("c/b", "b\n"), ("d/x", "x\n")] {
        put_key(&w, key, value);
    }
    delete_key(&w, "c/a");
    assert_eq!(
        tree(&w, "data"),
        vec![
            ("data/c".into(), None),
            ("data/c/b.md".into(), Some("b\n".into())),
            ("data/d".into(), None),
            ("data/d/x.md".into(), Some("x\n".into())),
        ]
    );
    delete_key(&w, "c/b");
    assert_eq!(
        tree(&w, "data"),
        vec![
            ("data/d".into(), None),
            ("data/d/x.md".into(), Some("x\n".into())),
        ]
    );
    delete_key(&w, "d/x");
    assert!(w.join("data").is_dir(), "the root itself is never removed");
    assert_eq!(tree(&w, "data"), Vec::<(String, Option<String>)>::new());
}

#[test]
fn a_deep_delete_stops_at_the_first_folder_that_still_holds_a_key_a_leftover_or_a_folder() {
    let w = workspace("prune-deep");
    for key in [
        "u1/state",
        "u1/lanes/l1/report",
        "u1/lanes/l2/report",
        "u2/lanes/l3/report",
    ] {
        put_key(&w, key, &format!("{key}\n"));
    }
    put(&w, "data/u1/lanes/l2/scratch.txt", "kept\n");
    delete_key(&w, "u1/lanes/l1/report");
    delete_key(&w, "u1/lanes/l2/report");
    delete_key(&w, "u2/lanes/l3/report");
    assert_eq!(
        tree(&w, "data"),
        vec![
            ("data/u1".into(), None),
            ("data/u1/lanes".into(), None),
            ("data/u1/lanes/l2".into(), None),
            ("data/u1/lanes/l2/scratch.txt".into(), Some("kept\n".into())),
            ("data/u1/state.md".into(), Some("u1/state\n".into())),
        ]
    );
}

#[test]
fn a_delete_of_a_key_the_fallback_root_alone_held_drops_the_emptied_fallback_root() {
    let w = workspace("prune-fallback");
    put(&w, "old/f/lanes/l1/report.md", "old\n");
    put_key(&w, "kept/state", "kept\n");
    delete_key(&w, "f/lanes/l1/report");
    assert_eq!(
        tree(&w, "data"),
        vec![
            ("data/kept".into(), None),
            ("data/kept/state.md".into(), Some("kept\n".into())),
        ]
    );
    assert!(!w.join("old").exists(), "the emptied fallback root is gone");
}

#[cfg(unix)]
#[test]
fn a_failed_batch_after_its_delete_restores_the_key_into_its_folder() {
    use std::os::unix::fs::PermissionsExt;
    let w = workspace("prune-rollback");
    put_key(&w, "c/a", "c/a\n");
    put_key(&w, "d/x", "x\n");
    let d = w.join("data/d");
    fs::set_permissions(&d, fs::Permissions::from_mode(0o555)).unwrap();
    if !mode_denies_writes(&d) {
        fs::set_permissions(&d, fs::Permissions::from_mode(0o755)).unwrap();
        return;
    }
    let o = driver(
        &w,
        &["store.batch", "m"],
        "action=delete\nkey=c/a\naction=put\nkey=d/y\nvalue_b64=cmVmdXNlZAo=\n",
    );
    fs::set_permissions(&d, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(
        o.status.code(),
        Some(2),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let stderr = String::from_utf8_lossy(&o.stderr);
    assert!(stderr.contains("action 2 (put 'd/y')"), "{stderr}");
    assert!(stderr.contains("(ERR_STORAGE_WRITE)"), "{stderr}");
    assert_eq!(
        fs::read_to_string(w.join("data/c/a.md")).unwrap(),
        "c/a\n",
        "the rolled back delete restores the key into its folder"
    );
    assert!(
        w.join("data/c").is_dir(),
        "the folder goes only once the whole commit landed"
    );
}
