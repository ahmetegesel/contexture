//! The landing's bytes: one Put is today's commit line, the plan's order is kept, a delete
//! carries no value, and the writes this build has no family for are told apart.

#![cfg(test)]

use ctx_core::contract::{Key, Write};
use ctx_loop::land::encode;
use ctx_loop::Unsupported;

fn put(key: &[u8], value: &[u8]) -> Write {
    Write::Put {
        key: Key::new(key.to_vec()),
        value: value.to_vec(),
    }
}

#[test]
fn a_put_encodes_todays_commit_bytes() {
    let w = put(b"u/backlog", b"a\n");
    let batch = encode(&[&w]).expect("a put is encodable");
    assert_eq!(batch, b"action=put\nkey=u/backlog\nvalue_b64=YQo=\n");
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

#[test]
fn a_key_is_escaped_and_a_delete_carries_no_value() {
    let d = Write::Delete {
        key: Key::new(b"u/a\\b\nc".to_vec()),
    };
    let batch = encode(&[&d]).expect("a delete is encodable");
    assert_eq!(batch, b"action=delete\nkey=u/a\\\\b\\nc\n");
}

#[test]
fn a_conditional_write_or_a_promotion_is_not_this_builds() {
    let c = Write::Cond {
        key: Key::new(b"u/backlog".to_vec()),
        expect: ctx_core::contract::Fingerprint::new(b"print".to_vec()),
        value: b"a".to_vec(),
    };
    assert!(matches!(encode(&[&c]), Err(Unsupported::Write)));
    let p = Write::Promote {
        prefix: Key::new(b"u/".to_vec()),
    };
    assert!(matches!(encode(&[&p]), Err(Unsupported::Write)));
}
