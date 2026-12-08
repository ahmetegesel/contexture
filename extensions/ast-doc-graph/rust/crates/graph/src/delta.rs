//! The incremental delta: reconcile the indexed files against the disk, re-read
//! only the dirty sources and docs, remove the rows of the modified and missing
//! files, re-derive the governance edges, and restamp `indexed_files`.
//!
//! The parity oracle was the shell pipeline (its delta branch): the same
//! reconciliation, the same removals and cascades, the same derived-edge
//! relink, the same indexed-file stamps, and the same summary block. The
//! shell retired with the 1.8.0 cutover; the rows are the contract, not the
//! SQL, and the JSON store replaced SQLite.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::docs_read::{discover_docs_module, DocsReadError, DocsReader, EXCLUDED_FOLDERS};
use crate::extract_docs::{extract_docs, DocsError};
use crate::extract_ts::{extract_files, relative_path};
use crate::load::{derive_edges, discover_sources, last_by_id, plan_mode, DocsMode};
use crate::model::{Doc, DocPitfall, DocRule, Edge, Graph, IndexedFile, Symbol};
use crate::parse::ParseError;
use crate::sha256::sha256_hex;
use crate::store::StoreError;

/// A delta refusal or failure. `code` is the exit tier the shell driver used:
/// one for a refusal before any write, two for a read, extract, or store
/// failure.
#[derive(Debug)]
pub enum DeltaError {
    NoDrawer { root: PathBuf, explicit: bool },
    RecordedRoot { recorded: String, here: PathBuf },
    RecordedSrc { recorded: String, wanted: PathBuf },
    EveryFileGone { here: PathBuf },
    Store(StoreError),
    Docs(DocsReadError),
    DocsExtract(DocsError),
    Extract(ParseError),
    Io { path: PathBuf, error: io::Error },
}

impl DeltaError {
    /// The shell driver's exit tier for this failure.
    pub fn code(&self) -> i32 {
        match self {
            DeltaError::NoDrawer { .. }
            | DeltaError::RecordedRoot { .. }
            | DeltaError::RecordedSrc { .. }
            | DeltaError::EveryFileGone { .. } => 1,
            DeltaError::Store(_)
            | DeltaError::Docs(_)
            | DeltaError::DocsExtract(_)
            | DeltaError::Extract(_)
            | DeltaError::Io { .. } => 2,
        }
    }
}

impl fmt::Display for DeltaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DeltaError::NoDrawer { root, explicit } => {
                if *explicit {
                    write!(
                        f,
                        "ast-doc-graph index runs inside a contexture drawer: CTX_ROOT names {}, which holds no .contexture folder",
                        root.display()
                    )
                } else {
                    write!(
                        f,
                        "ast-doc-graph index runs inside a contexture drawer: run it through ctx (ctx ast-doc-graph index), or from a repository root that holds its .contexture folder; {} holds none",
                        root.display()
                    )
                }
            }
            DeltaError::RecordedRoot { recorded, here } => write!(
                f,
                "the graph records the repository root {recorded}, not {}: run the delta with --repo-root {recorded}, or a full index of {} to rebuild the graph there",
                here.display(),
                here.display()
            ),
            DeltaError::RecordedSrc { recorded, wanted } => write!(
                f,
                "the graph records the source root {recorded}, not {}: run the delta without --src-dir, or a full index with that --src-dir to rebuild the graph",
                wanted.display()
            ),
            DeltaError::EveryFileGone { here } => write!(
                f,
                "every file the graph indexed is absent under {}: a delta there would empty the graph; run a full index of that repository to rebuild it",
                here.display()
            ),
            DeltaError::Store(error) => write!(f, "{error}"),
            DeltaError::Docs(error) => write!(f, "{error}"),
            DeltaError::DocsExtract(error) => write!(f, "{error}"),
            DeltaError::Extract(error) => write!(f, "{error}"),
            DeltaError::Io { path, error } => write!(f, "{}: {error}", path.display()),
        }
    }
}

impl std::error::Error for DeltaError {}

impl From<StoreError> for DeltaError {
    fn from(error: StoreError) -> Self {
        DeltaError::Store(error)
    }
}

impl From<DocsReadError> for DeltaError {
    fn from(error: DocsReadError) -> Self {
        DeltaError::Docs(error)
    }
}

impl From<DocsError> for DeltaError {
    fn from(error: DocsError) -> Self {
        DeltaError::DocsExtract(error)
    }
}

impl From<ParseError> for DeltaError {
    fn from(error: ParseError) -> Self {
        DeltaError::Extract(error)
    }
}

/// One delta run's request. `files` are the named files (repository-relative,
/// absolute, or logical docs addresses); empty means the newer-than-the-store
/// scan plus the reconciliation. `reconcile` false keeps the refusals and the
/// source root line but adds and removes no file beyond the named or newer ones.
pub struct DeltaRequest<'a> {
    pub graph: Graph,
    pub root: &'a Path,
    pub explicit_drawer: Option<&'a Path>,
    pub ctx: &'a Path,
    pub module: Option<&'a str>,
    pub explicit_src_root: Option<&'a Path>,
    pub docs_root: &'a str,
    pub mount: &'a Path,
    pub files: &'a [String],
    pub reconcile: bool,
    pub db: &'a Path,
}

