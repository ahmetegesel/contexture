//! The derived JSON graph store: one versioned file, written atomically.
//!
//! The default location is `.contexture/cache/ast-doc-graph/graph.json` under
//! the repository root; `--db` and `GRAPH_DB` override it. The store is derived
//! from the sources and is always rebuildable.
//!
//! A write goes to a sibling temporary file, is synced, and is renamed into
//! place: where a rename replaces, a failed write leaves the previous store
//! intact and a reader never sees a partial file. On Windows a rename over an
//! existing file is refused, so that one case falls back to removing the old
//! file and renaming the temporary one; the fallback has a window with no store
//! and a failed second rename leaves none, which only costs a rebuild. Phase 6
//! replaces the fallback with the platform's atomic replace.

use std::fmt;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use crate::model::{Graph, FORMAT};

/// The default store path under a repository root.
pub fn default_path(root: &Path) -> PathBuf {
    root.join(".contexture/cache/ast-doc-graph/graph.json")
}

/// A store read or write refusal.
#[derive(Debug)]
pub enum StoreError {
    Io {
        path: PathBuf,
        error: io::Error,
    },
    Json {
        path: PathBuf,
        error: serde_json::Error,
    },
    Format {
        path: PathBuf,
        found: String,
    },
}

impl fmt::Display for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StoreError::Io { path, error } => write!(f, "{}: {error}", path.display()),
            StoreError::Json { path, error } => write!(f, "{}: {error}", path.display()),
            StoreError::Format { path, found } => write!(
                f,
                "{}: unsupported store format '{found}', expected '{FORMAT}'",
                path.display()
            ),
        }
    }
}

impl std::error::Error for StoreError {}

/// Write the store to `path`: a sibling temporary file, synced, then renamed
/// into place. Where a rename replaces, a failed write leaves the previous
/// store intact. On Windows a rename over an existing file is refused by the
/// platform, so that one case falls back to a remove and a rename with a window
/// and no restore; the store is derived, so the cost is a rebuild. Phase 6
/// replaces the fallback with the platform's atomic replace.
pub fn write(graph: &Graph, path: &Path) -> Result<(), StoreError> {
    if graph.format != FORMAT {
        return Err(StoreError::Format {
            path: path.to_path_buf(),
            found: graph.format.clone(),
        });
    }
    let io_error = |error| StoreError::Io {
        path: path.to_path_buf(),
        error,
    };
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(io_error)?;
    }
    let bytes = serde_json::to_vec(graph).map_err(|error| StoreError::Json {
        path: path.to_path_buf(),
        error,
    })?;
    let temporary = path.with_extension(format!("tmp.{}", std::process::id()));
    {
        let mut file = fs::File::create(&temporary).map_err(|error| StoreError::Io {
            path: temporary.clone(),
            error,
        })?;
        file.write_all(&bytes).map_err(|error| StoreError::Io {
            path: temporary.clone(),
            error,
        })?;
        file.write_all(b"\n").map_err(|error| StoreError::Io {
            path: temporary.clone(),
            error,
        })?;
        file.sync_all().map_err(|error| StoreError::Io {
            path: temporary.clone(),
            error,
        })?;
    }
    if let Err(error) = fs::rename(&temporary, path) {
        let replaced = fs::remove_file(path).is_ok() && fs::rename(&temporary, path).is_ok();
        if !replaced {
            let _ = fs::remove_file(&temporary);
            return Err(StoreError::Io {
                path: path.to_path_buf(),
                error,
            });
        }
    }
    Ok(())
}

/// The one field read before the shape is trusted: the format policy lets a
/// shape break keep the fields it still shares, so the number must refuse the
/// store before serde reports a field the newer shape no longer carries.
#[derive(serde::Deserialize)]
struct FormatProbe {
    format: String,
}

/// Read and check one store file whole.
pub fn read(path: &Path) -> Result<Graph, StoreError> {
    let bytes = fs::read(path).map_err(|error| StoreError::Io {
        path: path.to_path_buf(),
        error,
    })?;
    let probe: FormatProbe = serde_json::from_slice(&bytes).map_err(|error| StoreError::Json {
        path: path.to_path_buf(),
        error,
    })?;
    if probe.format != FORMAT {
        return Err(StoreError::Format {
            path: path.to_path_buf(),
            found: probe.format,
        });
    }
    let graph: Graph = serde_json::from_slice(&bytes).map_err(|error| StoreError::Json {
        path: path.to_path_buf(),
        error,
    })?;
    Ok(graph)
}
