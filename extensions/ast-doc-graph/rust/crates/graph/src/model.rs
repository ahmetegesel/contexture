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

/// The derived graph store: one versioned JSON file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Graph {
    pub format: String,
    pub sources: Vec<String>,
    pub symbols: Vec<Symbol>,
    pub edges: Vec<Edge>,
}

impl Graph {
    pub fn new(sources: Vec<String>, symbols: Vec<Symbol>, edges: Vec<Edge>) -> Self {
        Self {
            format: FORMAT.to_string(),
            sources,
            symbols,
            edges,
        }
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
