//! ctx migrate: the workspace format migration's entry. The phase C1 stub answers rc 2 for a
//! shell era drawer the lookup serves to this verb alone; workspace-migrate replaces it with
//! the format steps, the backup, the freeze, and the extension upgrade hooks.

use std::ffi::OsString;

use crate::emit::err;

/// The stub's one line: the migration is not built into this binary yet.
pub fn main(_args: &[OsString]) -> i32 {
    err(b"ctx migrate: the workspace migration is not built into this ctx yet; this drawer is read only (ERR_CAPABILITY_UNSUPPORTED)");
    2
}
