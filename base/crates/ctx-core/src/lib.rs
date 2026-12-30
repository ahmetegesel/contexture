//! The pure core of the native ctx: the contract's types, the document model and its text moved
//! out of the record crate, and the unit verbs' decisions and answers. The crate has no
//! dependency at all and makes no bytes but the answer's wire form, the record's data protocol:
//! it reads no storage, file, environment, clock or stream, writes nothing, starts nothing, and
//! keeps no state between calls.

pub mod audit;
pub mod board;
pub mod bootstrap;
pub mod config;
pub mod contract;
pub mod data;
pub mod diagnose;
pub mod entries;
pub mod entry_text;
pub mod findings;
pub mod job;
pub mod lanes;
pub mod load;
pub mod model;
pub mod owners;
pub mod record_write {
    pub mod declaration;
    pub mod door;
    pub mod granular;
    pub mod mechanical;
    pub mod plan;
    pub mod refs;
    pub mod rename;
    pub mod trace;
    pub mod wire;
}
pub mod refs;
pub mod refs_to;
pub mod rhythm;
pub mod rhythm_records;
pub mod search;
pub mod sessions;
pub mod sha256;
pub mod store;
pub mod store_check;
pub mod store_decl;
pub mod store_rule;
pub mod store_text;
pub mod store_write;
pub mod sweep;
pub mod tasks;
pub mod text;
pub mod transfer;
pub mod unit_records;
pub mod units;
pub mod wire;
