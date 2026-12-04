//! The record crate's one refusal carrier: its Display body, its std::error::Error identity,
//! and the stderr bytes that stay the printed contract.

use ctx_record::store::Fail;

#[test]
fn a_refusal_displays_its_message_and_code_without_the_function_prefix() {
    let f = Fail::refuse(
        b"task.get",
        1,
        b"ERR_ENTITY_NOT_FOUND",
        b"task 'x' not found",
    );
    assert_eq!(f.to_string(), "task 'x' not found (ERR_ENTITY_NOT_FOUND)");
    assert_eq!(
        f.stderr,
        b"task.get: error: task 'x' not found (ERR_ENTITY_NOT_FOUND)\n"
    );
}

#[test]
fn a_refusal_keeps_non_utf8_bytes_in_stderr_and_is_lossy_in_display() {
    let f = Fail::refuse(b"store.get", 2, b"ERR_STORAGE_READ", b"bad \xff byte");
    assert!(f.stderr.contains(&0xff));
    assert_eq!(f.to_string(), "bad \u{fffd} byte (ERR_STORAGE_READ)");
}

#[test]
fn a_refusal_is_a_std_error_with_no_source() {
    let f = Fail::refuse(b"unit.get", 1, b"ERR_INVALID_ARGUMENT", b"bad");
    let e: &dyn std::error::Error = &f;
    assert!(e.source().is_none());
    assert_eq!(e.to_string(), "bad (ERR_INVALID_ARGUMENT)");
}