/// One delta run's answer, the summary the shell block prints and the graph it
/// wrote.
#[derive(Debug)]
pub struct DeltaOutcome {
    pub graph: Graph,
    pub modified_files: Vec<String>,
    pub updated_symbols: usize,
    pub updated_docs: usize,
    pub updated_rules: usize,
    pub updated_pitfalls: usize,
    pub new_edges: usize,
    pub edge_kinds: BTreeMap<String, usize>,
    pub total_edges: usize,
    pub unitless: Vec<(String, usize)>,
    pub warnings: Vec<String>,
}

/// A reconciliation's answer: the recorded source root (the shell's S line),
/// the discovered files the graph lacks in covered folders, and the indexed
/// files the disk lacks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reconcile {
    pub recorded_src: Option<String>,
    pub added: Vec<String>,
    pub gone: Vec<String>,
}

/// The file kind the reconciliation groups by: TypeScript or markdown. A `.d.ts`
/// declaration has no kind, as the shell's `fileKind` answered.
pub fn file_kind(file: &str) -> Option<&'static str> {
    if file.ends_with(".d.ts") {
        None
    } else if file.ends_with(".ts") || file.ends_with(".tsx") {
        Some("ts")
    } else if file.ends_with(".md") {
        Some("md")
    } else {
        None
    }
}

fn posix_dirname(path: &str) -> &str {
    match path.rsplit_once('/') {
        Some((dirname, _)) if !dirname.is_empty() => dirname,
        Some(_) => "/",
        None => ".",
    }
}

/// The shell's `reconcileFiles`: a discovered file joins only when its kind and
/// folder (or an ancestor folder) is covered by an indexed file; a gone file is
/// every indexed file the disk lacks.
pub fn reconcile_files(
    indexed: &[String],
    discovered: &[String],
    exists: &impl Fn(&str) -> bool,
) -> (Vec<String>, Vec<String>) {
    let held: HashSet<&str> = indexed.iter().map(String::as_str).collect();
    let mut covered: HashSet<String> = HashSet::new();
    for file in indexed {
        if let Some(kind) = file_kind(file) {
            covered.insert(format!("{kind} {}", posix_dirname(file)));
        }
    }
    let in_covered_folder = |file: &str| -> bool {
        let Some(kind) = file_kind(file) else {
            return false;
        };
        let mut dir = posix_dirname(file);
        loop {
            if covered.contains(&format!("{kind} {dir}")) {
                return true;
            }
            let parent = posix_dirname(dir);
            if parent == dir {
                return false;
            }
            dir = parent;
        }
    };
    let mut seen = HashSet::new();
    let added = discovered
        .iter()
        .filter(|file| !held.contains(file.as_str()) && in_covered_folder(file))
        .filter(|file| seen.insert((*file).clone()))
        .cloned()
        .collect();
    let gone = indexed
        .iter()
        .filter(|file| !exists(file))
        .cloned()
        .collect();
    (added, gone)
}

/// Two paths name one folder when they resolve alike or, both present, share a
/// real path.
pub fn same_folder(a: &Path, b: &Path) -> bool {
    if a == b {
        return true;
    }
    let Ok(real_a) = fs::canonicalize(a) else {
        return false;
    };
    let Ok(real_b) = fs::canonicalize(b) else {
        return false;
    };
    real_a == real_b
}

/// The doc ids a markdown file's path can name, the shell's
/// `candidateDocIdsForFile`: the docs-root-relative dotted id, its last part,
/// the whole path dotted, and the basename.
pub fn candidate_doc_ids_for_file(file: &str, docs_root: &str) -> Vec<String> {
    let without_prefix = file.strip_prefix("./").unwrap_or(file);
    let norm = without_prefix
        .strip_suffix(".md")
        .or_else(|| without_prefix.strip_suffix(".MD"))
        .unwrap_or(without_prefix)
        .to_string();
    let prefix = if docs_root.is_empty() {
        String::new()
    } else {
        format!("{}/", docs_root.trim_end_matches('/'))
    };
    let mut result: Vec<String> = Vec::new();
    if !prefix.is_empty() && norm.starts_with(&prefix) {
        let sub = &norm[prefix.len()..];
        result.push(format!("doc:{}", sub.replace('/', ":")));
        let parts = sub.split('/').collect::<Vec<_>>();
        if parts.len() > 1 {
            result.push(format!("doc:{}", parts[parts.len() - 1]));
        }
    }
    result.push(format!("doc:{}", norm.replace('/', ":")));
    let base = norm.rsplit('/').next().unwrap_or(&norm);
    result.push(format!("doc:{base}"));
    let mut deduped = Vec::new();
    for id in result {
        if !deduped.contains(&id) {
            deduped.push(id);
        }
    }
    deduped
}

/// The files a doc id can be stored at, the shell's `docFileCandidates`.
pub fn doc_file_candidates(doc_id: &str, docs_root: &str) -> Vec<String> {
    let Some(rest) = doc_id.strip_prefix("doc:") else {
        return Vec::new();
    };
    let parts = rest.split(':').collect::<Vec<_>>();
    let mut result = Vec::new();
    if !docs_root.is_empty() {
        result.push(format!(
            "{}/{}.md",
            docs_root.trim_end_matches('/'),
            parts.join("/")
        ));
        result.push(format!(
            "{}/{}.md",
            docs_root.trim_end_matches('/'),
            parts[parts.len() - 1]
        ));
    }
    result.push(format!("{}.md", parts.join("/")));
    result
}

