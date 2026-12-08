//! The phase 0 parity gate: the Rust extractor against the TypeScript
//! extractor's reference JSONL over the 61-file corpus, every field exact.
//!
//! The corpus is the frozen snapshot under `tests/fixtures/reference/files`,
//! the 61 files at 1dcd1152, so the gate never depends on the live tree's
//! current contents. The reference is the current extractor's output over that
//! snapshot, not a hand-written golden.

use std::path::{Path, PathBuf};

use graph::{compare, extract_graph, read_file_list, Edge, Graph, Reference, Symbol};

fn corpus_root() -> PathBuf {
    fixtures().join("files")
}

/// The checkout, for scratch only: the corpus is the frozen snapshot, never the live tree.
fn repository_root() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    std::fs::canonicalize(manifest.join("../../../../..")).expect("the repository root")
}

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/reference")
}

fn corpus(root: &Path) -> Vec<PathBuf> {
    read_file_list(&fixtures().join("files.txt"))
        .expect("the file list")
        .into_iter()
        .map(|name| root.join(name))
        .collect()
}

fn reference() -> Reference {
    graph::load_reference(
        &fixtures().join("symbols.jsonl"),
        &fixtures().join("edges.jsonl"),
    )
    .expect("the reference JSONL")
}

#[test]
fn the_comparator_reproduces_380_symbols_and_1309_edges_exactly() {
    let root = corpus_root();
    let graph = extract_graph(&root, &corpus(&root)).expect("extract the corpus");
    let reference = reference();
    let comparison = compare(&reference, &graph);
    assert_eq!(comparison.reference_symbols, 380);
    assert_eq!(comparison.reference_edges, 1309);
    assert_eq!(comparison.candidate_symbols, 380);
    assert_eq!(comparison.candidate_edges, 1309);
    assert_eq!(comparison.exact_symbols, 380);
    assert_eq!(comparison.common_edges, 1309);
    assert!(
        comparison.exact(),
        "the comparator is not exact:\n{}",
        comparison.summary()
    );
}

#[test]
fn a_planted_docstring_difference_reads_red() {
    let root = corpus_root();
    let graph = extract_graph(&root, &corpus(&root)).expect("extract the corpus");
    let mut reference = reference();
    let index = reference
        .symbols
        .iter()
        .position(|symbol| symbol.docstring.is_some())
        .expect("a symbol with a docstring");
    reference.symbols[index].docstring = Some("planted".to_string());
    let comparison = compare(&reference, &graph);
    assert!(!comparison.exact());
    assert_eq!(comparison.exact_symbols, 379);
    let docstring_matches = comparison
        .field_matches
        .iter()
        .find(|(field, _)| *field == "docstring")
        .map(|(_, count)| *count)
        .expect("the docstring field");
    assert_eq!(docstring_matches, 379);
}

#[test]
fn a_planted_missing_edge_reads_red() {
    let root = corpus_root();
    let graph = extract_graph(&root, &corpus(&root)).expect("extract the corpus");
    let mut reference = reference();
    reference.edges.push(Edge {
        source: "src/fake.ts".to_string(),
        target: "ghostCall".to_string(),
        kind: "CALLS".to_string(),
    });
    let comparison = compare(&reference, &graph);
    assert!(!comparison.exact());
    assert_eq!(comparison.reference_edges, 1310);
    assert_eq!(comparison.common_edges, 1309);
    assert_eq!(comparison.missing_edges.len(), 1);
}

