//! The corpus as the verbs read it: the whole corpus from one `scan`, its keys from one `list`,
//! one doc from one `get`, and the doc fingerprints the read verb's hash form prints. The
//! doorway (`wire`) is the only module that starts `ctx _data`; this module owns the shapes the
//! verbs share, including the key check the staging writes behind.

use std::fs;
use std::path::{Path, PathBuf};

use crate::model::key_valid;
use crate::scratch::Scratch;
use crate::wire::{self, Doorway, Refusal};

/// One stored doc: its key and its bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// The stored key, `<repo>/<slug>`.
    pub key: Vec<u8>,
    /// The stored bytes.
    pub bytes: Vec<u8>,
}

/// Why a corpus read stopped short.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadError {
    /// The doorway or driver refused: its exit code and line.
    Refusal(Refusal),
    /// The answer did not carry the shape it promised, or a value would not decode.
    Read,
    /// A key cannot be a doc address, so the corpus cannot be staged.
    Stage,
}

impl From<Refusal> for LoadError {
    fn from(refusal: Refusal) -> Self {
        Self::Refusal(refusal)
    }
}

/// Every doc in the store's order through one `scan`.
///
/// # Errors
///
/// The doorway's refusal, an answer this client cannot read, or a key that is not
/// `<repo>/<slug>` with valid segments.
pub fn scan(doorway: &Doorway) -> Result<Vec<Item>, LoadError> {
    let answer = doorway.call(&[b"scan"], b"")?;
    let items = wire::scan_items(&answer).map_err(|_| LoadError::Read)?;
    let mut out = Vec::with_capacity(items.len());
    for item in items {
        if split_key(&item.key).is_none() {
            return Err(LoadError::Stage);
        }
        let bytes = wire::b64_decode(&item.value_b64).map_err(|_| LoadError::Read)?;
        out.push(Item {
            key: item.key,
            bytes,
        });
    }
    Ok(out)
}

/// Every key in the store's order through one `list`.
///
/// # Errors
///
/// The doorway's or driver's refusal, or an answer with no keys array.
pub fn list(doorway: &Doorway) -> Result<Vec<Vec<u8>>, LoadError> {
    let answer = doorway.call(&[b"list"], b"")?;
    wire::list_keys(&answer).map_err(|_| LoadError::Read)
}

/// One doc's stored bytes; `None` when the store answers absent, which the shell read as a
/// missing doc (any semantic miss, exit 1).
///
/// # Errors
///
/// The doorway's or driver's refusal other than absence.
pub fn get(doorway: &Doorway, key: &[u8]) -> Result<Option<Vec<u8>>, Refusal> {
    match doorway.call(&[b"get", key], b"") {
        Ok(bytes) => Ok(Some(bytes)),
        Err(refusal) if refusal.rc == 1 => Ok(None),
        Err(refusal) => Err(refusal),
    }
}

/// One key and its stored-bytes fingerprint, as the hash form prints them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stamped {
    /// The stored key.
    pub key: Vec<u8>,
    /// The core sha256 of the stored bytes, in hex.
    pub fingerprint: Vec<u8>,
}

/// The keys' fingerprints in answer order, absent keys left out (the read verb's hash form).
///
/// # Errors
///
/// The doorway's or driver's refusal, or an answer line this client cannot read.
pub fn fingerprints(doorway: &Doorway, keys: &[Vec<u8>]) -> Result<Vec<Stamped>, LoadError> {
    if keys.is_empty() {
        return Ok(Vec::new());
    }
    let mut args: Vec<&[u8]> = Vec::with_capacity(keys.len() + 1);
    args.push(b"get");
    for key in keys {
        args.push(key);
    }
    args.push(b"--fingerprint");
    let answer = doorway.call(&args, b"")?;
    let mut out = Vec::with_capacity(keys.len());
    for line in answer.split(|&b| b == b'\n') {
        if line.is_empty() {
            continue;
        }
        let Some((key, fingerprint)) = wire::fingerprint(line) else {
            return Err(LoadError::Read);
        };
        if fingerprint != b"absent" {
            out.push(Stamped { key, fingerprint });
        }
    }
    Ok(out)
}

/// Split a stored key into its repo and slug, or `None` when it is not one doc address.
#[must_use]
pub fn split_key(key: &[u8]) -> Option<(&[u8], &[u8])> {
    let at = key.iter().position(|&b| b == b'/')?;
    let (repo, slug) = (&key[..at], &key[at + 1..]);
    if repo.is_empty() || slug.is_empty() || slug.contains(&b'/') {
        return None;
    }
    if !key_valid(repo) || !key_valid(slug) {
        return None;
    }
    Some((repo, slug))
}

/// Whether a key belongs to a repo.
#[must_use]
pub fn in_repo(key: &[u8], repo: &[u8]) -> bool {
    key.len() > repo.len() && key.starts_with(repo) && key[repo.len()] == b'/'
}

/// Stage the named docs as `docs/<key>.md` under a fresh corpus root in the verb's scratch,
/// the relative addresses the audit and the shell engines read.
///
/// # Errors
///
/// A folder or file cannot be made or written.
pub fn stage(scratch: &Scratch, items: &[Item], selected: &[Vec<u8>]) -> std::io::Result<PathBuf> {
    let root = scratch.path().join("corpus");
    fs::create_dir_all(root.join("docs"))?;
    for key in selected {
        let Some((repo, slug)) = split_key(key) else {
            return Err(std::io::Error::other("a staged key is not a doc address"));
        };
        let dir = root
            .join("docs")
            .join(String::from_utf8_lossy(repo).as_ref());
        fs::create_dir_all(&dir)?;
        let item = items
            .iter()
            .find(|item| item.key == *key)
            .ok_or_else(|| std::io::Error::other("a selected key is not in the corpus"))?;
        fs::write(
            dir.join(format!("{}.md", String::from_utf8_lossy(slug))),
            &item.bytes,
        )?;
    }
    Ok(root)
}

/// The relative logical address of a key: `docs/<repo>/<slug>.md`.
#[must_use]
pub fn address(key: &[u8]) -> String {
    format!("docs/{}.md", String::from_utf8_lossy(key))
}

/// One doc's lines, opened as awk reads them.
#[must_use]
pub fn lines(bytes: &[u8]) -> Vec<Vec<u8>> {
    crate::model::Doc::open(bytes).lines
}

/// The path a staged doc's address names under a corpus root.
#[must_use]
pub fn staged_path(root: &Path, key: &[u8]) -> PathBuf {
    root.join(address(key))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_splits_only_as_one_repo_and_one_slug() {
        assert_eq!(
            split_key(b"demo/orders"),
            Some((&b"demo"[..], &b"orders"[..]))
        );
        assert_eq!(split_key(b"demo"), None);
        assert_eq!(split_key(b"demo/a/b"), None);
        assert_eq!(split_key(b"/a"), None);
        assert_eq!(split_key(b"a/"), None);
        assert_eq!(split_key(b"a b/c"), None);
        assert!(in_repo(b"demo/orders", b"demo"));
        assert!(!in_repo(b"demo/orders", b"dem"));
        assert!(!in_repo(b"demon/orders", b"demo"));
    }

    #[test]
    fn an_address_is_the_logical_form_of_the_key() {
        assert_eq!(address(b"demo/orders"), "docs/demo/orders.md");
        assert_eq!(
            staged_path(Path::new("/w"), b"demo/orders"),
            PathBuf::from("/w/docs/demo/orders.md")
        );
    }
}
