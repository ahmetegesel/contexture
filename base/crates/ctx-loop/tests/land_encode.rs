//! The landing's encode bytes: the plan's writes keep their order in the one batch. Portable:
//! this file uses no shell stand-in, no unix-only mode, and no storage program.

#![cfg(test)]

use ctx_core::contract::{Key, Write};
use ctx_loop::land::encode;

fn put(key: &[u8], value: &[u8]) -> Write {
    Write::Put {
        key: Key::new(key.to_vec()),
        value: value.to_vec(),
    }
}

#[test]
fn puts_keep_the_plans_order_in_one_batch() {
    let a = put(b"u/backlog", b"a");
    let b = put(b"u/journal", b"ab");
    let batch = encode(&[&a, &b]).expect("the puts are encodable");
    assert_eq!(
        batch,
        b"action=put\nkey=u/backlog\nvalue_b64=YQ==\naction=put\nkey=u/journal\nvalue_b64=YWI=\n"
    );
}
