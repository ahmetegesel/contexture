//! The AST and documentation graph: model, TypeScript extraction, the derived
//! JSON store, and the exact parity comparator.
//!
//! The crate is its own workspace under the extension so it never touches the
//! base crates' lockfile. The parser is oxc 0.120.0, pinned exactly.

pub mod compare;
pub mod compare_docs;
pub mod delta;
pub mod docs_read;
pub mod extract_docs;
pub mod extract_ts;
pub mod freshness;
pub mod load;
pub mod model;
pub mod parse;
pub mod query;
pub mod search;
pub mod sha256;
pub mod store;
pub mod text;

use std::path::{Path, PathBuf};

pub use compare::{compare, load_reference, read_file_list, Comparison, Reference, FIELDS};
pub use compare_docs::{
    compare_docs, load_docs_reference, DocsComparison, DocsReference, EntityComparison, DOC_FIELDS,
    PITFALL_FIELDS, RULE_FIELDS,
};
pub use delta::{
    candidate_doc_ids_for_file, discover_docs_for_delta, doc_file_candidates, file_kind,
    indexed_docs, newer_files, reconcile, reconcile_files, run_delta, same_folder, stamp_for,
    units_defined_only_by, units_of_file, DeltaError, DeltaOutcome, DeltaRequest, Reconcile,
};
pub use docs_read::{
    discover_docs_module, docs_module_candidates, walk_corpus, DocHash, DocsReadError, DocsReader,
};
pub use extract_docs::{
    extract_docs, extract_evidence_symbols, parse_array, parse_doc, slugify, unquote, DocsError,
    DocsExtraction, ParseResult,
};
pub use extract_ts::{extract_file, extract_files, relative_path, ExtractedFile};
pub use freshness::{check_and_sync, guess_root, JitOutcome, JitRequest};
pub use load::{
    build_graph, derive_edges, discover_sources, file_matches_globs, glob_match, graph_meta,
    last_by_id, load, load_docs, plan_mode, project_relative, resolve_drawer, sources_of,
    stamp_indexed_files, DocsMode, DocsPlan, LoadError, LoadRequest, LoadedDocs, LoadedGraph,
};
pub use model::{Doc, DocPitfall, DocRule, Edge, Graph, GraphMeta, IndexedFile, Symbol, FORMAT};
pub use parse::{with_program, ParseError};
pub use query::{
    callees, callers, find_symbol, find_symbol_any, pitfalls, rules, symbol, Call, PitfallsAnswer,
    RulesAnswer, Stats, SymbolAnswer, TraversalAnswer, DEFAULT_DEPTH,
};
pub use search::{format_score, round3, search, SearchAnswer, SearchDocHit, SearchSymbolHit};
pub use sha256::{sha256, sha256_hex};
pub use store::{default_path, read, write, StoreError};

/// Extract a list of absolute source paths into a graph rooted at `root`.
pub fn extract_graph(root: &Path, files: &[PathBuf]) -> Result<Graph, ParseError> {
    let extracted = extract_files(files, root)?;
    let sources = files
        .iter()
        .map(|file| relative_path(root, file))
        .collect::<Vec<_>>();
    Ok(Graph::new(sources, extracted.symbols, extracted.edges))
}
