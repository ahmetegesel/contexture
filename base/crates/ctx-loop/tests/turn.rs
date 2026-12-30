//! The turn contract: a named set of units taken in name order before the first read, each unit
//! once, and given back whole when the set drops; an empty set takes nothing; the store handle's
//! one namespace takes its library lock as the second kind of set.

#![cfg(test)]

pub mod common;

use std::time::{Duration, Instant};

use ctx_core::contract::{TurnSet, Unit};
use ctx_loop::turn::{LibLock, Turn, Turns};
use ctx_storage::sys::{is_dir, mkdir_p, path_of, q, remove_tree};

fn scratch(name: &str) -> Vec<u8> {
    let root = q(&[
        env!("CARGO_MANIFEST_DIR").as_bytes(),
        b"/../../../.contexture/tmp/store-put-set/turn-",
        name.as_bytes(),
        b"-",
        std::process::id().to_string().as_bytes(),
    ]);
    remove_tree(&root);
    mkdir_p(&root);
    root
}

fn unit(name: &[u8]) -> Unit {
    Unit::new(name).expect("the unit")
}

fn lock(root: &[u8], name: &[u8]) -> Vec<u8> {
    q(&[root, b"/.contexture/tmp/locks/unit/", name, b".lock"])
}

fn library(root: &[u8], name: &[u8]) -> Vec<u8> {
    q(&[root, b"/.contexture/tmp/locks/lib/", name, b".lock"])
}

#[test]
fn the_turn_contract_takes_two_units_in_name_order_and_gives_them_back() {
    let root = scratch("two-units");
    let store = common::store(&root, b"unit");
    let set = TurnSet::Units(vec![unit(b"zeta"), unit(b"alpha"), unit(b"zeta")]);
    let held = Turns::take(&store, &set, 4242, ctx_storage::LOCK_WAIT).expect("the set");
    assert_eq!(
        held.units(),
        vec![b"alpha".as_slice(), b"zeta".as_slice()],
        "name order, each unit once"
    );
    for name in [b"alpha".as_slice(), b"zeta".as_slice()] {
        let at = lock(&root, name);
        assert!(is_dir(&at), "the lock folder of {name:?}");
        assert_eq!(
            std::fs::read(path_of(&q(&[&at, b"/pid"]))).expect("the holder"),
            b"4242\n"
        );
    }
    drop(held);
    for name in [b"alpha".as_slice(), b"zeta".as_slice()] {
        assert!(
            !is_dir(&lock(&root, name)),
            "the lock folder of {name:?} is given back"
        );
    }
    remove_tree(&root);
}

#[test]
fn an_empty_set_takes_nothing() {
    let root = scratch("empty");
    let store = common::store(&root, b"unit");
    let held =
        Turns::take(&store, &TurnSet::none(), 4242, ctx_storage::LOCK_WAIT).expect("the empty set");
    assert!(held.units().is_empty());
    assert!(!is_dir(&q(&[&root, b"/.contexture/tmp/locks"])));
    remove_tree(&root);
}

#[test]
fn the_namespace_set_takes_the_library_lock_with_the_holder_handed_in() {
    let root = scratch("namespace");
    let store = common::store(&root, b"store");
    let held = Turns::take(
        &store,
        &TurnSet::Namespace(b"store".to_vec()),
        4242,
        ctx_storage::LOCK_WAIT,
    )
    .expect("the namespace set");
    assert!(held.units().is_empty());
    let at = library(&root, b"store");
    assert!(is_dir(&at), "the library lock folder");
    assert_eq!(
        std::fs::read(path_of(&q(&[&at, b"/pid"]))).expect("the holder"),
        b"4242\n"
    );
    drop(held);
    assert!(!is_dir(&at), "the library lock is given back");
    remove_tree(&root);
}

