//! The loader: choose the docs mode, read the corpus through the installed docs
//! module or the repository walk, assemble the derived governance edges, and
//! record the graph roots and the indexed files.
//!
//! The parity oracle was the shell loader and the pipeline's mode choice
//! (the shell retired with the 1.8.0 cutover): the last incoming row per
//! id wins, the doc DEFINES edges are pushed for every incoming doc row, and
//! GOVERNS, WARNS, COVERS, and the doc DEFINES follow the oracle's rules with
//! the derived edges deduped by `(source, target, kind)` against the raw rows.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::docs_read::{
    discover_docs_module, walk_corpus, DocsReadError, DocsReader, EXCLUDED_FOLDERS,
};
use crate::extract_docs::{extract_docs, DocsError};
use crate::extract_ts::{extract_files, relative_path};
use crate::model::{Doc, DocPitfall, DocRule, Edge, Graph, GraphMeta, IndexedFile, Symbol};
use crate::parse::ParseError;
use crate::sha256::sha256_hex;

/// The docs side's mode: the installed docs module's read verb, or the
/// repository's markdown walked from disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocsMode {
    /// The docs module's read verb supplied the corpus at its logical addresses.
    Read,
    /// The repository's markdown was read from disk.
    Walk,
}

impl DocsMode {
    /// The recorded spelling, `read` or `walk`.
    pub fn as_str(self) -> &'static str {
        match self {
            DocsMode::Read => "read",
            DocsMode::Walk => "walk",
        }
    }
}

impl fmt::Display for DocsMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The mode choice: the docs module when one answers, the walk otherwise.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocsPlan {
    pub mode: DocsMode,
    pub module: Option<String>,
    pub drawer: PathBuf,
}

/// One run's loaded docs side and the read verb's hashes it carries.
#[derive(Debug, Clone, Default)]
pub struct LoadedDocs {
    pub mode: Option<DocsMode>,
    pub module: Option<String>,
    pub docs: Vec<Doc>,
    pub rules: Vec<DocRule>,
    pub pitfalls: Vec<DocPitfall>,
    /// The read verb's logical address -> sha256; empty in walk mode.
    pub hashes: BTreeMap<String, String>,
    /// The walk mode's discovered markdown, repository relative, a doc file or
    /// not; empty in read mode.
    pub walked: Vec<String>,
    /// Per file, the rules and pitfalls met before the first `@doc` line.
    pub unitless: Vec<(String, usize)>,
}

/// A loader refusal: no drawer, a read verb failure, an extraction failure, or
/// a file error.
#[derive(Debug)]
pub enum LoadError {
    NoDrawer { root: PathBuf },
    Docs(DocsReadError),
    DocsExtract(DocsError),
    Extract(ParseError),
    Io { path: PathBuf, error: io::Error },
}

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LoadError::NoDrawer { root } => write!(
                f,
                "ast-doc-graph index runs inside a contexture drawer: {} holds no .contexture folder; run it through ctx (ctx ast-doc-graph index), or from a repository root that holds its .contexture folder",
                root.display()
            ),
            LoadError::Docs(error) => write!(f, "{error}"),
            LoadError::DocsExtract(error) => write!(f, "{error}"),
            LoadError::Extract(error) => write!(f, "{error}"),
            LoadError::Io { path, error } => write!(f, "{}: {error}", path.display()),
        }
    }
}

impl std::error::Error for LoadError {}

impl From<DocsReadError> for LoadError {
    fn from(error: DocsReadError) -> Self {
        LoadError::Docs(error)
    }
}

impl From<DocsError> for LoadError {
    fn from(error: DocsError) -> Self {
        LoadError::DocsExtract(error)
    }
}

impl From<ParseError> for LoadError {
    fn from(error: ParseError) -> Self {
        LoadError::Extract(error)
    }
}

/// The drawer the shell pipeline resolves: an explicit drawer must hold
/// `.contexture`, else the repository root is the drawer when it holds one, and
/// a repository outside any drawer refuses before any read or write.
pub fn resolve_drawer(root: &Path, explicit: Option<&Path>) -> Result<PathBuf, LoadError> {
    if let Some(drawer) = explicit {
        if !drawer.join(".contexture").is_dir() {
            return Err(LoadError::NoDrawer {
                root: drawer.to_path_buf(),
            });
        }
        return Ok(drawer.to_path_buf());
    }
    if root.join(".contexture").is_dir() {
        return Ok(root.to_path_buf());
    }
    Err(LoadError::NoDrawer {
        root: root.to_path_buf(),
    })
}

