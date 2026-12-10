//! The turn contract: a named set of units taken in name order before the first read, each unit
//! once, and given back whole when the set drops; an empty set takes nothing.

#![cfg(test)]
#![cfg(unix)]

use ctx_core::contract::Unit;
use ctx_loop::turn::Turns;
use ctx_storage::sys::{is_dir, mkdir_p, path_of, q, remove_tree};

fn scratch(name: &str) -> Vec<u8> {
    let root = q(&[
        env!("CARGO_MANIFEST_DIR").as_bytes(),
        b"/../../../.contexture/tmp/recut-contract-job/turn-",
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

#[test]
fn the_turn_contract_takes_two_units_in_name_order_and_gives_them_back() {
    let root = scratch("two-units");
    let set = vec![unit(b"zeta"), unit(b"alpha"), unit(b"zeta")];
    let held = Turns::take(&root, &set, 4242).expect("the set");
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
    let held = Turns::take(&root, &[], 4242).expect("the empty set");
    assert!(held.units().is_empty());
    assert!(!is_dir(&q(&[&root, b"/.contexture/tmp/locks"])));
    remove_tree(&root);
}
