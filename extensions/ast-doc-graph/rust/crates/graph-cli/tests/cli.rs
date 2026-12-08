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
    std::fs::create_dir_all(dir.join(".contexture")).expect("create the drawer");
    std::fs::write(dir.join(".contexture/config"), "record.format: 1\n")
        .expect("write the drawer configuration");
    dir
}

fn run(dir: &Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_ast-doc-graph"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("run the ast-doc-graph binary")
}

fn run_env(dir: &Path, args: &[&str], key: &str, value: &str) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_ast-doc-graph"))
        .args(args)
        .current_dir(dir)
        .env(key, value)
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

/// An empty `GRAPH_DB` reads as unset, as the shell's `${GRAPH_DB:-}` and the
/// empty `--db` do: a full index lands the default store and a delta reads it,
/// never an empty path.
#[test]
fn an_empty_graph_db_reads_as_unset() {
    let dir = scratch("cli-empty-graph-db");
    std::fs::write(
        dir.join("src/one.ts"),
        "export function one(): number {\n  return 1;\n}\n",
    )
    .expect("write the source");
    std::fs::write(dir.join("files.txt"), "src/one.ts\n").expect("write the file list");

    let index = run_env(
        &dir,
        &["index", "--root", ".", "--files", "files.txt"],
        "GRAPH_DB",
        "",
    );
    assert!(
        index.status.success(),
        "index under an empty GRAPH_DB: {}",
        String::from_utf8_lossy(&index.stderr)
    );
    assert!(dir
        .join(".contexture/cache/ast-doc-graph/graph.json")
        .exists());

    let stats = run_env(&dir, &["stats"], "GRAPH_DB", "");
    assert!(
        stats.status.success(),
        "stats under an empty GRAPH_DB: {}",
        String::from_utf8_lossy(&stats.stderr)
    );
    assert!(String::from_utf8_lossy(&stats.stdout).contains("SYMBOLS: 1"));

    let delta = run_env(&dir, &["index", "--root", ".", "--delta"], "GRAPH_DB", "");
    assert!(
        delta.status.success(),
        "delta under an empty GRAPH_DB: {}",
        String::from_utf8_lossy(&delta.stderr)
    );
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

fn docs_fixture() -> PathBuf {
    repository_root().join("extensions/ast-doc-graph/rust/crates/graph/tests/fixtures/docs")
}

fn option(path: &Path) -> String {
    path.to_str().expect("a utf8 path").to_string()
}

#[test]
fn docs_walk_reads_the_docs_folder_whole() {
    let dir = scratch("cli-docs-walk");
    for relative in [
        "docs/a.md",
        "docs/node_modules/x.md",
        "docs/tests/y.md",
        "README.md",
    ] {
        let path = dir.join(relative);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("create the parent");
        std::fs::write(&path, "").expect("write the file");
    }
    let walk = run(&dir, &["docs-walk", "--root", "."]);
    assert!(
        walk.status.success(),
        "docs-walk: {}",
        String::from_utf8_lossy(&walk.stderr)
    );
    let out = String::from_utf8_lossy(&walk.stdout);
    assert!(out.contains("SOURCES: 3"), "{out}");
    assert!(out.contains("FILE: docs/a.md"), "{out}");
    assert!(out.contains("FILE: docs/node_modules/x.md"), "{out}");
    assert!(out.contains("FILE: docs/tests/y.md"), "{out}");
    assert!(!out.contains("FILE: README.md"), "{out}");
}

#[test]
fn docs_walk_prunes_the_excluded_folders_at_the_root_fallback() {
    let dir = scratch("cli-docs-walk-root");
    for relative in ["a.md", "node_modules/x.md", "tests/y.md"] {
        let path = dir.join(relative);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("create the parent");
        std::fs::write(&path, "").expect("write the file");
    }
    let walk = run(&dir, &["docs-walk", "--root", "."]);
    assert!(
        walk.status.success(),
        "docs-walk: {}",
        String::from_utf8_lossy(&walk.stderr)
    );
    let out = String::from_utf8_lossy(&walk.stdout);
    assert!(out.contains("SOURCES: 1"), "{out}");
    assert!(out.contains("FILE: a.md"), "{out}");
    assert!(!out.contains("node_modules"), "{out}");
    assert!(!out.contains("tests/"), "{out}");
}

#[test]
fn docs_compare_reads_the_edge_corpus_exact_and_a_plant_reads_red() {
    let root = docs_fixture();
    let reference = root.join("reference");
    let args = [
        "docs-compare",
        "--root",
        &option(&root),
        "--docs",
        &option(&reference.join("docs.jsonl")),
        "--rules",
        &option(&reference.join("rules.jsonl")),
        "--pitfalls",
        &option(&reference.join("pitfalls.jsonl")),
    ];
    let compare = run(&root, &args);
    assert!(
        compare.status.success(),
        "docs-compare: {}",
        String::from_utf8_lossy(&compare.stderr)
    );
    assert!(
        String::from_utf8_lossy(&compare.stdout).contains("RESULT: EXACT"),
        "{}",
        String::from_utf8_lossy(&compare.stdout)
    );

    let planted_dir = scratch("cli-docs-plant");
    let planted_rules = planted_dir.join("rules.jsonl");
    let text = std::fs::read_to_string(reference.join("rules.jsonl")).expect("the rules");
    let planted = text.replacen("\"statement\":\"", "\"statement\":\"Planted ", 1);
    assert_ne!(planted, text, "the plant rewrote one statement");
    std::fs::write(&planted_rules, planted).expect("write the planted rules");
    let planted_args = [
        "docs-compare",
        "--root",
        &option(&root),
        "--docs",
        &option(&reference.join("docs.jsonl")),
        "--rules",
        &option(&planted_rules),
        "--pitfalls",
        &option(&reference.join("pitfalls.jsonl")),
    ];
    let compare = run(&root, &planted_args);
    assert_eq!(compare.status.code(), Some(1), "a plant reads red");
    assert!(
        String::from_utf8_lossy(&compare.stdout).contains("RESULT: DIFFERENT"),
        "{}",
        String::from_utf8_lossy(&compare.stdout)
    );
}

#[test]
fn docs_read_refuses_when_no_docs_module_answers() {
    let dir = scratch("cli-docs-nomodule");
    let read = run(&dir, &["docs-read", "--root", ".", "--ctx", "no-such-ctx"]);
    assert_eq!(read.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&read.stderr).contains("no installed docs module"),
        "{}",
        String::from_utf8_lossy(&read.stderr)
    );
}

