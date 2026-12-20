//! The storage waits handed in from their callers: the lock directory's take bound and its
//! dead-holder takeover, pid-less grace and release guard, the posix namespace lock's own
//! refusal lines and lock-folder rule, and the freeze drain's short bound, quiet rounds,
//! locked-namespace order, listing and probe refusals, marker removal and the workspace whose
//! declarations it probes. Every case hands in a short wait and never waits the product's minute.

#![cfg(test)]

use std::ffi::OsString;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use ctx_storage::lockdir::{self, Fail};
use ctx_storage::posix::{lock_dir, take_namespace_lock, NamespaceLockFail};
use ctx_storage::resolver::{declared_namespaces, drain_namespaces, freeze_drain, DrainFail};
use ctx_storage::sys::{alive, env_bytes, is_dir, mkdir_p, path_of, q, remove_tree};

static NEXT: AtomicUsize = AtomicUsize::new(0);
static ENV_LOCK: Mutex<()> = Mutex::new(());

fn scratch(label: &str) -> Vec<u8> {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let root = q(&[
        env!("CARGO_TARGET_TMPDIR").as_bytes(),
        b"/storage-waits-",
        label.as_bytes(),
        b"-",
        std::process::id().to_string().as_bytes(),
        b"-",
        n.to_string().as_bytes(),
    ]);
    let _ = remove_tree(&root);
    assert!(mkdir_p(&root));
    root
}

fn dead_pid() -> Vec<u8> {
    let mut n = 900_000u32;
    while alive(n.to_string().as_bytes()) {
        n += 1;
    }
    n.to_string().into_bytes()
}

fn own_pid() -> Vec<u8> {
    std::process::id().to_string().into_bytes()
}

fn write_pid(lock: &[u8], pid: &[u8]) {
    assert!(mkdir_p(lock));
    assert!(std::fs::write(path_of(&q(&[lock, b"/pid"])), q(&[pid, b"\n"])).is_ok());
}

struct EnvGuard {
    key: &'static str,
    old: Option<OsString>,
}

impl EnvGuard {
    fn set(key: &'static str, value: String) -> EnvGuard {
        let old = std::env::var_os(key);
        std::env::set_var(key, value);
        EnvGuard { key, old }
    }
}

impl Drop for EnvGuard {
    fn drop(&mut self) {
        match self.old.take() {
            Some(v) => std::env::set_var(self.key, v),
            None => std::env::remove_var(self.key),
        }
    }
}

// [the-engine-r18] the lock directory's bound is the wait handed in
#[test]
fn the_lock_directory_refuses_a_live_holder_at_the_short_wait_and_keeps_its_lock() {
    let root = scratch("lockdir-timeout");
    let lock = q(&[&root, b"/store-n.lock"]);
    let holder = own_pid();
    write_pid(&lock, &holder);
    let t0 = Instant::now();
    let err = lockdir::take(&lock, b"4242", Duration::from_millis(150)).expect_err("the held lock");
    let elapsed = t0.elapsed();
    assert_eq!(err, Fail::Timeout);
    assert!(
        elapsed >= Duration::from_millis(100),
        "the short wait ran its polls: {elapsed:?}"
    );
    assert!(
        elapsed < Duration::from_secs(5),
        "the short wait returned promptly, never the product minute: {elapsed:?}"
    );
    assert_eq!(lockdir::holder(&lock), holder);
    assert!(is_dir(&lock), "the live holder keeps its lock folder");
    let _ = remove_tree(&root);
}

// [the-engine-r18] a dead holder is taken over at once, whatever wait is handed in
#[test]
fn the_lock_directory_takes_over_a_dead_holders_lock_at_once() {
    let root = scratch("lockdir-dead");
    let lock = q(&[&root, b"/store-d.lock"]);
    write_pid(&lock, &dead_pid());
    let mine = own_pid();
    let t0 = Instant::now();
    assert_eq!(
        lockdir::take(&lock, &mine, Duration::from_millis(150)),
        Ok(())
    );
    let elapsed = t0.elapsed();
    assert!(
        elapsed < Duration::from_secs(1),
        "the dead holder was taken over at once: {elapsed:?}"
    );
    assert_eq!(lockdir::holder(&lock), mine);
    lockdir::release(&lock, &mine);
    assert!(!is_dir(&lock));
    let _ = remove_tree(&root);
}

