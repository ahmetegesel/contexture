//! The store's shared text rules, one home: the space classes and payload, line, and JSON
//! escapes in `text`, the record grammar, the field declaration grammar, and the declaration's
//! stored composition. The grammar's failures are kinds; the one renderer in the record crate
//! makes today's sentence.

mod declaration;
mod error;
mod fields;
mod record;

pub use declaration::{
    compose, containers_decl, owner_line, retire_into, retired_line, retired_record, system_record,
    CONTAINERS, DROPPED_STATE,
};
pub use error::{StoreTextError, StoreTextKind, StoreViolation};
pub use fields::{
    apply, apply_with, conforms, decl_check, effective, list_names, moves_check, parse_move,
    removal_check, reserved, Action, ChangeFacts, Decl, FieldDecl, FieldFail, Move, RemovalRule,
    ERR_SCHEMA_VIOLATION, REFERENCE_FIELDS, RESERVED, RESERVED_PREFIXES,
};
pub use record::{b64, esc, jesc, parse, unesc, utf8_ok, Field, Malformed, Record, Shape};
