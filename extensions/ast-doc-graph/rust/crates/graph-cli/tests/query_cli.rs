//! The phase 4 query CLI over the derived JSON store: the seven clean-dialect
//! answers against the shell oracle's goldens, the grammar's refusals, and the
//! missing-store path.
//!
//! The stores come from the binary's own `load`, so a case proves the query
//! surface on the store the loader writes, never a hand-made one. All scratch
//! lives under the lane's scratch folder in the worktree; nothing is written
//! outside it.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

const MINI_CASES: &[(&str, &[&str])] = &[
    ("symbol-priceCart", &["symbol", "priceCart"]),
    ("symbol-roundTotal", &["symbol", "roundTotal"]),
    ("symbol-missing", &["symbol", "no-such-symbol"]),
    ("callers-priceCart-d5", &["callers", "priceCart"]),
    (
        "callers-priceCart-d1",
        &["callers", "priceCart", "--depth", "1"],
    ),
    (
        "callers-priceCart-d2",
        &["callers", "priceCart", "--depth", "2"],
    ),
    ("callers-missing", &["callers", "no-such-symbol"]),
    ("callees-priceCart-d5", &["callees", "priceCart"]),
    (
        "callees-priceCart-d1",
        &["callees", "priceCart", "--depth", "1"],
    ),
    (
        "callees-priceCart-d2",
        &["callees", "priceCart", "--depth=2"],
    ),
    ("callees-roundTotal", &["callees", "roundTotal"]),
    ("rules-priceCart", &["rules", "priceCart"]),
    ("rules-save", &["rules", "save"]),
    ("pitfalls-priceCart", &["pitfalls", "priceCart"]),
    ("pitfalls-save", &["pitfalls", "save"]),
    ("stats", &["stats"]),
    ("search-cart", &["search", "cart"]),
    ("search-rounded-total", &["search", "rounded total"]),
    ("search-validated", &["search", "validated"]),
    ("search-pricing", &["search", "pricing"]),
    ("search-rounding-bound", &["search", "rounding bound"]),
    ("search-cart-items", &["search", "cart items"]),
    ("search-checkout", &["search", "checkout"]),
    ("search-price", &["search", "price"]),
    // The review's case: an uppercase operator term, the shell's syntax-error
    // path into the whole-query phrase and its one-span snippet.
    ("search-operator-add", &["search", "validation AND pricing"]),
];

const CORPUS_CASES: &[(&str, &[&str])] = &[
    ("stats", &["stats"]),
    ("symbol-main", &["symbol", "main"]),
    ("symbol-load", &["symbol", "load"]),
    ("symbol-missing", &["symbol", "no-such-symbol"]),
    (
        "callers-parseDocMarkdown-d5",
        &["callers", "parseDocMarkdown"],
    ),
    (
        "callers-parseDocMarkdown-d1",
        &["callers", "parseDocMarkdown", "--depth", "1"],
    ),
    ("callees-main-d1", &["callees", "main", "--depth", "1"]),
    ("callees-main-d2", &["callees", "main", "--depth", "2"]),
    ("rules-main", &["rules", "main"]),
    ("pitfalls-main", &["pitfalls", "main"]),
    ("search-graph", &["search", "graph"]),
    ("search-load", &["search", "load"]),
    ("search-parser", &["search", "parser"]),
    ("search-index", &["search", "index"]),
    ("search-query", &["search", "query"]),
];

fn repository_root() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    std::fs::canonicalize(manifest.join("../../../../..")).expect("the repository root")
}

fn scratch(label: &str) -> PathBuf {
    let dir = repository_root()
        .join(".contexture/tmp/graph-phase-4/rust-tests")
        .join(format!("{label}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create the lane scratch folder");
    dir
}

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("create the destination folder");
    for entry in fs::read_dir(from).expect("read the fixture folder") {
        let entry = entry.expect("a fixture entry");
        let target = to.join(entry.file_name());
        if entry.file_type().expect("the entry type").is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).expect("copy the fixture file");
        }
    }
}

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/query")
}

fn run(dir: &Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_ast-doc-graph"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("run the ast-doc-graph binary")
}

