//! The record crate's storage handle: the shared loop's store client under the name the command
//! line's imports already use, one resolver and one namespace per caller.

pub use ctx_loop::store::{parse_keys, store_root, Fail, LibLock, Store};
