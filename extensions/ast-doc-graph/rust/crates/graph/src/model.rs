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

/// The derived graph store: one versioned JSON file.
///
/// The docs, rules, and pitfalls lists were added at `graph/1` additively: a
/// store written before them reads back with empty lists, and a store with none
/// omits them, so the code graph's bytes stay the same until a docs side lands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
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