/// The units a markdown file holds that no earlier candidate file holds too.
pub fn units_of_file(
    file: &str,
    doc_ids: &[String],
    docs_root: &str,
    exists: &impl Fn(&str) -> bool,
) -> Vec<String> {
    let norm = file.strip_prefix("./").unwrap_or(file);
    doc_ids
        .iter()
        .filter(|id| {
            let candidates = doc_file_candidates(id, docs_root);
            let Some(at) = candidates.iter().position(|candidate| candidate == norm) else {
                return false;
            };
            candidates[..at].iter().all(|candidate| !exists(candidate))
        })
        .cloned()
        .collect()
}

/// The units a set of modified files defines when no file outside the set
/// defines them too.
pub fn units_defined_only_by(edges: &[Edge], files: &HashSet<String>) -> Vec<String> {
    let units = edges
        .iter()
        .filter(|edge| edge.kind == "DEFINES" && edge.target.starts_with("doc:"))
        .collect::<Vec<_>>();
    let held_elsewhere = units
        .iter()
        .filter(|edge| !files.contains(&edge.source))
        .map(|edge| edge.target.as_str())
        .collect::<HashSet<_>>();
    let mut result = Vec::new();
    for edge in units {
        if files.contains(&edge.source)
            && !held_elsewhere.contains(edge.target.as_str())
            && !result.contains(&edge.target)
        {
            result.push(edge.target.clone());
        }
    }
    result
}

/// The markdown files the shell delta discovers for its reconciliation: the
/// repository's `docs/` folder when it exists, else the repository root, with
/// the exclusion folders pruned in either case (the shell delta's own rule).
pub fn discover_docs_for_delta(root: &Path) -> Vec<PathBuf> {
    let docs = root.join("docs");
    let scan = if docs.is_dir() {
        docs
    } else {
        root.to_path_buf()
    };
    let mut found = Vec::new();
    walk_markdown(&scan, &mut found);
    found.sort();
    found
}

fn walk_markdown(folder: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_dir() {
            let name = entry.file_name();
            if EXCLUDED_FOLDERS.iter().any(|excluded| name == *excluded) {
                continue;
            }
            walk_markdown(&path, found);
        } else if file_type.is_file() && entry.file_name().to_string_lossy().ends_with(".md") {
            found.push(path);
        }
    }
}

/// The files newer than `since` under `root`, pruned and filtered by kind.
pub fn newer_files(root: &Path, since: SystemTime, kind: &str) -> Vec<PathBuf> {
    newer_files_matching(root, since, kind, true)
}

/// The files newer than `since` under `root`, filtered by kind, with the
/// exclusion folders left in: the shell JIT's second markdown scan over the
/// recorded docs folder reads it plain, so a markdown under `docs/tests` or
/// `docs/node_modules` counts there even though the repository-root scan prunes
/// those folders.
pub fn newer_files_unpruned(root: &Path, since: SystemTime, kind: &str) -> Vec<PathBuf> {
    newer_files_matching(root, since, kind, false)
}

fn newer_files_matching(root: &Path, since: SystemTime, kind: &str, prune: bool) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    let mut visited = BTreeSet::new();
    while let Some(folder) = pending.pop() {
        if !visited.insert(folder.clone()) {
            continue;
        }
        let Ok(entries) = fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            if file_type.is_dir() {
                let name = entry.file_name();
                if prune && EXCLUDED_FOLDERS.iter().any(|excluded| name == *excluded) {
                    continue;
                }
                pending.push(path);
            } else if file_type.is_file() {
                let name = entry.file_name();
                let name = name.to_string_lossy();
                let wanted = match kind {
                    "ts" => is_ts_source(&name),
                    "md" => name.ends_with(".md"),
                    _ => false,
                };
                if !wanted {
                    continue;
                }
                let Ok(modified) = entry.metadata().and_then(|meta| meta.modified()) else {
                    continue;
                };
                if modified > since {
                    found.push(path);
                }
            }
        }
    }
    found.sort();
    found
}

fn is_ts_source(name: &str) -> bool {
    (name.ends_with(".ts") || name.ends_with(".tsx"))
        && !name.ends_with(".d.ts")
        && !name.ends_with(".test.ts")
        && !name.ends_with(".test.tsx")
        && !name.ends_with(".spec.ts")
        && !name.ends_with(".spec.tsx")
}

/// The recorded roots' check and reconciliation before a delta touches the
/// store: a changed repository or source root refuses, every indexed file gone
/// refuses, and the rest names what to add and remove. The docs addresses are
/// scoped out of the code reconcile when the current docs side is the read
/// mode, exactly as the shell scopes by the mode it discovered, never by the
/// mode the previous full load recorded.
pub fn reconcile(
    graph: &Graph,
    here: &Path,
    explicit_src_root: Option<&Path>,
    discovered: &[String],
    exists: &impl Fn(&str) -> bool,
    read_mode: bool,
) -> Result<Reconcile, DeltaError> {
    let recorded = graph.graph_meta.as_ref();
    if let Some(meta) = recorded {
        if !same_folder(here, Path::new(&meta.repo_root)) {
            return Err(DeltaError::RecordedRoot {
                recorded: meta.repo_root.clone(),
                here: here.to_path_buf(),
            });
        }
        if let Some(wanted) = explicit_src_root {
            if !same_folder(wanted, Path::new(&meta.src_root)) {
                return Err(DeltaError::RecordedSrc {
                    recorded: meta.src_root.clone(),
                    wanted: wanted.to_path_buf(),
                });
            }
        }
    }
    let scoped = if read_mode {
        graph
            .indexed_files
            .keys()
            .filter(|file| !is_read_docs_address(file))
            .cloned()
            .collect::<Vec<_>>()
    } else {
        graph.indexed_files.keys().cloned().collect::<Vec<_>>()
    };
    let (added, gone) = reconcile_files(&scoped, discovered, exists);
    if !scoped.is_empty() && gone.len() == scoped.len() {
        return Err(DeltaError::EveryFileGone {
            here: here.to_path_buf(),
        });
    }
    let recorded_src = recorded.map(|meta| meta.src_root.clone());
    Ok(Reconcile {
        recorded_src,
        added,
        gone,
    })
}

