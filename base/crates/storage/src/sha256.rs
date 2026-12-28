//! SHA-256 of the value bytes: one home in the pure core, re-exported here so every caller
//! under storage keeps its path. The fingerprint a conditional write names; one instance per
//! call, the whole value fed in slices, its digest the lowercase hex the caller compares.

pub use ctx_core::sha256::{hex, Sha256};
