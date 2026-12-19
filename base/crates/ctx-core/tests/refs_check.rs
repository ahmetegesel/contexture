//! The reference check's compressed-view refusal called with data: the refusal is the
//! RefCompressed kind carrying the full value, the writing unit's label and unit, and the rest
//! after `~/`, before any question about the owner, with no storage ask.

#![cfg(test)]

use ctx_core::contract::{Data, Decision, Function, RefusalKind, ERR_INVALID_ARGUMENT};
use ctx_core::refs::{decide_ref_check, RefCheck};

#[test]
fn refs_check_refuses_the_compressed_view_form_with_its_kind_and_values() {
    let job = RefCheck {
        label: b"refs-to".to_vec(),
        unit: b"u-a".to_vec(),
        values: vec![b"~/entry/x".to_vec()],
        shape: true,
        walk: false,
    };
    let data = Data::new();
    match decide_ref_check(&job, &data) {
        Decision::Refused(r) => {
            assert_eq!(r.function, Function::RefCheck);
            assert_eq!(r.code, ERR_INVALID_ARGUMENT);
            assert_eq!(
                r.kind,
                RefusalKind::RefCompressed {
                    label: b"refs-to".to_vec(),
                    value: b"~/entry/x".to_vec(),
                    unit: b"u-a".to_vec(),
                    rest: b"entry/x".to_vec(),
                }
            );
        }
        other => panic!("expected the compressed refusal, read {other:?}"),
    }
    assert!(
        data.asks().is_empty(),
        "the compressed refusal asks the owner nothing"
    );
}