#[test]
fn a_dead_library_holder_is_taken_over_at_once() {
    let root = scratch("namespace-dead");
    let dir = q(&[&root, b"/.contexture/tmp/locks/lib"]);
    mkdir_p(&dir);
    let at = q(&[&dir, b"/store.lock"]);
    std::fs::create_dir(path_of(&at)).expect("the lock folder");
    std::fs::write(path_of(&q(&[&at, b"/pid"])), b"999999999\n").expect("the dead holder");
    let store = common::store(&root, b"store");
    let held = Turns::take(
        &store,
        &TurnSet::Namespace(b"store".to_vec()),
        4242,
        Duration::from_millis(150),
    )
    .expect("the dead holder's lock");
    assert_eq!(
        std::fs::read(path_of(&q(&[&at, b"/pid"]))).expect("the holder"),
        b"4242\n"
    );
    drop(held);
    remove_tree(&root);
}

#[test]
fn a_dead_unit_holder_is_taken_over_at_once() {
    let root = scratch("unit-dead");
    let dir = q(&[&root, b"/.contexture/tmp/locks/unit"]);
    mkdir_p(&dir);
    let at = q(&[&dir, b"/u.lock"]);
    std::fs::create_dir(path_of(&at)).expect("the lock folder");
    std::fs::write(path_of(&q(&[&at, b"/pid"])), b"999999999\n").expect("the dead holder");
    let store = common::store(&root, b"unit");
    let held = Turns::take(
        &store,
        &TurnSet::Units(vec![unit(b"u")]),
        4242,
        Duration::from_millis(150),
    )
    .expect("the dead holder's lock");
    assert_eq!(held.units(), vec![b"u".as_slice()]);
    assert_eq!(
        std::fs::read(path_of(&q(&[&at, b"/pid"]))).expect("the holder"),
        b"4242\n"
    );
    drop(held);
    assert!(!is_dir(&at), "the unit lock is given back");
    remove_tree(&root);
}

// RC-01 [the-engine-r18] hands the one product wait ctx_storage::LOCK_WAIT through the public turn path: a live holder is waited on past 2 s, then the turn lands once the holder releases
#[test]
fn the_public_turn_holds_the_default_sixty_second_wait_constant() {
    let root = scratch("unit-default-bound");
    let dir = q(&[&root, b"/.contexture/tmp/locks/unit"]);
    mkdir_p(&dir);
    let at = q(&[&dir, b"/u.lock"]);
    std::fs::create_dir(path_of(&at)).expect("the lock folder");
    std::fs::write(
        path_of(&q(&[&at, b"/pid"])),
        format!("{}\n", std::process::id()).as_bytes(),
    )
    .expect("the holder");
    let thread_root = root.clone();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::scope(|scope| {
        let waiting = scope.spawn(move || {
            let store = common::store(&thread_root, b"unit");
            let result = Turns::take(
                &store,
                &TurnSet::Units(vec![unit(b"u")]),
                4242,
                ctx_storage::LOCK_WAIT,
            );
            let _ = tx.send(result);
        });
        let early = rx.recv_timeout(Duration::from_secs(2));
        // Always release the holder before joining, so a failure never waits out the 60 s bound.
        remove_tree(&at);
        let outcome = match early {
            Ok(result) => Err(ctx_loop::store::Fail {
                rc: 2,
                stderr: format!(
                    "the public turn finished while the holder was live within 2 s: {result:?}"
                )
                .into_bytes(),
            }),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                match rx.recv_timeout(Duration::from_secs(10)) {
                    Ok(result) => result,
                    Err(e) => Err(ctx_loop::store::Fail {
                        rc: 2,
                        stderr: format!("the turn did not return after release: {e:?}")
                            .into_bytes(),
                    }),
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => Err(ctx_loop::store::Fail {
                rc: 2,
                stderr: b"the waiting turn thread ended without a result".to_vec(),
            }),
        };
        waiting.join().expect("the waiting turn thread");
        let held =
            outcome.expect("the public turn held the default 60 s wait and landed after release");
        assert_eq!(
            held.units(),
            vec![b"u".as_slice()],
            "the unit turn taken once the holder released"
        );
        assert_eq!(
            std::fs::read(path_of(&q(&[&at, b"/pid"]))).expect("the holder"),
            b"4242\n"
        );
        drop(held);
        assert!(!is_dir(&at), "the unit lock is given back");
    });
    remove_tree(&root);
}

// RC-01 [the-engine-r18] the public turn waits for a live holder and takes the unit turn once it is given back; the inline src/turn.rs 150 ms test proves the refusal bound
#[test]
fn a_waiting_public_turn_takes_the_unit_turn_once_a_live_holder_gives_it_back() {
    let root = scratch("unit-wait-release");
    let dir = q(&[&root, b"/.contexture/tmp/locks/unit"]);
    mkdir_p(&dir);
    let at = q(&[&dir, b"/u.lock"]);
    std::fs::create_dir(path_of(&at)).expect("the lock folder");
    std::fs::write(
        path_of(&q(&[&at, b"/pid"])),
        format!("{}\n", std::process::id()).as_bytes(),
    )
    .expect("the holder");
    let release = at.clone();
    let holder = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(150));
        remove_tree(&release);
    });
    let store = common::store(&root, b"unit");
    let held = Turns::take(
        &store,
        &TurnSet::Units(vec![unit(b"u")]),
        4242,
        ctx_storage::LOCK_WAIT,
    )
    .expect("the turn once the holder gave it back");
    holder.join().expect("the holder thread");
    assert_eq!(held.units(), vec![b"u".as_slice()]);
    assert_eq!(
        std::fs::read(path_of(&q(&[&at, b"/pid"]))).expect("the holder"),
        b"4242\n"
    );
    drop(held);
    assert!(!is_dir(&at), "the unit lock is given back");
    remove_tree(&root);
}