/// Choose the docs mode: an explicit module, else the installed docs module
/// found through the drawer's install record, else the walk. A ctx that cannot
/// run or answer yields no module, as the shell's discovery does.
pub fn plan_mode(drawer: &Path, ctx: &Path, module: Option<&str>) -> DocsPlan {
    if let Some(module) = module {
        return DocsPlan {
            mode: DocsMode::Read,
            module: Some(module.to_string()),
            drawer: drawer.to_path_buf(),
        };
    }
    match discover_docs_module(ctx, drawer) {
        Some(module) => DocsPlan {
            mode: DocsMode::Read,
            module: Some(module),
            drawer: drawer.to_path_buf(),
        },
        None => DocsPlan {
            mode: DocsMode::Walk,
            module: None,
            drawer: drawer.to_path_buf(),
        },
    }
}

/// Read the docs side in the planned mode. The read mode runs the docs module
/// from the drawer, materializes its bytes under `mount`, and parses the mount;
/// the walk mode reads the repository's `docs/` folder whole, else the root
/// with the shell index's folders pruned.
pub fn load_docs(
    root: &Path,
    plan: &DocsPlan,
    ctx: &Path,
    docs_root: &str,
    mount: &Path,
) -> Result<LoadedDocs, LoadError> {
    match plan.mode {
        DocsMode::Read => {
            let module = plan.module.clone().unwrap_or_default();
            let reader = DocsReader::new(ctx, module.clone(), plan.drawer.clone());
            let hashes = reader.hashes()?;
            let mut by_address = BTreeMap::new();
            let mut addresses = Vec::new();
            for hash in &hashes {
                if !hash.address.starts_with("docs/") {
                    continue;
                }
                by_address.insert(hash.address.clone(), hash.sha256.clone());
                addresses.push(hash.address.clone());
            }
            // The shell extractor sorts its target files before parsing, so the
            // read verb's answer order never reaches the store's docs order.
            addresses.sort();
            reader.materialize(&addresses, mount)?;
            let files = addresses
                .iter()
                .map(|address| mount.join(address))
                .collect::<Vec<_>>();
            let extraction = extract_docs(mount, &files, docs_root)?;
            Ok(LoadedDocs {
                mode: Some(DocsMode::Read),
                module: Some(module),
                docs: extraction.docs,
                rules: extraction.rules,
                pitfalls: extraction.pitfalls,
                hashes: by_address,
                walked: Vec::new(),
                unitless: extraction.unitless,
            })
        }
        DocsMode::Walk => {
            let files = walk_corpus(root);
            let walked = files
                .iter()
                .map(|file| project_relative(root, file))
                .collect::<Vec<_>>();
            let extraction = extract_docs(root, &files, docs_root)?;
            Ok(LoadedDocs {
                mode: Some(DocsMode::Walk),
                module: None,
                docs: extraction.docs,
                rules: extraction.rules,
                pitfalls: extraction.pitfalls,
                hashes: BTreeMap::new(),
                walked,
                unitless: extraction.unitless,
            })
        }
    }
}

/// The last row per id wins, in the order the ids first appeared: what the
/// shell's `INSERT OR REPLACE` leaves and what its `lastById` keeps in memory.
pub fn last_by_id<T, F>(rows: Vec<T>, id: F) -> Vec<T>
where
    F: Fn(&T) -> &str,
{
    let mut slots: Vec<Option<T>> = Vec::new();
    let mut at: HashMap<String, usize> = HashMap::new();
    for row in rows {
        let key = id(&row).to_string();
        match at.get(&key) {
            Some(&index) => slots[index] = Some(row),
            None => {
                at.insert(key, slots.len());
                slots.push(Some(row));
            }
        }
    }
    slots.into_iter().flatten().collect()
}

/// The TypeScript sources the graph reads: the named files, else the scan root
/// walked whole with the shell index's 12 exclusion folders pruned and its test
/// and declaration files skipped, sorted for a deterministic order.
pub fn discover_sources(scan_root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![scan_root.to_path_buf()];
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
                if EXCLUDED_FOLDERS.iter().any(|excluded| name == *excluded) {
                    continue;
                }
                pending.push(path);
            } else if file_type.is_file() {
                let name = entry.file_name();
                let name = name.to_string_lossy();
                if is_source_name(&name) {
                    found.push(path);
                }
            }
        }
    }
    found.sort();
    found
}

fn is_source_name(name: &str) -> bool {
    (name.ends_with(".ts") || name.ends_with(".tsx"))
        && !name.ends_with(".d.ts")
        && !name.ends_with(".test.ts")
        && !name.ends_with(".test.tsx")
        && !name.ends_with(".spec.ts")
        && !name.ends_with(".spec.tsx")
}

