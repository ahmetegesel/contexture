//! The configuration turn in memory: the loop's file turn and the engine's configuration writer
//! share one turn-floor queue keyed by the config.lock folder, so a writer waits in memory behind
//! a file turn and takes no disk lock until the turn is granted; a writer frees a lock folder
//! under its own process id that the in-memory turn does not name.

#![cfg(test)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Mutex};
use std::time::{Duration, Instant};

use ctx_engine::config::writer::{apply, Mode};
use ctx_loop::turn::FileTurn;
use ctx_storage::registry::{self, Floor};
use ctx_storage::sys::os_bytes;

static NEXT: AtomicUsize = AtomicUsize::new(0);
static SERIAL: Mutex<()> = Mutex::new(());

fn serial() -> std::sync::MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(|e| e.into_inner())
}

fn scratch(label: &str) -> PathBuf {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("config-turn-{label}-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join(".contexture")).expect("the drawer folder");
    root
}

fn root_bytes(root: &Path) -> Vec<u8> {
    os_bytes(root.as_os_str())
}

fn drawer_bytes(root: &Path) -> Vec<u8> {
    os_bytes(root.join(".contexture").as_os_str())
}

fn dead_pid() -> u32 {
    let mut n = 900_000u32;
    while ctx_storage::sys::alive(n.to_string().as_bytes()) {
        n += 1;
    }
    n
}

fn config_lock(root: &Path) -> Vec<u8> {
    let r = root_bytes(root);
    ctx_storage::sys::q(&[&r, b"/.contexture/tmp/locks/config.lock"])
}

fn wait_until(mut cond: impl FnMut() -> bool, bound: Duration) -> bool {
    let started = Instant::now();
    while started.elapsed() < bound {
        if cond() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    cond()
}

#[test]
fn the_file_turn_holds_the_shared_config_turn_and_the_writer_waits_in_memory() {
    let _serial = serial();
    let root = scratch("shared");
    let conf = root.join(".contexture/config");
    fs::write(&conf, b"keep: 1\n").expect("the configuration");
    let holder_who = dead_pid();
    let turn = FileTurn::take(
        &root_bytes(&root),
        b".contexture/config",
        holder_who,
        Duration::from_secs(2),
    )
    .expect("the file turn");
    let lock = config_lock(&root);
    assert_eq!(
        fs::read(root.join(".contexture/tmp/locks/config.lock/pid")).expect("the disk pid"),
        format!("{holder_who}\n").into_bytes()
    );
    let (done_tx, done_rx) = mpsc::channel();
    let ctx = drawer_bytes(&root);
    let writer = std::thread::spawn(move || {
        let result = apply(&ctx, b"alpha.x", Mode::Set(b"one"), Duration::from_secs(2));
        let _ = done_tx.send(result.is_ok());
    });
    assert!(
        wait_until(
            || registry::waiters(Floor::Turn, &lock) == 1,
            Duration::from_secs(2)
        ),
        "the writer waits in the shared config turn queue"
    );
    assert!(
        matches!(done_rx.try_recv(), Err(mpsc::TryRecvError::Empty)),
        "the writer does not enter while the file turn holds the config turn"
    );
    assert_eq!(
        fs::read(root.join(".contexture/tmp/locks/config.lock/pid")).expect("the disk pid"),
        format!("{holder_who}\n").into_bytes(),
        "the waiting writer did not touch the disk lock folder"
    );
    assert_eq!(
        fs::read(&conf).expect("the configuration"),
        b"keep: 1\n",
        "the waiting writer wrote nothing"
    );
    let released = Instant::now();
    drop(turn);
    let ok = done_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("the writer woke after the file turn dropped");
    let elapsed = released.elapsed();
    writer.join().expect("the writer thread");
    assert!(ok, "the writer landed after the grant");
    assert!(
        elapsed < Duration::from_millis(200),
        "the writer woke promptly from the memory queue: {elapsed:?}"
    );
    assert_eq!(
        fs::read(&conf).expect("the configuration"),
        b"keep: 1\nalpha.x: one\n"
    );
    assert!(!root.join(".contexture/tmp/locks/config.lock").is_dir());
    assert_eq!(registry::waiters(Floor::Turn, &lock), 0);
    assert_eq!(registry::occupancy().turns, 0);
    let _ = fs::remove_dir_all(root);
}

#[test]
fn the_writer_frees_an_unknown_own_pid_config_lock_and_takes_it() {
    let _serial = serial();
    let root = scratch("own-pid");
    let lock = root.join(".contexture/tmp/locks/config.lock");
    fs::create_dir_all(&lock).expect("the stale lock folder");
    fs::write(
        lock.join("pid"),
        format!("{}\n", std::process::id()).into_bytes(),
    )
    .expect("the own id pid");
    let ctx = drawer_bytes(&root);
    let started = Instant::now();
    apply(
        &ctx,
        b"alpha.x",
        Mode::Set(b"one"),
        Duration::from_millis(150),
    )
    .expect("the writer frees its own process's unknown lock");
    let elapsed = started.elapsed();
    assert!(
        elapsed < Duration::from_secs(2),
        "the own-pid unknown lock was freed without the wait: {elapsed:?}"
    );
    assert_eq!(
        fs::read(root.join(".contexture/config")).expect("the configuration"),
        b"alpha.x: one\n"
    );
    assert!(!lock.is_dir(), "the writer gave its lock back");
    let _ = fs::remove_dir_all(root);
}