fn is_read_docs_address(file: &str) -> bool {
    file.starts_with("docs/") && file.ends_with(".md")
}

fn resolve_drawer(root: &Path, explicit: Option<&Path>) -> Result<PathBuf, DeltaError> {
    if let Some(drawer) = explicit {
        if !drawer.join(".contexture").is_dir() {
            return Err(DeltaError::NoDrawer {
                root: drawer.to_path_buf(),
                explicit: true,
            });
        }
        return Ok(drawer.to_path_buf());
    }
    if root.join(".contexture").is_dir() {
        return Ok(root.to_path_buf());
    }
    Err(DeltaError::NoDrawer {
        root: root.to_path_buf(),
        explicit: false,
    })
}

/// Run one delta. `Ok(None)` means nothing was dirty: the store is untouched
/// and the shell prints nothing.
pub fn run_delta(request: DeltaRequest<'_>) -> Result<Option<DeltaOutcome>, DeltaError> {
    let drawer = resolve_drawer(request.root, request.explicit_drawer)?;
    let plan = plan_mode(&drawer, request.ctx, request.module);
    let read_mode = plan.mode == DocsMode::Read;
    let recorded = request.graph.graph_meta.clone();
    let scan_root = match (&recorded, request.explicit_src_root) {
        (Some(meta), Some(wanted)) => {
            if !same_folder(wanted, Path::new(&meta.src_root)) {
                return Err(DeltaError::RecordedSrc {
                    recorded: meta.src_root.clone(),
                    wanted: wanted.to_path_buf(),
                });
            }
            PathBuf::from(&meta.src_root)
        }
        (Some(meta), None) => PathBuf::from(&meta.src_root),
        (None, Some(wanted)) => wanted.to_path_buf(),
        (None, None) => request.root.to_path_buf(),
    };
    if let Some(meta) = &recorded {
        if !same_folder(request.root, Path::new(&meta.repo_root)) {
            return Err(DeltaError::RecordedRoot {
                recorded: meta.repo_root.clone(),
                here: request.root.to_path_buf(),
            });
        }
    }

    // Reconcile: the discovered set is every TS source under the scan root and,
    // in the walk mode, the markdown the delta walks.
    let discovered = {
        let mut files = discover_sources(&scan_root)
            .iter()
            .map(|file| relative_path(request.root, file))
            .collect::<Vec<_>>();
        if !read_mode {
            files.extend(
                discover_docs_for_delta(request.root)
                    .iter()
                    .map(|file| relative_path(request.root, file)),
            );
        }
        files.sort();
        files
    };
    let exists = |file: &str| request.root.join(file).exists();
    let reconciled = reconcile(
        &request.graph,
        request.root,
        request.explicit_src_root,
        &discovered,
        &exists,
        read_mode,
    )?;

    let mut dirty: BTreeSet<String> = BTreeSet::new();
    let mut dirty_ts: BTreeSet<String> = BTreeSet::new();
    let mut dirty_docs: BTreeSet<String> = BTreeSet::new();
    let mut removed: BTreeSet<String> = BTreeSet::new();
    let mut warnings = Vec::new();

    if request.reconcile {
        dirty.extend(reconciled.added.iter().cloned());
        removed.extend(reconciled.gone.iter().cloned());
    }

    // The read mode's docs side: the read verb's hash list against the indexed
    // docs rows, always, whether files were named or not.
    let mut docs_hashes: BTreeMap<String, String> = BTreeMap::new();
    if read_mode {
        let module = plan.module.clone().unwrap_or_default();
        let reader = DocsReader::new(request.ctx, module, drawer.clone());
        for hash in reader.hashes()? {
            if hash.address.starts_with("docs/") {
                docs_hashes.insert(hash.address.clone(), hash.sha256.clone());
            }
        }
        for (file, indexed) in &request.graph.indexed_files {
            if !is_read_docs_address(file) {
                continue;
            }
            match docs_hashes.get(file) {
                Some(hash) if hash == &indexed.hash => {}
                Some(_) => {
                    dirty_docs.insert(file.clone());
                }
                None => {
                    removed.insert(file.clone());
                }
            }
        }
        for file in docs_hashes.keys() {
            if !request.graph.indexed_files.contains_key(file) {
                dirty_docs.insert(file.clone());
            }
        }
    }

    if request.files.is_empty() {
        let since = fs::metadata(request.db)
            .and_then(|meta| meta.modified())
            .unwrap_or(SystemTime::UNIX_EPOCH);
        let ts_root = if same_folder(&scan_root, request.root) {
            request.root
        } else {
            scan_root.as_path()
        };
        for file in newer_files(ts_root, since, "ts") {
            dirty.insert(relative_path(request.root, &file));
        }
        if !read_mode {
            for file in newer_files(&docs_scan_root(request.root), since, "md") {
                dirty.insert(relative_path(request.root, &file));
            }
        }
    } else {
        for raw in request.files {
            if read_mode && raw.starts_with("docs/") && raw.ends_with(".md") {
                if docs_hashes.contains_key(raw) {
                    dirty_docs.insert(raw.clone());
                } else {
                    removed.insert(raw.clone());
                }
                continue;
            }
            let target = resolve_target(request.root, raw);
            let Some(target) = target else {
                if !removed.contains(raw) {
                    warnings.push(format!("Warning: target file not found, skipping: {raw}"));
                }
                continue;
            };
            let target_abs = fs::canonicalize(&target).unwrap_or_else(|_| target.clone());
            if let Some(meta) = &recorded {
                let scan = Path::new(&meta.src_root);
                let is_ts = raw.ends_with(".ts") || raw.ends_with(".tsx");
                if is_ts && !target_abs.starts_with(scan) {
                    warnings.push(format!(
                        "Warning: outside the graph's source root {}, skipping: {raw}",
                        scan.display()
                    ));
                    continue;
                }
            }
            if let Ok(relative) = target_abs.strip_prefix(request.root) {
                dirty.insert(relative.to_string_lossy().replace('\\', "/"));
            } else {
                dirty.insert(raw.clone());
            }
        }
    }

    // The explicit and reconciled sets split into what to extract and what to
    // delete; a removed file is never extracted.
    for file in &dirty {
        if file.ends_with(".ts") || file.ends_with(".tsx") {
            if !file.ends_with(".d.ts") && !removed.contains(file) {
                dirty_ts.insert(file.clone());
            }
        } else if file.ends_with(".md") && !read_mode && !removed.contains(file) {
            dirty_docs.insert(file.clone());
        }
    }
    for file in &removed {
        dirty.remove(file);
    }
    let modified_count = dirty_ts.len() + dirty_docs.len() + removed.len();
    if modified_count == 0 {
        let graph = request.graph;
        return Ok(Some(DeltaOutcome {
            total_edges: graph.edges.len(),
            graph,
            modified_files: Vec::new(),
            updated_symbols: 0,
            updated_docs: 0,
            updated_rules: 0,
            updated_pitfalls: 0,
            new_edges: 0,
            edge_kinds: BTreeMap::new(),
            unitless: Vec::new(),
            warnings,
        }));
    }

    // Extract the dirty TypeScript files.
    let mut incoming_symbols: Vec<Symbol> = Vec::new();
    let mut incoming_edges: Vec<Edge> = Vec::new();
    if !dirty_ts.is_empty() {
        let paths = dirty_ts
            .iter()
            .map(|file| request.root.join(file))
            .collect::<Vec<_>>();
        let extracted = extract_files(&paths, request.root)?;
        incoming_symbols = extracted.symbols;
        incoming_edges = extracted.edges;
    }

    // Extract the dirty docs: the materialized logical addresses in the read
    // mode, the repository files in the walk mode.
    let mut incoming_docs: Vec<Doc> = Vec::new();
    let mut incoming_rules: Vec<DocRule> = Vec::new();
    let mut incoming_pitfalls: Vec<DocPitfall> = Vec::new();
    let mut unitless = Vec::new();
    if !dirty_docs.is_empty() {
        if read_mode {
            let module = plan.module.clone().unwrap_or_default();
            let reader = DocsReader::new(request.ctx, module, drawer.clone());
            let addresses = dirty_docs.iter().cloned().collect::<Vec<_>>();
            reader.materialize(&addresses, request.mount)?;
            let files = addresses
                .iter()
                .map(|address| request.mount.join(address))
                .collect::<Vec<_>>();
            let extraction = extract_docs(request.mount, &files, request.docs_root)?;
            incoming_docs = extraction.docs;
            incoming_rules = extraction.rules;
            incoming_pitfalls = extraction.pitfalls;
            unitless = extraction.unitless;
        } else {
            let files = dirty_docs
                .iter()
                .map(|file| request.root.join(file))
                .collect::<Vec<_>>();
            let extraction = extract_docs(request.root, &files, request.docs_root)?;
            incoming_docs = extraction.docs;
            incoming_rules = extraction.rules;
            incoming_pitfalls = extraction.pitfalls;
            unitless = extraction.unitless;
        }
    }

    let incoming_symbols = last_by_id(incoming_symbols, |symbol| symbol.id.as_str());
    let incoming_docs = last_by_id(incoming_docs, |doc| doc.id.as_str());
    let incoming_rules = last_by_id(incoming_rules, |rule| rule.id.as_str());
    let incoming_pitfalls = last_by_id(incoming_pitfalls, |pitfall| pitfall.id.as_str());

    // Every incoming file is modified too.
    let mut modified: BTreeSet<String> = dirty_ts
        .iter()
        .cloned()
        .chain(dirty_docs.iter().cloned())
        .chain(removed.iter().cloned())
        .collect();
    for symbol in &incoming_symbols {
        modified.insert(symbol.file.clone());
    }
    for doc in &incoming_docs {
        modified.insert(doc.file.clone());
    }

    // The indexed-file stamps for every modified file.
    let mut stamps: BTreeMap<String, Option<IndexedFile>> = BTreeMap::new();
    for file in &modified {
        let stamp = stamp_for(request.root, file, &docs_hashes, read_mode);
        stamps.insert(file.clone(), stamp);
    }

    let sources = {
        let mut sources = request
            .graph
            .sources
            .iter()
            .filter(|source| !modified.contains(*source))
            .cloned()
            .collect::<Vec<_>>();
        sources.extend(dirty_ts.iter().cloned());
        sources.sort();
        sources.dedup();
        sources
    };

    let raw_edges = incoming_edges;
    let raw_count = raw_edges.len() + incoming_docs.len();
    let (graph, derived_count) = apply_delta(
        request.graph,
        &modified,
        &stamps,
        incoming_symbols.clone(),
        incoming_docs.clone(),
        incoming_rules.clone(),
        incoming_pitfalls.clone(),
        raw_edges.clone(),
        sources,
        request.docs_root,
        &exists,
    );

    let mut edge_kinds: BTreeMap<String, usize> = BTreeMap::new();
    for edge in &raw_edges {
        *edge_kinds.entry(edge.kind.clone()).or_insert(0) += 1;
    }
    for _doc in &incoming_docs {
        *edge_kinds.entry("DEFINES".to_string()).or_insert(0) += 1;
    }
    for edge in graph.edges.iter().skip(graph.edges.len() - derived_count) {
        *edge_kinds.entry(edge.kind.clone()).or_insert(0) += 1;
    }
    let total_edges = graph.edges.len();
    Ok(Some(DeltaOutcome {
        graph,
        modified_files: modified.into_iter().collect(),
        updated_symbols: incoming_symbols.len(),
        updated_docs: incoming_docs.len(),
        updated_rules: incoming_rules.len(),
        updated_pitfalls: incoming_pitfalls.len(),
        new_edges: raw_count + derived_count,
        edge_kinds,
        total_edges,
        unitless,
        warnings,
    }))
}