#[test]
fn a_namespace_the_store_does_not_answer_for_is_the_loops_own_refusal() {
    let root = scratch("namespace-other");
    let store = common::store(&root, b"store");
    let err = Turns::take(
        &store,
        &TurnSet::Namespace(b"unit".to_vec()),
        4242,
        ctx_storage::LOCK_WAIT,
    )
    .expect_err("the other namespace");
    assert_eq!(err.rc, 2);
    assert_eq!(
        err.stderr,
        b"lib.lock: error: the loop's store answers namespace 'store', not 'unit' (ERR_CAPABILITY_UNSUPPORTED)\n"
    );
    remove_tree(&root);
}

#[test]
fn the_public_turn_refuses_a_live_holder_at_the_short_wait_with_the_exact_line() {
    let root = scratch("unit-short-hold");
    let dir = q(&[&root, b"/.contexture/tmp/locks/unit"]);
    mkdir_p(&dir);
    let at = lock(&root, b"u");
    std::fs::create_dir(path_of(&at)).expect("the lock folder");
    let holder = format!("{}\n", std::process::id()).into_bytes();
    std::fs::write(path_of(&q(&[&at, b"/pid"])), &holder).expect("the holder");
    let started = Instant::now();
    let err = Turn::take_waiting(&root, b"u", 4242, Duration::from_millis(150))
        .expect_err("the held turn");
    let elapsed = started.elapsed();
    assert_eq!(err.rc, 2);
    assert_eq!(
        err.stderr,
        b"unit: error: the unit lock of 'u' is held (60 s timeout) (ERR_STORAGE_LOCKED)\n"
    );
    assert!(
        elapsed >= Duration::from_millis(100),
        "the short wait was spent: {elapsed:?}"
    );
    assert!(
        elapsed < Duration::from_secs(5),
        "the short wait bounded the refusal: {elapsed:?}"
    );
    assert!(is_dir(&at), "the live holder's lock folder is kept");
    assert_eq!(
        std::fs::read(path_of(&q(&[&at, b"/pid"]))).expect("the holder"),
        holder,
        "the live holder's pid is untouched"
    );
    remove_tree(&root);
}

