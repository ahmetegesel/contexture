//! The landing's encode bytes: the plan's writes keep their order in the one batch. Portable:
//! this file uses no shell stand-in, no unix-only mode, and no storage program.

#![cfg(test)]

use ctx_core::contract::{Expect, Fingerprint, Key, Write};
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

#[test]
fn conditional_puts_and_deletes_emit_their_if_match_lines_in_order() {
    let fp = b"c4b4cd8611e5ab927c2ba2c74e0aa51bb30a7e39ce65452ce76c7c05cfd6826b".to_vec();
    let create = Write::PutIf {
        key: Key::new(b"alpha/scope/ship-the-door".to_vec()),
        value: b"a".to_vec(),
        expect: Expect::Absent,
    };
    let update = Write::PutIf {
        key: Key::new(b"alpha/scope/begin-the-work".to_vec()),
        value: b"ab".to_vec(),
        expect: Expect::Fingerprint(Fingerprint::new(fp.clone())),
    };
    let trace = Write::PutIf {
        key: Key::new(b"_trace/alpha/scope/begin-the-work/1".to_vec()),
        value: b"t".to_vec(),
        expect: Expect::Absent,
    };
    let delete = Write::DeleteIf {
        key: Key::new(b"memo/m1".to_vec()),
        expect: Expect::Fingerprint(Fingerprint::new(fp.clone())),
    };
    let batch = encode(&[&create, &update, &trace, &delete]).expect("conditional writes encode");
    let expected = format!(
        "action=put\nkey=alpha/scope/ship-the-door\nvalue_b64=YQ==\nif-match=absent\n\
         action=put\nkey=alpha/scope/begin-the-work\nvalue_b64=YWI=\nif-match={}\n\
         action=put\nkey=_trace/alpha/scope/begin-the-work/1\nvalue_b64=dA==\nif-match=absent\n\
         action=delete\nkey=memo/m1\nif-match={}\n",
        String::from_utf8_lossy(&fp),
        String::from_utf8_lossy(&fp)
    );
    assert_eq!(String::from_utf8(batch).expect("utf8"), expected);
}