fn docs_scan_root(root: &Path) -> PathBuf {
    let docs = root.join("docs");
    if docs.is_dir() {
        docs
    } else {
        root.to_path_buf()
    }
}

fn resolve_target(root: &Path, raw: &str) -> Option<PathBuf> {
    let direct = PathBuf::from(raw);
    if direct.is_file() {
        return Some(direct);
    }
    let under = root.join(raw);
    if under.is_file() {
        return Some(under);
    }
    None
}

fn stamp_disk(root: &Path, file: &str) -> Option<IndexedFile> {
    let absolute = root.join(file);
    let metadata = fs::metadata(&absolute).ok()?;
    let mtime = metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_secs_f64())
        .unwrap_or(0.0);
    let hash = fs::read(&absolute)
        .map(|bytes| sha256_hex(&bytes))
        .unwrap_or_default();
    Some(IndexedFile {
        mtime,
        hash,
        mode: DocsMode::Walk.as_str().to_string(),
    })
}

/// The shell's `indexed_files` stamp for one file: the read verb's hash for a
/// logical address, else the file's mtime and sha256; absent files remove the
/// row. A read-mode docs address without a hash removes its row on a delta.
pub fn stamp_for(
    root: &Path,
    file: &str,
    docs_hashes: &BTreeMap<String, String>,
    read_mode: bool,
) -> Option<IndexedFile> {
    if let Some(hash) = docs_hashes.get(file) {
        return Some(IndexedFile {
            mtime: 0.0,
            hash: hash.clone(),
            mode: DocsMode::Read.as_str().to_string(),
        });
    }
    if read_mode && is_read_docs_address(file) {
        return None;
    }
    stamp_disk(root, file)
}

