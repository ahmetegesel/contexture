//! The exact symbol and edge comparator: every reference row has a candidate
//! row at the same occurrence of its key, every field is equal, and no row is
//! left over on either side. A repeated key (a TypeScript overload emits several
//! symbol rows under one id) compares by occurrence, never by a collapsed map.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::model::{Edge, Graph, Symbol};
use crate::store::StoreError;

/// One reference corpus: the TypeScript extractor's symbol and edge rows.
#[derive(Debug, Clone, Default)]
pub struct Reference {
    pub symbols: Vec<Symbol>,
    pub edges: Vec<Edge>,
}

impl Reference {
    /// The number of symbol rows, repeated keys included.
    pub fn symbol_rows(&self) -> usize {
        self.symbols.len()
    }

    /// The number of edge rows, repeated keys included.
    pub fn edge_rows(&self) -> usize {
        self.edges.len()
    }
}

/// The field order the comparator reports.
pub const FIELDS: [&str; 8] = [
    "name",
    "qname",
    "kind",
    "file",
    "line_start",
    "line_end",
    "signature",
    "docstring",
];

/// The comparison of one candidate graph against the reference.
#[derive(Debug, Clone)]
pub struct Comparison {
    pub reference_symbols: usize,
    pub candidate_symbols: usize,
    pub exact_symbols: usize,
    pub field_matches: Vec<(&'static str, usize)>,
    pub missing_symbols: Vec<String>,
    pub extra_symbols: Vec<String>,
    pub reference_edges: usize,
    pub candidate_edges: usize,
    pub candidate_edge_rows: usize,
    pub common_edges: usize,
    pub missing_edges: Vec<(String, String, String)>,
    pub extra_edges: Vec<(String, String, String)>,
}

impl Comparison {
    /// Exact means the symbol rows pair up occurrence by occurrence with every
    /// field equal, the edge rows pair up key by key with equal counts, and no
    /// row is left over on either side.
    pub fn exact(&self) -> bool {
        self.reference_symbols == self.candidate_symbols
            && self.exact_symbols == self.reference_symbols
            && self.missing_symbols.is_empty()
            && self.extra_symbols.is_empty()
            && self.reference_edges == self.candidate_edges
            && self.missing_edges.is_empty()
            && self.extra_edges.is_empty()
    }

    pub fn summary(&self) -> String {
        let fields = self
            .field_matches
            .iter()
            .map(|(field, count)| format!("{field}={count}"))
            .collect::<Vec<_>>()
            .join(" ");
        let mut out = String::new();
        out.push_str(&format!(
            "SYMBOLS: reference={} candidate={} exact={}\n",
            self.reference_symbols, self.candidate_symbols, self.exact_symbols
        ));
        out.push_str(&format!("FIELDS: {fields}\n"));
        out.push_str(&format!(
            "EDGES: reference={} candidate={} rows={} common={}\n",
            self.reference_edges, self.candidate_edges, self.candidate_edge_rows, self.common_edges
        ));
        out.push_str(&format!(
            "RESULT: {}\n",
            if self.exact() { "EXACT" } else { "DIFFERENT" }
        ));
        for id in self.missing_symbols.iter().take(10) {
            out.push_str(&format!("MISSING SYMBOL: {id}\n"));
        }
        for id in self.extra_symbols.iter().take(10) {
            out.push_str(&format!("EXTRA SYMBOL: {id}\n"));
        }
        for (source, target, kind) in self.missing_edges.iter().take(10) {
            out.push_str(&format!("MISSING EDGE: {source} -> {target} [{kind}]\n"));
        }
        for (source, target, kind) in self.extra_edges.iter().take(10) {
            out.push_str(&format!("EXTRA EDGE: {source} -> {target} [{kind}]\n"));
        }
        out
    }
}

/// Read a JSONL list of symbols or edges, one object per line.
fn read_jsonl<T: serde::de::DeserializeOwned>(path: &Path) -> Result<Vec<T>, StoreError> {
    let text = fs::read_to_string(path).map_err(|error| StoreError::Io {
        path: path.to_path_buf(),
        error,
    })?;
    let mut rows = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let row = serde_json::from_str(line).map_err(|error| StoreError::Json {
            path: PathBuf::from(path),
            error,
        })?;
        rows.push(row);
    }
    Ok(rows)
}

/// Load the reference symbols and edges from their JSONL files.
pub fn load_reference(symbols_path: &Path, edges_path: &Path) -> Result<Reference, StoreError> {
    Ok(Reference {
        symbols: read_jsonl(symbols_path)?,
        edges: read_jsonl(edges_path)?,
    })
}