// [the-engine-r18] a pid-less lock gets its ten polls of grace within a short wait
#[test]
fn the_lock_directory_gives_a_pidless_lock_its_grace() {
    let root = scratch("lockdir-grace");
    let lock = q(&[&root, b"/store-g.lock"]);
    assert!(mkdir_p(&lock));
    let mine = own_pid();
    let t0 = Instant::now();
    assert_eq!(
        lockdir::take(&lock, &mine, Duration::from_millis(1_000)),
        Ok(())
    );
    let elapsed = t0.elapsed();
    assert!(
        elapsed >= Duration::from_millis(800),
        "the pid-less lock stood through its grace: {elapsed:?}"
    );
    assert!(
        elapsed < Duration::from_secs(5),
        "the grace finished well under the product minute: {elapsed:?}"
    );
    assert_eq!(lockdir::holder(&lock), mine);
    lockdir::release(&lock, &mine);
    assert!(!is_dir(&lock));
    let _ = remove_tree(&root);
}

// [the-engine-r18, the-engine-r-lock1] a release removes only its own holder's lock
#[test]
fn the_lock_directory_release_guard_leaves_another_holders_lock() {
    let root = scratch("lockdir-release");
    let lock = q(&[&root, b"/config.lock"]);
    let other = b"999999".to_vec();
    write_pid(&lock, &other);
    lockdir::release(&lock, b"4242");
    assert!(is_dir(&lock));
    assert_eq!(lockdir::holder(&lock), other);
    lockdir::release(&lock, &other);
    assert!(!is_dir(&lock));
    let _ = remove_tree(&root);
}

fn workspace_tmp(label: &str) -> Vec<u8> {
    let root = scratch(label);
    assert!(mkdir_p(&q(&[&root, b"/.contexture/tmp"])));
    root
}

// [the-engine-r18] the namespace lock's bound is the wait handed in, with its exact line
#[test]
fn the_namespace_lock_refuses_a_live_holder_at_the_short_wait_with_its_exact_line() {
    let root = workspace_tmp("ns-live");
    let folder = lock_dir(&root);
    assert_eq!(folder, q(&[&root, b"/.contexture/tmp/locks"]));
    let lock = q(&[&folder, b"/store-unit.lock"]);
    let holder = own_pid();
    write_pid(&lock, &holder);
    let t0 = Instant::now();
    let fail = take_namespace_lock(&root, b"unit", b"4242", Duration::from_millis(150))
        .expect_err("the held namespace lock");
    let elapsed = t0.elapsed();
    assert_eq!(fail, NamespaceLockFail::Timeout);
    assert_matches_timeout_line(&fail);
    assert!(elapsed >= Duration::from_millis(100), "{elapsed:?}");
    assert!(
        elapsed < Duration::from_secs(5),
        "the namespace wait returned promptly: {elapsed:?}"
    );
    assert_eq!(lockdir::holder(&lock), holder);
    assert!(is_dir(&lock), "the live holder keeps its namespace lock");
    let _ = remove_tree(&root);
}

fn assert_matches_timeout_line(fail: &NamespaceLockFail) {
    assert_eq!(
        fail.line(b"store.put", b"unit", b""),
        b"store.put: error: the storage layer's namespace 'unit' is locked (60 s timeout) (ERR_STORAGE_LOCKED)\n"
    );
    assert_eq!(
        fail.line(b"storage.sweep", b"unit", b" (2 items swept before it)"),
        b"storage.sweep: error: the storage layer's namespace 'unit' is locked (60 s timeout) (2 items swept before it) (ERR_STORAGE_LOCKED)\n"
    );
}

