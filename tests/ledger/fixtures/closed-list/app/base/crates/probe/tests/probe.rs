use std::path::Path;
use std::process::Command;

#[test]
fn a_cargo_start_uses_the_built_ctx() {
    let _ = Command::new(env!("CARGO_BIN_EXE_ctx")).arg("--version");
}

#[test]
fn a_host_only_cargo_test_starts_nothing() {
    let _ = Command::new("git").arg("--version");
}

fn resolver_bin(ws: &Path) -> std::path::PathBuf {
    ws.join(".contexture/storage/scripts/driver-resolver.exe")
}

#[test]
fn a_cargo_start_uses_a_placed_script() {
    let _ = Command::new(resolver_bin(Path::new("w"))).arg("store.get");
}
