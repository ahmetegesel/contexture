//! The verb's require lines at the program's own edge: a direct run names the module need, as
//! the shell wrapper named it from its own folder.
#![cfg(test)]

use std::process::Command;

#[test]
fn a_direct_run_without_a_module_tag_names_the_module_need() {
    let out = Command::new(env!("CARGO_BIN_EXE_docs"))
        .arg("audit")
        .env("CTX_BIN", env!("CARGO_BIN_EXE_docs"))
        .env_remove("CTX_MODULE")
        .env_remove("CTX_MODULE_DIR")
        .env_remove("CTX_ROOT")
        .env_remove("DOCS_WORKSPACE_ROOT")
        .output()
        .expect("run");
    assert_eq!(out.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.starts_with("ctx "), "{stderr}");
    assert!(
        stderr.ends_with(
            "ctx did not start this program for a module (need: CTX_MODULE and CTX_MODULE_DIR) (ERR_INVALID_ARGUMENT)\n"
        ),
        "{stderr}"
    );
}