#[allow(clippy::too_many_arguments)]
fn apply_delta(
    graph: Graph,
    modified: &BTreeSet<String>,
    stamps: &BTreeMap<String, Option<IndexedFile>>,
    incoming_symbols: Vec<Symbol>,
    incoming_docs: Vec<Doc>,
    incoming_rules: Vec<DocRule>,
    incoming_pitfalls: Vec<DocPitfall>,
    incoming_edges: Vec<Edge>,
    sources: Vec<String>,
    docs_root: &str,
    exists: &impl Fn(&str) -> bool,
) -> (Graph, usize) {
    let mut symbols = graph.symbols;
    let mut docs = graph.docs;
    let mut rules = graph.rules;
    let mut pitfalls = graph.pitfalls;
    let mut edges = graph.edges;

    let mut doc_ids: BTreeSet<String> = incoming_docs.iter().map(|doc| doc.id.clone()).collect();
    for file in modified {
        if file.ends_with(".md") {
            for id in candidate_doc_ids_for_file(file, docs_root) {
                doc_ids.insert(id);
            }
        }
    }
    let modified_files = modified.iter().cloned().collect::<HashSet<_>>();
    for id in units_defined_only_by(&edges, &modified_files) {
        doc_ids.insert(id);
    }
    for edge in &edges {
        if edge.kind == "COVERS"
            && edge.source.starts_with("doc:")
            && modified.contains(&edge.target)
            && edge.target.ends_with(".md")
        {
            doc_ids.insert(edge.source.clone());
        }
    }
    let existing_doc_ids = docs.iter().map(|doc| doc.id.clone()).collect::<Vec<_>>();
    for file in modified {
        if file.ends_with(".md") {
            for id in units_of_file(file, &existing_doc_ids, docs_root, exists) {
                doc_ids.insert(id);
            }
        }
    }

    let mut removed_ids: BTreeSet<String> = doc_ids.clone();
    for doc_id in &doc_ids {
        for rule in rules.iter().filter(|rule| &rule.doc_id == doc_id) {
            removed_ids.insert(rule.id.clone());
        }
        for pitfall in pitfalls.iter().filter(|pitfall| &pitfall.doc_id == doc_id) {
            removed_ids.insert(pitfall.id.clone());
        }
    }
    docs.retain(|doc| !doc_ids.contains(&doc.id));
    rules.retain(|rule| !doc_ids.contains(&rule.doc_id));
    pitfalls.retain(|pitfall| !doc_ids.contains(&pitfall.doc_id));

    for symbol in symbols
        .iter()
        .filter(|symbol| modified.contains(&symbol.file))
    {
        removed_ids.insert(symbol.id.clone());
    }
    symbols.retain(|symbol| !modified.contains(&symbol.file));

    edges.retain(|edge| {
        !modified.contains(&edge.source)
            && !modified.contains(&edge.target)
            && !removed_ids.contains(&edge.source)
            && !removed_ids.contains(&edge.target)
    });

    for symbol in incoming_symbols {
        if let Some(at) = symbols.iter().position(|old| old.id == symbol.id) {
            let old = symbols.remove(at);
            edges.retain(|edge| edge.source != old.id && edge.target != old.id);
        }
        symbols.push(symbol);
    }
    let incoming_doc_defines = incoming_docs
        .iter()
        .filter(|doc| !doc.file.is_empty())
        .map(|doc| (doc.file.clone(), doc.id.clone()))
        .collect::<Vec<_>>();
    for doc in incoming_docs {
        if let Some(at) = docs.iter().position(|old| old.id == doc.id) {
            let old = docs.remove(at);
            edges.retain(|edge| edge.source != old.id && edge.target != old.id);
        }
        docs.push(doc);
    }
    for rule in incoming_rules {
        if let Some(at) = rules.iter().position(|old| old.id == rule.id) {
            let old = rules.remove(at);
            edges.retain(|edge| edge.source != old.id);
        }
        rules.push(rule);
    }
    for pitfall in incoming_pitfalls {
        if let Some(at) = pitfalls.iter().position(|old| old.id == pitfall.id) {
            let old = pitfalls.remove(at);
            edges.retain(|edge| edge.source != old.id);
        }
        pitfalls.push(pitfall);
    }

    let mut raw_edges = incoming_edges;
    // A DEFINES edge belongs to the doc row the run just re-extracted. A unit
    // that survives a removed file is held by another file's edge, which the
    // edge retain above keeps; re-adding the removed file's edge here would
    // keep the unit alive after its last holder left.
    for (file, id) in incoming_doc_defines {
        raw_edges.push(Edge {
            source: file,
            target: id,
            kind: "DEFINES".to_string(),
        });
    }
    edges.extend(raw_edges);
    let derived = derive_edges(&symbols, &docs, &rules, &pitfalls, &edges);
    let derived_count = derived.len();
    edges.extend(derived);

    let mut indexed_files = graph.indexed_files;
    for (file, stamp) in stamps {
        match stamp {
            Some(stamp) => {
                indexed_files.insert(file.clone(), stamp.clone());
            }
            None => {
                indexed_files.remove(file);
            }
        }
    }

    (
        Graph {
            format: graph.format,
            sources,
            symbols,
            edges,
            docs,
            rules,
            pitfalls,
            graph_meta: graph.graph_meta,
            indexed_files,
        },
        derived_count,
    )
}

