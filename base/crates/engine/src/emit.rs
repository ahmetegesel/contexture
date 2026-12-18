//! The stream selector a table goes to, re-exported from the sink module for callers that name
//! it as `crate::emit::To`. Every write goes through the passed-in sink in `stream.rs`; this
//! module holds no writer.

pub use crate::stream::To;
