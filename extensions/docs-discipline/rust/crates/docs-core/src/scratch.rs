//! The verb's scratch folder: one folder of its own inside the per-verb root the engine
//! exports at dispatch (`CTX_SCRATCH_ROOT`), the drawer's `.contexture/tmp` when no root is
//! exported (an undispatched run), and the system temp only when the drawer cannot be
//! written. It is removed when the value is dropped, so no run leaves the corpus staged.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static COUNTER: AtomicU64 = AtomicU64::new(0);

/// One run's scratch folder; dropping it removes the whole tree.
#[derive(Debug)]
pub struct Scratch {
    path: PathBuf,
}

impl Scratch {
    /// Make the folder under the first writable base: `CTX_SCRATCH_ROOT`, then the drawer's
    /// `.contexture/tmp`, then the host's temp folder (the shell's own last resort).
    ///
    /// # Errors
    ///
    /// No base can be made writable, or the folder cannot be created.
    pub fn create(root: &Path) -> io::Result<Self> {
        let mut bases = Vec::new();
        if let Some(base) = std::env::var_os("CTX_SCRATCH_ROOT") {
            bases.push(PathBuf::from(base));
        }
        bases.push(root.join(".contexture").join("tmp"));
        bases.push(std::env::temp_dir());
        let mut last = None;
        for base in bases {
            if fs::create_dir_all(&base).is_err() || !writable(&base) {
                continue;
            }
            match unique_dir(&base) {
                Ok(path) => return Ok(Self { path }),
                Err(e) => last = Some(e),
            }
        }
        Err(last.unwrap_or_else(|| io::Error::other("no writable scratch base")))
    }

    /// The folder itself.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

fn writable(base: &Path) -> bool {
    let probe = base.join(format!(".probe-{}", unique_token()));
    match fs::write(&probe, b"") {
        Ok(()) => {
            let _ = fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

fn unique_token() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{}-{n}-{nanos}", std::process::id())
}

fn unique_dir(base: &Path) -> io::Result<PathBuf> {
    for _ in 0..16 {
        let path = base.join(format!("docs-io.{}", unique_token()));
        match fs::create_dir(&path) {
            Ok(()) => return Ok(path),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "no unique scratch folder name after sixteen tries",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scratch_is_made_under_the_named_root_and_removed_on_drop() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-scratch")
            .join(format!("scratch-test-{}", unique_token()));
        fs::create_dir_all(root.join(".contexture")).expect("root");
        let path = {
            let scratch = Scratch::create(&root).expect("scratch");
            let path = scratch.path().to_path_buf();
            assert!(path.is_dir());
            path
        };
        assert!(!path.exists());
        let _ = fs::remove_dir_all(&root);
    }
}
