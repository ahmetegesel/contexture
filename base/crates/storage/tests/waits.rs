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
use ctx_storage::{FREEZE_POLL_MS, FREEZE_QUIET_ROUNDS, LOCK_WAIT};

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

/// The expected fallback lock folder in the product's one path spelling: the raw test temp path
/// spelled through the product's helper as `lock_dir` spells TMPDIR.
fn fallback_locks(tmp: &[u8]) -> Vec<u8> {
    q(&[
        &ctx_storage::sys::decode_path(tmp),
        b"/contexture-",
        &env_bytes("USER"),
        b"/locks",
    ])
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
    let expected = fallback_locks(&tmp);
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
    let expected = fallback_locks(&tmp);
    assert_eq!(lock_dir(&root), expected);
    let _ = std::fs::set_permissions(path_of(&t), std::fs::Permissions::from_mode(0o755));
    let _ = remove_tree(&root);
    let _ = remove_tree(&tmp);
}

// [the-engine-r24] the posix driver's health entry run in a child of this test binary, so the
// storage library the test carries holds any planted line of the health read path
#[test]
fn read_health_driver_helper() {
    let raw = if let Some(raw) = std::env::var_os("CTX_READ_HEALTH_ARGS") {
        raw
    } else if let Some(ns) = std::env::var_os("CTX_READ_HEALTH_NAMESPACE") {
        let mut raw = OsString::from("storage.health");
        raw.push("\n");
        raw.push(ns);
        raw
    } else {
        return;
    };
    let args: Vec<OsString> = raw
        .to_string_lossy()
        .split('\n')
        .map(OsString::from)
        .collect();
    std::process::exit(ctx_storage::posix::main(&args));
}

