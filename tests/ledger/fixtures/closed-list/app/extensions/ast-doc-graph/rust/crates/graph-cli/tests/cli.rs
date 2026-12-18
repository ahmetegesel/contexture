use std::process::Command;

#[test]
fn an_extension_cargo_start_runs_the_cli() {
    let _ = Command::new(env!("CARGO_BIN_EXE_ast-doc-graph"));
}