// [the-engine-r18] every namespace lock refusal line is exact
#[test]
fn the_namespace_lock_refusal_lines_are_exact_for_every_branch() {
    assert_eq!(
        NamespaceLockFail::Folder.line(b"store.put", b"unit", b""),
        b"store.put: error: cannot make the storage layer's lock folder (ERR_STORAGE_WRITE)\n"
    );
    assert_eq!(
        NamespaceLockFail::HolderPid.line(b"store.put", b"unit", b""),
        b"store.put: error: cannot write the storage layer's lock holder pid (ERR_STORAGE_WRITE)\n"
    );
    assert_matches_timeout_line(&NamespaceLockFail::Timeout);
}

// [the-engine-r18] the namespace lock takes over a dead holder at once under a short wait
#[test]
fn the_namespace_lock_takes_over_a_dead_holders_lock_at_once() {
    let root = workspace_tmp("ns-dead");
    let lock = q(&[&lock_dir(&root), b"/store-unit.lock"]);
    write_pid(&lock, &dead_pid());
    let mine = own_pid();
    let t0 = Instant::now();
    let taken = take_namespace_lock(&root, b"unit", &mine, Duration::from_millis(150))
        .expect("the dead holder's lock");
    assert!(
        t0.elapsed() < Duration::from_secs(1),
        "the dead holder was taken over at once"
    );
    assert_eq!(taken, lock);
    assert_eq!(lockdir::holder(&lock), mine);
    lockdir::release(&lock, &mine);
    assert!(!is_dir(&lock));
    let _ = remove_tree(&root);
}

// [the-engine-r18] a lock folder that cannot be made refuses with its own exact line
#[test]
fn the_namespace_lock_refuses_a_lock_folder_that_cannot_be_made() {
    let root = workspace_tmp("ns-folder");
    let locks = q(&[&root, b"/.contexture/tmp/locks"]);
    assert!(std::fs::write(path_of(&locks), b"not a folder").is_ok());
    let fail = take_namespace_lock(&root, b"unit", b"4242", Duration::from_millis(150))
        .expect_err("the unmakeable lock folder");
    assert_eq!(fail, NamespaceLockFail::Folder);
    assert_eq!(
        fail.line(b"store.put", b"unit", b""),
        b"store.put: error: cannot make the storage layer's lock folder (ERR_STORAGE_WRITE)\n"
    );
    let _ = remove_tree(&root);
}

// [the-engine-r24] with the workspace scratch unable to hold the lock folder, the lock lives
// in the per-user fallback folder, laid out the one folder rule on every platform
#[test]
fn the_lock_folder_falls_back_when_the_workspace_scratch_is_not_a_folder() {
    let _serial = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let root = scratch("rule-file");
    assert!(mkdir_p(&q(&[&root, b"/.contexture"])));
    assert!(std::fs::write(path_of(&q(&[&root, b"/.contexture/tmp"])), b"file").is_ok());
    let tmp = scratch("rule-tmp");
    let tmp_s = String::from_utf8_lossy(&tmp).into_owned();
    let _guard = EnvGuard::set("TMPDIR", tmp_s);
    let expected = q(&[&tmp, b"/contexture-", &env_bytes("USER"), b"/locks"]);
    assert_eq!(lock_dir(&root), expected);
    let mine = own_pid();
    let taken = take_namespace_lock(&root, b"unit", &mine, Duration::from_millis(150))
        .expect("the fallback lock folder holds the namespace lock");
    assert_eq!(taken, q(&[&expected, b"/store-unit.lock"]));
    lockdir::release(&taken, &mine);
    assert!(!is_dir(&taken));
    let _ = remove_tree(&root);
    let _ = remove_tree(&tmp);
}

