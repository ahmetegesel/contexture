//! The store's shared text rules, one home: the space classes and payload, line, and JSON
//! escapes in `text`, the record grammar, and the field declaration grammar. The grammar's
//! failures are kinds; the one renderer in the record crate makes today's sentence.

mod error;
mod fields;
mod record;

pub use error::{StoreTextError, StoreTextKind, StoreViolation};
pub use fields::{
    apply, conforms, decl_check, effective, reserved, Action, Decl, FieldDecl, FieldFail,
    ERR_SCHEMA_VIOLATION, RESERVED, RESERVED_PREFIXES,
};
pub use record::{b64, esc, jesc, parse, unesc, utf8_ok, Field, Malformed, Record, Shape};
