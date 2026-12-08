//! The derived JSON graph store: one versioned file, written atomically.
//!
//! The default location is `.contexture/cache/ast-doc-graph/graph.json` under
//! the repository root; `--db` and `GRAPH_DB` override it. The store is derived
//! from the sources and is always rebuildable.
//!
//! A write goes to a sibling temporary file, is synced, and is moved into place
//! with the platform's replace: a rename on Unix, `MoveFileExW` with
//! `MOVEFILE_REPLACE_EXISTING` on Windows. A failed write leaves the previous
//! store intact and a reader never sees a partial file. The parent folder is
//! synced after the replace on Unix, so a completed write survives a crash; the
//! store is derived, so even a lost rename costs only a rebuild.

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

/// Write the store to `path`: a sibling temporary file, synced, then moved into
/// place. A failed write leaves the previous store intact.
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
    sweep_stale_temps(path);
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
    if let Err(error) = replace(&temporary, path) {
        let _ = fs::remove_file(&temporary);
        return Err(StoreError::Io {
            path: path.to_path_buf(),
            error,
        });
    }
    if let Some(parent) = path.parent() {
        sync_folder(parent);
    }
    Ok(())
}

/// A killed write leaves its sibling temporary behind; the next write removes
/// the ones older than an hour, so a crash leaves one stray file at most and
/// never a permanent one. A concurrent writer's fresh temp is never touched.
const STALE_TEMP_AGE: std::time::Duration = std::time::Duration::from_secs(3600);

fn sweep_stale_temps(path: &Path) {
    let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
        return;
    };
    let prefix = format!("{}.tmp.", name.to_string_lossy());
    let Ok(entries) = fs::read_dir(parent) else {
        return;
    };
    for entry in entries.flatten() {
        if !entry.file_name().to_string_lossy().starts_with(&prefix) {
            continue;
        }
        let Ok(modified) = entry.metadata().and_then(|metadata| metadata.modified()) else {
            continue;
        };
        if modified
            .elapsed()
            .map(|age| age >= STALE_TEMP_AGE)
            .unwrap_or(false)
        {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// The platform's replacing move: a rename on Unix; on Windows a rename refuses
/// an existing destination, so `MoveFileExW` replaces it. Written as one target
/// gated call rather than a dependency, since this is the crate's only native
/// call.
#[cfg(not(windows))]
fn replace(from: &Path, to: &Path) -> io::Result<()> {
    fs::rename(from, to)
}

#[cfg(windows)]
fn replace(from: &Path, to: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt;

    #[link(name = "kernel32")]
    extern "system" {
        fn MoveFileExW(existing: *const u16, new: *const u16, flags: u32) -> i32;
    }
    const MOVEFILE_REPLACE_EXISTING: u32 = 0x1;
    const MOVEFILE_WRITE_THROUGH: u32 = 0x8;

    let wide = |path: &Path| {
        path.as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect::<Vec<u16>>()
    };
    let existing = wide(from);
    let destination = wide(to);
    // SAFETY: both buffers are NUL terminated and outlive the call, and the
    // call copies no memory back into the caller.
    let moved = unsafe {
        MoveFileExW(
            existing.as_ptr(),
            destination.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    };
    if moved == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

/// Make the replacing move durable where the platform can sync a folder; a
/// Windows folder handle cannot be opened for sync, and the write-through move
/// already covers that target.
#[cfg(unix)]
fn sync_folder(folder: &Path) {
    if let Ok(handle) = fs::File::open(folder) {
        let _ = handle.sync_all();
    }
}

#[cfg(not(unix))]
fn sync_folder(_folder: &Path) {}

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