#[test]
fn the_public_library_turn_refuses_a_live_holder_at_the_short_wait_with_the_exact_line() {
    let root = scratch("library-short-hold");
    let dir = q(&[&root, b"/.contexture/tmp/locks/lib"]);
    mkdir_p(&dir);
    let at = library(&root, b"store");
    std::fs::create_dir(path_of(&at)).expect("the library lock folder");
    let holder = format!("{}\n", std::process::id()).into_bytes();
    std::fs::write(path_of(&q(&[&at, b"/pid"])), &holder).expect("the holder");
    let started = Instant::now();
    let err = LibLock::take_waiting(&root, b"store", 4242, Duration::from_millis(150))
        .expect_err("the held library lock");
    let elapsed = started.elapsed();
    assert_eq!(err.rc, 2);
    assert_eq!(
        err.stderr,
        b"lib.lock: error: the library lock of 'store' is held (60 s timeout) (ERR_STORAGE_LOCKED)\n"
    );
    assert!(
        elapsed >= Duration::from_millis(100),
        "the short wait was spent: {elapsed:?}"
    );
    assert!(
        elapsed < Duration::from_secs(5),
        "the short wait bounded the refusal: {elapsed:?}"
    );
    assert!(is_dir(&at), "the live holder's library lock is kept");
    assert_eq!(
        std::fs::read(path_of(&q(&[&at, b"/pid"]))).expect("the holder"),
        holder,
        "the live holder's pid is untouched"
    );
    remove_tree(&root);
}

#[test]
fn the_store_lock_refuses_a_live_library_holder_at_the_short_wait_with_the_exact_line() {
    let root = scratch("store-lock-short-hold");
    let dir = q(&[&root, b"/.contexture/tmp/locks/lib"]);
    mkdir_p(&dir);
    let at = library(&root, b"store");
    std::fs::create_dir(path_of(&at)).expect("the library lock folder");
    let holder = format!("{}\n", std::process::id()).into_bytes();
    std::fs::write(path_of(&q(&[&at, b"/pid"])), &holder).expect("the holder");
    let store = common::store(&root, b"store");
    let started = Instant::now();
    let err = store
        .lock(4242, Duration::from_millis(150))
        .expect_err("the held library lock");
    let elapsed = started.elapsed();
    assert_eq!(err.rc, 2);
    assert_eq!(
        err.stderr,
        b"lib.lock: error: the library lock of 'store' is held (60 s timeout) (ERR_STORAGE_LOCKED)\n"
    );
    assert!(
        elapsed >= Duration::from_millis(100),
        "the short wait was spent: {elapsed:?}"
    );
    assert!(
        elapsed < Duration::from_secs(5),
        "the short wait bounded the refusal: {elapsed:?}"
    );
    assert!(is_dir(&at), "the live holder's library lock is kept");
    assert_eq!(
        std::fs::read(path_of(&q(&[&at, b"/pid"]))).expect("the holder"),
        holder
    );
    remove_tree(&root);
}

#[test]
fn the_namespace_turn_refuses_a_live_library_holder_at_the_short_wait_with_the_exact_line() {
    let root = scratch("namespace-short-hold");
    let dir = q(&[&root, b"/.contexture/tmp/locks/lib"]);
    mkdir_p(&dir);
    let at = library(&root, b"store");
    std::fs::create_dir(path_of(&at)).expect("the library lock folder");
    let holder = format!("{}\n", std::process::id()).into_bytes();
    std::fs::write(path_of(&q(&[&at, b"/pid"])), &holder).expect("the holder");
    let store = common::store(&root, b"store");
    let started = Instant::now();
    let err = Turns::take(
        &store,
        &TurnSet::Namespace(b"store".to_vec()),
        4242,
        Duration::from_millis(150),
    )
    .expect_err("the held namespace turn");
    let elapsed = started.elapsed();
    assert_eq!(err.rc, 2);
    assert_eq!(
        err.stderr,
        b"lib.lock: error: the library lock of 'store' is held (60 s timeout) (ERR_STORAGE_LOCKED)\n"
    );
    assert!(
        elapsed >= Duration::from_millis(100),
        "the short wait was spent: {elapsed:?}"
    );
    assert!(
        elapsed < Duration::from_secs(5),
        "the short wait bounded the refusal: {elapsed:?}"
    );
    assert!(is_dir(&at), "the live holder's library lock is kept");
    assert_eq!(
        std::fs::read(path_of(&q(&[&at, b"/pid"]))).expect("the holder"),
        holder
    );
    remove_tree(&root);
}

