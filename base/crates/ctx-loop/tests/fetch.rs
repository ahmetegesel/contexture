//! The fetch's grouping: one grouped read for a unit's state and named parts, the one-get-per-key
//! fallback when the grouped read refuses, absence recorded, and the storage failure carried.

#![cfg(test)]

use std::cell::RefCell;

use ctx_core::contract::{Ask, Part, Unit};
use ctx_loop::fetch::{answer_unit, FetchError};
use ctx_loop::store::Fail;

fn unit() -> Unit {
    Unit::new(b"u").expect("the unit")
}

fn fail() -> Fail {
    Fail {
        rc: 2,
        stderr: b"store.get: error: the read refused (ERR_STORAGE_LOCKED)\n".to_vec(),
    }
}

#[test]
fn a_units_state_and_parts_are_one_grouped_read_with_state_first() {
    let grouped = RefCell::new(Vec::<Vec<Vec<u8>>>::new());
    let singles = RefCell::new(0usize);
    let gm = |keys: &[&[u8]]| {
        grouped
            .borrow_mut()
            .push(keys.iter().map(|k| k.to_vec()).collect());
        Ok(vec![Some(b"state".to_vec()), Some(b"backlog".to_vec())])
    };
    let one = |_k: &[u8]| {
        *singles.borrow_mut() += 1;
        Ok(None)
    };
    let a = answer_unit(&unit(), &[Part::backlog()], gm, one).expect("the fetched unit");
    assert_eq!(
        *grouped.borrow(),
        vec![vec![b"u/state".to_vec(), b"u/backlog".to_vec()]]
    );
    assert_eq!(*singles.borrow(), 0);
    match a {
        Ask::Unit { state, parts, .. } => {
            assert_eq!(state.as_deref(), Some(b"state".as_slice()));
            assert_eq!(parts, vec![(Part::backlog(), Some(b"backlog".to_vec()))]);
        }
        other => panic!("expected the unit's answer, got {other:?}"),
    }
}

#[test]
fn a_refused_grouped_read_falls_back_to_one_get_per_key_and_records_absence() {
    let reads = RefCell::new(Vec::<Vec<u8>>::new());
    let gm = |_keys: &[&[u8]]| -> Result<Vec<Option<Vec<u8>>>, Fail> { Err(fail()) };
    let one = |k: &[u8]| {
        reads.borrow_mut().push(k.to_vec());
        if k == b"u/state" {
            Ok(Some(b"state".to_vec()))
        } else {
            Ok(None)
        }
    };
    let a = answer_unit(&unit(), &[Part::backlog()], gm, one).expect("the fetched unit");
    assert_eq!(
        *reads.borrow(),
        vec![b"u/state".to_vec(), b"u/backlog".to_vec()]
    );
    match a {
        Ask::Unit { state, parts, .. } => {
            assert_eq!(state.as_deref(), Some(b"state".as_slice()));
            assert_eq!(parts, vec![(Part::backlog(), None)]);
        }
        other => panic!("expected the unit's answer, got {other:?}"),
    }
}

#[test]
fn a_missing_state_answers_the_unit_before_its_parts_are_read() {
    let reads = RefCell::new(Vec::<Vec<u8>>::new());
    let gm = |_keys: &[&[u8]]| -> Result<Vec<Option<Vec<u8>>>, Fail> { Err(fail()) };
    let one = |k: &[u8]| {
        reads.borrow_mut().push(k.to_vec());
        Ok(None)
    };
    let a = answer_unit(&unit(), &[Part::backlog()], gm, one).expect("the fetched unit");
    // the state alone was read: an unreadable part never hides a unit that does not exist, as
    // today's fetch_unit answered required = 1
    assert_eq!(*reads.borrow(), vec![b"u/state".to_vec()]);
    match a {
        Ask::Unit { state, parts, .. } => {
            assert_eq!(state, None);
            assert_eq!(parts, vec![(Part::backlog(), None)]);
        }
        other => panic!("expected the unit's answer, got {other:?}"),
    }
}

#[test]
fn a_fallback_read_that_refuses_carries_the_storage_failure() {
    let gm = |_keys: &[&[u8]]| -> Result<Vec<Option<Vec<u8>>>, Fail> { Err(fail()) };
    let one = |_k: &[u8]| -> Result<Option<Vec<u8>>, Fail> { Err(fail()) };
    assert!(matches!(
        answer_unit(&unit(), &[Part::backlog()], gm, one),
        Err(FetchError::Storage(f)) if f.rc == 2
    ));
}
