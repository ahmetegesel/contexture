//! The turn floor in memory: the unit turn, the library lock, and the configuration turn take
//! their floor slot first come first served before touching disk, count the memory wait in the
//! one wait, keep name order for unit sets, free an own-pid lock the list does not name, give the
//! disk lock back before releasing the lease, and register and release their cleanup holds.

#![cfg(test)]

pub mod common;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Mutex};
use std::time::{Duration, Instant};

use ctx_core::contract::{TurnSet, Unit};
use ctx_loop::file;
use ctx_loop::turn::{FileTurn, LibLock, Turn, Turns};
use ctx_storage::registry::{self, Floor};
use ctx_storage::sys::{is_dir, mkdir_p, path_of, q, remove_tree};

static NEXT: AtomicUsize = AtomicUsize::new(0);
static SERIAL: Mutex<()> = Mutex::new(());

fn serial() -> std::sync::MutexGuard<'static, ()> {
    let guard = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    registry::declare_app_handler();
    guard
}

fn scratch(label: &str) -> PathBuf {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("turn-memory-{label}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join(".contexture")).expect("the drawer folder");
    root
}

fn bytes(root: &Path) -> Vec<u8> {
    root.to_string_lossy().as_bytes().to_vec()
}

fn unit_lock(root: &[u8], name: &[u8]) -> Vec<u8> {
    q(&[root, b"/.contexture/tmp/locks/unit/", name, b".lock"])
}

fn lib_lock(root: &[u8], name: &[u8]) -> Vec<u8> {
    q(&[root, b"/.contexture/tmp/locks/lib/", name, b".lock"])
}

fn config_lock(root: &[u8]) -> Vec<u8> {
    q(&[root, b"/.contexture/tmp/locks/config.lock"])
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

fn unit(name: &[u8]) -> Unit {
    Unit::new(name).expect("the unit name")
}

fn plant_lock(lock: &[u8], pid: &[u8]) {
    mkdir_p(lock);
    std::fs::write(path_of(&q(&[lock, b"/pid"])), q(&[pid, b"\n"])).expect("the plant pid");
}

#[test]
fn unit_turns_take_names_in_order_and_once() {
    let _serial = serial();
    let root = scratch("names");
    let store = common::store(&bytes(&root), b"unit");
    let set = TurnSet::Units(vec![unit(b"zeta"), unit(b"alpha"), unit(b"zeta")]);
    let held = Turns::take(&store, &set, 4242, Duration::from_secs(2)).expect("the unit set");
    assert_eq!(
        held.units(),
        vec![b"alpha".as_slice(), b"zeta".as_slice()],
        "name order, each unit once"
    );
    let root_b = bytes(&root);
    for name in [b"alpha".as_slice(), b"zeta".as_slice()] {
        let at = unit_lock(&root_b, name);
        assert!(is_dir(&at));
        assert_eq!(
            std::fs::read(path_of(&q(&[&at, b"/pid"]))).expect("the pid"),
            b"4242\n"
        );
    }
    assert_eq!(registry::occupancy().turns, 2);
    drop(held);
    for name in [b"alpha".as_slice(), b"zeta".as_slice()] {
        assert!(!is_dir(&unit_lock(&root_b, name)));
    }
    assert_eq!(registry::occupancy().turns, 0);
    assert_eq!(registry::occupancy().holds, 0);
    let _ = remove_tree(&root_b);
}

#[test]
fn fcfs_turn_queue_promotes_waiters_in_arrival_order() {
    let _serial = serial();
    let root = scratch("fcfs");
    let root_b = bytes(&root);
    let lock = unit_lock(&root_b, b"u");
    let holder = Turn::take_waiting(&root_b, b"u", 1, Duration::from_secs(5)).expect("holder");
    assert!(is_dir(&lock));
    let (order_tx, order_rx) = mpsc::channel();
    let mut handles = Vec::new();
    for i in 0..3u32 {
        let (tx, root_copy) = (order_tx.clone(), root_b.clone());
        let handle = std::thread::spawn(move || {
            let turn = Turn::take_waiting(&root_copy, b"u", 10 + i, Duration::from_secs(5))
                .expect("the queued turn");
            let _ = tx.send(i);
            drop(turn);
        });
        assert!(
            wait_until(
                || registry::waiters(Floor::Turn, &lock) == (i as usize) + 1,
                Duration::from_secs(2)
            ),
            "waiter {} queued in memory",
            i + 1
        );
        handles.push(handle);
    }
    assert_eq!(registry::occupancy().turns, 1);
    drop(holder);
    for handle in handles {
        handle.join().expect("the waiter thread");
    }
    let mut order = Vec::new();
    while let Ok(i) = order_rx.try_recv() {
        order.push(i);
    }
    assert_eq!(order, vec![0, 1, 2], "the turn queue promotes the head");
    assert_eq!(registry::occupancy().turns, 0);
    assert_eq!(registry::occupancy().holds, 0);
    assert!(!is_dir(&lock));
    let _ = remove_tree(&root_b);
}

#[test]
fn same_program_turn_wait_wakes_promptly_and_takes_disk_only_when_granted() {
    let _serial = serial();
    let root = scratch("prompt");
    let root_b = bytes(&root);
    let lock = lib_lock(&root_b, b"store");
    let holder =
        LibLock::take_waiting(&root_b, b"store", 100, Duration::from_secs(2)).expect("holder");
    assert_eq!(
        std::fs::read(path_of(&q(&[&lock, b"/pid"]))).expect("the holder pid"),
        b"100\n"
    );
    let (tx, rx) = mpsc::channel();
    let waiter_root = root_b.clone();
    let waiter = std::thread::spawn(move || {
        let result = LibLock::take_waiting(&waiter_root, b"store", 200, Duration::from_secs(2));
        let _ = tx.send(result);
    });
    assert!(
        wait_until(
            || registry::waiters(Floor::Turn, &lock) == 1,
            Duration::from_secs(2)
        ),
        "the second change waits in memory on the turn floor"
    );
    assert_eq!(registry::occupancy().turns, 1);
    assert_eq!(
        std::fs::read(path_of(&q(&[&lock, b"/pid"]))).expect("the holder pid"),
        b"100\n",
        "the waiter touched no disk lock before the grant"
    );
    assert!(rx.try_recv().is_err(), "the waiter has not entered yet");
    let released = Instant::now();
    drop(holder);
    let taken = rx
        .recv_timeout(Duration::from_secs(2))
        .expect("the waiter result")
        .expect("the waiter turn");
    let elapsed = released.elapsed();
    waiter.join().expect("the waiter thread");
    assert!(
        elapsed < Duration::from_millis(100),
        "the memory wait woke promptly after the release: {elapsed:?}"
    );
    assert_eq!(
        std::fs::read(path_of(&q(&[&lock, b"/pid"]))).expect("the taker pid"),
        b"200\n",
        "the disk lock was taken only when the turn was granted"
    );
    assert_eq!(registry::occupancy().turns, 1);
    drop(taken);
    assert!(!is_dir(&lock));
    assert_eq!(registry::occupancy().turns, 0);
    assert_eq!(registry::occupancy().holds, 0);
    let _ = remove_tree(&root_b);
}

#[test]
fn own_pid_unknown_turn_locks_are_freed_for_unit_library_and_config() {
    let _serial = serial();
    let root = scratch("own-pid");
    let root_b = bytes(&root);
    let own = std::process::id();
    let own_b = own.to_string().into_bytes();
    let unit_at = unit_lock(&root_b, b"own");
    plant_lock(&unit_at, &own_b);
    let started = Instant::now();
    let turn = Turn::take_waiting(&root_b, b"own", own, Duration::from_millis(150))
        .expect("the own-pid unit lock is freed");
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "the own-pid unit lock was freed without the wait"
    );
    assert!(is_dir(&unit_at), "the taken unit lock stands");
    assert_eq!(
        std::fs::read(path_of(&q(&[&unit_at, b"/pid"]))).expect("the unit pid"),
        q(&[&own_b, b"\n"])
    );
    drop(turn);
    assert!(!is_dir(&unit_at));

    let lib_at = lib_lock(&root_b, b"store");
    plant_lock(&lib_at, &own_b);
    let started = Instant::now();
    let lock = LibLock::take_waiting(&root_b, b"store", own, Duration::from_millis(150))
        .expect("the own-pid library lock is freed");
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "the own-pid library lock was freed without the wait"
    );
    drop(lock);
    assert!(!is_dir(&lib_at));

    let config_at = config_lock(&root_b);
    plant_lock(&config_at, &own_b);
    let started = Instant::now();
    let file_turn = FileTurn::take(
        &root_b,
        b".contexture/config",
        own,
        Duration::from_millis(150),
    )
    .expect("the own-pid configuration lock is freed");
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "the own-pid configuration lock was freed without the wait"
    );
    assert!(is_dir(&config_at));
    assert_eq!(
        std::fs::read(path_of(&q(&[&config_at, b"/pid"]))).expect("the config pid"),
        q(&[&own_b, b"\n"])
    );
    drop(file_turn);
    assert!(!is_dir(&config_at));
    assert_eq!(registry::occupancy().turns, 0);
    assert_eq!(registry::occupancy().holds, 0);
    let _ = remove_tree(&root_b);
}

