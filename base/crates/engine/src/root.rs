//! The workspace root as a process state: the one way the engine changes into it before a
//! child runs, apart from the top dispatch so help and the package layer can use it without
//! reaching the dispatch module.

use ctx_storage::sys::path_of;

/// cd to the workspace root, PWD following it as the shell's cd set it.
pub fn enter_root(root: &[u8]) -> bool {
    if std::env::set_current_dir(path_of(root)).is_err() {
        return false;
    }
    std::env::set_var("PWD", path_of(root));
    true
}
