//! The ast-doc-graph binary. Phase 0 serves three commands: `index` writes the
//! derived JSON store, `stats` reads it back, and `compare` runs the exact
//! parity comparator against the TypeScript extractor's reference JSONL. Phase 2
//! adds the docs side: `docs-walk` lists the markdown fallback, `docs-read` answers
//! through the installed docs module's read verb, and `docs-compare` checks the
//! docs extractor against the oracle's docs, rules, and pitfalls JSONL. Phase 3
//! adds `load`: the whole pipeline, mode choice through `docs-read` or the walk,
//! the derived edges, graph_meta, and indexed_files. Phase 4 adds `query`: the
//! seven clean-dialect answers over the JSON store.

use std::collections::BTreeMap;
use std::env;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

mod query;

use graph::{
    compare, compare_docs, default_path, discover_docs_module, discover_sources, extract_docs,
    extract_graph, load, load_docs_reference, read, read_file_list, resolve_drawer, run_delta,
    walk_corpus, write, DeltaRequest, DocsReader, Graph, LoadError, LoadRequest,
};

const USAGE: &str = "usage:
  ast-doc-graph index [--repo-root <path>] [--src-dir <dir>] [--db <path>] [--drawer <path>] [--cache-dir <path>] [--clean | --delta [--no-reconcile]] [--file <path>]... [files...]
  ast-doc-graph query symbol|search|callers|callees|rules|pitfalls|stats [args] [--db <path>] [--depth N] [--no-sync]
  ast-doc-graph index --help | help   this usage
engine verbs (maintainers; not the shipped commands):
  ast-doc-graph load --root <root> [--db <path>] [--drawer <path>] [--ctx <path>] [--module <name>] [--src-root <dir>] [--docs-root <folder>] [--files <list>] [--mount <dir>] [<file>...]
  ast-doc-graph load --delta --root <root> [--db <path>] [--drawer <path>] [--ctx <path>] [--module <name>] [--src-root <dir>] [--docs-root <folder>] [--no-reconcile] [--file-list <list>] [<file>...]
  ast-doc-graph stats [--root <root>] [--db <path>]
  ast-doc-graph compare --root <root> --symbols <reference-symbols.jsonl> --edges <reference-edges.jsonl> [--files <list>] [<file>...]
  ast-doc-graph docs-walk --root <root> [<file>...]
  ast-doc-graph docs-read --root <root> [--drawer <path>] [--ctx <path>] [--module <name>] [--out <dir>]
  ast-doc-graph docs-compare --root <root> [--docs-root <folder>] --docs <reference-docs.jsonl> --rules <reference-rules.jsonl> --pitfalls <reference-pitfalls.jsonl> [--files <list>] [<file>...]

index runs the whole pipeline: it chooses the docs mode (the installed docs module's
read verb through the drawer, else the repository walk), extracts the TypeScript sources
and the docs corpus, derives GOVERNS, WARNS, COVERS, and the doc DEFINES edges, and
writes the derived JSON store with graph_meta and indexed_files. The repository must sit
inside a contexture drawer. --clean removes the store before the load, so a failed load
leaves none; --clean and --delta refuse together.
index --delta re-reads only the named files, else those newer than the store, plus the
reconciliation's added and removed files; it removes their rows, re-derives the edges,
restamps indexed_files, and prints the delta summary. No dirty file writes nothing.
--no-reconcile keeps the named or newer files alone. --cache-dir keeps the read mode's
materialized corpus under <path>/docs-mount.
query answers the seven clean-dialect queries over the JSON store.
The store defaults to <repo-root>/.contexture/cache/ast-doc-graph/graph.json; --db or
GRAPH_DB overrides it.
A file with a syntax error is never refused: it contributes the parser's recovered rows
(none on a fatal error), with no diagnostic, and the rest of the index proceeds.";

