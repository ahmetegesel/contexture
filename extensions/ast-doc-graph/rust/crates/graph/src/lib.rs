//! The AST and documentation graph: model, TypeScript extraction, the derived
//! JSON store, and the exact parity comparator.
//!
//! The crate is its own workspace under the extension so it never touches the
//! base crates' lockfile. The parser is oxc 0.120.0, pinned exactly.

pub mod compare;
pub mod extract_ts;
pub mod model;
pub mod parse;
pub mod store;

use std::path::{Path, PathBuf};

pub use compare::{compare, load_reference, read_file_list, Comparison, Reference, FIELDS};
pub use extract_ts::{extract_file, extract_files, relative_path, ExtractedFile};
pub use model::{Edge, Graph, Symbol, FORMAT};
pub use parse::{with_program, ParseError};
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
