//! The exact symbol and edge comparator: every reference symbol key present
//! once, every field equal, every reference edge present once, and no extra.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::model::{Edge, Graph, Symbol};
use crate::store::StoreError;

/// One reference corpus: the TypeScript extractor's symbol and edge JSONL.
#[derive(Debug, Clone, Default)]
pub struct Reference {
    pub symbols: BTreeMap<String, Symbol>,
    pub edges: BTreeSet<(String, String, String)>,
    pub symbol_rows: usize,
    pub edge_rows: usize,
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
    /// Exact means the symbol key sets are equal, every field of every symbol
    /// is equal, and the edge sets are equal with no duplicate rows.
    pub fn exact(&self) -> bool {
        self.reference_symbols == self.candidate_symbols
            && self.exact_symbols == self.reference_symbols
            && self.missing_symbols.is_empty()
            && self.extra_symbols.is_empty()
            && self.reference_edges == self.candidate_edges
            && self.candidate_edge_rows == self.candidate_edges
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
    let symbols: Vec<Symbol> = read_jsonl(symbols_path)?;
    let edges: Vec<Edge> = read_jsonl(edges_path)?;
    let mut by_id = BTreeMap::new();
    for symbol in &symbols {
        by_id.insert(symbol.id.clone(), symbol.clone());
    }
    let edge_set = edges
        .iter()
        .map(|edge| (edge.source.clone(), edge.target.clone(), edge.kind.clone()))
        .collect::<BTreeSet<_>>();
    Ok(Reference {
        symbol_rows: symbols.len(),
        edge_rows: edges.len(),
        symbols: by_id,
        edges: edge_set,
    })
}

/// Compare one candidate graph against the reference, field by field.
pub fn compare(reference: &Reference, candidate: &Graph) -> Comparison {
    let candidate_symbols = candidate.symbols_by_id();
    let candidate_edges = candidate.edge_keys();

    let mut exact_symbols = 0;
    let mut field_matches = FIELDS.iter().map(|field| (*field, 0)).collect::<Vec<_>>();
    for (id, expected) in &reference.symbols {
        let Some(actual) = candidate_symbols.get(id.as_str()) else {
            continue;
        };
        let mut same = true;
        for (index, field) in FIELDS.iter().enumerate() {
            let equal = field_equal(expected, actual, field);
            if equal {
                field_matches[index].1 += 1;
            } else {
                same = false;
            }
        }
        if same {
            exact_symbols += 1;
        }
    }

    let reference_ids = reference.symbols.keys().cloned().collect::<BTreeSet<_>>();
    let candidate_ids = candidate_symbols
        .keys()
        .map(|id| id.to_string())
        .collect::<BTreeSet<_>>();
    let missing_symbols = reference_ids
        .difference(&candidate_ids)
        .cloned()
        .collect::<Vec<_>>();
    let extra_symbols = candidate_ids
        .difference(&reference_ids)
        .cloned()
        .collect::<Vec<_>>();

    let candidate_edge_rows = candidate.edges.len();
    let common_edges = reference.edges.intersection(&candidate_edges).count();
    let missing_edges = reference
        .edges
        .difference(&candidate_edges)
        .cloned()
        .collect::<Vec<_>>();
    let extra_edges = candidate_edges
        .difference(&reference.edges)
        .map(|(source, target, kind)| (source.to_string(), target.to_string(), kind.to_string()))
        .collect::<Vec<_>>();

    Comparison {
        reference_symbols: reference.symbol_rows,
        candidate_symbols: candidate.symbols.len(),
        exact_symbols,
        field_matches,
        missing_symbols,
        extra_symbols,
        reference_edges: reference.edge_rows,
        candidate_edges: candidate_edges.len(),
        candidate_edge_rows,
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