#[derive(Default)]
struct Options {
    root: Option<PathBuf>,
    db: Option<PathBuf>,
    files_list: Option<PathBuf>,
    cache_dir: Option<PathBuf>,
    symbols: Option<PathBuf>,
    edges: Option<PathBuf>,
    docs: Option<PathBuf>,
    rules: Option<PathBuf>,
    pitfalls: Option<PathBuf>,
    docs_root: Option<String>,
    src_root: Option<PathBuf>,
    ctx: Option<PathBuf>,
    module: Option<String>,
    drawer: Option<PathBuf>,
    mount: Option<PathBuf>,
    out: Option<PathBuf>,
    files: Vec<PathBuf>,
    delta: bool,
    clean: bool,
    no_reconcile: bool,
}

fn main() -> ExitCode {
    let args = env::args().skip(1).collect::<Vec<_>>();
    let Some(verb) = args.first() else {
        eprintln!("{USAGE}");
        return ExitCode::from(1);
    };
    if verb == "-h" || verb == "--help" {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    let rest = &args[1..];
    if verb == "help" {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    if verb != "query" && rest.iter().any(|arg| arg == "-h" || arg == "--help") {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    match verb.as_str() {
        "index" => index(rest),
        "load" => load_command(rest),
        "query" => query::run(rest),
        "stats" => stats(rest),
        "compare" => compare_command(rest),
        "docs-walk" => docs_walk(rest),
        "docs-read" => docs_read(rest),
        "docs-compare" => docs_compare(rest),
        other => {
            eprintln!("ast-doc-graph: unknown command '{other}'");
            eprintln!("{USAGE}");
            ExitCode::from(1)
        }
    }
}

fn load_command(args: &[String]) -> ExitCode {
    let options = match parse(args) {
        Ok(options) => options,
        Err(message) => return usage_error(&message),
    };
    full_command(&options, false)
}

/// The shipped `index`: the shell grammar over the one pipeline. A clean full
/// run removes the store after the repository, drawer, source and output checks
/// and before the load, so a pre-load refusal touches no store and a failed
/// load leaves none; a clean delta is the shell's refusal.
fn index(args: &[String]) -> ExitCode {
    if args.len() == 1 && args[0] == "help" {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    let options = match parse(args) {
        Ok(options) => options,
        Err(message) => return usage_error(&message),
    };
    if options.clean && options.delta {
        eprintln!("Error: --clean and --delta cannot be used together.");
        return ExitCode::from(1);
    }
    full_command(&options, options.clean)
}

fn full_command(options: &Options, clean: bool) -> ExitCode {
    if options.delta {
        return delta_command(options);
    }
    let root = match root(options) {
        Ok(root) => root,
        Err(message) => return usage_error(&message),
    };
    let explicit_drawer = options
        .drawer
        .clone()
        .or_else(|| env::var_os("CTX_ROOT").map(PathBuf::from));
    let drawer = match resolve_drawer(&root, explicit_drawer.as_deref()) {
        Ok(drawer) => drawer,
        Err(error) => {
            eprintln!("ast-doc-graph: {error}");
            return ExitCode::from(1);
        }
    };
    let ctx = options
        .ctx
        .clone()
        .or_else(|| env::var_os("CTX_BIN").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("ctx"));
    let docs_root = options
        .docs_root
        .clone()
        .unwrap_or_else(|| "docs".to_string());
    let src_root = match &options.src_root {
        Some(dir) => {
            let candidate = if dir.is_absolute() {
                dir.clone()
            } else {
                root.join(dir)
            };
            match std::fs::canonicalize(&candidate) {
                Ok(canonical) => canonical,
                Err(error) => {
                    eprintln!(
                        "ast-doc-graph: source directory {}: {error}",
                        candidate.display()
                    );
                    return ExitCode::from(1);
                }
            }
        }
        None => root.clone(),
    };
    let db = options
        .db
        .clone()
        .or_else(environ_db)
        .unwrap_or_else(|| default_path(&root));
    let files = match load_files(&root, &src_root, options) {
        Ok(files) => files,
        Err(message) => return usage_error(&message),
    };
    if clean {
        if let Err(error) = std::fs::remove_file(&db) {
            if error.kind() != std::io::ErrorKind::NotFound {
                eprintln!("ast-doc-graph: {}: {error}", db.display());
                return ExitCode::from(2);
            }
        }
    }
    let keep_mount = options.mount.is_some() || options.cache_dir.is_some();
    if !keep_mount {
        sweep_stale_mounts(db.parent().unwrap_or_else(|| Path::new(".")));
    }
    let mount = match (&options.mount, &options.cache_dir) {
        (Some(mount), _) => mount.clone(),
        (None, Some(cache)) => cache.join("docs-mount"),
        (None, None) => db
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join(format!("mount.{}", std::process::id())),
    };
    let request = LoadRequest {
        root: &root,
        drawer: &drawer,
        ctx: &ctx,
        module: options.module.as_deref(),
        src_root: &src_root,
        docs_root: &docs_root,
        files: &files,
        mount: &mount,
    };
    let loaded = load(&request);
    if !keep_mount {
        let _ = std::fs::remove_dir_all(&mount);
    }
    let loaded = match loaded {
        Ok(loaded) => loaded,
        Err(error) => {
            eprintln!("ast-doc-graph: {error}");
            return match error {
                LoadError::NoDrawer { .. } => ExitCode::from(1),
                _ => ExitCode::from(2),
            };
        }
    };
    for (file, count) in &loaded.unitless {
        let noun = if *count == 1 { "entry" } else { "entries" };
        eprintln!(
            "Warning: skipping {count} rule or pitfall {noun} before any @doc line in {file}"
        );
    }
    if let Err(error) = write(&loaded.graph, &db) {
        eprintln!("ast-doc-graph: {error}");
        return ExitCode::from(2);
    }
    println!("@graph_loaded");
    println!("  DATABASE: {}", db.display());
    println!("  FORMAT: {}", loaded.graph.format);
    println!("  MODE: {}", loaded.mode);
    if let Some(module) = &loaded.module {
        println!("  MODULE: {module}");
    }
    if let Some(cache) = &options.cache_dir {
        if loaded.mode.as_str() == "read" {
            println!("  MOUNT: {}", cache.join("docs-mount/docs").display());
        }
    }
    println!("  SOURCES: {}", loaded.graph.sources.len());
    println!("  SYMBOLS: {}", loaded.graph.symbols.len());
    println!("  EDGES: {}", loaded.graph.edges.len());
    for (kind, count) in edge_kinds(&loaded.graph) {
        println!("    {kind}: {count}");
    }
    println!("  DOCS: {}", loaded.graph.docs.len());
    println!("  RULES: {}", loaded.graph.rules.len());
    println!("  PITFALLS: {}", loaded.graph.pitfalls.len());
    println!("  INDEXED_FILES: {}", loaded.graph.indexed_files.len());
    ExitCode::SUCCESS
}

fn delta_command(options: &Options) -> ExitCode {
    let root = match root(options) {
        Ok(root) => root,
        Err(message) => return usage_error(&message),
    };
    let db = options
        .db
        .clone()
        .or_else(environ_db)
        .unwrap_or_else(|| default_path(&root));
    let db = canonical_store(&db);
    if !db.is_file() {
        eprintln!(
            "Error: graph store not found at {} for delta indexing.",
            db.display()
        );
        return ExitCode::from(1);
    }
    let graph = match read(&db) {
        Ok(graph) => graph,
        Err(error) => {
            eprintln!("ast-doc-graph: {error}");
            return ExitCode::from(2);
        }
    };
    let explicit_drawer = options
        .drawer
        .clone()
        .or_else(|| env::var_os("CTX_ROOT").map(PathBuf::from));
    let ctx = options
        .ctx
        .clone()
        .or_else(|| env::var_os("CTX_BIN").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("ctx"));
    let docs_root = options
        .docs_root
        .clone()
        .unwrap_or_else(|| "docs".to_string());
    let explicit_src_root = match &options.src_root {
        Some(dir) => {
            let candidate = if dir.is_absolute() {
                dir.clone()
            } else {
                root.join(dir)
            };
            match std::fs::canonicalize(&candidate) {
                Ok(canonical) => Some(canonical),
                Err(error) => {
                    eprintln!(
                        "ast-doc-graph: source directory {}: {error}",
                        candidate.display()
                    );
                    return ExitCode::from(1);
                }
            }
        }
        None => None,
    };
    let mut files = options
        .files
        .iter()
        .map(|file| file.to_string_lossy().to_string())
        .collect::<Vec<_>>();
    if let Some(list) = &options.files_list {
        match std::fs::read_to_string(list) {
            Ok(text) => files.extend(
                text.lines()
                    .map(str::trim)
                    .filter(|line| !line.is_empty())
                    .map(str::to_string),
            ),
            Err(error) => return usage_error(&format!("{}: {error}", list.display())),
        }
    }
    let keep_mount = options.mount.is_some() || options.cache_dir.is_some();
    let mount = match (&options.mount, &options.cache_dir) {
        (Some(mount), _) => mount.clone(),
        (None, Some(cache)) => cache.join("docs-mount"),
        (None, None) => db
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join(format!("mount.{}", std::process::id())),
    };
    let request = DeltaRequest {
        graph,
        root: &root,
        explicit_drawer: explicit_drawer.as_deref(),
        ctx: &ctx,
        module: options.module.as_deref(),
        explicit_src_root: explicit_src_root.as_deref(),
        docs_root: &docs_root,
        mount: &mount,
        files: &files,
        reconcile: !options.no_reconcile,
        db: &db,
    };
    let result = run_delta(request);
    if !keep_mount {
        let _ = std::fs::remove_dir_all(&mount);
    }
    let delta = match result {
        Ok(delta) => delta,
        Err(error) => {
            eprintln!("Error: {error}");
            return ExitCode::from(error.code() as u8);
        }
    };
    let Some(delta) = delta else {
        return ExitCode::SUCCESS;
    };
    for (file, count) in &delta.unitless {
        let noun = if *count == 1 { "entry" } else { "entries" };
        eprintln!(
            "Warning: skipping {count} rule or pitfall {noun} before any @doc line in {file}"
        );
    }
    for warning in &delta.warnings {
        eprintln!("{warning}");
    }
    if delta.modified_files.is_empty() {
        return ExitCode::SUCCESS;
    }
    if let Err(error) = write(&delta.graph, &db) {
        eprintln!("ast-doc-graph: {error}");
        return ExitCode::from(2);
    }
    println!("@graph_loaded");
    println!("  MODE: delta");
    println!("  DATABASE: {}", db.display());
    println!("  MODIFIED_FILES: {}", delta.modified_files.len());
    for file in &delta.modified_files {
        println!("    {file}");
    }
    println!("  UPDATED_SYMBOLS: {}", delta.updated_symbols);
    println!("  UPDATED_DOCS: {}", delta.updated_docs);
    println!("  UPDATED_RULES: {}", delta.updated_rules);
    println!("  UPDATED_PITFALLS: {}", delta.updated_pitfalls);
    println!("  NEW_EDGES: {}", delta.new_edges);
    for (kind, count) in &delta.edge_kinds {
        println!("    {kind}: {count}");
    }
    println!("  TOTAL_EDGES: {}", delta.total_edges);
    ExitCode::SUCCESS
}

fn stats(args: &[String]) -> ExitCode {
    let options = match parse(args) {
        Ok(options) => options,
        Err(message) => return usage_error(&message),
    };
    let root = match root(&options) {
        Ok(root) => root,
        Err(message) => return usage_error(&message),
    };
    let db = options
        .db
        .clone()
        .or_else(environ_db)
        .unwrap_or_else(|| default_path(&root));
    let graph = match read(&db) {
        Ok(graph) => graph,
        Err(error) => {
            eprintln!("ast-doc-graph: {error}");
            return ExitCode::from(2);
        }
    };
    println!("@graph_stats");
    println!("  STORE: {}", db.display());
    println!("  FORMAT: {}", graph.format);
    println!("  SOURCES: {}", graph.sources.len());
    println!("  SYMBOLS: {}", graph.symbols.len());
    println!("  EDGES: {}", graph.edges.len());
    for (kind, count) in edge_kinds(&graph) {
        println!("    {kind}: {count}");
    }
    ExitCode::SUCCESS
}

fn compare_command(args: &[String]) -> ExitCode {
    let options = match parse(args) {
        Ok(options) => options,
        Err(message) => return usage_error(&message),
    };
    let root = match root(&options) {
        Ok(root) => root,
        Err(message) => return usage_error(&message),
    };
    let (Some(symbols), Some(edges)) = (options.symbols.clone(), options.edges.clone()) else {
        return usage_error("compare needs --symbols <path> and --edges <path>");
    };
    let files = match source_files(&root, &options) {
        Ok(files) => files,
        Err(message) => return usage_error(&message),
    };
    let graph = match extract_graph(&root, &files) {
        Ok(graph) => graph,
        Err(error) => {
            eprintln!("ast-doc-graph: {error}");
            return ExitCode::from(2);
        }
    };
    let reference = match graph::load_reference(&symbols, &edges) {
        Ok(reference) => reference,
        Err(error) => {
            eprintln!("ast-doc-graph: {error}");
            return ExitCode::from(2);
        }
    };
    let comparison = compare(&reference, &graph);
    println!("@graph_compare");
    for line in comparison.summary().lines() {
        println!("  {line}");
    }
    if comparison.exact() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

fn docs_walk(args: &[String]) -> ExitCode {
    let options = match parse(args) {
        Ok(options) => options,
        Err(message) => return usage_error(&message),
    };
    let root = match root(&options) {
        Ok(root) => root,
        Err(message) => return usage_error(&message),
    };
    let files = match docs_files(&root, &options) {
        Ok(files) => files,
        Err(message) => return usage_error(&message),
    };
    println!("@docs_walk");
    println!("  MODE: walk");
    println!("  SOURCES: {}", files.len());
    for file in &files {
        println!("  FILE: {}", relative(&root, file));
    }
    ExitCode::SUCCESS
}

fn docs_read(args: &[String]) -> ExitCode {
    let options = match parse(args) {
        Ok(options) => options,
        Err(message) => return usage_error(&message),
    };
    let root = match root(&options) {
        Ok(root) => root,
        Err(message) => return usage_error(&message),
    };
    let ctx = options
        .ctx
        .clone()
        .or_else(|| env::var_os("CTX_BIN").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("ctx"));
    let drawer = options.drawer.clone().unwrap_or_else(|| root.clone());
    let module = match &options.module {
        Some(module) => module.clone(),
        None => match discover_docs_module(&ctx, &drawer) {
            Some(module) => module,
            None => {
                eprintln!("ast-doc-graph: no installed docs module answers help read");
                return ExitCode::from(1);
            }
        },
    };
    let reader = DocsReader::new(&ctx, &module, &drawer);
    let hashes = match reader.hashes() {
        Ok(hashes) => hashes,
        Err(error) => {
            eprintln!("ast-doc-graph: {error}");
            return ExitCode::from(2);
        }
    };
    println!("@docs_read");
    println!("  MODE: read");
    println!("  MODULE: {module}");
    println!("  DOCS: {}", hashes.len());
    if let Some(out) = &options.out {
        let addresses = hashes
            .iter()
            .map(|hash| hash.address.clone())
            .collect::<Vec<_>>();
        let written = match reader.materialize(&addresses, out) {
            Ok(written) => written,
            Err(error) => {
                eprintln!("ast-doc-graph: {error}");
                return ExitCode::from(2);
            }
        };
        println!("  MOUNT: {}", out.join("docs").display());
        println!("  WRITTEN: {written}");
    } else {
        for hash in &hashes {
            println!("  HASH: {}\t{}", hash.address, hash.sha256);
        }
    }
    ExitCode::SUCCESS
}

fn docs_compare(args: &[String]) -> ExitCode {
    let options = match parse(args) {
        Ok(options) => options,
        Err(message) => return usage_error(&message),
    };
    let root = match root(&options) {
        Ok(root) => root,
        Err(message) => return usage_error(&message),
    };
    let (Some(docs), Some(rules), Some(pitfalls)) = (
        options.docs.clone(),
        options.rules.clone(),
        options.pitfalls.clone(),
    ) else {
        return usage_error("docs-compare needs --docs, --rules, and --pitfalls");
    };
    let docs_root = options
        .docs_root
        .clone()
        .unwrap_or_else(|| "docs".to_string());
    let files = match docs_files(&root, &options) {
        Ok(files) => files,
        Err(message) => return usage_error(&message),
    };
    let extraction = match extract_docs(&root, &files, &docs_root) {
        Ok(extraction) => extraction,
        Err(error) => {
            eprintln!("ast-doc-graph: {error}");
            return ExitCode::from(2);
        }
    };
    for (file, count) in &extraction.unitless {
        let noun = if *count == 1 { "entry" } else { "entries" };
        eprintln!(
            "Warning: skipping {count} rule or pitfall {noun} before any @doc line in {file}"
        );
    }
    let reference = match load_docs_reference(&docs, &rules, &pitfalls) {
        Ok(reference) => reference,
        Err(error) => {
            eprintln!("ast-doc-graph: {error}");
            return ExitCode::from(2);
        }
    };
    let comparison = compare_docs(&reference, &extraction);
    println!("@docs_compare");
    for line in comparison.summary().lines() {
        println!("  {line}");
    }
    if comparison.exact() {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}

/// The docs files a compare or walk reads: the named list, or the walk.
fn docs_files(root: &Path, options: &Options) -> Result<Vec<PathBuf>, String> {
    let mut files = Vec::new();
    if let Some(list) = &options.files_list {
        let names = read_file_list(list).map_err(|error| error.to_string())?;
        files.extend(names.iter().map(|name| root.join(name)));
    }
    files.extend(options.files.iter().map(|file| {
        if file.is_absolute() {
            file.clone()
        } else {
            root.join(file)
        }
    }));
    if files.is_empty() {
        files = walk_corpus(root);
    }
    Ok(files)
}

fn relative(root: &Path, file: &Path) -> String {
    graph::relative_path(root, file)
}

/// Every long option the parser accepts with a value; the one table the
/// unknown-option refusal and the value read share.
const KNOWN_OPTIONS: [&str; 20] = [
    "--root",
    "--repo-root",
    "--db",
    "--files",
    "--file-list",
    "--file",
    "--cache-dir",
    "--symbols",
    "--edges",
    "--docs",
    "--rules",
    "--pitfalls",
    "--docs-root",
    "--src-root",
    "--src-dir",
    "--ctx",
    "--module",
    "--drawer",
    "--mount",
    "--out",
];

fn parse(args: &[String]) -> Result<Options, String> {
    let mut options = Options::default();
    let mut index = 0;
    while index < args.len() {
        let arg = &args[index];
        if arg == "--" {
            options
                .files
                .extend(args[index + 1..].iter().map(PathBuf::from));
            break;
        }
        if arg == "--delta" {
            options.delta = true;
            index += 1;
            continue;
        }
        if arg == "--clean" {
            options.clean = true;
            index += 1;
            continue;
        }
        if arg == "--no-reconcile" {
            options.no_reconcile = true;
            index += 1;
            continue;
        }
        if arg == "--file" || arg == "--file-list" {
            index += 1;
            let Some(value) = args.get(index) else {
                return Err(format!("{arg} needs a value"));
            };
            match arg.as_str() {
                "--file" => options.files.push(PathBuf::from(value)),
                _ => options.files_list = Some(PathBuf::from(value)),
            }
            index += 1;
            continue;
        }
        if let Some((name, value)) = arg.split_once('=') {
            set_option(&mut options, name, value)?;
        } else if arg.starts_with("--") {
            let name = arg.as_str();
            if !KNOWN_OPTIONS.contains(&name) {
                return Err(format!("unknown option '{name}'"));
            }
            index += 1;
            let Some(value) = args.get(index) else {
                return Err(format!("{name} needs a value"));
            };
            set_option(&mut options, name, value)?;
        } else {
            options.files.push(PathBuf::from(arg));
        }
        index += 1;
    }
    Ok(options)
}

fn set_option(options: &mut Options, name: &str, value: &str) -> Result<(), String> {
    match name {
        "--root" | "--repo-root" => options.root = Some(PathBuf::from(value)),
        "--db" => options.db = (!value.is_empty()).then(|| PathBuf::from(value)),
        "--file" => options.files.push(PathBuf::from(value)),
        "--files" | "--file-list" => options.files_list = Some(PathBuf::from(value)),
        "--cache-dir" => options.cache_dir = Some(PathBuf::from(value)),
        "--symbols" => options.symbols = Some(PathBuf::from(value)),
        "--edges" => options.edges = Some(PathBuf::from(value)),
        "--docs" => options.docs = Some(PathBuf::from(value)),
        "--rules" => options.rules = Some(PathBuf::from(value)),
        "--pitfalls" => options.pitfalls = Some(PathBuf::from(value)),
        "--docs-root" => options.docs_root = Some(value.to_string()),
        "--src-root" | "--src-dir" => options.src_root = Some(PathBuf::from(value)),
        "--ctx" => options.ctx = Some(PathBuf::from(value)),
        "--module" => options.module = Some(value.to_string()),
        "--drawer" => options.drawer = Some(PathBuf::from(value)),
        "--mount" => options.mount = Some(PathBuf::from(value)),
        "--out" => options.out = Some(PathBuf::from(value)),
        other => return Err(format!("unknown option '{other}'")),
    }
    Ok(())
}

fn root(options: &Options) -> Result<PathBuf, String> {
    let root = match &options.root {
        Some(root) => root.clone(),
        None => env::current_dir().map_err(|error| format!("no working folder: {error}"))?,
    };
    std::fs::canonicalize(&root).map_err(|error| format!("{}: {error}", root.display()))
}

fn source_files(root: &Path, options: &Options) -> Result<Vec<PathBuf>, String> {
    let mut files = Vec::new();
    if let Some(list) = &options.files_list {
        let names = read_file_list(list).map_err(|error| error.to_string())?;
        files.extend(names.iter().map(|name| root.join(name)));
    }
    files.extend(options.files.iter().map(|file| {
        if file.is_absolute() {
            file.clone()
        } else {
            root.join(file)
        }
    }));
    if files.is_empty() {
        return Err("no source files: pass a --files list or file paths".to_string());
    }
    Ok(files)
}

/// The loader's sources: the named files, else every TS source under the scan
/// root with the shell index's folders pruned.
fn load_files(root: &Path, src_root: &Path, options: &Options) -> Result<Vec<PathBuf>, String> {
    let mut files = Vec::new();
    if let Some(list) = &options.files_list {
        let names = read_file_list(list).map_err(|error| error.to_string())?;
        files.extend(names.iter().map(|name| root.join(name)));
    }
    files.extend(options.files.iter().map(|file| {
        if file.is_absolute() {
            file.clone()
        } else {
            root.join(file)
        }
    }));
    if files.is_empty() {
        files = discover_sources(src_root);
    }
    Ok(files)
}

/// A killed run leaves its `mount.<pid>` folder beside the store; a later run
/// removes the ones older than an hour.
fn sweep_stale_mounts(folder: &Path) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let file_name = entry.file_name();
        let name = file_name.to_string_lossy();
        let Some(pid) = name.strip_prefix("mount.") else {
            continue;
        };
        if pid.is_empty() || !pid.chars().all(|character| character.is_ascii_digit()) {
            continue;
        }
        let Ok(modified) = entry.metadata().and_then(|metadata| metadata.modified()) else {
            continue;
        };
        if modified
            .elapsed()
            .map(|age| age >= std::time::Duration::from_secs(3600))
            .unwrap_or(false)
        {
            let _ = std::fs::remove_dir_all(entry.path());
        }
    }
}

fn environ_db() -> Option<PathBuf> {
    // an empty GRAPH_DB reads as unset, as the shell's `${GRAPH_DB:-}` did and
    // as an empty --db does
    env::var_os("GRAPH_DB")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

/// The shell driver's store path: the parent's real path joined to the file
/// name, so a relative `--db` still prints as the absolute path the shell's
/// summary names and its missing-store refusal quotes.
fn canonical_store(path: &Path) -> PathBuf {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let parent = if parent.as_os_str().is_empty() {
        Path::new(".")
    } else {
        parent
    };
    let Ok(folder) = std::fs::canonicalize(parent) else {
        return path.to_path_buf();
    };
    match path.file_name() {
        Some(name) => folder.join(name),
        None => path.to_path_buf(),
    }
}

fn edge_kinds(graph: &Graph) -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    for edge in &graph.edges {
        *counts.entry(edge.kind.clone()).or_insert(0) += 1;
    }
    counts
}

fn usage_error(message: &str) -> ExitCode {
    eprintln!("ast-doc-graph: {message}");
    eprintln!("{USAGE}");
    ExitCode::from(1)
}
