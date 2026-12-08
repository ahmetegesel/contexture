//! The phase 0 store round trip: write the derived JSON store, read it whole,
//! and prove the atomic write leaves no temporary file and replaces an older
//! store completely.

use std::path::{Path, PathBuf};

use graph::{read, write, Edge, Graph, Symbol};

fn scratch(label: &str) -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = manifest.join("../../../../..");
    let dir = root
        .join(".contexture/tmp/graph-phase-1/rust-tests")
        .join(format!("{label}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create the lane scratch folder");
    dir
}

fn sample_graph(symbol_name: &str) -> Graph {
    Graph::new(
        vec!["src/one.ts".to_string()],
        vec![Symbol {
            id: format!("sym:src/one.ts:{symbol_name}"),
            name: symbol_name.to_string(),
            qname: symbol_name.to_string(),
            kind: "function".to_string(),
            file: "src/one.ts".to_string(),
            line_start: 1,
            line_end: 3,
            signature: Some("(value: number) => number".to_string()),
            docstring: Some("Adds one.".to_string()),
        }],
        vec![
            Edge {
                source: "src/one.ts".to_string(),
                target: format!("sym:src/one.ts:{symbol_name}"),
                kind: "DEFINES".to_string(),
            },
            Edge {
                source: format!("sym:src/one.ts:{symbol_name}"),
                target: "Math.round".to_string(),
                kind: "CALLS".to_string(),
            },
        ],
    )
}

#[test]
fn the_store_round_trips_every_field() {
    let dir = scratch("roundtrip");
    let path = dir.join("graph.json");
    let graph = sample_graph("addOne");
    write(&graph, &path).expect("write the store");
    let loaded = read(&path).expect("read the store back");
    assert_eq!(loaded, graph);
    assert_eq!(loaded.format, graph::FORMAT);
    assert!(!dir
        .join(format!("graph.json.tmp.{}", std::process::id()))
        .exists());
    assert!(!dir
        .join(format!("graph.tmp.{}", std::process::id()))
        .exists());
}

#[test]
fn a_second_write_replaces_the_store_completely() {
    let dir = scratch("replace");
    let path = dir.join("graph.json");
    write(&sample_graph("addOne"), &path).expect("write the first store");
    write(&sample_graph("addTwo"), &path).expect("replace the store");
    let loaded = read(&path).expect("read the replaced store");
    assert_eq!(loaded.symbols.len(), 1);
    assert_eq!(loaded.symbols[0].name, "addTwo");
    assert_eq!(loaded.edges.len(), 2);
}

/// The format policy lets a shape break increment the number, so the store a
/// newer writer leaves is exactly the one whose shape this crate cannot parse:
/// the refusal must name the format, never a missing field.
#[test]
fn a_newer_shape_refuses_by_format_name() {
    let dir = scratch("format-shape");
    let path = dir.join("graph.json");
    std::fs::write(
        &path,
        "{\"format\":\"graph/2\",\"symbols\":[{\"id\":\"s\",\"name\":\"n\"}],\"edges\":[]}",
    )
    .expect("plant a newer shape");
    let error = read(&path).expect_err("a newer shape refuses");
    assert!(
        matches!(error, graph::StoreError::Format { .. }),
        "the refusal is a format refusal: {error}"
    );
    assert!(error.to_string().contains("graph/2"));
    assert!(error.to_string().contains(graph::FORMAT));
}

/// The writer and the reader share one format: a graph carrying another number
/// would be written and then refused by this same crate, so the write refuses it
/// and leaves no file.
#[test]
fn a_graph_with_another_format_is_refused_and_writes_nothing() {
    let dir = scratch("format-write");
    let path = dir.join("graph.json");
    let mut graph = sample_graph("addOne");
    graph.format = "graph/2".to_string();
    let error = write(&graph, &path).expect_err("a foreign format refuses");
    assert!(
        matches!(error, graph::StoreError::Format { .. }),
        "the refusal is a format refusal: {error}"
    );
    assert!(error.to_string().contains("graph/2"));
    assert!(!path.exists(), "the refused write leaves no store");
}

#[test]
fn a_failed_format_read_refuses_by_name() {
    let dir = scratch("format");
    let path = dir.join("graph.json");
    std::fs::write(
        &path,
        "{\"format\":\"graph/0\",\"sources\":[],\"symbols\":[],\"edges\":[]}",
    )
    .expect("plant an older format");
    let error = read(&path).expect_err("an older format refuses");
    assert!(error.to_string().contains("graph/0"));
    assert!(error.to_string().contains(graph::FORMAT));
}

fn docs_graph() -> Graph {
    sample_graph("addOne").with_docs(
        vec![graph::Doc {
            id: "doc:workspace:one".to_string(),
            repo: "workspace".to_string(),
            kind: "conventions".to_string(),
            summary: "One doc".to_string(),
            sources: vec!["src/**".to_string()],
            keywords: vec!["one".to_string()],
            file: "docs/workspace/one.md".to_string(),
        }],
        vec![graph::DocRule {
            id: "rule:one:a-rule".to_string(),
            doc_id: "doc:workspace:one".to_string(),
            statement: "A rule".to_string(),
            evidence_symbols: vec!["addOne".to_string()],
            evidence_raw: Some("addOne".to_string()),
            detail: Some("The detail".to_string()),
            anti: Some("The anti".to_string()),
            good: Some("The good".to_string()),
        }],
        vec![graph::DocPitfall {
            id: "pitfall:one:p1".to_string(),
            doc_id: "doc:workspace:one".to_string(),
            severity: "high".to_string(),
            pitfall_type: "bug".to_string(),
            statement: "A pitfall".to_string(),
            trigger: Some("A trigger".to_string()),
            evidence_symbols: vec!["addOne".to_string()],
            evidence_raw: Some("addOne".to_string()),
            detail: Some("The consequence".to_string()),
        }],
    )
}