#[cfg(unix)]
#[test]
fn docs_read_materializes_through_the_read_verb() {
    use std::os::unix::fs::PermissionsExt;
    let dir = scratch("cli-docs-read");
    let content = "@doc structural one\n  repo: r\n  description: \"d\"\n";
    std::fs::write(dir.join("one.md"), content).expect("write the doc bytes");
    let stub = dir.join("stub-ctx");
    std::fs::write(
        &stub,
        "#!/bin/sh\nhere=$(CDPATH= cd -- \"$(dirname -- \"$0\")\" && pwd)\ncase \"$3\" in\n  --hash) printf 'docs/r/one.md\\th1\\n'; exit 0 ;;\n  docs/r/one.md) cat \"$here/one.md\"; exit 0 ;;\nesac\nexit 1\n",
    )
    .expect("write the stub");
    let mut permissions = std::fs::metadata(&stub)
        .expect("the stub metadata")
        .permissions();
    permissions.set_mode(0o755);
    std::fs::set_permissions(&stub, permissions).expect("make the stub executable");

    let out = dir.join("mount");
    let read = run(
        &dir,
        &[
            "docs-read",
            "--root",
            ".",
            "--ctx",
            &option(&stub),
            "--module",
            "docs",
            "--out",
            &option(&out),
        ],
    );
    assert!(
        read.status.success(),
        "docs-read: {}",
        String::from_utf8_lossy(&read.stderr)
    );
    let stdout = String::from_utf8_lossy(&read.stdout);
    assert!(stdout.contains("DOCS: 1"), "{stdout}");
    assert_eq!(
        std::fs::read_to_string(out.join("docs/r/one.md")).expect("the materialized doc"),
        content
    );
}

