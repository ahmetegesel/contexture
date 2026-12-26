//! The migrated landing mode's refusals render under the private door's own `record.write` label
//! in both forms, with the semantic exit code class, so a caller inspects the first refusal line
//! of a refused upgrade list without a second label or a different class.

#![cfg(test)]

use ctx_core::contract::{
    Function, RecordWireProblem, Refusal, RefusalKind, ERR_ENTITY_EXISTS, ERR_INVALID_ARGUMENT,
};
use ctx_record::refusal::{exit_class, line, Form};

fn text(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).expect("utf8")
}

#[test]
fn migrated_refusals_render_under_the_door_record_write_label() {
    let exists = Refusal::new(
        Function::RecordMigrate,
        ERR_ENTITY_EXISTS,
        RefusalKind::RecordAlreadyExists {
            record: b"acme/ship".to_vec(),
            version: 2,
        },
    );
    let want =
        "record.write: error: record 'acme/ship' already exists at version 2 (ERR_ENTITY_EXISTS)\n";
    assert_eq!(text(line(&exists, Form::Door)), want);
    assert_eq!(text(line(&exists, Form::Line)), want);
    assert_eq!(exit_class(&exists), 1);

    let removal = Refusal::new(
        Function::RecordMigrate,
        ERR_INVALID_ARGUMENT,
        RefusalKind::RecordCommand {
            act: Vec::new(),
            why: b"a migrated record list carries no removals".to_vec(),
            next: Vec::new(),
        },
    );
    assert_eq!(
        text(line(&removal, Form::Door)),
        "record.write: error: a migrated record list carries no removals (ERR_INVALID_ARGUMENT)\n"
    );
    assert_eq!(exit_class(&removal), 1);

    let wire = Refusal::new(
        Function::RecordMigrate,
        ERR_INVALID_ARGUMENT,
        RefusalKind::RecordWire {
            item: 1,
            problem: RecordWireProblem::EmptyRequest,
        },
    );
    assert_eq!(
        text(line(&wire, Form::Door)),
        "record.write: error: item 1: a request carries at least one item (ERR_INVALID_ARGUMENT)\n"
    );
    assert_eq!(exit_class(&wire), 1);
}