/// The docs, rules, and pitfalls fields are additive at graph/1: a store that
/// carries them round trips every field, and a store written before them reads
/// back with empty lists under the same format number.
#[test]
fn the_docs_side_round_trips_and_an_older_store_reads_empty() {
    let dir = scratch("docs-roundtrip");
    let path = dir.join("graph.json");
    let graph = docs_graph();
    write(&graph, &path).expect("write the docs store");
    let loaded = read(&path).expect("read the docs store");
    assert_eq!(loaded, graph);
    assert_eq!(loaded.docs.len(), 1);
    assert_eq!(loaded.rules[0].evidence_symbols, ["addOne"]);
    assert_eq!(loaded.pitfalls[0].pitfall_type, "bug");

    let older = dir.join("older.json");
    std::fs::write(
        &older,
        "{\"format\":\"graph/1\",\"sources\":[],\"symbols\":[],\"edges\":[]}",
    )
    .expect("plant an older store");
    let loaded = read(&older).expect("an older store reads");
    assert!(loaded.docs.is_empty());
    assert!(loaded.rules.is_empty());
    assert!(loaded.pitfalls.is_empty());
}

/// A graph with no docs side keeps the code graph's bytes: the additive fields
/// are omitted until a docs side lands.
#[test]
fn a_graph_without_docs_serializes_without_the_docs_keys() {
    let dir = scratch("docs-absent");
    let path = dir.join("graph.json");
    write(&sample_graph("addOne"), &path).expect("write the code store");
    let text = std::fs::read_to_string(&path).expect("read the store text");
    assert!(!text.contains("\"docs\""), "{text}");
    assert!(!text.contains("\"rules\""), "{text}");
    assert!(!text.contains("\"pitfalls\""), "{text}");
    assert!(!text.contains("\"graph_meta\""), "{text}");
    assert!(!text.contains("\"indexed_files\""), "{text}");
}

fn loaded_graph() -> Graph {
    let meta = graph::GraphMeta {
        repo_root: "/repo".to_string(),
        src_root: "/repo".to_string(),
        docs_root: "docs".to_string(),
        docs_mode: "read".to_string(),
    };
    let indexed = [
        (
            "docs/workspace/one.md".to_string(),
            graph::IndexedFile {
                mtime: 0.0,
                hash: "h1".to_string(),
                mode: "read".to_string(),
            },
        ),
        (
            "src/one.ts".to_string(),
            graph::IndexedFile {
                mtime: 1_796_000_000.5,
                hash: "h2".to_string(),
                mode: "walk".to_string(),
            },
        ),
    ]
    .into_iter()
    .collect();
    docs_graph().with_meta(meta).with_indexed_files(indexed)
}

/// The loader's graph_meta and indexed_files are additive at graph/1: a store
/// that carries them round trips every field, and a store written before them
/// reads back with none under the same format number.
#[test]
fn the_loader_fields_round_trip_and_an_older_store_reads_empty() {
    let dir = scratch("loader-fields");
    let path = dir.join("graph.json");
    let graph = loaded_graph();
    write(&graph, &path).expect("write the loader store");
    let loaded = read(&path).expect("read the loader store");
    assert_eq!(loaded, graph);
    assert_eq!(loaded.format, graph::FORMAT);
    let meta = loaded.graph_meta.expect("the meta");
    assert_eq!(meta.docs_mode, "read");
    assert_eq!(loaded.indexed_files.len(), 2);
    assert_eq!(loaded.indexed_files["docs/workspace/one.md"].mode, "read");
    assert_eq!(loaded.indexed_files["src/one.ts"].mtime, 1_796_000_000.5);

    let older = dir.join("older.json");
    std::fs::write(
        &older,
        "{\"format\":\"graph/1\",\"sources\":[],\"symbols\":[],\"edges\":[]}",
    )
    .expect("plant an older store");
    let loaded = read(&older).expect("an older store reads");
    assert!(loaded.graph_meta.is_none());
    assert!(loaded.indexed_files.is_empty());
}

/// A killed write leaves its sibling temporary; the next write sweeps the old
/// one and never touches a fresh one. The writer's current shape and the pre-fix
/// `graph.tmp.<pid>` shape both go, while a lookalike that does not end in a pid
/// stays.
#[test]
fn a_stale_temporary_is_swept_and_a_fresh_one_kept() {
    let dir = scratch("stale-temp");
    let path = dir.join("graph.json");
    let stale = dir.join("graph.json.tmp.999999");
    let fresh = dir.join("graph.json.tmp.999998");
    let legacy = dir.join("graph.tmp.999997");
    let lookalike = dir.join("graph.json.tmp.notes");
    std::fs::write(&stale, "old").expect("plant the stale temp");
    std::fs::write(&fresh, "new").expect("plant the fresh temp");
    std::fs::write(&legacy, "old").expect("plant the legacy temp");
    std::fs::write(&lookalike, "keep").expect("plant the lookalike");
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(7200);
    for file in [&stale, &legacy, &lookalike] {
        std::fs::File::options()
            .write(true)
            .open(file)
            .expect("open the aged file")
            .set_modified(old)
            .expect("age the file");
    }
    write(&sample_graph("addOne"), &path).expect("write the store");
    assert!(!stale.exists(), "a stale current-shape temporary is swept");
    assert!(!legacy.exists(), "a stale pre-fix temporary is swept");
    assert!(fresh.exists(), "a fresh temporary is kept");
    assert!(lookalike.exists(), "a lookalike without a pid is kept");
}
