//! The zero-daemon just-in-time freshness check in front of every query: scan
//! the recorded roots for files newer than the store, compare the docs module's
//! hash list with `indexed_files`, and either run an inline delta for one or two
//! dirty files or print the advisory for three or more.
//!
//! The parity oracle was the shell `graph-query`'s `check_and_sync_freshness`: the same
//! bands, the same notices, the same guessed root for a store that records none,
//! and the same rule that a failed inline delta answers from the store as it
//! stands.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::SystemTime;

use crate::delta::{self, DeltaRequest};
use crate::docs_read::DocsReader;
use crate::model::Graph;
use crate::store;

/// The freshness check's request: the graph just read, its store path, the
/// working folder, the runtime to reach the docs module, the drawer under ctx
/// dispatch, and the `--no-sync` flag.
pub struct JitRequest<'a> {
    pub graph: &'a Graph,
    pub db: &'a Path,
    pub cwd: &'a Path,
    pub ctx: &'a Path,
    pub ctx_root: Option<&'a Path>,
    pub module: Option<&'a str>,
    pub no_sync: bool,
}

/// The freshness check's answer: the store's graph after an inline delta and the
/// stderr notices in the shell's order.
#[derive(Debug, Default)]
pub struct JitOutcome {
    pub graph: Option<Graph>,
    pub notices: Vec<String>,
}

impl JitOutcome {
    /// The graph the query answers from: the updated one when a delta ran, else
    /// the one the caller read.
    pub fn answer<'a>(&'a self, original: &'a Graph) -> &'a Graph {
        self.graph.as_ref().unwrap_or(original)
    }
}