/// Build the mini store the way phase 3 did: the fixture repository inside a
/// scratch drawer, the walk mode, the default store path given explicitly.
fn mini_store(dir: &Path) -> PathBuf {
    let drawer = dir.join("drawer");
    fs::create_dir_all(drawer.join(".contexture")).expect("create the drawer");
    let mini = drawer.join("mini");
    copy_tree(
        &repository_root().join("extensions/ast-doc-graph/tests/fixtures/mini-repo"),
        &mini,
    );
    let store = dir.join("mini.json");
    let loaded = run(
        dir,
        &[
            "load",
            "--root",
            mini.to_str().expect("a utf8 path"),
            "--drawer",
            drawer.to_str().expect("a utf8 path"),
            "--db",
            store.to_str().expect("a utf8 path"),
        ],
    );
    assert!(
        loaded.status.success(),
        "load the mini repository: {}",
        String::from_utf8_lossy(&loaded.stderr)
    );
    store
}

/// Build the 61-file corpus store from the frozen reference's file list.
fn corpus_store(dir: &Path) -> PathBuf {
    let reference = repository_root()
        .join("extensions/ast-doc-graph/rust/crates/graph/tests/fixtures/reference");
    let corpus = dir.join("corpus");
    fs::create_dir_all(&corpus).expect("create the corpus root");
    let list = fs::read_to_string(reference.join("files.txt")).expect("read the file list");
    for file in list.lines().filter(|line| !line.is_empty()) {
        let from = reference.join("files").join(file);
        let to = corpus.join(file);
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent).expect("create the corpus folder");
        }
        fs::copy(&from, &to).expect("copy the corpus file");
    }
    let drawer = dir.join("drawer");
    fs::create_dir_all(drawer.join(".contexture")).expect("create the drawer");
    let store = dir.join("corpus.json");
    let loaded = run(
        dir,
        &[
            "load",
            "--root",
            corpus.to_str().expect("a utf8 path"),
            "--drawer",
            drawer.to_str().expect("a utf8 path"),
            "--db",
            store.to_str().expect("a utf8 path"),
            "--files",
            reference.join("files.txt").to_str().expect("a utf8 path"),
        ],
    );
    assert!(
        loaded.status.success(),
        "load the reference corpus: {}",
        String::from_utf8_lossy(&loaded.stderr)
    );
    store
}

fn check(directory: &str, store: &Path, cases: &[(&str, &[&str])]) {
    let store_text = store.to_str().expect("a utf8 store path");
    for (label, args) in cases {
        let mut words = vec!["query"];
        words.extend_from_slice(args);
        words.extend_from_slice(&["--db", store_text, "--no-sync"]);
        let output = run(store.parent().expect("the store folder"), &words);
        let golden = fixtures().join(directory).join(format!("{label}.out"));
        let expected = fs::read_to_string(&golden)
            .expect("read the golden")
            .replace("<store>", store_text);
        let rc = fs::read_to_string(fixtures().join(directory).join(format!("{label}.rc")))
            .expect("read the golden rc")
            .trim()
            .parse::<i32>()
            .expect("a numeric rc");
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert_eq!(stdout, expected, "{directory}/{label}: stdout");
        assert_eq!(
            output.status.code(),
            Some(rc),
            "{directory}/{label}: rc ({})",
            String::from_utf8_lossy(&output.stderr)
        );
        assert_eq!(
            String::from_utf8_lossy(&output.stderr),
            "",
            "{directory}/{label}: stderr"
        );
    }
}

#[test]
fn the_mini_repository_answers_match_the_shell() {
    let dir = scratch("mini-parity");
    let store = mini_store(&dir);
    check("mini", &store, MINI_CASES);
}

#[test]
fn the_corpus_answers_match_the_shell() {
    let dir = scratch("corpus-parity");
    let store = corpus_store(&dir);
    check("corpus", &store, CORPUS_CASES);
}

#[test]
fn the_usage_answers_without_a_store_and_names_the_seven_subcommands() {
    for args in [vec!["query"], vec!["query", "--help"], vec!["query", "-h"]] {
        let output = run(&repository_root(), &args);
        assert!(output.status.success(), "{args:?}");
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(stdout.contains("Usage:"), "{args:?}: {stdout}");
        for word in [
            "symbol", "search", "callers", "callees", "rules", "pitfalls", "stats",
        ] {
            assert!(stdout.contains(word), "{args:?} names {word}");
        }
    }
}

