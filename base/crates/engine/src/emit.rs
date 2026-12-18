//! The stream selector a table goes to, re-exported from the sink module so the package layer
//! keeps its `crate::emit::To` spelling. Every write goes through the passed-in sink in
//! `stream.rs`; this module holds no writer.

pub use crate::stream::To;
