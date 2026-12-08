//! docs-core: the docs module's engines, shared by the `docs` program and its tests.
//!
//! The modules follow responsibility: `wire` is the only one that spawns `ctx _data`,
//! `delta` will be the only one that spawns git, and `model` holds the one doc and key
//! surface the verbs and the audit read.

#![forbid(unsafe_code)]

pub mod args;
pub mod audit;
pub mod check;
pub mod corpus;
pub mod delta;
pub mod edit;
pub mod editargs;
pub mod entity;
pub mod glob;
pub mod grammar;
pub mod model;
pub mod multi;
pub mod nudge;
pub mod query;
pub mod scratch;
pub mod wire;
pub mod write;