#[test]
fn the_public_turn_refuses_a_lock_folder_it_cannot_make() {
    let root = scratch("unit-folder-failure");
    mkdir_p(&q(&[&root, b"/.contexture/tmp"]));
    std::fs::write(path_of(&q(&[&root, b"/.contexture/tmp/locks"])), b"file")
        .expect("the folder blocker");
    let started = Instant::now();
    let err = Turn::take_waiting(&root, b"u", 4242, Duration::from_millis(150))
        .expect_err("the folder refusal");
    let elapsed = started.elapsed();
    assert_eq!(err.rc, 2);
    assert_eq!(
        err.stderr,
        b"unit: error: cannot create the lock folder (ERR_STORAGE_WRITE)\n"
    );
    assert!(
        elapsed < Duration::from_secs(5),
        "the folder refusal does not wait: {elapsed:?}"
    );
    remove_tree(&root);
}

#[test]
fn the_public_library_turn_refuses_a_lock_folder_it_cannot_make() {
    let root = scratch("library-folder-failure");
    mkdir_p(&q(&[&root, b"/.contexture/tmp"]));
    std::fs::write(path_of(&q(&[&root, b"/.contexture/tmp/locks"])), b"file")
        .expect("the folder blocker");
    let started = Instant::now();
    let err = LibLock::take_waiting(&root, b"store", 4242, Duration::from_millis(150))
        .expect_err("the folder refusal");
    let elapsed = started.elapsed();
    assert_eq!(err.rc, 2);
    assert_eq!(
        err.stderr,
        b"lib.lock: error: cannot create the library lock folder of 'store' (ERR_STORAGE_WRITE)\n"
    );
    assert!(
        elapsed < Duration::from_secs(5),
        "the folder refusal does not wait: {elapsed:?}"
    );
    remove_tree(&root);
}

#[test]
fn the_public_turns_state_their_holder_pid_refusal_lines() {
    let turn = Turn::holder_pid_refusal();
    assert_eq!(turn.rc, 2);
    assert_eq!(
        turn.stderr,
        b"unit: error: cannot write the unit lock holder pid (ERR_STORAGE_WRITE)\n"
    );
    let library = LibLock::holder_pid_refusal(b"store");
    assert_eq!(library.rc, 2);
    assert_eq!(
        library.stderr,
        b"lib.lock: error: cannot write the library lock holder pid of 'store' (ERR_STORAGE_WRITE)\n"
    );
}

#[test]
fn the_public_turn_takes_over_a_dead_holder_at_the_short_wait() {
    let root = scratch("unit-dead-short");
    let dir = q(&[&root, b"/.contexture/tmp/locks/unit"]);
    mkdir_p(&dir);
    let at = lock(&root, b"d");
    std::fs::create_dir(path_of(&at)).expect("the dead lock folder");
    std::fs::write(path_of(&q(&[&at, b"/pid"])), b"999999999\n").expect("the dead holder");
    let started = Instant::now();
    let turn = Turn::take_waiting(&root, b"d", 4242, Duration::from_millis(150))
        .expect("the dead holder's turn");
    let elapsed = started.elapsed();
    assert!(
        elapsed < Duration::from_secs(5),
        "the dead holder is taken over at once: {elapsed:?}"
    );
    assert_eq!(
        std::fs::read(path_of(&q(&[&at, b"/pid"]))).expect("the holder"),
        b"4242\n"
    );
    drop(turn);
    assert!(!is_dir(&at), "the unit lock is given back");
    remove_tree(&root);
}

