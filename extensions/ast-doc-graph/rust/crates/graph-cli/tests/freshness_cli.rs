//! The just-in-time freshness bands: silent on a clean graph, an inline delta
//! for one or two dirty files, the advisory for three, `--no-sync`, the absent
//! and guessed roots' notices, and the one notice a failed inline delta prints
//! while the query still answers.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use graph::{default_path, read, write};

fn repository_root() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    std::fs::canonicalize(manifest.join("../../../../..")).expect("the repository root")
}

fn scratch(label: &str) -> PathBuf {
    let dir = repository_root()
        .join(".contexture/tmp/graph-phase-5/cli-tests")
        .join(format!("{label}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join(".contexture")).expect("create the lane scratch drawer");
    dir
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

fn run(dir: &Path, args: &[&str], env: &[(&str, &Path)]) -> std::process::Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_ast-doc-graph"));
    command.args(args).current_dir(dir);
    for (key, value) in env {
        command.env(key, value);
    }
    command.output().expect("run the ast-doc-graph binary")
}

fn full(dir: &Path, extra: &[&str]) {
    let mut args = vec!["load", "--root", "."];
    args.extend_from_slice(extra);
    let output = run(dir, &args, &[]);
    assert!(
        output.status.success(),
        "load: {}",
        String::from_utf8_lossy(&output.stderr)
    );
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

fn query(dir: &Path, args: &[&str], env: &[(&str, &Path)]) -> std::process::Output {
    let db = store(dir);
    let mut all = vec!["query"];
    all.extend_from_slice(args);
    all.extend(["--db", db.to_str().expect("a utf8 path")]);
    run(dir, &all, env)
}

#[test]
fn a_clean_graph_is_silent() {
    let dir = scratch("jit-clean");
    write_source(&dir, "src/one.ts", "oneWork");
    full(&dir, &[]);
    let output = query(&dir, &["stats"], &[]);
    assert!(output.status.success());
    assert!(output.stderr.is_empty(), "{:?}", output.stderr);
}

#[test]
fn one_dirty_file_syncs_before_the_answer() {
    let dir = scratch("jit-one");
    write_source(&dir, "src/one.ts", "oneWork");
    full(&dir, &[]);
    let edit = dir.join("src/one.ts");
    fs::write(
        &edit,
        "export function oneWork(): number {\n  return 1;\n}\nexport function extraWork(): number {\n  return 2;\n}\n",
    )
    .expect("edit the source");
    past_store(&edit, &dir);
    let output = query(&dir, &["symbol", "extraWork"], &[]);
    assert!(
        output.status.success(),
        "query: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty(), "{:?}", output.stderr);
    let out = String::from_utf8_lossy(&output.stdout);
    assert!(out.contains("LOCATION: src/one.ts:"), "{out}");
    let graph = read(&store(&dir)).expect("the synced store");
    assert!(graph
        .symbols
        .iter()
        .any(|symbol| symbol.name == "extraWork"));
}

#[test]
fn two_dirty_files_sync_before_the_answer() {
    let dir = scratch("jit-two");
    let originals = [("src/a.ts", "aWork"), ("src/b.ts", "bWork")];
    for (file, name) in originals {
        write_source(&dir, file, name);
    }
    full(&dir, &[]);
    for (file, name) in [("src/a.ts", "extraA"), ("src/b.ts", "extraB")] {
        let edit = dir.join(file);
        fs::write(
            &edit,
            format!(
                "export function extraPlaceholder(): number {{\n  return 1;\n}}\nexport function {name}(): number {{\n  return 2;\n}}\n"
            ),
        )
        .expect("edit the source");
        past_store(&edit, &dir);
    }
    let output = query(&dir, &["stats"], &[]);
    assert!(output.status.success());
    assert!(output.stderr.is_empty(), "{:?}", output.stderr);
    let graph = read(&store(&dir)).expect("the synced store");
    assert!(graph.symbols.iter().any(|symbol| symbol.name == "extraA"));
    assert!(graph.symbols.iter().any(|symbol| symbol.name == "extraB"));
}

#[test]
fn three_dirty_files_print_the_advisory_and_sync_nothing() {
    let dir = scratch("jit-three");
    for (file, name) in [
        ("src/a.ts", "aWork"),
        ("src/b.ts", "bWork"),
        ("src/c.ts", "cWork"),
    ] {
        write_source(&dir, file, name);
    }
    full(&dir, &[]);
    for (file, name) in [
        ("src/a.ts", "aWork"),
        ("src/b.ts", "bWork"),
        ("src/c.ts", "cWork"),
    ] {
        let edit = dir.join(file);
        fs::write(
            &edit,
            format!(
                "export function {name}(): number {{\n  return 1;\n}}\nexport function {name}x(): number {{\n  return 2;\n}}\n"
            ),
        )
        .expect("edit the source");
        past_store(&edit, &dir);
    }
    let output = query(&dir, &["stats"], &[]);
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "[ast-doc-graph: 3 files modified since last index. Run ctx ast-doc-graph index --delta to refresh]\n"
    );
    let graph = read(&store(&dir)).expect("the unsynced store");
    assert!(!graph.symbols.iter().any(|symbol| symbol.name == "aWorkx"));
}

#[test]
fn no_sync_skips_the_freshness_check() {
    let dir = scratch("jit-nosync");
    for (file, name) in [
        ("src/a.ts", "aWork"),
        ("src/b.ts", "bWork"),
        ("src/c.ts", "cWork"),
    ] {
        write_source(&dir, file, name);
    }
    full(&dir, &[]);
    for file in ["src/a.ts", "src/b.ts", "src/c.ts"] {
        let edit = dir.join(file);
        fs::write(
            &edit,
            "export function changed(): number {\n  return 1;\n}\n",
        )
        .expect("edit the source");
        past_store(&edit, &dir);
    }
    let output = query(&dir, &["stats", "--no-sync"], &[]);
    assert!(output.status.success());
    assert!(output.stderr.is_empty(), "{:?}", output.stderr);
    let graph = read(&store(&dir)).expect("the store");
    assert!(!graph.symbols.iter().any(|symbol| symbol.name == "changed"));
}

#[test]
fn an_absent_recorded_root_prints_the_rebuild_notice_and_answers() {
    let dir = scratch("jit-absent");
    write_source(&dir, "src/one.ts", "oneWork");
    full(&dir, &[]);
    let moved = dir.with_file_name(format!(
        "{}-moved",
        dir.file_name().expect("a name").to_string_lossy()
    ));
    let _ = fs::remove_dir_all(&moved);
    fs::rename(&dir, &moved).expect("move the repository");
    let db = store(&moved);
    let output = run(
        &moved,
        &["query", "stats", "--db", db.to_str().expect("a utf8 path")],
        &[],
    );
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        format!(
            "[ast-doc-graph: the repository root the graph records, {}, is absent; answering from the graph as it stands. Run a full ctx ast-doc-graph index of the repository to rebuild it]\n",
            dir.display()
        )
    );
    assert!(String::from_utf8_lossy(&output.stdout).contains("SYMBOLS: 1"));
}

#[test]
fn a_store_without_the_record_guesses_the_drawer_and_prints_the_notice() {
    let dir = scratch("jit-guess");
    write_source(&dir, "src/one.ts", "oneWork");
    full(&dir, &[]);
    let mut graph = read(&store(&dir)).expect("the store");
    graph.graph_meta = None;
    write(&graph, &store(&dir)).expect("strip the record");
    let output = query(&dir, &["stats"], &[]);
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        format!(
            "[ast-doc-graph: the graph records no repository root, so its refresh takes {} as a guess and removes no file. Run a full ctx ast-doc-graph index of the repository to record its root]\n",
            dir.display()
        )
    );
}

#[test]
fn a_failed_inline_delta_prints_one_notice_and_the_query_still_answers() {
    let dir = scratch("jit-failed");
    write_source(&dir, "src/one.ts", "oneWork");
    full(&dir, &[]);
    let edit = dir.join("src/one.ts");
    fs::write(
        &edit,
        "export function oneWork(): number {\n  return 1;\n}\nexport function extraWork(): number {\n  return 2;\n}\n",
    )
    .expect("edit the source");
    past_store(&edit, &dir);
    let stray = dir.join("stray");
    fs::create_dir_all(&stray).expect("create the stray folder");
    let output = query(&dir, &["stats"], &[("CTX_ROOT", &stray)]);
    assert!(output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("[ast-doc-graph: the inline delta index failed (rc 1: Error: ast-doc-graph index runs inside a contexture drawer: CTX_ROOT names"),
        "{stderr}"
    );
    assert!(
        stderr.contains(
            "answering from the graph as it stands. Run ctx ast-doc-graph index --delta to refresh]"
        ),
        "{stderr}"
    );
    let graph = read(&store(&dir)).expect("the unsynced store");
    assert!(!graph
        .symbols
        .iter()
        .any(|symbol| symbol.name == "extraWork"));
}

#[test]
fn a_docs_root_markdown_under_an_excluded_folder_counts_like_the_shell() {
    let dir = scratch("jit-docs-excluded");
    write_source(&dir, "src/one.ts", "oneWork");
    fs::create_dir_all(dir.join("docs/workspace")).expect("create the docs folder");
    fs::write(
        dir.join("docs/workspace/one.md"),
        "@doc structural one\n  repo: workspace\n  description: \"one\"\n  sources: [src/**]\n",
    )
    .expect("write the workspace doc");
    full(&dir, &[]);
    let nested = dir.join("docs/tests/nested.md");
    fs::create_dir_all(nested.parent().expect("a parent")).expect("create docs/tests");
    fs::write(
        &nested,
        "@doc structural nested\n  repo: workspace\n  description: \"nested\"\n  sources: [src/**]\n",
    )
    .expect("write a markdown under docs/tests");
    past_store(&nested, &dir);

    let output = query(&dir, &["stats"], &[]);
    assert!(
        output.status.success(),
        "query: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty(), "{:?}", output.stderr);
    let graph = read(&store(&dir)).expect("the synced store");
    assert!(
        graph.docs.iter().any(|doc| doc.id == "doc:tests:nested"),
        "{:?}",
        graph
            .docs
            .iter()
            .map(|doc| doc.id.as_str())
            .collect::<Vec<_>>()
    );
}

#[cfg(unix)]
fn read_mode_drawer(dir: &Path) -> (PathBuf, PathBuf) {
    use std::os::unix::fs::PermissionsExt;
    let state = dir.join(".contexture/extensions/.state");
    fs::create_dir_all(&state).expect("create the state folder");
    fs::write(state.join("docs.files"), "module docsx docs\n").expect("write the install record");
    let doc = dir.join("store-doc/one.md");
    fs::create_dir_all(doc.parent().expect("a parent")).expect("create the doc folder");
    fs::write(
        &doc,
        "@doc capability one\n  repo: r\n  description: \"d\"\n  sources: [src/**]\n\n@contract\n  - rule: \"One rule\"\n    evidence: \"oneWork\"\n",
    )
    .expect("write the doc");
    let hashes = dir.join("hashes");
    let text = fs::read_to_string(&doc).expect("the doc text");
    fs::write(
        &hashes,
        format!("docs/r/one.md\t{}\n", graph::sha256_hex(text.as_bytes())),
    )
    .expect("write the hash list");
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
fn a_changed_doc_hash_syncs_inline_under_dispatch() {
    let dir = scratch("jit-docs");
    write_source(&dir, "src/one.ts", "oneWork");
    let (stub, doc) = read_mode_drawer(&dir);
    full(&dir, &["--ctx", stub.to_str().expect("a utf8 path")]);
    let edited = "@doc capability one\n  repo: r\n  description: \"d\"\n  sources: [src/**]\n\n@contract\n  - rule: \"One rule\"\n    evidence: \"oneWork\"\n  - rule: \"A refreshed rule holds\"\n    evidence: \"oneWork\"\n";
    fs::write(&doc, edited).expect("edit the doc");
    let anchor = fs::metadata(store(&dir))
        .and_then(|meta| meta.modified())
        .expect("the store's time");
    fs::File::open(&doc)
        .expect("the doc")
        .set_modified(anchor + Duration::from_secs(10))
        .expect("set a future time");
    fs::write(
        dir.join("hashes"),
        format!("docs/r/one.md\t{}\n", graph::sha256_hex(edited.as_bytes())),
    )
    .expect("move the hash");
    let output = query(&dir, &["stats"], &[("CTX_ROOT", &dir), ("CTX_BIN", &stub)]);
    assert!(
        output.status.success(),
        "query: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(output.stderr.is_empty(), "{:?}", output.stderr);
    let graph = read(&store(&dir)).expect("the synced store");
    assert_eq!(graph.rules.len(), 2);
}

#[cfg(unix)]
#[test]
fn a_read_mode_docs_check_outside_dispatch_prints_the_notice() {
    let dir = scratch("jit-docs-nodispatch");
    write_source(&dir, "src/one.ts", "oneWork");
    let (stub, _doc) = read_mode_drawer(&dir);
    full(&dir, &["--ctx", stub.to_str().expect("a utf8 path")]);
    let output = query(&dir, &["stats"], &[]);
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8_lossy(&output.stderr),
        "[ast-doc-graph: the graph's docs side was read through the docs module; its freshness check runs only under ctx dispatch (ctx ast-doc-graph query). Run ctx ast-doc-graph index --delta to refresh]\n"
    );
}