/// The graph's indexed docs rows, the read-mode hash comparison's left side.
pub fn indexed_docs(graph: &Graph) -> BTreeMap<String, String> {
    graph
        .indexed_files
        .iter()
        .filter(|(file, _)| is_read_docs_address(file))
        .map(|(file, indexed)| (file.clone(), indexed.hash.clone()))
        .collect()
}

/// The installed docs module's name, or none when no read verb answers.
pub fn docs_module(ctx: &Path, drawer: &Path, module: Option<&str>) -> Option<String> {
    module
        .map(str::to_string)
        .or_else(|| discover_docs_module(ctx, drawer))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn symbol(id: &str, name: &str, file: &str) -> Symbol {
        Symbol {
            id: id.to_string(),
            name: name.to_string(),
            qname: name.to_string(),
            kind: "function".to_string(),
            file: file.to_string(),
            line_start: 1,
            line_end: 2,
            signature: None,
            docstring: None,
        }
    }

    #[test]
    fn candidate_ids_reproduce_the_shell() {
        assert_eq!(
            candidate_doc_ids_for_file("docs/workspace/alpha.md", "docs"),
            vec![
                "doc:workspace:alpha".to_string(),
                "doc:alpha".to_string(),
                "doc:docs:workspace:alpha".to_string()
            ]
        );
        assert_eq!(
            candidate_doc_ids_for_file("./docs/alpha.md", "docs"),
            vec!["doc:alpha".to_string(), "doc:docs:alpha".to_string()]
        );
    }

    #[test]
    fn doc_file_candidates_reproduce_the_shell() {
        assert_eq!(
            doc_file_candidates("doc:workspace:alpha", "docs"),
            vec![
                "docs/workspace/alpha.md".to_string(),
                "docs/alpha.md".to_string(),
                "workspace/alpha.md".to_string()
            ]
        );
    }

    #[test]
    fn a_unit_belongs_to_the_first_candidate_that_exists() {
        let ids = vec!["doc:workspace:alpha".to_string(), "doc:alpha".to_string()];
        let none = units_of_file("docs/alpha.md", &ids, "docs", &|_| false);
        assert_eq!(none, ids);
        let earlier = units_of_file("docs/alpha.md", &ids, "docs", &|candidate| {
            candidate == "docs/workspace/alpha.md"
        });
        assert_eq!(earlier, vec!["doc:alpha".to_string()]);
    }

    #[test]
    fn reconcile_adds_only_inside_a_covered_folder() {
        let indexed = vec!["src/a/one.ts".to_string()];
        let discovered = vec![
            "src/a/two.ts".to_string(),
            "src/b/three.ts".to_string(),
            "src/a/two.d.ts".to_string(),
        ];
        let (added, gone) = reconcile_files(&indexed, &discovered, &|file| file == "src/a/one.ts");
        assert_eq!(added, vec!["src/a/two.ts".to_string()]);
        assert!(gone.is_empty());
        let (_, gone) = reconcile_files(&indexed, &discovered, &|_| false);
        assert_eq!(gone, indexed);
    }

    #[test]
    fn a_unit_two_files_hold_survives_one_removal() {
        let edges = vec![
            Edge {
                source: "docs/one.md".to_string(),
                target: "doc:shared".to_string(),
                kind: "DEFINES".to_string(),
            },
            Edge {
                source: "docs/two.md".to_string(),
                target: "doc:shared".to_string(),
                kind: "DEFINES".to_string(),
            },
        ];
        let files = HashSet::from(["docs/two.md".to_string()]);
        assert!(units_defined_only_by(&edges, &files).is_empty());
        let files = HashSet::from(["docs/one.md".to_string(), "docs/two.md".to_string()]);
        assert_eq!(units_defined_only_by(&edges, &files), vec!["doc:shared"]);
    }

    #[test]
    fn apply_delta_removes_a_modified_file_and_relinks_its_governance() {
        let doc = Doc {
            id: "doc:workspace:alpha".to_string(),
            repo: "workspace".to_string(),
            kind: "structural".to_string(),
            summary: "alpha".to_string(),
            sources: vec!["src/**".to_string()],
            keywords: vec!["alpha".to_string()],
            file: "docs/workspace/alpha.md".to_string(),
        };
        let rule = DocRule {
            id: "rule:alpha:one".to_string(),
            doc_id: doc.id.clone(),
            statement: "alpha holds".to_string(),
            evidence_symbols: vec!["alphaWork".to_string()],
            evidence_raw: None,
            detail: None,
            anti: None,
            good: None,
        };
        let old = symbol("sym:src/a.ts:alphaWork", "alphaWork", "src/a.ts");
        let graph = Graph::new(
            vec!["src/a.ts".to_string()],
            vec![old],
            vec![Edge {
                source: "src/a.ts".to_string(),
                target: "sym:src/a.ts:alphaWork".to_string(),
                kind: "DEFINES".to_string(),
            }],
        )
        .with_docs(vec![doc], vec![rule], Vec::new());
        let mut modified = BTreeSet::new();
        modified.insert("src/a.ts".to_string());
        let fresh = symbol("sym:src/a.ts:alphaWork", "alphaWork", "src/a.ts");
        let stamp = Some(IndexedFile {
            mtime: 1.0,
            hash: "h".to_string(),
            mode: "walk".to_string(),
        });
        let stamps = BTreeMap::from([("src/a.ts".to_string(), stamp)]);
        let (graph, derived) = apply_delta(
            graph,
            &modified,
            &stamps,
            vec![fresh],
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            vec!["src/a.ts".to_string()],
            "docs",
            &|_| false,
        );
        assert_eq!(graph.symbols.len(), 1);
        assert!(derived > 0);
        assert!(graph
            .edges
            .iter()
            .any(|edge| edge.source == "rule:alpha:one"
                && edge.target == "sym:src/a.ts:alphaWork"
                && edge.kind == "GOVERNS"));
        assert!(graph
            .edges
            .iter()
            .any(|edge| edge.source == "doc:workspace:alpha"
                && edge.target == "sym:src/a.ts:alphaWork"
                && edge.kind == "COVERS"));
    }

    #[test]
    fn apply_delta_removes_a_removed_doc_and_its_rules() {
        let doc = Doc {
            id: "doc:workspace:beta".to_string(),
            repo: "workspace".to_string(),
            kind: "structural".to_string(),
            summary: "beta".to_string(),
            sources: Vec::new(),
            keywords: Vec::new(),
            file: "docs/workspace/beta.md".to_string(),
        };
        let rule = DocRule {
            id: "rule:beta:one".to_string(),
            doc_id: doc.id.clone(),
            statement: "beta holds".to_string(),
            evidence_symbols: Vec::new(),
            evidence_raw: None,
            detail: None,
            anti: None,
            good: None,
        };
        let graph = Graph::new(Vec::new(), Vec::new(), Vec::new()).with_docs(
            vec![doc],
            vec![rule],
            Vec::new(),
        );
        let mut modified = BTreeSet::new();
        modified.insert("docs/workspace/beta.md".to_string());
        let (graph, _) = apply_delta(
            graph,
            &modified,
            &BTreeMap::new(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            "docs",
            &|_| false,
        );
        assert!(graph.docs.is_empty());
        assert!(graph.rules.is_empty());
        assert!(graph.edges.is_empty());
    }

    #[test]
    fn the_store_model_keeps_the_documented_shape() {
        let graph = Graph::new(vec!["a.ts".to_string()], Vec::new(), Vec::new());
        assert_eq!(graph.format, crate::model::FORMAT);
    }
}