/// A file's repository-relative path when it sits under the root, else the path
/// as given with forward slashes.
pub fn project_relative(root: &Path, path: &Path) -> String {
    let absolute = if path.is_absolute() {
        path.to_path_buf()
    } else {
        root.join(path)
    };
    match absolute.strip_prefix(root) {
        Ok(relative) => relative.to_string_lossy().replace('\\', "/"),
        Err(_) => path.to_string_lossy().replace('\\', "/"),
    }
}

/// The TS source list in extraction order, repository-relative.
pub fn sources_of(root: &Path, files: &[PathBuf]) -> Vec<String> {
    files.iter().map(|file| relative_path(root, file)).collect()
}

/// Build the store's graph from the extracted artifacts: the last row per id,
/// the doc DEFINES edges, and the derived edges deduped against the raw rows.
pub fn build_graph(
    sources: Vec<String>,
    symbols: Vec<Symbol>,
    edges: Vec<Edge>,
    docs: Vec<Doc>,
    rules: Vec<DocRule>,
    pitfalls: Vec<DocPitfall>,
) -> Graph {
    let mut all_edges = edges;
    for doc in &docs {
        if doc.file.is_empty() {
            continue;
        }
        all_edges.push(Edge {
            source: doc.file.clone(),
            target: doc.id.clone(),
            kind: "DEFINES".to_string(),
        });
    }
    let symbols = last_by_id(symbols, |symbol| symbol.id.as_str());
    let docs = last_by_id(docs, |doc| doc.id.as_str());
    let rules = last_by_id(rules, |rule| rule.id.as_str());
    let pitfalls = last_by_id(pitfalls, |pitfall| pitfall.id.as_str());
    let derived = derive_edges(&symbols, &docs, &rules, &pitfalls, &all_edges);
    all_edges.extend(derived);
    Graph::new(sources, symbols, all_edges).with_docs(docs, rules, pitfalls)
}

/// The derived edges the shell loader computes: GOVERNS per rule, WARNS per
/// pitfall, COVERS per doc, each deduped by `(source, target, kind)` against
/// `existing` and the edges added before it.
pub fn derive_edges(
    symbols: &[Symbol],
    docs: &[Doc],
    rules: &[DocRule],
    pitfalls: &[DocPitfall],
    existing: &[Edge],
) -> Vec<Edge> {
    let mut by_qname: HashMap<&str, Vec<&Symbol>> = HashMap::new();
    let mut by_name: HashMap<&str, Vec<&Symbol>> = HashMap::new();
    for symbol in symbols {
        by_qname
            .entry(symbol.qname.as_str())
            .or_default()
            .push(symbol);
        by_name
            .entry(symbol.name.as_str())
            .or_default()
            .push(symbol);
    }
    let docs_by_id = docs
        .iter()
        .map(|doc| (doc.id.as_str(), doc))
        .collect::<HashMap<_, _>>();
    let mut seen = existing
        .iter()
        .map(|edge| (edge.source.clone(), edge.target.clone(), edge.kind.clone()))
        .collect::<BTreeSet<_>>();
    let mut derived = Vec::new();
    let mut add = |source: &str, target: &str, kind: &str| {
        if source.is_empty() || target.is_empty() || kind.is_empty() {
            return;
        }
        let key = (source.to_string(), target.to_string(), kind.to_string());
        if seen.insert(key.clone()) {
            derived.push(Edge {
                source: key.0,
                target: key.1,
                kind: key.2,
            });
        }
    };

    for rule in rules {
        let sources = docs_by_id
            .get(rule.doc_id.as_str())
            .map(|doc| doc.sources.as_slice())
            .unwrap_or(&[]);
        link_evidence(
            &rule.id,
            &rule.evidence_symbols,
            sources,
            "GOVERNS",
            &by_qname,
            &by_name,
            &mut add,
        );
    }
    for pitfall in pitfalls {
        let sources = docs_by_id
            .get(pitfall.doc_id.as_str())
            .map(|doc| doc.sources.as_slice())
            .unwrap_or(&[]);
        link_evidence(
            &pitfall.id,
            &pitfall.evidence_symbols,
            sources,
            "WARNS",
            &by_qname,
            &by_name,
            &mut add,
        );
    }
    for doc in docs {
        if doc.sources.is_empty() {
            continue;
        }
        let mut covered = Vec::new();
        let mut covered_set = BTreeSet::new();
        for symbol in symbols {
            if file_matches_globs(&symbol.file, &doc.sources) {
                add(&doc.id, &symbol.id, "COVERS");
                if covered_set.insert(symbol.file.as_str()) {
                    covered.push(symbol.file.as_str());
                }
            }
        }
        for file in covered {
            add(&doc.id, file, "COVERS");
        }
    }
    derived
}

