//! The fetch's prefix routing: a reserved `_trace/` or `_decl/` prefix asks the resolved
//! `record.list` call where storage's reserved areas are admitted, while every ordinary prefix
//! keeps the strict `store.list` call of a module's own keys.

#![cfg(test)]

pub mod common;

use ctx_core::contract::{Ask, Key, Lacked, ListAnswer};
use ctx_loop::fetch::answer;
use ctx_storage::sys::{mkdir_p, q, remove_tree};

fn scratch(name: &str) -> Vec<u8> {
    let root = q(&[
        env!("CARGO_MANIFEST_DIR").as_bytes(),
        b"/../../../.contexture/tmp/build-loop-engine-search/fetch-reserved-",
        name.as_bytes(),
        b"-",
        std::process::id().to_string().as_bytes(),
    ]);
    remove_tree(&root);
    mkdir_p(&root);
    common::init_workspace(&root);
    common::declare(
        &root,
        "unit",
        "root: .contexture/units\nsuffix: .md\nkey: <unit...>\n",
    );
    root
}

fn prefix_lack(prefix: &[u8]) -> Lacked {
    Lacked::Prefix {
        prefix: Key::new(prefix.to_vec()),
    }
}

#[test]
fn a_reserved_prefix_answers_through_record_list_and_the_message_is_the_stores() {
    let root = scratch("reserved");
    common::plant(
        &root,
        b".contexture/units/_trace/u/finding/F/1.md",
        b"finding\n",
    );
    common::plant(&root, b".contexture/units/_decl/unit.md", b"declaration\n");
    common::plant(&root, b".contexture/units/u/note/n1.md", b"note\n");
    let store = common::store(&root, b"unit");
    let a = answer(&store, b"", &prefix_lack(b"_trace/u/finding/F/")).expect("the answer");
    assert_eq!(
        a,
        Ask::Prefix {
            prefix: Key::new(b"_trace/u/finding/F/".to_vec()),
            answer: ListAnswer::Keys(vec![b"_trace/u/finding/F/1".to_vec()]),
        }
    );
    let a = answer(&store, b"", &prefix_lack(b"_decl/")).expect("the answer");
    assert_eq!(
        a,
        Ask::Prefix {
            prefix: Key::new(b"_decl/".to_vec()),
            answer: ListAnswer::Keys(vec![b"_decl/unit".to_vec()]),
        }
    );
    let a = answer(&store, b"", &prefix_lack(b"u/")).expect("the answer");
    assert_eq!(
        a,
        Ask::Prefix {
            prefix: Key::new(b"u/".to_vec()),
            answer: ListAnswer::Keys(vec![b"u/note/n1".to_vec()]),
        }
    );
    remove_tree(&root);
}