fn group_symbols(symbols: &[Symbol]) -> BTreeMap<String, Vec<usize>> {
    let mut groups: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (index, symbol) in symbols.iter().enumerate() {
        groups.entry(symbol.id.clone()).or_default().push(index);
    }
    groups
}

fn group_edges(edges: &[Edge]) -> BTreeMap<(String, String, String), usize> {
    let mut groups: BTreeMap<(String, String, String), usize> = BTreeMap::new();
    for edge in edges {
        *groups
            .entry((edge.source.clone(), edge.target.clone(), edge.kind.clone()))
            .or_insert(0) += 1;
    }
    groups
}

fn occurrence_label(id: &str, occurrence: usize, total: usize) -> String {
    format!("{id} (occurrence {occurrence} of {total})")
}

/// Compare one candidate graph against the reference, row by row.
pub fn compare(reference: &Reference, candidate: &Graph) -> Comparison {
    let reference_groups = group_symbols(&reference.symbols);
    let candidate_groups = group_symbols(&candidate.symbols);

    let mut exact_symbols = 0;
    let mut field_matches = FIELDS.iter().map(|field| (*field, 0)).collect::<Vec<_>>();
    let mut missing_symbols = Vec::new();
    let mut extra_symbols = Vec::new();

    for (id, reference_indices) in &reference_groups {
        let candidate_indices = candidate_groups.get(id);
        for (occurrence, reference_index) in reference_indices.iter().enumerate() {
            let expected = &reference.symbols[*reference_index];
            let Some(candidate_index) =
                candidate_indices.and_then(|indices| indices.get(occurrence))
            else {
                missing_symbols.push(occurrence_label(
                    id,
                    occurrence + 1,
                    reference_indices.len(),
                ));
                continue;
            };
            let actual = &candidate.symbols[*candidate_index];
            let mut same = true;
            for (index, field) in FIELDS.iter().enumerate() {
                if field_equal(expected, actual, field) {
                    field_matches[index].1 += 1;
                } else {
                    same = false;
                }
            }
            if same {
                exact_symbols += 1;
            }
        }
    }

    for (id, candidate_indices) in &candidate_groups {
        let reference_count = reference_groups.get(id).map_or(0, Vec::len);
        for occurrence in reference_count..candidate_indices.len() {
            extra_symbols.push(occurrence_label(
                id,
                occurrence + 1,
                candidate_indices.len(),
            ));
        }
    }

    let reference_edge_counts = group_edges(&reference.edges);
    let candidate_edge_counts = group_edges(&candidate.edges);
    let mut common_edges = 0;
    let mut missing_edges = Vec::new();
    let mut extra_edges = Vec::new();
    for (key, count) in &reference_edge_counts {
        let have = candidate_edge_counts.get(key).copied().unwrap_or(0);
        common_edges += (*count).min(have);
        for _ in have..*count {
            missing_edges.push(key.clone());
        }
    }
    for (key, count) in &candidate_edge_counts {
        let want = reference_edge_counts.get(key).copied().unwrap_or(0);
        for _ in want..*count {
            extra_edges.push(key.clone());
        }
    }

    Comparison {
        reference_symbols: reference.symbol_rows(),
        candidate_symbols: candidate.symbols.len(),
        exact_symbols,
        field_matches,
        missing_symbols,
        extra_symbols,
        reference_edges: reference.edge_rows(),
        candidate_edges: candidate.edges.len(),
        candidate_edge_rows: candidate.edges.len(),
        common_edges,
        missing_edges,
        extra_edges,
    }
}

fn field_equal(expected: &Symbol, actual: &Symbol, field: &str) -> bool {
    match field {
        "name" => expected.name == actual.name,
        "qname" => expected.qname == actual.qname,
        "kind" => expected.kind == actual.kind,
        "file" => expected.file == actual.file,
        "line_start" => expected.line_start == actual.line_start,
        "line_end" => expected.line_end == actual.line_end,
        "signature" => expected.signature == actual.signature,
        "docstring" => expected.docstring == actual.docstring,
        _ => false,
    }
}

/// Load a file list: one repository-relative path per line, `#` comments and
/// blank lines skipped.
pub fn read_file_list(path: &Path) -> Result<Vec<String>, StoreError> {
    let text = fs::read_to_string(path).map_err(|error| StoreError::Io {
        path: path.to_path_buf(),
        error,
    })?;
    Ok(text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(str::to_string)
        .collect())
}
