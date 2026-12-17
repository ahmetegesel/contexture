//! The store record grammar: the core's one home, re-exported here so the storage layer and the
//! store verbs read the same rules. A malformed record is a kind the record crate's renderer
//! turns into today's sentence.

pub use ctx_core::store_text::{
    b64, esc, jesc, parse, unesc, utf8_ok, Field, Malformed, Record, Shape,
};