#[test]
fn holds_register_on_take_and_stage_and_release_on_normal_release() {
    let _serial = serial();
    let root = scratch("holds");
    let root_b = bytes(&root);
    assert_eq!(registry::occupancy().holds, 0);
    let turn = Turn::take_waiting(&root_b, b"h", 1, Duration::from_secs(2)).expect("turn");
    assert_eq!(registry::occupancy().holds, 1);
    drop(turn);
    assert_eq!(registry::occupancy().holds, 0);

    let lock =
        LibLock::take_waiting(&root_b, b"store", 1, Duration::from_secs(2)).expect("library lock");
    assert_eq!(registry::occupancy().holds, 1);
    drop(lock);
    assert_eq!(registry::occupancy().holds, 0);

    let file_turn = FileTurn::take(&root_b, b".contexture/config", 1, Duration::from_secs(2))
        .expect("file turn");
    assert_eq!(registry::occupancy().holds, 1);
    let stage = q(&[&root_b, b"/.contexture/config.tmp.1"]);
    file::write(&root_b, b".contexture/config", b"a: 1\n", 1).expect("the file write");
    assert_eq!(registry::occupancy().holds, 1, "the stage hold released");
    assert!(!is_dir(&stage));
    drop(file_turn);
    assert_eq!(registry::occupancy().holds, 0);
    assert_eq!(registry::occupancy().turns, 0);

    let held_stage = q(&[&root_b, b"/.contexture/stage.hold"]);
    ctx_loop::clean::hold_file(&held_stage);
    assert_eq!(registry::occupancy().holds, 1);
    ctx_loop::clean::release_file(&held_stage);
    assert_eq!(registry::occupancy().holds, 0);
    let _ = remove_tree(&root_b);
}

