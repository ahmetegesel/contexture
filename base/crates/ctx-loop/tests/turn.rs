//! The turn contract: a named set of units taken in name order before the first read, each unit
//! once, and given back whole when the set drops; an empty set takes nothing; the store handle's
//! one namespace takes its library lock as the second kind of set.

#![cfg(test)]

use ctx_core::contract::{TurnSet, Unit};
use ctx_loop::store::Store;
use ctx_loop::turn::Turns;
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
    let store = Store::open(&root, b"unit");
    let set = TurnSet::Units(vec![unit(b"zeta"), unit(b"alpha"), unit(b"zeta")]);
    let held = Turns::take(&store, &set, 4242).expect("the set");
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
    let store = Store::open(&root, b"unit");
    let held = Turns::take(&store, &TurnSet::none(), 4242).expect("the empty set");
    assert!(held.units().is_empty());
    assert!(!is_dir(&q(&[&root, b"/.contexture/tmp/locks"])));
    remove_tree(&root);
}

#[test]
fn the_namespace_set_takes_the_library_lock_with_the_holder_handed_in() {
    let root = scratch("namespace");
    let store = Store::open(&root, b"store");
    let held = Turns::take(&store, &TurnSet::Namespace(b"store".to_vec()), 4242)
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
    let store = Store::open(&root, b"store");
    let held = Turns::take(&store, &TurnSet::Namespace(b"store".to_vec()), 4242)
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
    let store = Store::open(&root, b"unit");
    let held = Turns::take(&store, &TurnSet::Units(vec![unit(b"u")]), 4242)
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

// RC-01 [the-engine-r18] holds the default 60 s WAIT constant through the public turn path: a live holder is waited on past 2 s, then the turn lands once the holder releases; reddens when WAIT is planted 60 s -> 1 s (TURN-BOUND)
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
            let store = Store::open(&thread_root, b"unit");
            let result = Turns::take(&store, &TurnSet::Units(vec![unit(b"u")]), 4242);
            let _ = tx.send(result);
        });
        let early = rx.recv_timeout(std::time::Duration::from_secs(2));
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
                match rx.recv_timeout(std::time::Duration::from_secs(10)) {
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
        std::thread::sleep(std::time::Duration::from_millis(150));
        remove_tree(&release);
    });
    let store = Store::open(&root, b"unit");
    let held = Turns::take(&store, &TurnSet::Units(vec![unit(b"u")]), 4242)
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
    let store = Store::open(&root, b"store");
    let err = Turns::take(&store, &TurnSet::Namespace(b"unit".to_vec()), 4242)
        .expect_err("the other namespace");
    assert_eq!(err.rc, 2);
    assert_eq!(
        err.stderr,
        b"lib.lock: error: the loop's store answers namespace 'store', not 'unit' (ERR_CAPABILITY_UNSUPPORTED)\n"
    );
    remove_tree(&root);
}