/// The shell index reads the install record under DRAWER, the workspace root,
/// never under the repository root it indexes, so a repository nested below the
/// drawer still finds its docs module through the drawer.
#[cfg(unix)]
#[test]
fn docs_read_discovers_the_module_in_the_named_drawer() {
    use std::os::unix::fs::PermissionsExt;
    let dir = scratch("cli-docs-drawer");
    let drawer = dir.join("drawer");
    let state = drawer.join(".contexture/extensions/.state");
    std::fs::create_dir_all(&state).expect("create the drawer state");
    std::fs::write(
        state.join("docs-discipline.files"),
        "package docs-discipline\nversion 1.6.5\nmodule docsx docs\n",
    )
    .expect("write the install record");
    let repo = dir.join("repo");
    std::fs::create_dir_all(&repo).expect("create the repository root");
    let stub = dir.join("stub-ctx");
    std::fs::write(
        &stub,
        "#!/bin/sh\ncase \"$1\" in\n  docsx)\n    case \"$2\" in\n      help) exit 0 ;;\n      read)\n        case \"$3\" in\n          --hash) printf 'docs/demo/one.md\\th1\\n'; exit 0 ;;\n          docs/demo/one.md) printf 'one\\n'; exit 0 ;;\n        esac\n        ;;\n    esac\n    ;;\nesac\nexit 1\n",
    )
    .expect("write the stub");
    let mut permissions = std::fs::metadata(&stub)
        .expect("the stub metadata")
        .permissions();
    permissions.set_mode(0o755);
    std::fs::set_permissions(&stub, permissions).expect("make the stub executable");

    let out = dir.join("mount");
    let read = run(
        &repo,
        &[
            "docs-read",
            "--root",
            ".",
            "--drawer",
            &option(&drawer),
            "--ctx",
            &option(&stub),
            "--out",
            &option(&out),
        ],
    );
    assert!(
        read.status.success(),
        "docs-read through the drawer: {}",
        String::from_utf8_lossy(&read.stderr)
    );
    let stdout = String::from_utf8_lossy(&read.stdout);
    assert!(stdout.contains("MODULE: docsx"), "{stdout}");
    assert!(stdout.contains("DOCS: 1"), "{stdout}");
    assert_eq!(
        std::fs::read_to_string(out.join("docs/demo/one.md")).expect("the materialized doc"),
        "one\n"
    );
}

/// A killed run leaves its mount folder beside the store; a later full run
/// sweeps the ones older than an hour and keeps a fresh one.
#[test]
fn a_stale_mount_is_swept_and_a_fresh_one_kept() {
    let dir = scratch("cli-stale-mount");
    std::fs::write(
        dir.join("src/one.ts"),
        "export function addOne(value: number): number {\n  return value + 1;\n}\n",
    )
    .expect("write the source");
    std::fs::write(dir.join("files.txt"), "src/one.ts\n").expect("write the file list");
    let store = dir.join(".contexture/cache/ast-doc-graph");
    std::fs::create_dir_all(&store).expect("create the store folder");
    let stale = store.join("mount.999999");
    let fresh = store.join("mount.999998");
    for folder in [&stale, &fresh] {
        std::fs::create_dir_all(folder).expect("plant a mount");
    }
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(7200);
    std::fs::File::open(&stale)
        .expect("open the stale folder")
        .set_modified(old)
        .expect("age the stale folder");
    let index = run(&dir, &["index", "--root", ".", "--files", "files.txt"]);
    assert!(
        index.status.success(),
        "index: {}",
        String::from_utf8_lossy(&index.stderr)
    );
    assert!(!stale.exists(), "a stale mount is swept");
    assert!(fresh.exists(), "a fresh mount is kept");
}
