//! The record rules the command line still reads from this crate: the unit identifier rule and
//! the reference shape rule, one definition each in the pure core. The record engine that held
//! the fetch, stage, and commit is gone; the data program answers every function through the
//! doors, the pure core, and the shared loop.

pub use ctx_core::contract::{ident_valid, ref_shape_ok};