fn link_evidence(
    source: &str,
    evidence: &[String],
    doc_sources: &[String],
    kind: &str,
    by_qname: &HashMap<&str, Vec<&Symbol>>,
    by_name: &HashMap<&str, Vec<&Symbol>>,
    add: &mut impl FnMut(&str, &str, &str),
) {
    for token in evidence {
        let token = token.trim();
        if token.is_empty() {
            continue;
        }
        if let Some(matches) = by_qname.get(token) {
            if !matches.is_empty() {
                for symbol in matches {
                    add(source, &symbol.id, kind);
                }
                continue;
            }
        }
        let Some(matches) = by_name.get(token) else {
            continue;
        };
        if matches.len() == 1 {
            add(source, &matches[0].id, kind);
            continue;
        }
        let in_scope = matches
            .iter()
            .filter(|symbol| file_matches_globs(&symbol.file, doc_sources))
            .collect::<Vec<_>>();
        for symbol in in_scope {
            add(source, &symbol.id, kind);
        }
    }
}

/// The oracle's glob match: a leading `./` drops, an exact pattern or a pattern
/// ending in `/` matches as a prefix, otherwise `*`, `?`, and `**` match as the
/// shell loader's `globToRegex` reads them.
pub fn file_matches_globs(file: &str, sources: &[String]) -> bool {
    let file = file.strip_prefix("./").unwrap_or(file);
    for pattern in sources {
        let pattern = pattern.strip_prefix("./").unwrap_or(pattern);
        if pattern == file {
            return true;
        }
        if pattern.ends_with('/') && file.starts_with(pattern) {
            return true;
        }
        if glob_match(pattern, file) {
            return true;
        }
    }
    false
}

/// Match a glob against a whole path: `*` and `?` stay inside one path segment,
/// `**` crosses segments, and `**/` may match no folder at all.
pub fn glob_match(pattern: &str, text: &str) -> bool {
    let pattern = pattern.chars().collect::<Vec<_>>();
    let text = text.chars().collect::<Vec<_>>();
    let mut memo = vec![vec![None; text.len() + 1]; pattern.len() + 1];
    glob_go(&pattern, &text, 0, 0, &mut memo)
}

fn glob_go(
    pattern: &[char],
    text: &[char],
    pattern_at: usize,
    text_at: usize,
    memo: &mut [Vec<Option<bool>>],
) -> bool {
    if let Some(answer) = memo[pattern_at][text_at] {
        return answer;
    }
    let answer = if pattern_at == pattern.len() {
        text_at == text.len()
    } else if pattern[pattern_at] == '*'
        && pattern_at + 1 < pattern.len()
        && pattern[pattern_at + 1] == '*'
    {
        if pattern_at + 2 < pattern.len() && pattern[pattern_at + 2] == '/' {
            let mut answer = glob_go(pattern, text, pattern_at + 3, text_at, memo);
            let mut index = text_at + 1;
            while !answer && index <= text.len() {
                if text[index - 1] == '/' {
                    answer = glob_go(pattern, text, pattern_at + 3, index, memo);
                }
                index += 1;
            }
            answer
        } else {
            let mut answer = glob_go(pattern, text, pattern_at + 2, text_at, memo);
            let mut index = text_at + 1;
            while !answer && index <= text.len() {
                answer = glob_go(pattern, text, pattern_at + 2, index, memo);
                index += 1;
            }
            answer
        }
    } else if pattern[pattern_at] == '*' {
        let mut answer = glob_go(pattern, text, pattern_at + 1, text_at, memo);
        let mut index = text_at + 1;
        while !answer && index <= text.len() && text[index - 1] != '/' {
            answer = glob_go(pattern, text, pattern_at + 1, index, memo);
            index += 1;
        }
        answer
    } else if pattern[pattern_at] == '?' {
        text_at < text.len()
            && text[text_at] != '/'
            && glob_go(pattern, text, pattern_at + 1, text_at + 1, memo)
    } else {
        text_at < text.len()
            && text[text_at] == pattern[pattern_at]
            && glob_go(pattern, text, pattern_at + 1, text_at + 1, memo)
    };
    memo[pattern_at][text_at] = Some(answer);
    answer
}

