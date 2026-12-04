//! The storage core of the native ctx: each module answers one piece of the shell storage
//! core byte for byte, the shell engine being the parity target.
//!
//! One refusal carrier crosses the crate: [`fail::Refusal`], holding the exit code, the
//! contract code, the message and the mover's detail, with `Display` and `std::error::Error`;
//! each tool prints its `render(label)` and the cross-crate `Result` functions document their
//! error bytes. A lock's step outcome is not a refusal and stays [`lockdir::Fail`].

pub mod behavior;
pub mod clear;
pub mod conf;
pub mod datafile;
pub mod drawer;
pub mod entry;
pub mod fail;
pub mod fields;
pub mod flags;
pub mod json;
pub mod keyrule;
mod lock;
pub mod lockdir;
pub mod mover;
pub mod posix;
pub mod records;
pub mod resolver;
pub mod sha256;
pub mod store_data;
pub mod sys;
pub mod text;
mod tool;