#[test]
fn a_failed_turn_take_leaves_no_slot_folder_or_hold() {
    let _serial = serial();
    let root = scratch("failed");
    let root_b = bytes(&root);
    let store = common::store(&root_b, b"unit");
    let beta = unit_lock(&root_b, b"beta");
    let foreign = std::process::id().to_string().into_bytes();
    plant_lock(&beta, &foreign);
    let err = Turns::take(
        &store,
        &TurnSet::Units(vec![unit(b"beta"), unit(b"alpha")]),
        4242,
        Duration::from_millis(150),
    )
    .expect_err("the live second unit refuses the set");
    assert_eq!(err.rc, 2);
    assert_eq!(
        err.stderr,
        b"unit: error: the unit lock of 'beta' is held (60 s timeout) (ERR_STORAGE_LOCKED)\n"
    );
    let alpha = unit_lock(&root_b, b"alpha");
    assert!(
        !is_dir(&alpha),
        "the first unit's lock folder is given back"
    );
    assert!(is_dir(&beta), "the live holder's folder is kept");
    assert_eq!(
        std::fs::read(path_of(&q(&[&beta, b"/pid"]))).expect("the foreign pid"),
        q(&[&foreign, b"\n"])
    );
    assert_eq!(registry::occupancy().turns, 0);
    assert_eq!(registry::occupancy().holds, 0);

    let single = unit_lock(&root_b, b"single");
    plant_lock(&single, &foreign);
    let err = Turn::take_waiting(&root_b, b"single", 4242, Duration::from_millis(120))
        .expect_err("the live single unit refuses");
    assert_eq!(err.rc, 2);
    assert_eq!(registry::occupancy().turns, 0);
    assert_eq!(registry::occupancy().holds, 0);
    let _ = remove_tree(&root_b);
}

#[test]
fn each_turn_drop_gives_the_disk_lock_back_before_the_lease() {
    let source = include_str!("../src/turn.rs");
    for name in ["Turn", "LibLock", "FileTurn"] {
        let marker = format!("impl Drop for {name}");
        let after = source
            .split_once(&marker)
            .map(|(_, rest)| rest)
            .expect("the drop impl");
        let block = after
            .split_once("\n}\n")
            .map(|(body, _)| body)
            .expect("the drop body");
        let disk_at = if name == "FileTurn" {
            block.find("lockdir::release_steps(").unwrap_or(usize::MAX)
        } else {
            block.find("remove_tree(").unwrap_or(usize::MAX)
        };
        let lease_at = block.find("self.lease.take()").unwrap_or(0);
        assert!(
            disk_at != usize::MAX && lease_at > disk_at,
            "{name} releases the disk lock before the memory lease"
        );
    }
}