/// The store's indexed files: every explicit file, symbol file, walked markdown
/// and doc file, stamped with the read verb's hash for a logical docs address or
/// the file's own mtime, sha256, and mode. The walked list holds every markdown
/// the run discovered, a file that parses to no doc included, as the shell's
/// index stamped its whole markdown walk.
pub fn stamp_indexed_files(
    root: &Path,
    explicit: &[String],
    graph: &Graph,
    hashes: &BTreeMap<String, String>,
    mode: DocsMode,
    walked: &[String],
) -> BTreeMap<String, IndexedFile> {
    let mut files = BTreeSet::new();
    for file in explicit {
        files.insert(file.clone());
    }
    for symbol in &graph.symbols {
        files.insert(symbol.file.clone());
    }
    for doc in &graph.docs {
        files.insert(doc.file.clone());
    }
    for file in walked {
        files.insert(file.clone());
    }
    let mut indexed = BTreeMap::new();
    for file in files {
        if let Some(hash) = hashes.get(&file) {
            indexed.insert(
                file,
                IndexedFile {
                    mtime: 0.0,
                    hash: hash.clone(),
                    mode: DocsMode::Read.as_str().to_string(),
                },
            );
            continue;
        }
        if mode == DocsMode::Read && is_docs_address(&file) {
            indexed.insert(
                file,
                IndexedFile {
                    mtime: 0.0,
                    hash: String::new(),
                    mode: DocsMode::Read.as_str().to_string(),
                },
            );
            continue;
        }
        indexed.insert(file.clone(), stamp_file(root, &file));
    }
    indexed
}

fn is_docs_address(file: &str) -> bool {
    file.starts_with("docs/") && file.to_ascii_lowercase().ends_with(".md")
}

fn stamp_file(root: &Path, file: &str) -> IndexedFile {
    let absolute = root.join(file);
    let Ok(metadata) = fs::metadata(&absolute) else {
        return IndexedFile {
            mtime: 0.0,
            hash: String::new(),
            mode: DocsMode::Walk.as_str().to_string(),
        };
    };
    let mtime = metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|duration| duration.as_secs_f64())
        .unwrap_or(0.0);
    let hash = fs::read(&absolute)
        .map(|bytes| sha256_hex(&bytes))
        .unwrap_or_default();
    IndexedFile {
        mtime,
        hash,
        mode: DocsMode::Walk.as_str().to_string(),
    }
}

/// The roots and docs mode a full load records.
pub fn graph_meta(root: &Path, src_root: &Path, docs_root: &str, mode: DocsMode) -> GraphMeta {
    GraphMeta {
        repo_root: root.to_string_lossy().to_string(),
        src_root: src_root.to_string_lossy().to_string(),
        docs_root: docs_root.to_string(),
        docs_mode: mode.as_str().to_string(),
    }
}

/// Extract the named sources, read the docs side, and assemble the whole graph:
/// the one call the CLI's `load` verb makes.
pub struct LoadRequest<'a> {
    pub root: &'a Path,
    pub drawer: &'a Path,
    pub ctx: &'a Path,
    pub module: Option<&'a str>,
    pub src_root: &'a Path,
    pub docs_root: &'a str,
    pub files: &'a [PathBuf],
    pub mount: &'a Path,
}

/// One loader run's answer: the graph and the mode it chose.
pub struct LoadedGraph {
    pub graph: Graph,
    pub mode: DocsMode,
    pub module: Option<String>,
    pub unitless: Vec<(String, usize)>,
}

/// Extract the sources, read the docs side, build the graph, and stamp the
/// indexed files. Two loaders over the same artifacts read the same graph.
pub fn load(request: &LoadRequest<'_>) -> Result<LoadedGraph, LoadError> {
    let plan = plan_mode(request.drawer, request.ctx, request.module);
    let docs = load_docs(
        request.root,
        &plan,
        request.ctx,
        request.docs_root,
        request.mount,
    )?;
    let extracted = extract_files(request.files, request.root)?;
    let sources = sources_of(request.root, request.files);
    let mut graph = build_graph(
        sources.clone(),
        extracted.symbols,
        extracted.edges,
        docs.docs,
        docs.rules,
        docs.pitfalls,
    );
    let meta = graph_meta(request.root, request.src_root, request.docs_root, plan.mode);
    let mode = docs.mode.unwrap_or(plan.mode);
    let indexed = stamp_indexed_files(
        request.root,
        &sources,
        &graph,
        &docs.hashes,
        mode,
        &docs.walked,
    );
    graph = graph.with_meta(meta).with_indexed_files(indexed);
    Ok(LoadedGraph {
        graph,
        mode,
        module: docs.module,
        unitless: docs.unitless,
    })
}