fn review_scratch(label: &str) -> PathBuf {
    let dir = repository_root()
        .join(".contexture/tmp/graph-phase-1/review-tests")
        .join(format!("{label}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("create the review scratch folder");
    dir
}

fn write_jsonl(path: &Path, rows: Vec<String>) {
    std::fs::write(path, rows.join("\n") + "\n").expect("write the jsonl");
}

fn sum_symbol(signature: &str) -> Symbol {
    Symbol {
        id: "sym:src/over.ts:sum".to_string(),
        name: "sum".to_string(),
        qname: "sum".to_string(),
        kind: "function".to_string(),
        file: "src/over.ts".to_string(),
        line_start: 2,
        line_end: 4,
        signature: Some(signature.to_string()),
        docstring: None,
    }
}

fn twice_symbol() -> Symbol {
    Symbol {
        id: "sym:src/over.ts:twice".to_string(),
        name: "twice".to_string(),
        qname: "twice".to_string(),
        kind: "function".to_string(),
        file: "src/over.ts".to_string(),
        line_start: 8,
        line_end: 10,
        signature: Some("(v: any) => any".to_string()),
        docstring: None,
    }
}

fn over_edges() -> Vec<Edge> {
    vec![
        Edge {
            source: "src/over.ts".to_string(),
            target: "sym:src/over.ts:sum".to_string(),
            kind: "DEFINES".to_string(),
        },
        Edge {
            source: "sym:src/over.ts:sum".to_string(),
            target: "twice".to_string(),
            kind: "CALLS".to_string(),
        },
        Edge {
            source: "src/over.ts".to_string(),
            target: "sym:src/over.ts:twice".to_string(),
            kind: "DEFINES".to_string(),
        },
    ]
}

fn reference_from(dir: &Path, symbols: &[Symbol], edges: Vec<Edge>) -> Reference {
    write_jsonl(
        &dir.join("symbols.jsonl"),
        symbols
            .iter()
            .map(|symbol| serde_json::to_string(symbol).expect("serialize a symbol"))
            .collect(),
    );
    write_jsonl(
        &dir.join("edges.jsonl"),
        edges
            .iter()
            .map(|edge| serde_json::to_string(edge).expect("serialize an edge"))
            .collect(),
    );
    graph::load_reference(&dir.join("symbols.jsonl"), &dir.join("edges.jsonl"))
        .expect("the reference jsonl")
}

/// A TypeScript overload emits several symbol rows under one id (the current
/// extractor does), so the comparator must compare occurrences, not a map key.
#[test]
fn repeated_ids_compare_by_occurrence_and_read_exact() {
    let dir = review_scratch("duplicates-exact");
    let symbols = vec![
        sum_symbol("(a: string) => string"),
        sum_symbol("(a: number) => number"),
        twice_symbol(),
    ];
    let reference = reference_from(&dir, &symbols, over_edges());
    let candidate = Graph::new(vec!["src/over.ts".to_string()], symbols, over_edges());
    let comparison = compare(&reference, &candidate);
    assert!(
        comparison.exact(),
        "an exact overload graph must read exact:\n{}",
        comparison.summary()
    );
    assert_eq!(comparison.reference_symbols, 3);
    assert_eq!(comparison.exact_symbols, 3);
    assert!(comparison.missing_symbols.is_empty());
    assert!(comparison.extra_symbols.is_empty());
}

#[test]
fn a_repeated_candidate_row_reads_as_an_extra_occurrence() {
    let dir = review_scratch("duplicates-extra");
    let reference = reference_from(
        &dir,
        &[sum_symbol("(a: string) => string"), twice_symbol()],
        over_edges(),
    );
    let mut edges = over_edges();
    edges.push(edges[2].clone());
    let candidate = Graph::new(
        vec!["src/over.ts".to_string()],
        vec![
            sum_symbol("(a: string) => string"),
            sum_symbol("(a: number) => number"),
            twice_symbol(),
        ],
        edges,
    );
    let comparison = compare(&reference, &candidate);
    assert!(!comparison.exact());
    assert_eq!(comparison.extra_symbols.len(), 1);
    assert!(
        comparison.extra_symbols[0].contains("occurrence 2"),
        "the extra row is named by its occurrence: {}",
        comparison.extra_symbols[0]
    );
    assert_eq!(comparison.extra_edges.len(), 1);
    assert_eq!(
        comparison.extra_edges[0],
        (
            "src/over.ts".to_string(),
            "sym:src/over.ts:twice".to_string(),
            "DEFINES".to_string()
        )
    );
}
