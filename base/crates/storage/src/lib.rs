//! The storage core of the native ctx: each module answers one piece of the shell storage
//! core byte for byte, the shell engine being the parity target.

pub mod behavior;
pub mod clear;
pub mod conf;
pub mod datafile;
pub mod entry;
pub mod fail;
pub mod fields;
pub mod flags;
pub mod json;
pub mod keyrule;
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