#[test]
fn a_pidless_unit_lock_gets_its_ten_poll_grace_and_is_taken_over() {
    let root = scratch("unit-pidless-grace");
    let dir = q(&[&root, b"/.contexture/tmp/locks/unit"]);
    mkdir_p(&dir);
    let at = lock(&root, b"p");
    std::fs::create_dir(path_of(&at)).expect("the pidless lock folder");
    let started = Instant::now();
    let turn = Turn::take_waiting(&root, b"p", 4242, Duration::from_millis(5000))
        .expect("the pidless lock's grace");
    let elapsed = started.elapsed();
    assert!(
        elapsed >= Duration::from_millis(800),
        "the ten poll grace was spent: {elapsed:?}"
    );
    assert!(
        elapsed < Duration::from_secs(5),
        "the short wait bounded the grace: {elapsed:?}"
    );
    assert_eq!(
        std::fs::read(path_of(&q(&[&at, b"/pid"]))).expect("the holder"),
        b"4242\n"
    );
    drop(turn);
    assert!(!is_dir(&at), "the unit lock is given back");
    remove_tree(&root);
}

#[test]
fn a_pidless_library_lock_gets_its_ten_poll_grace_and_is_taken_over() {
    let root = scratch("library-pidless-grace");
    let dir = q(&[&root, b"/.contexture/tmp/locks/lib"]);
    mkdir_p(&dir);
    let at = library(&root, b"store");
    std::fs::create_dir(path_of(&at)).expect("the pidless library lock folder");
    let started = Instant::now();
    let lock = LibLock::take_waiting(&root, b"store", 4242, Duration::from_millis(5000))
        .expect("the pidless library lock's grace");
    let elapsed = started.elapsed();
    assert!(
        elapsed >= Duration::from_millis(800),
        "the ten poll grace was spent: {elapsed:?}"
    );
    assert!(
        elapsed < Duration::from_secs(5),
        "the short wait bounded the grace: {elapsed:?}"
    );
    assert_eq!(
        std::fs::read(path_of(&q(&[&at, b"/pid"]))).expect("the holder"),
        b"4242\n"
    );
    drop(lock);
    assert!(!is_dir(&at), "the library lock is given back");
    remove_tree(&root);
}

#[test]
fn turns_give_the_first_units_lock_back_when_the_second_units_lock_is_held_live() {
    let root = scratch("first-lock-back");
    let dir = q(&[&root, b"/.contexture/tmp/locks/unit"]);
    mkdir_p(&dir);
    let held = lock(&root, b"beta");
    std::fs::create_dir(path_of(&held)).expect("the second unit's lock folder");
    let holder = format!("{}\n", std::process::id()).into_bytes();
    std::fs::write(path_of(&q(&[&held, b"/pid"])), &holder).expect("the holder");
    let store = common::store(&root, b"unit");
    let started = Instant::now();
    let err = Turns::take(
        &store,
        &TurnSet::Units(vec![unit(b"beta"), unit(b"alpha")]),
        4242,
        Duration::from_millis(150),
    )
    .expect_err("the second unit held live");
    let elapsed = started.elapsed();
    assert_eq!(err.rc, 2);
    assert_eq!(
        err.stderr,
        b"unit: error: the unit lock of 'beta' is held (60 s timeout) (ERR_STORAGE_LOCKED)\n"
    );
    assert!(
        elapsed >= Duration::from_millis(100),
        "the short wait was spent: {elapsed:?}"
    );
    assert!(
        elapsed < Duration::from_secs(5),
        "the short wait bounded the refusal: {elapsed:?}"
    );
    assert!(
        !is_dir(&lock(&root, b"alpha")),
        "the first unit's lock folder is given back"
    );
    assert!(
        is_dir(&held),
        "the live second holder's lock folder is untouched"
    );
    assert_eq!(
        std::fs::read(path_of(&q(&[&held, b"/pid"]))).expect("the holder"),
        holder,
        "the live second holder's pid is untouched"
    );
    remove_tree(&root);
}
