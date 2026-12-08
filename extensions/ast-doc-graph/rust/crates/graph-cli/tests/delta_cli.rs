//! The delta verb: the reconciliation, the removals and their cascades, the
//! relink, the indexed-file stamps, the no-op run, and the failure that leaves
//! the store as it was.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

use graph::{default_path, read, write, Graph};

fn repository_root() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    std::fs::canonicalize(manifest.join("../../../../..")).expect("the repository root")
}

fn scratch(label: &str) -> PathBuf {
    let dir = repository_root()
        .join(".contexture/tmp/graph-phase-5/cli-tests")
        .join(format!("{label}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create the lane scratch folder");
    dir
}

fn drawer(dir: &Path) {
    fs::create_dir_all(dir.join(".contexture")).expect("make the scratch a drawer");
}

fn write_source(dir: &Path, rel: &str, name: &str) {
    let path = dir.join(rel);
    fs::create_dir_all(path.parent().expect("a parent")).expect("create the source folder");
    fs::write(
        &path,
        format!("export function {name}(): number {{\n  return 1;\n}}\n"),
    )
    .expect("write the source");
}

fn run(dir: &Path, args: &[&str]) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_ast-doc-graph"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("run the ast-doc-graph binary")
}

fn full(dir: &Path, extra: &[&str]) -> Graph {
    let mut args = vec!["load", "--root", "."];
    args.extend_from_slice(extra);
    let output = run(dir, &args);
    assert!(
        output.status.success(),
        "load: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    read(&default_path(dir)).expect("the loaded store")
}

fn store(dir: &Path) -> PathBuf {
    default_path(dir)
}

fn past_store(path: &Path, dir: &Path) {
    let anchor = fs::metadata(store(dir))
        .and_then(|meta| meta.modified())
        .expect("the store's time");
    fs::OpenOptions::new()
        .write(true)
        .open(path)
        .expect("the edited file")
        .set_modified(anchor + Duration::from_secs(10))
        .expect("set a future modified time");
}

fn names(graph: &Graph) -> Vec<String> {
    graph
        .symbols
        .iter()
        .map(|symbol| symbol.name.clone())
        .collect()
}

#[test]
fn a_named_delta_adds_the_new_symbol_and_keeps_the_unrelated_one() {
    let dir = scratch("delta-one");
    drawer(&dir);
    write_source(&dir, "src/one.ts", "oneWork");
    write_source(&dir, "src/two.ts", "twoWork");
    let before = full(&dir, &[]);
    assert_eq!(names(&before).len(), 2);
    let indexed_before = before.indexed_files["src/one.ts"].clone();

    let edit = dir.join("src/one.ts");
    fs::write(
        &edit,
        "export function oneWork(): number {\n  return 1;\n}\nexport function extraWork(): number {\n  return 2;\n}\n",
    )
    .expect("edit the source");
    past_store(&edit, &dir);

    let output = run(&dir, &["load", "--delta", "--root", ".", "src/one.ts"]);
    assert!(
        output.status.success(),
        "delta: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let out = String::from_utf8_lossy(&output.stdout);
    assert!(out.contains("MODE: delta"), "{out}");
    assert!(out.contains("MODIFIED_FILES: 1"), "{out}");
    assert!(out.contains("UPDATED_SYMBOLS: 2"), "{out}");

    let after = read(&store(&dir)).expect("the delta store");
    assert_eq!(names(&after).len(), 3);
    assert!(names(&after).contains(&"oneWork".to_string()));
    assert!(names(&after).contains(&"extraWork".to_string()));
    assert!(names(&after).contains(&"twoWork".to_string()));
    assert_ne!(
        after.indexed_files["src/one.ts"].mtime,
        indexed_before.mtime
    );
}

#[test]
fn a_bare_delta_removes_a_removed_source() {
    let dir = scratch("delta-removed");
    drawer(&dir);
    write_source(&dir, "src/one.ts", "oneWork");
    write_source(&dir, "src/two.ts", "twoWork");
    full(&dir, &[]);
    fs::remove_file(dir.join("src/two.ts")).expect("remove the source");

    let output = run(&dir, &["load", "--delta", "--root", "."]);
    assert!(
        output.status.success(),
        "delta: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let after = read(&store(&dir)).expect("the delta store");
    assert_eq!(names(&after), vec!["oneWork".to_string()]);
    assert!(!after.indexed_files.contains_key("src/two.ts"));
}

#[test]
fn a_clean_delta_prints_nothing_and_leaves_the_store_byte_equal() {
    let dir = scratch("delta-clean");
    drawer(&dir);
    write_source(&dir, "src/one.ts", "oneWork");
    full(&dir, &[]);
    let before = fs::read(store(&dir)).expect("the store bytes");
    let output = run(&dir, &["load", "--delta", "--root", "."]);
    assert!(output.status.success());
    assert!(output.stdout.is_empty(), "{:?}", output.stdout);
    assert!(output.stderr.is_empty(), "{:?}", output.stderr);
    let after = fs::read(store(&dir)).expect("the store bytes");
    assert_eq!(before, after);
}

#[test]
fn a_bare_delta_adds_an_old_file_inside_a_covered_folder() {
    let dir = scratch("delta-added");
    drawer(&dir);
    write_source(&dir, "src/orders/one.ts", "oneWork");
    full(&dir, &[]);
    let added = dir.join("src/orders/added.ts");
    fs::write(
        &added,
        "export function addedWork(): number {\n  return 2;\n}\n",
    )
    .expect("write the added source");
    let old = SystemTime::now() - Duration::from_secs(86_400);
    fs::File::open(&added)
        .expect("the added file")
        .set_modified(old)
        .expect("set an old time");

    let output = run(&dir, &["load", "--delta", "--root", "."]);
    assert!(
        output.status.success(),
        "delta: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let after = read(&store(&dir)).expect("the delta store");
    assert!(names(&after).contains(&"addedWork".to_string()));
}

#[test]
fn a_delta_in_another_repository_root_refuses_and_leaves_the_store() {
    let dir = scratch("delta-other-root");
    drawer(&dir);
    write_source(&dir, "src/one.ts", "oneWork");
    full(&dir, &[]);
    let other = scratch("delta-other-root-target");
    drawer(&other);
    let before = fs::read(store(&dir)).expect("the store bytes");
    let output = run(
        &other,
        &[
            "load",
            "--delta",
            "--root",
            ".",
            "--db",
            store(&dir).to_str().expect("a utf8 path"),
        ],
    );
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("the graph records the repository root"),
        "{stderr}"
    );
    assert_eq!(fs::read(store(&dir)).expect("the store bytes"), before);
}

#[test]
fn a_delta_with_another_source_root_refuses_naming_both() {
    let dir = scratch("delta-other-src");
    drawer(&dir);
    write_source(&dir, "src/one.ts", "oneWork");
    write_source(&dir, "tools/two.ts", "twoWork");
    full(&dir, &["--src-root", "src"]);
    let output = run(
        &dir,
        &["load", "--delta", "--root", ".", "--src-root", "tools"],
    );
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("the graph records the source root"),
        "{stderr}"
    );
}

#[test]
fn a_delta_whose_files_are_all_gone_refuses_before_emptying_the_graph() {
    let dir = scratch("delta-all-gone");
    drawer(&dir);
    write_source(&dir, "src/one.ts", "oneWork");
    let mut graph = full(&dir, &[]);
    graph.graph_meta = None;
    write(&graph, &store(&dir)).expect("strip the recorded root");
    let other = scratch("delta-all-gone-target");
    drawer(&other);
    let output = run(
        &other,
        &[
            "load",
            "--delta",
            "--root",
            ".",
            "--db",
            store(&dir).to_str().expect("a utf8 path"),
        ],
    );
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("every file the graph indexed is absent under"),
        "{stderr}"
    );
    let after = read(&store(&dir)).expect("the store");
    assert_eq!(after.symbols.len(), 1);
}

#[test]
fn a_bare_delta_removes_a_removed_doc_with_its_rules() {
    let dir = scratch("delta-doc");
    drawer(&dir);
    write_source(&dir, "src/one.ts", "oneWork");
    fs::create_dir_all(dir.join("docs/workspace")).expect("create the docs folder");
    fs::write(
        dir.join("docs/workspace/alpha.md"),
        "@doc structural alpha\n  repo: workspace\n  description: \"alpha probe\"\n  sources: [src/**]\n  keywords: [alpha]\n\n@contract\n  - rule: \"alpha holds\"\n    id: alpha-r1\n    evidence: \"oneWork\"\n",
    )
    .expect("write the doc");
    let before = full(&dir, &[]);
    assert_eq!(before.docs.len(), 1);
    assert_eq!(before.rules.len(), 1);
    fs::remove_file(dir.join("docs/workspace/alpha.md")).expect("remove the doc");
    let output = run(&dir, &["load", "--delta", "--root", "."]);
    assert!(
        output.status.success(),
        "delta: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let after = read(&store(&dir)).expect("the delta store");
    assert!(after.docs.is_empty());
    assert!(after.rules.is_empty());
    assert!(!after.indexed_files.contains_key("docs/workspace/alpha.md"));
}

#[test]
fn a_named_file_the_graph_never_held_warns_and_changes_nothing() {
    let dir = scratch("delta-named-unknown");
    drawer(&dir);
    write_source(&dir, "src/one.ts", "oneWork");
    full(&dir, &[]);
    let output = run(
        &dir,
        &["load", "--delta", "--root", ".", "docs/workspace/nope.md"],
    );
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "Warning: target file not found, skipping: docs/workspace/nope.md\n"
    );
    let after = read(&store(&dir)).expect("the store");
    assert_eq!(after.symbols.len(), 1);
}

#[test]
fn no_reconcile_keeps_a_gone_file_and_an_old_unindexed_one_out() {
    let dir = scratch("delta-no-reconcile");
    drawer(&dir);
    write_source(&dir, "src/one.ts", "oneWork");
    fs::create_dir_all(dir.join("docs/workspace")).expect("create the docs folder");
    fs::write(
        dir.join("docs/workspace/alpha.md"),
        "@doc structural alpha\n  repo: workspace\n  description: \"alpha probe\"\n  sources: [src/**]\n\n@contract\n  - rule: \"alpha holds\"\n    id: alpha-r1\n    evidence: \"oneWork\"\n",
    )
    .expect("write the alpha doc");
    fs::write(
        dir.join("docs/workspace/beta.md"),
        "@doc structural beta\n  repo: workspace\n  description: \"beta probe\"\n  sources: [src/**]\n",
    )
    .expect("write the beta doc");
    full(&dir, &[]);
    fs::remove_file(dir.join("docs/workspace/beta.md")).expect("remove the beta doc");
    let gamma = dir.join("docs/workspace/gamma.md");
    fs::write(
        &gamma,
        "@doc structural gamma\n  repo: workspace\n  description: \"gamma probe\"\n  sources: [src/**]\n",
    )
    .expect("write the gamma doc");
    fs::File::open(&gamma)
        .expect("the gamma doc")
        .set_modified(std::time::SystemTime::now() - Duration::from_secs(86_400))
        .expect("set an old time");
    let alpha = dir.join("docs/workspace/alpha.md");
    fs::write(
        &alpha,
        "@doc structural alpha\n  repo: workspace\n  description: \"alpha probe\"\n  sources: [src/**]\n\n@contract\n  - rule: \"alpha holds\"\n    id: alpha-r1\n    evidence: \"oneWork\"\n  - rule: \"alpha also holds\"\n    id: alpha-r2\n    evidence: \"oneWork\"\n",
    )
    .expect("edit the alpha doc");
    past_store(&alpha, &dir);
    let output = run(&dir, &["load", "--delta", "--root", ".", "--no-reconcile"]);
    assert!(
        output.status.success(),
        "delta: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let after = read(&store(&dir)).expect("the delta store");
    let mut ids = after
        .docs
        .iter()
        .map(|doc| doc.id.as_str())
        .collect::<Vec<_>>();
    ids.sort();
    assert_eq!(ids, vec!["doc:workspace:alpha", "doc:workspace:beta"]);
    assert_eq!(
        after
            .rules
            .iter()
            .filter(|rule| rule.doc_id == "doc:workspace:alpha")
            .count(),
        2
    );
    assert!(!after.indexed_files.contains_key("docs/workspace/gamma.md"));
}

#[test]
fn the_delta_summary_names_a_relative_store_absolutely() {
    let dir = scratch("delta-relative-db");
    drawer(&dir);
    write_source(&dir, "src/one.ts", "oneWork");
    let loaded = run(&dir, &["load", "--root", ".", "--db", "store.json"]);
    assert!(
        loaded.status.success(),
        "load: {}",
        String::from_utf8_lossy(&loaded.stderr)
    );
    let edit = dir.join("src/one.ts");
    fs::write(
        &edit,
        "export function oneWork(): number {\n  return 1;\n}\nexport function extraWork(): number {\n  return 2;\n}\n",
    )
    .expect("edit the source");
    let anchor = fs::metadata(dir.join("store.json"))
        .and_then(|meta| meta.modified())
        .expect("the store's time");
    fs::OpenOptions::new()
        .write(true)
        .open(&edit)
        .expect("the edited file")
        .set_modified(anchor + Duration::from_secs(10))
        .expect("set a future modified time");
    let output = run(
        &dir,
        &["load", "--delta", "--root", ".", "--db", "store.json"],
    );
    assert!(
        output.status.success(),
        "delta: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let out = String::from_utf8_lossy(&output.stdout);
    assert!(
        out.contains(&format!("  DATABASE: {}", dir.join("store.json").display())),
        "{out}"
    );
}

#[cfg(unix)]
fn stub_ctx(dir: &Path, doc_text: &str) -> (PathBuf, PathBuf) {
    use std::os::unix::fs::PermissionsExt;
    let state = dir.join(".contexture/extensions/.state");
    fs::create_dir_all(&state).expect("create the state folder");
    fs::write(state.join("docs.files"), "module docsx docs\n").expect("write the install record");
    let doc = dir.join("store-doc/one.md");
    fs::create_dir_all(doc.parent().expect("a parent")).expect("create the doc folder");
    fs::write(&doc, doc_text).expect("write the doc");
    let hash = format!(
        "docs/r/one.md\t{}\n",
        graph::sha256_hex(doc_text.as_bytes())
    );
    let hashes = dir.join("hashes");
    fs::write(&hashes, hash).expect("write the hash list");
    let stub = dir.join("stub-ctx");
    fs::write(
        &stub,
        format!(
            "#!/bin/sh\ncase \"$1\" in\n  docsx)\n    case \"$2\" in\n      help) exit 0 ;;\n      read)\n        case \"$3\" in\n          --hash) cat '{}' ; exit 0 ;;\n          docs/r/one.md) cat '{}' ; exit 0 ;;\n        esac ;;\n    esac ;;\nesac\nexit 1\n",
            hashes.display(),
            doc.display()
        ),
    )
    .expect("write the stub ctx");
    let mut permissions = fs::metadata(&stub)
        .expect("the stub metadata")
        .permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&stub, permissions).expect("make the stub executable");
    (stub, doc)
}

#[cfg(unix)]
#[test]
fn a_read_mode_delta_materializes_only_the_changed_doc() {
    let dir = scratch("delta-read");
    drawer(&dir);
    write_source(&dir, "src/one.ts", "oneWork");
    let (stub, doc) = stub_ctx(
        &dir,
        "@doc capability one\n  repo: r\n  description: \"d\"\n  sources: [src/**]\n\n@contract\n  - rule: \"One rule\"\n    evidence: \"oneWork\"\n",
    );
    full(&dir, &["--ctx", stub.to_str().expect("a utf8 path")]);
    let edited = "@doc capability one\n  repo: r\n  description: \"d\"\n  sources: [src/**]\n\n@contract\n  - rule: \"One rule\"\n    evidence: \"oneWork\"\n  - rule: \"A refreshed rule holds\"\n    evidence: \"oneWork\"\n";
    fs::write(&doc, edited).expect("edit the doc");
    fs::write(
        dir.join("hashes"),
        format!("docs/r/one.md\t{}\n", graph::sha256_hex(edited.as_bytes())),
    )
    .expect("move the hash");
    let output = run(
        &dir,
        &[
            "load",
            "--delta",
            "--root",
            ".",
            "--ctx",
            stub.to_str().expect("a utf8 path"),
        ],
    );
    assert!(
        output.status.success(),
        "delta: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let after = read(&store(&dir)).expect("the delta store");
    assert_eq!(after.rules.len(), 2);
    assert_eq!(
        after.indexed_files["docs/r/one.md"].hash,
        graph::sha256_hex(edited.as_bytes())
    );
}

#[cfg(unix)]
#[test]
fn a_walk_delta_after_the_docs_module_is_gone_removes_the_read_mode_docs() {
    let dir = scratch("delta-mode-gone");
    drawer(&dir);
    write_source(&dir, "src/one.ts", "oneWork");
    let (stub, _doc) = stub_ctx(
        &dir,
        "@doc capability one\n  repo: r\n  description: \"d\"\n  sources: [src/**]\n",
    );
    full(&dir, &["--ctx", stub.to_str().expect("a utf8 path")]);
    fs::remove_file(dir.join(".contexture/extensions/.state/docs.files"))
        .expect("remove the docs install record");
    let edit = dir.join("src/one.ts");
    fs::write(
        &edit,
        "export function oneWork(): number {\n  return 1;\n}\nexport function extraWork(): number {\n  return 2;\n}\n",
    )
    .expect("edit the source");
    past_store(&edit, &dir);
    let output = run(
        &dir,
        &[
            "load",
            "--delta",
            "--root",
            ".",
            "--ctx",
            stub.to_str().expect("a utf8 path"),
        ],
    );
    assert!(
        output.status.success(),
        "delta: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let after = read(&store(&dir)).expect("the delta store");
    assert!(
        after.docs.is_empty(),
        "{:?}",
        after
            .docs
            .iter()
            .map(|doc| doc.id.as_str())
            .collect::<Vec<_>>()
    );
    assert!(!after.indexed_files.contains_key("docs/r/one.md"));
}

#[cfg(unix)]
#[test]
fn a_failed_read_leaves_the_store_byte_equal() {
    use std::os::unix::fs::PermissionsExt;
    let dir = scratch("delta-failed");
    drawer(&dir);
    write_source(&dir, "src/one.ts", "oneWork");
    let (stub, _doc) = stub_ctx(
        &dir,
        "@doc capability one\n  repo: r\n  description: \"d\"\n  sources: [src/**]\n",
    );
    full(&dir, &["--ctx", stub.to_str().expect("a utf8 path")]);
    let before = fs::read(store(&dir)).expect("the store bytes");
    fs::write(
        &stub,
        "#!/bin/sh\ncase \"$2\" in\n  help) exit 0 ;;\n  read) echo 'storage exploded' >&2 ; exit 2 ;;\nesac\nexit 1\n",
    )
    .expect("break the read verb");
    let mut permissions = fs::metadata(&stub)
        .expect("the stub metadata")
        .permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&stub, permissions).expect("keep it executable");
    let output = run(
        &dir,
        &[
            "load",
            "--delta",
            "--root",
            ".",
            "--ctx",
            stub.to_str().expect("a utf8 path"),
        ],
    );
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(fs::read(store(&dir)).expect("the store bytes"), before);
}
