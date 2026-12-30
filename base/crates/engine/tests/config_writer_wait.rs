//! The configuration writer's wait handed in and its exact refusal lines, proven in process on
//! every platform with short waits: a live holder refused at the short wait keeping its lock, a
//! dead holder taken over at once, a pid-less lock given its grace, a lock folder that cannot
//! be made, and the pure refusal mapping for both lock failures. The product's own callers hand
//! in the one constant; these tests hand in milliseconds and never wait the 60 s bound.

#![cfg(test)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};

use ctx_engine::config::writer::{apply, lock_refusal, write, Mode};
use ctx_engine::stream::Output;
use ctx_storage::lockdir::Fail as LockFail;

const LIVE_LINE: &[u8] =
    b"config.lock: error: the configuration lock is held (60 s timeout) (ERR_STORAGE_LOCKED)\n";
const FOLDER_LINE: &[u8] =
    b"config.lock: error: cannot create the configuration lock folder (ERR_STORAGE_WRITE)\n";
const PID_LINE: &[u8] =
    b"config.lock: error: cannot write the configuration lock holder pid (ERR_STORAGE_WRITE)\n";

static SERIAL: Mutex<()> = Mutex::new(());

fn serial() -> MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(|e| e.into_inner())
}

fn scratch(label: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("config-writer-wait-{label}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("the drawer folder");
    dir
}

fn hold_lock(drawer: &Path, pid: Option<u32>) -> PathBuf {
    let dir = drawer.join("tmp/locks/config.lock");
    fs::create_dir_all(&dir).expect("the lock folder");
    if let Some(pid) = pid {
        fs::write(dir.join("pid"), format!("{pid}\n")).expect("the lock holder pid");
    }
    dir
}

fn dead_pid() -> u32 {
    let mut n = 900_000u32;
    while ctx_storage::sys::alive(n.to_string().as_bytes()) {
        n += 1;
    }
    n
}

fn clean(drawer: &Path) {
    let _ = fs::remove_dir_all(drawer);
}

fn ctx_bytes(drawer: &Path) -> Vec<u8> {
    ctx_storage::sys::os_bytes(drawer.as_os_str())
}

struct LiveChild(std::process::Child);

impl Drop for LiveChild {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn live_foreign_child() -> LiveChild {
    let child = Command::new(std::env::current_exe().expect("the test executable"))
        .args([
            "--exact",
            "holds_its_pid_live_for_the_parent",
            "--nocapture",
        ])
        .env("CTX_CONFIG_WRITER_LIVE_CHILD", "1")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("the live child starts");
    LiveChild(child)
}

#[test]
fn holds_its_pid_live_for_the_parent() {
    if std::env::var_os("CTX_CONFIG_WRITER_LIVE_CHILD").is_none() {
        return;
    }
    std::thread::sleep(Duration::from_secs(30));
}

#[test]
fn the_configuration_writer_refuses_a_live_holder_at_the_short_wait_with_the_exact_line() {
    let _serial = serial();
    let drawer = scratch("live");
    let child = live_foreign_child();
    let foreign = child.0.id();
    let lock = hold_lock(&drawer, Some(foreign));
    let pid_file = lock.join("pid");
    let pid_before = fs::read(&pid_file).expect("the holder pid file");

    let started = Instant::now();
    let ctx = ctx_bytes(&drawer);
    let refused = apply(
        &ctx,
        b"alpha.x",
        Mode::Set(b"one"),
        Duration::from_millis(150),
    )
    .expect_err("a live holder refuses the writer");
    let elapsed = started.elapsed();
    assert_eq!(refused.rc, 2, "the refusal exit code");
    assert_eq!(refused.stderr, LIVE_LINE, "the refusal line");
    assert!(
        elapsed >= Duration::from_millis(100) && elapsed < Duration::from_secs(5),
        "the short wait elapsed: {elapsed:?}"
    );
    assert!(lock.is_dir(), "the live holder's lock folder was removed");
    assert_eq!(
        fs::read(&pid_file).expect("the holder pid after"),
        pid_before,
        "the live holder's pid file changed"
    );
    assert!(
        !drawer.join("config").exists(),
        "a refused write created the configuration"
    );

    let mut out = Output::capture();
    let rc = write(
        &ctx,
        b"alpha.x",
        Mode::Set(b"one"),
        Duration::from_millis(150),
        &mut out,
    );
    assert_eq!(rc, 2, "the write wrapper exit code");
    assert!(out.out_text().is_empty(), "the write wrapper stdout");
    assert_eq!(out.err_text(), LIVE_LINE, "the write wrapper stderr");
    assert!(lock.is_dir(), "the write wrapper removed the holder's lock");
    clean(&drawer);
}

#[test]
fn the_configuration_writer_takes_over_a_dead_holders_lock_at_once() {
    let _serial = serial();
    let drawer = scratch("dead");
    let dead = dead_pid();
    let lock = hold_lock(&drawer, Some(dead));
    let started = Instant::now();
    let ctx = ctx_bytes(&drawer);
    apply(
        &ctx,
        b"alpha.x",
        Mode::Set(b"one"),
        Duration::from_millis(150),
    )
    .expect("a dead holder's lock is taken over");
    let elapsed = started.elapsed();
    assert!(
        elapsed < Duration::from_secs(5),
        "the takeover elapsed: {elapsed:?}"
    );
    assert_eq!(
        fs::read(drawer.join("config")).expect("the written configuration"),
        b"alpha.x: one\n",
        "the rewritten configuration"
    );
    assert!(!lock.exists(), "the writer left its lock behind");
    clean(&drawer);
}

#[test]
fn the_configuration_writer_gives_a_pidless_lock_its_grace_before_taking_it() {
    let _serial = serial();
    let drawer = scratch("grace");
    let lock = hold_lock(&drawer, None);
    let started = Instant::now();
    let ctx = ctx_bytes(&drawer);
    apply(&ctx, b"alpha.x", Mode::Set(b"one"), Duration::from_secs(5))
        .expect("a pid-less lock gets its grace and is taken");
    let elapsed = started.elapsed();
    assert!(
        elapsed >= Duration::from_millis(800) && elapsed < Duration::from_secs(5),
        "the grace elapsed: {elapsed:?}"
    );
    assert_eq!(
        fs::read(drawer.join("config")).expect("the written configuration"),
        b"alpha.x: one\n",
        "the rewritten configuration"
    );
    assert!(!lock.exists(), "the writer left its lock behind");
    clean(&drawer);
}

#[test]
fn the_configuration_writer_refuses_a_lock_folder_it_cannot_make_with_the_exact_line() {
    let _serial = serial();
    let drawer = scratch("folder");
    fs::create_dir_all(drawer.join("tmp")).expect("the tmp folder");
    fs::write(drawer.join("tmp/locks"), b"not a folder\n").expect("the lock folder plant");
    let started = Instant::now();
    let ctx = ctx_bytes(&drawer);
    let refused = apply(
        &ctx,
        b"alpha.x",
        Mode::Set(b"one"),
        Duration::from_millis(150),
    )
    .expect_err("an unmakeable lock folder refuses the writer");
    let elapsed = started.elapsed();
    assert_eq!(refused.rc, 2, "the refusal exit code");
    assert_eq!(refused.stderr, FOLDER_LINE, "the refusal line");
    assert!(
        elapsed < Duration::from_secs(5),
        "the refusal elapsed: {elapsed:?}"
    );
    assert!(
        !drawer.join("config").exists(),
        "a refused write created the configuration"
    );
    let mut out = Output::capture();
    let rc = write(
        &ctx,
        b"alpha.x",
        Mode::Set(b"one"),
        Duration::from_millis(150),
        &mut out,
    );
    assert_eq!(rc, 2, "the write wrapper exit code");
    assert!(out.out_text().is_empty(), "the write wrapper stdout");
    assert_eq!(out.err_text(), FOLDER_LINE, "the write wrapper stderr");
    clean(&drawer);
}

#[test]
fn the_configuration_writer_states_the_exact_lock_refusal_lines() {
    let _serial = serial();
    let pid = lock_refusal(Err(LockFail::HolderPid)).expect_err("the holder pid refusal");
    assert_eq!(pid.rc, 2, "the holder pid exit code");
    assert_eq!(pid.stderr, PID_LINE, "the holder pid line");
    let timeout = lock_refusal(Err(LockFail::Timeout)).expect_err("the timeout refusal");
    assert_eq!(timeout.rc, 2, "the timeout exit code");
    assert_eq!(timeout.stderr, LIVE_LINE, "the timeout line");
    assert!(
        lock_refusal(Ok(())).is_ok(),
        "an answered lock passes the pure seam"
    );
}
