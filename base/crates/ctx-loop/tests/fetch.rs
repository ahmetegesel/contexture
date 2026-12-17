//! The fetch's answers in the store contract's words: a group of keys is one batched get with
//! each key's value or its recorded absence in the asked order, and a failed call is the group's
//! whole answer carrying the storage's exit code and its line; a prefix is one listing, its
//! failure the same way. The loop reads keys, never a state or a part.

#![cfg(test)]

use ctx_core::contract::{Ask, GroupAnswer, Key, ListAnswer, ReadFailed};
use ctx_loop::fetch::{answer_group, answer_groups, answer_prefix, answer_prefix_checked};
use ctx_loop::store::Fail;

fn keys() -> Vec<Key> {
    vec![
        Key::new(b"u/state".to_vec()),
        Key::new(b"u/backlog".to_vec()),
    ]
}

fn fail() -> Fail {
    Fail {
        rc: 2,
        stderr: b"store.get: error: the read refused (ERR_STORAGE_LOCKED)\n".to_vec(),
    }
}

#[test]
fn a_group_is_one_batched_get_in_the_asked_order() {
    let asked = std::cell::RefCell::new(Vec::<Vec<Vec<u8>>>::new());
    let a = answer_group(&keys(), |refs| {
        asked
            .borrow_mut()
            .push(refs.iter().map(|k| k.to_vec()).collect());
        Ok(vec![Some(b"state".to_vec()), None])
    });
    assert_eq!(
        *asked.borrow(),
        vec![vec![b"u/state".to_vec(), b"u/backlog".to_vec()]]
    );
    assert_eq!(
        a,
        Ask::Group {
            keys: keys(),
            answer: GroupAnswer::Keys(vec![Some(b"state".to_vec()), None]),
        }
    );
}

#[test]
fn a_failed_group_carries_the_storage_exit_code_and_line_as_values() {
    let a = answer_group(&keys(), |_refs| Err(fail()));
    assert_eq!(
        a,
        Ask::Group {
            keys: keys(),
            answer: GroupAnswer::Failed(ReadFailed {
                code: 2,
                line: b"store.get: error: the read refused (ERR_STORAGE_LOCKED)\n".to_vec(),
            }),
        }
    );
}

#[test]
fn a_prefix_is_one_listing_of_the_stores_keys() {
    let prefix = Key::new(b"u/".to_vec());
    let a = answer_prefix(&prefix, |p| {
        assert_eq!(p, b"u/");
        Ok(vec![b"u/state".to_vec(), b"u/lanes/l/report".to_vec()])
    });
    assert_eq!(
        a,
        Ask::Prefix {
            prefix,
            answer: ListAnswer::Keys(vec![b"u/state".to_vec(), b"u/lanes/l/report".to_vec()]),
        }
    );
}

#[test]
fn a_failed_listing_carries_its_exit_code_and_line_as_values() {
    let prefix = Key::new(b"u/".to_vec());
    let a = answer_prefix(&prefix, |_p| {
        Err(Fail {
            rc: 2,
            stderr: b"store.list: error: the read refused (ERR_STORAGE_READ)\n".to_vec(),
        })
    });
    assert_eq!(
        a,
        Ask::Prefix {
            prefix,
            answer: ListAnswer::Failed(ReadFailed {
                code: 2,
                line: b"store.list: error: the read refused (ERR_STORAGE_READ)\n".to_vec(),
            }),
        }
    );
}

#[test]
fn a_checked_prefix_answers_the_same_listing_under_its_own_ask() {
    let prefix = Key::new(b"ideas/".to_vec());
    let a = answer_prefix_checked(&prefix, |p| {
        assert_eq!(p, b"ideas/");
        Ok(vec![b"ideas/one".to_vec()])
    });
    assert_eq!(
        a,
        Ask::PrefixChecked {
            prefix,
            answer: ListAnswer::Keys(vec![b"ideas/one".to_vec()]),
        }
    );
}

#[test]
fn a_set_of_groups_is_one_call_for_each_group_in_order_and_stops_at_the_first_failure() {
    let groups: Vec<Vec<Key>> = ["u/state", "u/backlog", "u/journal"]
        .iter()
        .map(|k| vec![Key::new(k.as_bytes().to_vec())])
        .collect();
    let asked = std::cell::RefCell::new(Vec::<Vec<Vec<u8>>>::new());
    let asks = answer_groups(&groups, |refs| {
        asked
            .borrow_mut()
            .push(refs.iter().map(|k| k.to_vec()).collect());
        if refs[0] == b"u/backlog" {
            Err(fail())
        } else {
            Ok(vec![Some(refs[0].to_vec())])
        }
    });
    assert_eq!(
        *asked.borrow(),
        vec![vec![b"u/state".to_vec()], vec![b"u/backlog".to_vec()]],
        "one call a group, in order, none after the failed one"
    );
    assert_eq!(
        asks,
        vec![
            Ask::Group {
                keys: groups[0].clone(),
                answer: GroupAnswer::Keys(vec![Some(b"u/state".to_vec())]),
            },
            Ask::Group {
                keys: groups[1].clone(),
                answer: GroupAnswer::Failed(ReadFailed {
                    code: 2,
                    line: b"store.get: error: the read refused (ERR_STORAGE_LOCKED)\n".to_vec(),
                }),
            },
        ]
    );
    let all = answer_groups(&groups, |refs| Ok(vec![Some(refs[0].to_vec())]));
    assert_eq!(all.len(), 3, "every group answered when none fails");
}
