//! The AST and documentation graph model.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// The store format written by this crate. It changes when the shape changes
/// incompatibly; added optional fields keep the number.
pub const FORMAT: &str = "graph/1";

/// One code symbol, mirroring the TypeScript extractor's record exactly.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Symbol {
    pub id: String,
    pub name: String,
    pub qname: String,
    pub kind: String,
    pub file: String,
    pub line_start: u32,
    pub line_end: u32,
    pub signature: Option<String>,
    pub docstring: Option<String>,
}

/// One graph edge. CALLS targets are raw textual targets; DEFINES targets are
/// symbol ids, exactly as the TypeScript extractor emits them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Edge {
    pub source: String,
    pub target: String,
    pub kind: String,
}

/// One documentation unit, mirroring the docs extractor's record exactly. The
/// `file` is the doc's path relative to the project root, which under the read
/// mode is its logical address `docs/<repo>/<slug>.md`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Doc {
    pub id: String,
    pub repo: String,
    pub kind: String,
    pub summary: String,
    pub sources: Vec<String>,
    pub keywords: Vec<String>,
    pub file: String,
}

/// One contract rule of a doc, with its evidence symbols already extracted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocRule {
    pub id: String,
    pub doc_id: String,
    pub statement: String,
    pub evidence_symbols: Vec<String>,
    pub evidence_raw: Option<String>,
    pub detail: Option<String>,
    pub anti: Option<String>,
    pub good: Option<String>,
}

/// One pitfall of a doc, with its evidence symbols already extracted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocPitfall {
    pub id: String,
    pub doc_id: String,
    pub severity: String,
    /// The pitfall's class (bug, tech-debt, gotcha, drift-risk); the JSON field
    /// is named `type` to mirror the docs extractor's record.
    #[serde(rename = "type")]
    pub pitfall_type: String,
    pub statement: String,
    pub trigger: Option<String>,
    pub evidence_symbols: Vec<String>,
    pub evidence_raw: Option<String>,
    pub detail: Option<String>,
}

/// One indexed file, keyed in the store by its repository-relative path or its
/// logical docs address. `mtime` is seconds since the Unix epoch, zero when the
/// docs read verb supplied the content hash; `mode` is `read` when the hash came
/// from the read verb and `walk` when it was read from disk.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IndexedFile {
    pub mtime: f64,
    pub hash: String,
    pub mode: String,
}

/// The graph's recorded roots and docs mode: one row, the last full load's
/// absolute repository and source scan roots, its docs walk folder relative to
/// the repository root, and how its docs side was read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GraphMeta {
    pub repo_root: String,
    pub src_root: String,
    pub docs_root: String,
    pub docs_mode: String,
}

/// The derived graph store: one versioned JSON file.
///
/// The docs, rules, and pitfalls lists were added at `graph/1` additively: a
/// store written before them reads back with empty lists, and a store with none
/// omits them, so the code graph's bytes stay the same until a docs side lands.
/// `graph_meta` and `indexed_files` join them the same way: absent from a store
/// written before them, omitted when a graph carries none.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Graph {
    pub format: String,
    pub sources: Vec<String>,
    pub symbols: Vec<Symbol>,
    pub edges: Vec<Edge>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub docs: Vec<Doc>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<DocRule>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pitfalls: Vec<DocPitfall>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub graph_meta: Option<GraphMeta>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub indexed_files: BTreeMap<String, IndexedFile>,
}

impl Graph {
    pub fn new(sources: Vec<String>, symbols: Vec<Symbol>, edges: Vec<Edge>) -> Self {
        Self {
            format: FORMAT.to_string(),
            sources,
            symbols,
            edges,
            docs: Vec::new(),
            rules: Vec::new(),
            pitfalls: Vec::new(),
            graph_meta: None,
            indexed_files: BTreeMap::new(),
        }
    }

    /// Attach the docs side extracted from a docs corpus.
    pub fn with_docs(
        mut self,
        docs: Vec<Doc>,
        rules: Vec<DocRule>,
        pitfalls: Vec<DocPitfall>,
    ) -> Self {
        self.docs = docs;
        self.rules = rules;
        self.pitfalls = pitfalls;
        self
    }

    /// Record the roots and docs mode of the full load that wrote the store.
    pub fn with_meta(mut self, meta: GraphMeta) -> Self {
        self.graph_meta = Some(meta);
        self
    }

    /// Record the files the load indexed, keyed by their logical paths.
    pub fn with_indexed_files(mut self, indexed_files: BTreeMap<String, IndexedFile>) -> Self {
        self.indexed_files = indexed_files;
        self
    }

    /// Symbol rows keyed by id, for lookup and comparison.
    pub fn symbols_by_id(&self) -> BTreeMap<&str, &Symbol> {
        self.symbols.iter().map(|s| (s.id.as_str(), s)).collect()
    }

    /// Edge keys as a set, for comparison.
    pub fn edge_keys(&self) -> std::collections::BTreeSet<(String, String, String)> {
        self.edges
            .iter()
            .map(|e| (e.source.clone(), e.target.clone(), e.kind.clone()))
            .collect()
    }
}
