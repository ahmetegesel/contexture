//! The field declaration grammar: the core's one home, re-exported here so the storage layer and
//! the store verbs check the same rules. A refused line is a kind the record crate's renderer
//! turns into today's sentence; the data file reader rewords it for its own program line.

pub use ctx_core::store_text::{
    apply, conforms, decl_check, effective, reserved, Action, Decl, FieldDecl, FieldFail, RESERVED,
    RESERVED_PREFIXES,
};