/// Run the freshness check. A clean graph returns no notices. One or two dirty
/// files run the delta in process and write the store; a failure prints one
/// notice and leaves the store as it was. Three or more print the advisory and
/// sync nothing.
pub fn check_and_sync(request: &JitRequest<'_>) -> JitOutcome {
    let mut outcome = JitOutcome::default();
    if request.no_sync {
        return outcome;
    }
    let (repo_root, src_root, docs_mode, docs_root, no_reconcile) = match request
        .graph
        .graph_meta
        .as_ref()
    {
        Some(meta) => (
            PathBuf::from(&meta.repo_root),
            PathBuf::from(&meta.src_root),
            meta.docs_mode.clone(),
            meta.docs_root.clone(),
            false,
        ),
        None => {
            let guess = guess_root(request.db, request.cwd);
            outcome.notices.push(format!(
                    "[ast-doc-graph: the graph records no repository root, so its refresh takes {} as a guess and removes no file. Run a full ctx ast-doc-graph index of the repository to record its root]",
                    guess.display()
                ));
            (
                guess.clone(),
                guess,
                "walk".to_string(),
                "docs".to_string(),
                true,
            )
        }
    };
    if request.graph.graph_meta.is_some() && !repo_root.is_dir() {
        outcome.notices.push(format!(
            "[ast-doc-graph: the repository root the graph records, {}, is absent; answering from the graph as it stands. Run a full ctx ast-doc-graph index of the repository to rebuild it]",
            repo_root.display()
        ));
        return outcome;
    }

    let now = fs::metadata(request.db)
        .and_then(|meta| meta.modified())
        .unwrap_or(SystemTime::UNIX_EPOCH);
    let read_mode = docs_mode == "read";
    let mut dirty: BTreeSet<String> = BTreeSet::new();

    let same = delta::same_folder(&src_root, &repo_root);
    let ts_root = if same {
        repo_root.as_path()
    } else {
        src_root.as_path()
    };
    for file in delta::newer_files(ts_root, now, "ts") {
        dirty.insert(relative(&repo_root, &file));
    }
    if !read_mode {
        for file in delta::newer_files(&repo_root, now, "md") {
            dirty.insert(relative(&repo_root, &file));
        }
        // The shell's second markdown scan over the recorded docs folder reads
        // it plain, never with the exclusion prune (a newer markdown under
        // docs/tests counts); a guessed root records no folder, so it skips
        // this scan.
        if !no_reconcile && !docs_root.is_empty() {
            let docs_folder = repo_root.join(&docs_root);
            if docs_folder.is_dir() {
                for file in delta::newer_files_unpruned(&docs_folder, now, "md") {
                    dirty.insert(relative(&repo_root, &file));
                }
            }
        }
    }

    // The docs side's hash comparison, only under ctx dispatch.
    let mut docs_dirty = 0usize;
    if read_mode {
        match request.ctx_root {
            None => outcome.notices.push(
                "[ast-doc-graph: the graph's docs side was read through the docs module; its freshness check runs only under ctx dispatch (ctx ast-doc-graph query). Run ctx ast-doc-graph index --delta to refresh]"
                    .to_string(),
            ),
            Some(drawer) => {
                let module = delta::docs_module(request.ctx, drawer, request.module);
                match module {
                    None => outcome.notices.push(
                        "[ast-doc-graph: the graph's docs side was read through the docs module, which is not installed now; the docs freshness is skipped. Run a full ctx ast-doc-graph index to rebuild the graph]"
                            .to_string(),
                    ),
                    Some(module) => {
                        let reader = DocsReader::new(request.ctx, module, drawer);
                        match reader.hashes() {
                            Ok(hashes) => {
                                let indexed = delta::indexed_docs(request.graph);
                                let mut current = BTreeSet::new();
                                for hash in hashes {
                                    current.insert(hash.address.clone());
                                    match indexed.get(&hash.address) {
                                        Some(old) if old == &hash.sha256 => {}
                                        _ => docs_dirty += 1,
                                    }
                                }
                                for address in indexed.keys() {
                                    if !current.contains(address) {
                                        docs_dirty += 1;
                                    }
                                }
                            }
                            Err(_) => {
                                // A read failure skips the docs freshness, as the
                                // shell's suppressed read did.
                            }
                        }
                    }
                }
            }
        }
    }

    // The gone files: an indexed file absent under the root is dirty too, unless
    // every one reads gone (another root's store).
    if !no_reconcile {
        let total = request.graph.indexed_files.len();
        let mut gone = Vec::new();
        for file in request.graph.indexed_files.keys() {
            if read_mode && file.starts_with("docs/") && file.ends_with(".md") {
                continue;
            }
            let absolute = if Path::new(file).is_absolute() {
                PathBuf::from(file)
            } else {
                repo_root.join(file)
            };
            if !absolute.exists() {
                gone.push(file.clone());
            }
        }
        if !gone.is_empty() && gone.len() < total {
            dirty.extend(gone);
        }
    }

    let count = dirty.len() + docs_dirty;
    if count == 0 {
        return outcome;
    }
    if count > 2 {
        outcome.notices.push(format!(
            "[ast-doc-graph: {count} files modified since last index. Run ctx ast-doc-graph index --delta to refresh]"
        ));
        return outcome;
    }

    // The inline delta: the named dirty files (empty when only the docs side is
    // dirty, so the delta's own hash comparison finds them).
    let mount = request
        .db
        .parent()
        .unwrap_or_else(|| Path::new("."))
        .join(format!("mount.{}", std::process::id()));
    let files = dirty.iter().cloned().collect::<Vec<_>>();
    let request_delta = DeltaRequest {
        graph: request.graph.clone(),
        root: &repo_root,
        explicit_drawer: request.ctx_root,
        ctx: request.ctx,
        module: request.module,
        explicit_src_root: None,
        docs_root: &docs_root,
        mount: &mount,
        files: &files,
        reconcile: !no_reconcile,
        db: request.db,
    };
    let result = delta::run_delta(request_delta);
    let _ = fs::remove_dir_all(&mount);
    match result {
        Ok(Some(answer)) if answer.modified_files.is_empty() => {}
        Ok(Some(answer)) => {
            if let Err(error) = store::write(&answer.graph, request.db) {
                outcome.notices.push(inline_failure(2, &error.to_string()));
            } else {
                outcome.graph = Some(answer.graph);
            }
        }
        Ok(None) => {}
        Err(error) => outcome
            .notices
            .push(inline_failure(error.code(), &error.to_string())),
    }
    outcome
}

