//! The phase 0 store round trip: write the derived JSON store, read it whole,
//! and prove the atomic write leaves no temporary file and replaces an older
//! store completely.

use std::path::{Path, PathBuf};

use graph::{read, write, Edge, Graph, Symbol};

fn scratch(label: &str) -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = manifest.join("../../../../..");
    let dir = root
        .join(".contexture/tmp/graph-phase-0/rust-tests")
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
