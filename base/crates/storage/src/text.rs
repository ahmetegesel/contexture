//! The text rules the crates share: the core's one definitions, re-exported here so the storage
//! layer and the drivers read the same bytes. A wire whose shell parser spells a byte differently
//! names the difference at the one mode in `ctx_core::text`, never a second copy.

pub use ctx_core::text::*;
