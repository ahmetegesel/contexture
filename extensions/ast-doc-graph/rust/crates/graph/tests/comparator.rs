//! The phase 0 parity gate: the Rust extractor against the TypeScript
//! extractor's reference JSONL over the 61-file corpus, every field exact.
//!
//! The test reads the repository checkout it lives in, so it runs from the
//! port's worktree. The reference is the current extractor's output, not a
//! hand-written golden.

use std::path::{Path, PathBuf};

use graph::{compare, extract_graph, read_file_list, Reference};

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
    let root = repository_root();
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
    let root = repository_root();
    let graph = extract_graph(&root, &corpus(&root)).expect("extract the corpus");
    let mut reference = reference();
    let id = reference
        .symbols
        .keys()
        .find(|id| reference.symbols[*id].docstring.is_some())
        .expect("a symbol with a docstring")
        .clone();
    reference
        .symbols
        .get_mut(&id)
        .expect("the symbol")
        .docstring = Some("planted".to_string());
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
    let root = repository_root();
    let graph = extract_graph(&root, &corpus(&root)).expect("extract the corpus");
    let mut reference = reference();
    reference.edges.insert((
        "src/fake.ts".to_string(),
        "ghostCall".to_string(),
        "CALLS".to_string(),
    ));
    reference.edge_rows += 1;
    let comparison = compare(&reference, &graph);
    assert!(!comparison.exact());
    assert_eq!(comparison.reference_edges, 1310);
    assert_eq!(comparison.common_edges, 1309);
    assert_eq!(comparison.missing_edges.len(), 1);
}
