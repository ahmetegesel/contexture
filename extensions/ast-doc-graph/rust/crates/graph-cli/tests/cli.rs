//! The phase 0 CLI: index into the default store, then read it back without a
//! flag, so the store path the report names resolves from the working folder.
//!
//! The cases run the built binary in a scratch repository under the lane's
//! scratch, never the checkout.

use std::path::{Path, PathBuf};
use std::process::Command;

fn repository_root() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    std::fs::canonicalize(manifest.join("../../../../..")).expect("the repository root")
}

fn scratch(label: &str) -> PathBuf {
    let dir = repository_root()
        .join(".contexture/tmp/graph-phase-1/review-tests")
        .join(format!("{label}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).expect("create the scratch repository");
    dir
}

fn run(dir: &Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_ast-doc-graph"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("run the ast-doc-graph binary")
}

#[test]
fn stats_reads_the_default_store_a_default_index_wrote() {
    let dir = scratch("cli-default");
    std::fs::write(
        dir.join("src/one.ts"),
        "export function addOne(value: number): number {\n  return value + 1;\n}\n",
    )
    .expect("write the source");
    std::fs::write(dir.join("files.txt"), "src/one.ts\n").expect("write the file list");

    let index = run(&dir, &["index", "--root", ".", "--files", "files.txt"]);
    assert!(
        index.status.success(),
        "index: {}",
        String::from_utf8_lossy(&index.stderr)
    );
    assert!(dir
        .join(".contexture/cache/ast-doc-graph/graph.json")
        .exists());
    assert!(String::from_utf8_lossy(&index.stdout).contains("SYMBOLS: 1"));

    let stats = run(&dir, &["stats"]);
    assert!(
        stats.status.success(),
        "stats with no flag: {}",
        String::from_utf8_lossy(&stats.stderr)
    );
    let out = String::from_utf8_lossy(&stats.stdout);
    assert!(out.contains("SYMBOLS: 1"), "{out}");
    assert!(
        out.contains(".contexture/cache/ast-doc-graph/graph.json"),
        "{out}"
    );

    let elsewhere = run(
        &repository_root(),
        &[
            "stats",
            "--root",
            dir.to_str().expect("a utf8 scratch path"),
        ],
    );
    assert!(
        elsewhere.status.success(),
        "stats --root: {}",
        String::from_utf8_lossy(&elsewhere.stderr)
    );
    assert!(String::from_utf8_lossy(&elsewhere.stdout).contains("SYMBOLS: 1"));
}

/// The compiler API extractor silently recovers a malformed file; the index
/// keeps that non-fatal contract, so one syntax error cannot fail a full run
/// and prints no diagnostic. oxc's fatal recovery drops the statements, so the
/// malformed file contributes no rows.
#[test]
fn a_malformed_source_indexes_with_no_diagnostic() {
    let dir = scratch("cli-malformed");
    std::fs::write(
        dir.join("src/bad.ts"),
        "export function goodBefore(): number {\n  return 1;\n}\n\nconst broken = ;\n",
    )
    .expect("write the malformed source");
    std::fs::write(
        dir.join("src/good.ts"),
        "export function stillIndexed(value: number): number {\n  return value + 1;\n}\n",
    )
    .expect("write the clean source");
    std::fs::write(dir.join("files.txt"), "src/bad.ts\nsrc/good.ts\n")
        .expect("write the file list");

    let index = run(&dir, &["index", "--root", ".", "--files", "files.txt"]);
    assert!(
        index.status.success(),
        "index refused a malformed source: {}",
        String::from_utf8_lossy(&index.stderr)
    );
    assert!(
        index.stderr.is_empty(),
        "the oracle prints no diagnostic: {}",
        String::from_utf8_lossy(&index.stderr)
    );
    assert!(
        String::from_utf8_lossy(&index.stdout).contains("SYMBOLS: 1"),
        "{}",
        String::from_utf8_lossy(&index.stdout)
    );
}