#[cfg(unix)]
// [the-engine-r24] a workspace scratch that exists but is unwritable falls back to the folder
#[test]
fn the_lock_folder_falls_back_when_the_workspace_scratch_is_unwritable() {
    use std::os::unix::fs::PermissionsExt;
    let _serial = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let root = scratch("rule-mode");
    let t = q(&[&root, b"/.contexture/tmp"]);
    assert!(mkdir_p(&t));
    std::fs::set_permissions(path_of(&t), std::fs::Permissions::from_mode(0o555))
        .expect("the read-only scratch mode");
    if ctx_storage::sys::writable(&t) {
        // a privileged host writes through the mode bits; the rule's mode branch is not shown
        let _ = std::fs::set_permissions(path_of(&t), std::fs::Permissions::from_mode(0o755));
        let _ = remove_tree(&root);
        return;
    }
    let tmp = scratch("rule-mode-tmp");
    let tmp_s = String::from_utf8_lossy(&tmp).into_owned();
    let _guard = EnvGuard::set("TMPDIR", tmp_s);
    let expected = q(&[&tmp, b"/contexture-", &env_bytes("USER"), b"/locks"]);
    assert_eq!(lock_dir(&root), expected);
    let _ = std::fs::set_permissions(path_of(&t), std::fs::Permissions::from_mode(0o755));
    let _ = remove_tree(&root);
    let _ = remove_tree(&tmp);
}

// [the-engine-r24] the posix driver's health entry run in a child of this test binary, so the
// storage library the test carries holds any planted line of the health read path
#[test]
fn read_health_driver_helper() {
    let Some(ns) = std::env::var_os("CTX_READ_HEALTH_NAMESPACE") else {
        return;
    };
    let args = vec![OsString::from("storage.health"), ns];
    std::process::exit(ctx_storage::posix::main(&args));
}