fn inline_failure(code: i32, reason: &str) -> String {
    let reason = reason.lines().next().unwrap_or("").trim();
    format!(
        "[ast-doc-graph: the inline delta index failed (rc {code}: Error: {reason}); answering from the graph as it stands. Run ctx ast-doc-graph index --delta to refresh]"
    )
}

fn relative(root: &Path, file: &Path) -> String {
    file.strip_prefix(root)
        .map(|path| path.to_string_lossy().replace('\\', "/"))
        .unwrap_or_else(|_| file.to_string_lossy().replace('\\', "/"))
}

/// The shell's guessed root for a store that records none: the store folder
/// when it holds a project marker, else the working folder's git top level,
/// else the working folder. The port's default store sits under the drawer's
/// `.contexture/cache`, so the nearest ancestor holding a `.contexture` folder
/// is the drawer and wins over the generic markers: a `.contexture` folder that
/// itself holds a `docs` child must not be taken for the repository root.
pub fn guess_root(db: &Path, cwd: &Path) -> PathBuf {
    let markers = ["backend", "docs", ".contexture", "src"];
    let marker_at = |folder: &Path| {
        folder.join(".git").is_dir()
            || folder.join("package.json").is_file()
            || markers.iter().any(|marker| folder.join(marker).is_dir())
    };
    if let Some(parent) = db.parent() {
        let parent = if parent.as_os_str().is_empty() {
            Path::new(".")
        } else {
            parent
        };
        let parent = if parent.is_absolute() {
            parent.to_path_buf()
        } else {
            cwd.join(parent)
        };
        for ancestor in parent.ancestors() {
            if ancestor.join(".contexture").is_dir() {
                return fs::canonicalize(ancestor).unwrap_or_else(|_| ancestor.to_path_buf());
            }
        }
        for ancestor in parent.ancestors() {
            if marker_at(ancestor) {
                return fs::canonicalize(ancestor).unwrap_or_else(|_| ancestor.to_path_buf());
            }
        }
    }
    if let Ok(output) = Command::new("git")
        .arg("-C")
        .arg(cwd)
        .args(["rev-parse", "--show-toplevel"])
        .output()
    {
        if output.status.success() {
            let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if !text.is_empty() {
                return PathBuf::from(text);
            }
        }
    }
    cwd.to_path_buf()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repository_root() -> PathBuf {
        let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
        std::fs::canonicalize(manifest.join("../../../../..")).expect("the repository root")
    }

    fn scratch(label: &str) -> PathBuf {
        let dir = repository_root()
            .join(".contexture/tmp/graph-phase-5/rust-tests")
            .join(format!("{label}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create the lane scratch folder");
        dir
    }

    /// A drawer's `.contexture` folder may hold a `docs` child, so the generic
    /// marker walk would take that folder itself for the repository root; the
    /// nearest ancestor holding `.contexture` is the drawer and must win.
    #[test]
    fn the_guessed_root_prefers_the_drawer_over_a_contexture_child_marker() {
        let dir = scratch("guess-drawer");
        fs::create_dir_all(dir.join(".contexture/docs")).expect("create the drawer docs");
        let db = dir.join(".contexture/cache/ast-doc-graph/graph.json");
        fs::create_dir_all(db.parent().expect("a parent")).expect("create the store folder");
        assert_eq!(
            guess_root(&db, &dir),
            fs::canonicalize(&dir).expect("the canonical drawer")
        );
    }
}