#[test]
fn an_unknown_subcommand_refuses_naming_the_seven() {
    let output = run(&repository_root(), &["query", "symbols", "x"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "Error: unknown subcommand: symbols (known: symbol, search, callers, callees, rules, pitfalls, stats)\n"
    );
    let help = run(&repository_root(), &["query", "help"]);
    assert_eq!(help.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&help.stderr).contains("unknown subcommand: help"));
}

#[test]
fn each_subcommand_refuses_without_its_target() {
    let dir = scratch("missing-target");
    let store = mini_store(&dir);
    let store_text = store.to_str().expect("a utf8 store path");
    for (word, message) in [
        (
            "symbol",
            "Error: symbol requires a target symbol name or qname.\n",
        ),
        (
            "callers",
            "Error: callers requires a target symbol name or qname.\n",
        ),
        (
            "callees",
            "Error: callees requires a target symbol name or qname.\n",
        ),
        (
            "rules",
            "Error: rules requires a target symbol name or qname.\n",
        ),
        (
            "pitfalls",
            "Error: pitfalls requires a target symbol name or qname.\n",
        ),
        ("search", "Error: search requires a query string.\n"),
    ] {
        let output = run(&dir, &["query", word, "--db", store_text]);
        assert_eq!(output.status.code(), Some(1), "{word}");
        assert_eq!(String::from_utf8_lossy(&output.stderr), message, "{word}");
    }
}

#[test]
fn a_bad_depth_refuses_before_any_store_is_read() {
    for depth in ["0", "-1", "abc"] {
        let output = run(&repository_root(), &["query", "stats", "--depth", depth]);
        assert_eq!(output.status.code(), Some(1), "{depth}");
        assert_eq!(
            String::from_utf8_lossy(&output.stderr),
            "Error: --depth must be a positive integer.\n",
            "{depth}"
        );
    }
    let missing = run(&repository_root(), &["query", "stats", "--depth"]);
    assert_eq!(missing.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&missing.stderr),
        "Error: --depth requires an integer argument\n"
    );
    let db = run(&repository_root(), &["query", "stats", "--db"]);
    assert_eq!(db.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&db.stderr),
        "Error: --db requires a path argument\n"
    );
}

#[test]
fn a_depth_past_usize_is_a_positive_integer_and_echoes_its_text() {
    let dir = scratch("huge-depth");
    let store = mini_store(&dir);
    let depth = "99999999999999999999";
    let output = run(
        &dir,
        &[
            "query",
            "callers",
            "priceCart",
            "--depth",
            depth,
            "--db",
            store.to_str().expect("a utf8 store path"),
            "--no-sync",
        ],
    );
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let golden = fs::read_to_string(fixtures().join("mini/callers-priceCart-d5.out"))
        .expect("read the depth-five golden")
        .replace("(depth: 5)", &format!("(depth: {depth})"));
    assert_eq!(String::from_utf8_lossy(&output.stdout), golden);
}

#[test]
fn an_absent_store_refuses_with_its_path() {
    let dir = scratch("missing-store");
    let store = dir.join("absent.json");
    let output = run(
        &dir,
        &[
            "query",
            "stats",
            "--db",
            store.to_str().expect("a utf8 path"),
        ],
    );
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        format!(
            "Error: database file does not exist at: {}\n",
            store.display()
        )
    );
}

#[test]
fn a_flag_before_the_subcommand_passes_through() {
    let dir = scratch("flag-first");
    let store = mini_store(&dir);
    let output = run(
        &dir,
        &[
            "query",
            "--db",
            store.to_str().expect("a utf8 path"),
            "stats",
            "--no-sync",
        ],
    );
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("SYMBOLS: 6"));
}

#[test]
fn the_store_may_come_from_graph_db() {
    let dir = scratch("graph-db-env");
    let store = mini_store(&dir);
    let output = Command::new(env!("CARGO_BIN_EXE_ast-doc-graph"))
        .args(["query", "stats"])
        .current_dir(&dir)
        .env("GRAPH_DB", &store)
        .output()
        .expect("run the query");
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("SYMBOLS: 6"));
}