fn driver_health_child(root: &[u8], tmp: &[u8], env: &[(&str, &str)]) -> (i32, String, String) {
    let mut child = Command::new(std::env::current_exe().expect("the test executable's path"));
    child
        .args([
            "--exact",
            "read_health_driver_helper",
            "--quiet",
            "--nocapture",
        ])
        .current_dir(path_of(root))
        .env("TMPDIR", path_of(tmp).into_os_string())
        .env("CTX_CEILING_DIRECTORIES", env!("CARGO_TARGET_TMPDIR"))
        .env_remove("CTX_READ_HEALTH_ARGS")
        .env_remove("CTX_READ_HEALTH_NAMESPACE")
        .env_remove("CTX_DIR")
        .env_remove("CTX_MODULE")
        .env_remove("CTX_STORE_WORKSPACE");
    for (k, v) in env {
        child.env(k, v);
    }
    let out = child.output().expect("the health driver child");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn read_health(root: &[u8], tmp: &[u8], ns: &str) -> (i32, String, String) {
    driver_health_child(root, tmp, &[("CTX_READ_HEALTH_NAMESPACE", ns)])
}

fn read_healths(root: &[u8], tmp: &[u8], args: &[&str]) -> (i32, String, String) {
    let raw = args.join("\n");
    driver_health_child(root, tmp, &[("CTX_READ_HEALTH_ARGS", &raw)])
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
    let locks = fallback_locks(&tmp);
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

// [the-engine-r24, the-engine-r-mvf01] storage.healths answers one plain facts line per asked
// namespace in asked order, the same facts storage.health answers alone
#[test]
fn the_healths_driver_answers_one_plain_facts_line_per_namespace_in_order() {
    let _serial = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let root = workspace_tmp("healths-order");
    assert!(mkdir_p(&q(&[&root, b"/.contexture/modules/notes"])));
    assert!(mkdir_p(&q(&[&root, b"/.contexture/notes"])));
    assert!(mkdir_p(&q(&[&root, b"/.contexture/modules/extra"])));
    assert!(mkdir_p(&q(&[&root, b"/.contexture/extra"])));
    assert!(std::fs::write(
        path_of(&q(&[&root, b"/.contexture/config"])),
        b"record.format: 1\n"
    )
    .is_ok());
    for ns in [b"notes".as_slice(), b"extra".as_slice()] {
        let dir = q(&[&root, b"/.contexture/modules/", ns]);
        assert!(mkdir_p(&dir));
        assert!(std::fs::write(
            path_of(&q(&[&dir, b"/data"])),
            q(&[b"root: .contexture/", ns, b"\nkey: <id>\n"])
        )
        .is_ok());
    }
    let locks = q(&[&root, b"/.contexture/tmp/locks"]);
    write_pid(&q(&[&locks, b"/store-notes.lock"]), &own_pid());
    let tmp = scratch("healths-order-tmp");
    let (rc, out, err) = read_healths(&root, &tmp, &["storage.healths", "notes", "extra"]);
    assert_eq!(rc, 0, "healths reads rc 0: {err}");
    assert_eq!(err, "");
    let lines: Vec<&str> = out
        .lines()
        .filter(|l| l.starts_with("{\"driver\":\"posix\""))
        .collect();
    assert_eq!(
        lines.len(),
        2,
        "one plain facts line per asked namespace: {out}"
    );
    assert_eq!(
        lines[0],
        "{\"driver\":\"posix\",\"namespace\":\"notes\",\"made\":true,\"readable\":true,\"writable\":true,\"present\":false,\"locked\":true}"
    );
    assert_eq!(
        lines[1],
        "{\"driver\":\"posix\",\"namespace\":\"extra\",\"made\":true,\"readable\":true,\"writable\":true,\"present\":false,\"locked\":false}"
    );
    let (rc, out, err) = read_health(&root, &tmp, "notes");
    assert_eq!(rc, 0, "the single health reads rc 0: {err}");
    assert_eq!(health_answer(&out), lines[0]);
    let (rc, out, err) = read_health(&root, &tmp, "extra");
    assert_eq!(rc, 0, "the single health reads rc 0: {err}");
    assert_eq!(health_answer(&out), lines[1]);
    let (rc, _out, err) = read_healths(&root, &tmp, &["storage.healths"]);
    assert_eq!(rc, 1, "the driver refuses healths without a namespace");
    assert!(
        err.contains(
            "storage.healths: error: storage.healths takes the namespaces (ERR_INVALID_ARGUMENT)"
        ),
        "the driver's refusal line: {err}"
    );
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
        20,
        100,
        b"posix",
        &mark,
        || Ok(vec![b"alpha".to_vec()]),
        |names| {
            calls += 1;
            Ok(vec![true; names.len()])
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

// [the-engine-r-mvf01] a locked namespace is asked first from then on, one call a round for all
#[test]
fn the_freeze_drain_moves_a_locked_namespace_to_the_front() {
    let root = scratch("drain-front");
    let mut list = vec![b"alpha".to_vec(), b"beta".to_vec()];
    let mut rounds: Vec<Vec<Vec<u8>>> = Vec::new();
    let fail = drain_namespaces(
        Duration::from_millis(250),
        20,
        100,
        b"posix",
        &mut list,
        |names| {
            rounds.push(names.to_vec());
            Ok(names.iter().map(|ns| ns == b"beta").collect())
        },
    )
    .expect_err("beta stayed locked");
    assert_eq!(fail, timeout_fail(b"beta"));
    assert_eq!(list, vec![b"beta".to_vec(), b"alpha".to_vec()]);
    assert_eq!(
        rounds,
        vec![
            vec![b"alpha".to_vec(), b"beta".to_vec()],
            vec![b"beta".to_vec(), b"alpha".to_vec()],
            vec![b"beta".to_vec(), b"alpha".to_vec()],
        ]
    );
    let _ = remove_tree(&root);
}

// [the-engine-r-mvf01] the product's freeze defaults are today's 60 s wait, 20 quiet rounds,
// and 100 ms poll step; with small values handed in the drain stops exactly at the quiet rounds
#[test]
fn the_freeze_drain_stops_after_twenty_quiet_rounds() {
    assert_eq!(LOCK_WAIT, Duration::from_secs(60));
    assert_eq!(FREEZE_QUIET_ROUNDS, 20);
    assert_eq!(FREEZE_POLL_MS, 100);
    let root = scratch("drain-quiet");
    let mut list = vec![b"alpha".to_vec()];
    let mut calls = 0usize;
    let t0 = Instant::now();
    drain_namespaces(
        Duration::from_secs(1),
        3,
        30,
        b"posix",
        &mut list,
        |names| {
            calls += 1;
            assert_eq!(names, [b"alpha".to_vec()].as_slice());
            Ok(vec![false; names.len()])
        },
    )
    .expect("the quiet drain");
    assert_eq!(
        calls, 3,
        "the drain stops on the third quiet round handed in"
    );
    assert!(
        t0.elapsed() >= Duration::from_millis(50),
        "the quiet rounds ran their poll step: {:?}",
        t0.elapsed()
    );
    assert!(
        t0.elapsed() < Duration::from_secs(5),
        "the short drain returned promptly: {:?}",
        t0.elapsed()
    );
    let _ = remove_tree(&root);
}

// [the-engine-r-mvf01] a locked round resets the quiet count, moves the locked namespace to the
// front, and the quiet rounds handed in then stop the drain
#[test]
fn the_freeze_drain_resets_the_quiet_count_after_a_locked_round() {
    let root = scratch("drain-reset");
    let mut list = vec![b"alpha".to_vec(), b"beta".to_vec()];
    let mut calls = 0usize;
    drain_namespaces(
        Duration::from_secs(2),
        4,
        30,
        b"posix",
        &mut list,
        |names| {
            calls += 1;
            Ok(if calls == 1 {
                vec![false, true]
            } else {
                vec![false; names.len()]
            })
        },
    )
    .expect("one locked round then four quiet ones");
    assert_eq!(calls, 5, "the locked round was not counted as quiet");
    assert_eq!(list, vec![b"beta".to_vec(), b"alpha".to_vec()]);
    let _ = remove_tree(&root);
}

// [the-engine-r-mvf01] a locked round after quiet progress resets the quiet count, so the full
// quiet rounds handed in must be read again after the locked round
#[test]
fn the_freeze_drain_resets_the_quiet_count_after_quiet_progress_then_a_locked_round() {
    let root = scratch("drain-reset-progress");
    let mut list = vec![b"alpha".to_vec()];
    let mut calls = 0usize;
    drain_namespaces(Duration::from_secs(2), 3, 5, b"posix", &mut list, |_| {
        calls += 1;
        Ok(vec![calls == 3])
    })
    .expect("two quiet rounds, one locked, then three quiet rounds");
    assert_eq!(
        calls, 6,
        "the locked round reset the two quiet rounds already read"
    );
    assert_eq!(list, vec![b"alpha".to_vec()]);
    let _ = remove_tree(&root);
}

// [the-engine-r-mvf01] an empty declared namespace list asks the probe with the empty slice and
// its empty facts answer is accepted, the drain still finishing by the quiet rounds handed in
#[test]
fn the_freeze_drain_drains_an_empty_namespace_list_by_its_quiet_rounds() {
    let mut list: Vec<Vec<u8>> = Vec::new();
    let mut seen: Vec<Vec<Vec<u8>>> = Vec::new();
    let t0 = Instant::now();
    drain_namespaces(Duration::from_secs(1), 3, 5, b"posix", &mut list, |names| {
        seen.push(names.to_vec());
        Ok(Vec::new())
    })
    .expect("the empty drain finishes by its quiet rounds");
    assert_eq!(
        seen.len(),
        3,
        "the drain reads the quiet rounds even with no namespace declared"
    );
    assert!(
        seen.iter().all(Vec::is_empty),
        "the probe is called with the empty slice and its empty facts answer accepted"
    );
    assert!(
        t0.elapsed() >= Duration::from_millis(10),
        "the empty drain ran its poll step: {:?}",
        t0.elapsed()
    );
    assert!(
        t0.elapsed() < Duration::from_secs(5),
        "the short empty drain returned promptly: {:?}",
        t0.elapsed()
    );
}

// [the-engine-r-mvf01] the wait and poll step handed in bound the rounds: polls(wait, poll_ms)
#[test]
fn the_freeze_drain_bounds_rounds_by_the_wait_and_poll_step_handed_in() {
    for (wait_ms, poll_ms, expected) in [(5u64, 1u64, 5usize), (10, 3, 4), (3, 5, 1)] {
        let root = scratch("drain-poll");
        let mut list = vec![b"alpha".to_vec()];
        let mut calls = 0usize;
        let fail = drain_namespaces(
            Duration::from_millis(wait_ms),
            20,
            poll_ms,
            b"posix",
            &mut list,
            |names| {
                calls += 1;
                Ok(vec![true; names.len()])
            },
        )
        .expect_err("always locked past the poll bound");
        assert_eq!(fail.code, "ERR_STORAGE_LOCKED");
        assert_eq!(
            calls, expected,
            "wait {wait_ms} ms in polls of {poll_ms} ms"
        );
        let _ = remove_tree(&root);
    }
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
        20,
        100,
        b"posix",
        &mark,
        || declared_namespaces(&root),
        |names| Ok(vec![false; names.len()]),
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
        20,
        100,
        b"posix",
        &mark,
        || Ok(vec![b"db".to_vec()]),
        |names| Err(names[0].clone()),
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

// [the-engine-r-mvf01] a probe error or a short answer on a namespace among several names that
// namespace in the READ refusal and never reads quiet
#[test]
fn the_freeze_drain_refuses_a_missing_namespace_or_probe_error_naming_it() {
    let (root, mark) = marker_root("drain-probe-many-error");
    let fail = freeze_drain(
        Duration::from_millis(150),
        20,
        100,
        b"posix",
        &mark,
        || Ok(vec![b"alpha".to_vec(), b"beta".to_vec(), b"gamma".to_vec()]),
        |names| {
            assert_eq!(names.len(), 3);
            Err(b"beta".to_vec())
        },
    )
    .expect_err("the unreadable beta");
    assert_eq!(fail.rc, 2);
    assert_eq!(fail.code, "ERR_STORAGE_READ");
    assert_eq!(
        fail.line(),
        b"driver-resolver: ERROR: the health of namespace 'beta' cannot be read through driver 'posix' (ERR_STORAGE_READ)\n"
    );
    assert!(!is_dir(&mark));
    let _ = remove_tree(&root);

    let (root, mark) = marker_root("drain-probe-many-short");
    let mut calls = 0usize;
    let fail = freeze_drain(
        Duration::from_millis(150),
        20,
        100,
        b"posix",
        &mark,
        || Ok(vec![b"alpha".to_vec(), b"beta".to_vec(), b"gamma".to_vec()]),
        |_| {
            calls += 1;
            Ok(vec![false, false])
        },
    )
    .expect_err("the missing gamma fact");
    assert_eq!(calls, 1, "a short answer refuses at once, never quiet");
    assert_eq!(fail.rc, 2);
    assert_eq!(fail.code, "ERR_STORAGE_READ");
    assert_eq!(
        fail.line(),
        b"driver-resolver: ERROR: the health of namespace 'gamma' cannot be read through driver 'posix' (ERR_STORAGE_READ)\n"
    );
    assert!(!is_dir(&mark));
    let _ = remove_tree(&root);
}

// [the-engine-r-mvf01] one probe call a round asks every namespace, and a locked one among
// several still locks the round, moves to the front, and is named past the bound
#[test]
fn the_freeze_drain_asks_once_a_round_for_every_namespace_and_a_locked_one_among_several_still_locks(
) {
    let root = scratch("drain-many");
    let mut list = vec![b"alpha".to_vec(), b"beta".to_vec(), b"gamma".to_vec()];
    let mut rounds: Vec<Vec<Vec<u8>>> = Vec::new();
    let fail = drain_namespaces(
        Duration::from_millis(20),
        3,
        5,
        b"posix",
        &mut list,
        |names| {
            rounds.push(names.to_vec());
            Ok(names.iter().map(|ns| ns == b"beta").collect())
        },
    )
    .expect_err("beta stayed locked among several");
    assert_eq!(fail, timeout_fail(b"beta"));
    assert_eq!(
        rounds.len(),
        4,
        "one probe call a round until the wait of 20 ms in polls of 5 ms"
    );
    assert_eq!(
        rounds[0],
        vec![b"alpha".to_vec(), b"beta".to_vec(), b"gamma".to_vec()]
    );
    for round in &rounds[1..] {
        assert_eq!(
            round,
            &vec![b"beta".to_vec(), b"alpha".to_vec(), b"gamma".to_vec()],
            "every namespace is asked every round, the locked one first"
        );
    }
    assert_eq!(
        list,
        vec![b"beta".to_vec(), b"alpha".to_vec(), b"gamma".to_vec()]
    );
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
    let mut asked: Vec<Vec<Vec<u8>>> = Vec::new();
    let fail = freeze_drain(
        Duration::from_millis(150),
        20,
        100,
        b"posix",
        &mark,
        || declared_namespaces(&here),
        |names| {
            asked.push(names.to_vec());
            Ok(vec![true; names.len()])
        },
    )
    .expect_err("the frozen workspace's namespace stayed locked");
    assert_eq!(fail, timeout_fail(b"mvloc"));
    assert_eq!(
        asked,
        vec![vec![b"mvloc".to_vec()], vec![b"mvloc".to_vec()]]
    );
    assert!(!is_dir(&mark));
    let _ = remove_tree(&here);
    let _ = remove_tree(&there);
}

/// A tiny Rust counting stand-in source driver compiled directly to a unique temporary
/// executable sibling and renamed into the workspace's posix driver path: rustc is the only
/// process that opens the executable for write, so the parent holds no write descriptor on any
/// executable file another test thread's child could inherit. It appends each invocation's
/// arguments to the log and answers plain facts lines for every asked namespace.
fn counting_driver(sb: &[u8], log: &[u8], tag: &str) -> Vec<u8> {
    let folder = q(&[sb, b"/.contexture/extensions/storage/drivers/counting"]);
    let _ = remove_tree(&folder);
    assert!(mkdir_p(&folder));
    let suffix = std::env::consts::EXE_SUFFIX;
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let tmp_bin = q(&[
        &folder,
        b"/.driver.tmp.",
        std::process::id().to_string().as_bytes(),
        b".",
        n.to_string().as_bytes(),
        suffix.as_bytes(),
    ]);
    let src = q(&[
        &folder,
        b"/counting-driver-",
        tag.as_bytes(),
        b"-src-",
        std::process::id().to_string().as_bytes(),
        b"-",
        n.to_string().as_bytes(),
        b".rs",
    ]);
    let dest = q(&[&folder, b"/driver", suffix.as_bytes()]);
    let log_s = String::from_utf8_lossy(log).into_owned();
    let template = "use std::io::Write;\nfn main() {\n    let args: Vec<String> = std::env::args().skip(1).collect();\n    let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(__LOG__) else {\n        std::process::exit(2);\n    };\n    if writeln!(f, \"{}\", args.join(\" \")).is_err() || args.first().map(String::as_str) != Some(\"storage.healths\") {\n        std::process::exit(2);\n    }\n    for ns in &args[1..] {\n        println!(\"{{\\\"driver\\\":\\\"posix\\\",\\\"namespace\\\":\\\"{}\\\",\\\"made\\\":true,\\\"readable\\\":true,\\\"writable\\\":true,\\\"present\\\":false,\\\"locked\\\":false}}\", ns);\n    }\n}\n";
    let source = template.replace("__LOG__", &format!("{log_s:?}"));
    assert!(std::fs::write(path_of(&src), source.as_bytes()).is_ok());
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| OsString::from("rustc"));
    let status = Command::new(rustc)
        .arg("--edition=2021")
        .arg("-o")
        .arg(path_of(&tmp_bin))
        .arg(path_of(&src))
        .status()
        .expect("rustc compiles the counting driver");
    let _ = std::fs::remove_file(path_of(&src));
    assert!(status.success(), "the counting driver compiled");
    let tmp_path = path_of(&tmp_bin);
    let dest_path = path_of(&dest);
    #[cfg(windows)]
    if dest_path.exists() {
        assert!(std::fs::remove_file(&dest_path).is_ok());
    }
    assert!(std::fs::rename(&tmp_path, &dest_path).is_ok());
    dest
}

#[test]
fn resolver_move_child() {
    let Ok(raw) = std::env::var("CTX_WAITS_RESOLVER_ARGS") else {
        return;
    };
    let args: Vec<OsString> = if raw.is_empty() {
        Vec::new()
    } else {
        raw.split('\n').map(OsString::from).collect()
    };
    let rc = ctx_storage::resolver::main(&OsString::from("driver-resolver"), &args);
    std::process::exit(rc);
}

// [the-engine-r-mvf01] one source driver start per round for every declared namespace, twenty
// starts per take with two declared namespaces
#[test]
fn the_freeze_drain_starts_the_source_driver_once_a_round_for_every_declared_namespace() {
    let _serial = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let root = scratch("drain-counting");
    for ns in [b"alpha".as_slice(), b"beta".as_slice()] {
        let dir = q(&[&root, b"/.contexture/modules/", ns]);
        assert!(mkdir_p(&dir));
        assert!(std::fs::write(
            path_of(&q(&[&dir, b"/data"])),
            q(&[b"root: .contexture/", ns, b"\nkey: <id>\n"])
        )
        .is_ok());
    }
    assert!(mkdir_p(&q(&[&root, b"/.contexture/tmp"])));
    assert!(std::fs::write(
        path_of(&q(&[&root, b"/.contexture/config"])),
        b"record.format: 1\n"
    )
    .is_ok());
    let log = q(&[&root, b"/count.log"]);
    let _driver = counting_driver(&root, &log, "two-ns");
    let args = format!(
        "move-freeze\n{}\nposix",
        String::from_utf8_lossy(&own_pid())
    );
    let out = Command::new(std::env::current_exe().expect("the test executable's path"))
        .args(["--exact", "resolver_move_child", "--quiet", "--nocapture"])
        .current_dir(path_of(&root))
        .env("CTX_WAITS_RESOLVER_ARGS", args)
        .env("CTX_STORAGE_DRIVER", "counting")
        .env("CTX_CEILING_DIRECTORIES", env!("CARGO_TARGET_TMPDIR"))
        .env(
            "TMPDIR",
            path_of(&q(&[&root, b"/.contexture/tmp"])).into_os_string(),
        )
        .env_remove("CTX_DIR")
        .env_remove("CTX_STORE_WORKSPACE")
        .env_remove("CTX_MODULE")
        .output()
        .expect("the resolver move child");
    assert_eq!(
        out.status.code(),
        Some(0),
        "the take drained: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = std::fs::read_to_string(path_of(&log)).expect("the counting driver log");
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(
        lines.len(),
        20,
        "one driver start per round across the twenty quiet rounds: {text}"
    );
    assert!(
        lines
            .iter()
            .all(|l| l.starts_with("storage.healths ") && *l == lines[0]),
        "every round asks every namespace in one call: {text}"
    );
    let mut names: Vec<&str> = lines[0].split_whitespace().skip(1).collect();
    names.sort_unstable();
    assert_eq!(
        names,
        vec!["alpha", "beta"],
        "one call carries both declared namespaces: {text}"
    );
    assert!(is_dir(&q(&[
        &root,
        b"/.contexture/tmp/locks/storage-moving"
    ])));
    let _ = remove_tree(&root);
}

// [the-engine-r-mvf01] a workspace declaring no namespace makes no source driver start and does
// not panic, the take still draining its quiet rounds and leaving its marker
#[test]
fn the_freeze_drain_starts_no_source_driver_when_no_namespace_is_declared() {
    let _serial = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let root = scratch("drain-zero-ns");
    assert!(mkdir_p(&q(&[&root, b"/.contexture/modules"])));
    assert!(mkdir_p(&q(&[&root, b"/.contexture/tmp"])));
    assert!(std::fs::write(
        path_of(&q(&[&root, b"/.contexture/config"])),
        b"record.format: 1\n"
    )
    .is_ok());
    assert!(declared_namespaces(&root)
        .expect("the empty declaration listing")
        .is_empty());
    let log = q(&[&root, b"/count.log"]);
    let _driver = counting_driver(&root, &log, "zero-ns");
    let args = format!(
        "move-freeze\n{}\nposix",
        String::from_utf8_lossy(&own_pid())
    );
    let out = Command::new(std::env::current_exe().expect("the test executable's path"))
        .args(["--exact", "resolver_move_child", "--quiet", "--nocapture"])
        .current_dir(path_of(&root))
        .env("CTX_WAITS_RESOLVER_ARGS", args)
        .env("CTX_STORAGE_DRIVER", "counting")
        .env("CTX_CEILING_DIRECTORIES", env!("CARGO_TARGET_TMPDIR"))
        .env(
            "TMPDIR",
            path_of(&q(&[&root, b"/.contexture/tmp"])).into_os_string(),
        )
        .env_remove("CTX_DIR")
        .env_remove("CTX_STORE_WORKSPACE")
        .env_remove("CTX_MODULE")
        .output()
        .expect("the resolver move child");
    assert_eq!(
        out.status.code(),
        Some(0),
        "the take drained with no namespace declared: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let started = std::fs::read_to_string(path_of(&log)).unwrap_or_default();
    assert_eq!(
        started, "",
        "no source driver start for zero declared namespaces: {started}"
    );
    assert!(is_dir(&q(&[
        &root,
        b"/.contexture/tmp/locks/storage-moving"
    ])));
    let _ = remove_tree(&root);
}
