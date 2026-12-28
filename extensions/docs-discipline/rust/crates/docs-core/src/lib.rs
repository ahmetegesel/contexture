//! docs-core: the docs module's engines, shared by the `docs` program and its tests.
//!
//! The modules follow responsibility: `wire` is the only one that spawns `ctx _data`,
//! `delta` will be the only one that spawns git, and `model` holds the one doc and key
//! surface the verbs and the audit read.

#![forbid(unsafe_code)]

pub mod address;
pub mod args;
pub mod assembly;
pub mod audit;
pub mod check;
pub mod convert;
pub mod corpus;
pub mod declarations;
pub mod delta;
pub mod edit;
pub mod editargs;
pub mod entity;
pub mod glob;
pub mod grammar;
pub mod json;
pub mod model;
pub mod multi;
pub mod nudge;
pub mod query;
pub mod records;
pub mod scratch;
pub mod sha256;
pub mod split;
pub mod wire;
pub mod write;