fn read_health(root: &[u8], tmp: &[u8], ns: &str) -> (i32, String, String) {
    let out = Command::new(std::env::current_exe().expect("the test executable's path"))
        .args([
            "--exact",
            "read_health_driver_helper",
            "--quiet",
            "--nocapture",
        ])
        .current_dir(path_of(root))
        .env("CTX_READ_HEALTH_NAMESPACE", ns)
        .env("TMPDIR", path_of(tmp).into_os_string())
        .env("CTX_CEILING_DIRECTORIES", env!("CARGO_TARGET_TMPDIR"))
        .env_remove("CTX_DIR")
        .env_remove("CTX_MODULE")
        .env_remove("CTX_STORE_WORKSPACE")
        .output()
        .expect("the health driver child");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn health_answer(stdout: &str) -> &str {
    let mut answers = stdout
        .lines()
        .filter(|l| l.starts_with("{\"driver\":\"posix\""));
    let answer = answers.next().expect("the health answer line");
    assert!(answers.next().is_none(), "one health answer line: {stdout}");
    answer
}

// [the-engine-r24] the health read finds a live namespace lock through the fallback folder the
// one lock folder rule chooses when the workspace scratch is not a folder; the driver reports
// the plain locked fact the resolver door turns into the locked verdict
#[test]
fn the_health_read_finds_a_live_lock_through_the_fallback_folder() {
    let _serial = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let root = scratch("health-rule-file");
    assert!(mkdir_p(&q(&[&root, b"/.contexture/modules/notes"])));
    assert!(mkdir_p(&q(&[&root, b"/.contexture/notes"])));
    assert!(std::fs::write(
        path_of(&q(&[&root, b"/.contexture/config"])),
        b"record.format: 1\n"
    )
    .is_ok());
    assert!(std::fs::write(
        path_of(&q(&[&root, b"/.contexture/modules/notes/module"])),
        b"# summary: notes\n# data-format: 1\n"
    )
    .is_ok());
    assert!(std::fs::write(
        path_of(&q(&[&root, b"/.contexture/modules/notes/data"])),
        b"root: .contexture/notes\nkey: <id>\nfield: what: required block\nfield: status: optional line one-of OPEN|DONE default OPEN\n"
    )
    .is_ok());
    assert!(std::fs::write(path_of(&q(&[&root, b"/.contexture/tmp"])), b"file").is_ok());
    let tmp = scratch("health-rule-tmp");
    let _guard = EnvGuard::set("TMPDIR", String::from_utf8_lossy(&tmp).into_owned());
    let locks = q(&[&tmp, b"/contexture-", &env_bytes("USER"), b"/locks"]);
    assert_eq!(lock_dir(&root), locks);
    let (rc, out, err) = read_health(&root, &tmp, "notes");
    assert_eq!(rc, 0, "health without a lock reads ok: {err}");
    assert_eq!(
        health_answer(&out),
        "{\"driver\":\"posix\",\"namespace\":\"notes\",\"made\":true,\"readable\":true,\"writable\":true,\"present\":false,\"locked\":false}"
    );
    let lock = q(&[&locks, b"/store-notes.lock"]);
    write_pid(&lock, &own_pid());
    let (rc, out, err) = read_health(&root, &tmp, "notes");
    assert_eq!(rc, 0, "health with a fallback lock reads rc 0: {err}");
    assert_eq!(
        health_answer(&out),
        "{\"driver\":\"posix\",\"namespace\":\"notes\",\"made\":true,\"readable\":true,\"writable\":true,\"present\":false,\"locked\":true}"
    );
    let _ = remove_tree(&lock);
    let _ = remove_tree(&root);
    let _ = remove_tree(&tmp);
}

fn marker_root(label: &str) -> (Vec<u8>, Vec<u8>) {
    let root = scratch(label);
    let mark = q(&[&root, b"/storage-moving"]);
    assert!(mkdir_p(&mark));
    (root, mark)
}

fn timeout_fail(ns: &[u8]) -> DrainFail {
    DrainFail {
        rc: 2,
        code: "ERR_STORAGE_LOCKED",
        message: q(&[
            b"the storage layer's namespace '",
            ns,
            b"' is still locked by a writer (60 s timeout)",
        ]),
    }
}

// [the-engine-r-mvf01] a locked namespace past the short wait refuses with its exact line and
// the drain removes its marker
#[test]
fn the_freeze_drain_refuses_a_locked_namespace_at_the_short_wait_and_removes_the_marker() {
    let (root, mark) = marker_root("drain-timeout");
    let mut calls = 0usize;
    let fail = freeze_drain(
        Duration::from_millis(250),
        b"posix",
        &mark,
        || Ok(vec![b"alpha".to_vec()]),
        |_| {
            calls += 1;
            Ok(true)
        },
    )
    .expect_err("the locked namespace");
    assert_eq!(fail, timeout_fail(b"alpha"));
    assert_eq!(
        fail.line(),
        b"driver-resolver: ERROR: the storage layer's namespace 'alpha' is still locked by a writer (60 s timeout) (ERR_STORAGE_LOCKED)\n"
    );
    assert_eq!(calls, 3, "the short wait polls the locked namespace");
    assert!(!is_dir(&mark), "the drain removes its marker on refusal");
    let _ = remove_tree(&root);
}

// [the-engine-r-mvf01] a locked namespace is probed first from then on
#[test]
fn the_freeze_drain_moves_a_locked_namespace_to_the_front() {
    let root = scratch("drain-front");
    let mut list = vec![b"alpha".to_vec(), b"beta".to_vec()];
    let mut probed: Vec<Vec<u8>> = Vec::new();
    let fail = drain_namespaces(Duration::from_millis(250), b"posix", &mut list, |ns| {
        probed.push(ns.to_vec());
        Ok(ns == b"beta")
    })
    .expect_err("beta stayed locked");
    assert_eq!(fail, timeout_fail(b"beta"));
    assert_eq!(list, vec![b"beta".to_vec(), b"alpha".to_vec()]);
    assert_eq!(
        probed,
        vec![
            b"alpha".to_vec(),
            b"beta".to_vec(),
            b"beta".to_vec(),
            b"beta".to_vec(),
        ]
    );
    let _ = remove_tree(&root);
}

// [the-engine-r-mvf01] twenty quiet rounds in a row stop the drain
#[test]
fn the_freeze_drain_stops_after_twenty_quiet_rounds() {
    let root = scratch("drain-quiet");
    let mut list = vec![b"alpha".to_vec()];
    let mut calls = 0usize;
    let t0 = Instant::now();
    drain_namespaces(Duration::from_millis(150), b"posix", &mut list, |_| {
        calls += 1;
        Ok(false)
    })
    .expect("the quiet drain");
    assert_eq!(calls, 20, "the drain stops on the twentieth quiet round");
    assert!(
        t0.elapsed() >= Duration::from_millis(1_000),
        "the quiet rounds ran their shared step: {:?}",
        t0.elapsed()
    );
    let _ = remove_tree(&root);
}

// [the-engine-r-mvf01] a locked round resets the quiet count before twenty quiet rounds stop it
#[test]
fn the_freeze_drain_resets_the_quiet_count_after_a_locked_round() {
    let root = scratch("drain-reset");
    let mut list = vec![b"alpha".to_vec()];
    let mut calls = 0usize;
    drain_namespaces(Duration::from_millis(500), b"posix", &mut list, |_| {
        calls += 1;
        Ok(calls == 1)
    })
    .expect("one locked round then twenty quiet ones");
    assert_eq!(calls, 21, "the locked round was not counted as quiet");
    let _ = remove_tree(&root);
}

// [the-engine-r-mvf01] a listing or probe read failure refuses with its exact line and removes
// the marker
#[test]
fn the_freeze_drain_refuses_a_listing_or_probe_read_failure() {
    let root = scratch("drain-list-fail");
    let mark = q(&[&root, b"/storage-moving"]);
    assert!(mkdir_p(&mark));
    let fail = freeze_drain(
        Duration::from_millis(150),
        b"posix",
        &mark,
        || declared_namespaces(&root),
        |_| Ok(false),
    )
    .expect_err("the missing declaration drawer");
    assert_eq!(fail.rc, 2);
    assert_eq!(fail.code, "ERR_STORAGE_READ");
    assert_eq!(
        fail.line(),
        b"driver-resolver: ERROR: the module declarations cannot be listed whole, so the writes in flight cannot be drained (ERR_STORAGE_READ)\n"
    );
    assert!(!is_dir(&mark));
    let _ = remove_tree(&root);

    let (root, mark) = marker_root("drain-probe-fail");
    let fail = freeze_drain(
        Duration::from_millis(150),
        b"posix",
        &mark,
        || Ok(vec![b"db".to_vec()]),
        |_| Err(()),
    )
    .expect_err("the unreadable health");
    assert_eq!(fail.rc, 2);
    assert_eq!(fail.code, "ERR_STORAGE_READ");
    assert_eq!(
        fail.line(),
        b"driver-resolver: ERROR: the health of namespace 'db' cannot be read through driver 'posix' (ERR_STORAGE_READ)\n"
    );
    assert!(!is_dir(&mark));
    let _ = remove_tree(&root);
}

fn workspace_with(label: &str, ns: &[u8]) -> Vec<u8> {
    let root = scratch(label);
    let dir = q(&[&root, b"/.contexture/modules/", ns]);
    assert!(mkdir_p(&dir));
    let data = q(&[b"root: .contexture/", ns, b"\nkey: <id>\n"]);
    assert!(std::fs::write(path_of(&q(&[&dir, b"/data"])), data).is_ok());
    root
}

// [the-engine-r-mvf01] the drain probes the declared namespaces of the workspace it freezes,
// even when CTX_STORE_WORKSPACE names another workspace
#[test]
fn the_freeze_drain_probes_the_workspaces_own_declared_namespaces() {
    let _serial = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let here = workspace_with("drain-here", b"mvloc");
    let there = workspace_with("drain-there", b"mvother");
    let there_s = String::from_utf8_lossy(&there).into_owned();
    let _guard = EnvGuard::set("CTX_STORE_WORKSPACE", there_s);
    assert_eq!(
        declared_namespaces(&here).expect("the frozen workspace listing"),
        vec![b"mvloc".to_vec()]
    );
    let mark = q(&[&here, b"/storage-moving"]);
    assert!(mkdir_p(&mark));
    let mut probed: Vec<Vec<u8>> = Vec::new();
    let fail = freeze_drain(
        Duration::from_millis(150),
        b"posix",
        &mark,
        || declared_namespaces(&here),
        |ns| {
            probed.push(ns.to_vec());
            Ok(true)
        },
    )
    .expect_err("the frozen workspace's namespace stayed locked");
    assert_eq!(fail, timeout_fail(b"mvloc"));
    assert_eq!(probed, vec![b"mvloc".to_vec(), b"mvloc".to_vec()]);
    assert!(!is_dir(&mark));
    let _ = remove_tree(&here);
    let _ = remove_tree(&there);
}
