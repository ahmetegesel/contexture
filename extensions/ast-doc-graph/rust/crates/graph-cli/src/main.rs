//! The ast-doc-graph binary. Phase 0 serves three commands: `index` writes the
//! derived JSON store, `stats` reads it back, and `compare` runs the exact
//! parity comparator against the TypeScript extractor's reference JSONL. Phase 2
//! adds the docs side: `docs-walk` lists the markdown fallback, `docs-read` answers
//! through the installed docs module's read verb, and `docs-compare` checks the
//! docs extractor against the oracle's docs, rules, and pitfalls JSONL.

use std::collections::BTreeMap;
use std::env;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use graph::{
    compare, compare_docs, default_path, discover_docs_module, extract_docs, extract_graph,
    load_docs_reference, read, read_file_list, walk_corpus, write, DocsReader, Graph,
};

const USAGE: &str = "usage:
  ast-doc-graph index --root <root> [--db <path>] [--files <list>] [<file>...]
  ast-doc-graph stats [--root <root>] [--db <path>]
  ast-doc-graph compare --root <root> --symbols <reference-symbols.jsonl> --edges <reference-edges.jsonl> [--files <list>] [<file>...]
  ast-doc-graph docs-walk --root <root> [<file>...]
  ast-doc-graph docs-read --root <root> [--drawer <path>] [--ctx <path>] [--module <name>] [--out <dir>]
  ast-doc-graph docs-compare --root <root> [--docs-root <folder>] --docs <reference-docs.jsonl> --rules <reference-rules.jsonl> --pitfalls <reference-pitfalls.jsonl> [--files <list>] [<file>...]

index extracts the named files and writes the derived JSON store.
stats reads a store whole and prints its counts; with no --db or GRAPH_DB it reads
the default store under --root, else the working folder.
compare extracts the same files and checks every symbol field and edge exactly.
docs-walk lists the markdown the walk mode reads: the repository's docs folder whole
when it exists, else the repository root with the shell index's folders pruned.
docs-read answers through the docs module's read verb: the hash list, and with --out
each doc's exact bytes at its logical address under <out>/docs. --drawer names the
workspace root holding the install record (default: --root), the drawer the shell
index reads while --root names the repository it indexes.
docs-compare parses the docs files (the walk list when none are named) and checks
every doc, rule, and pitfall field exactly.
A file with a syntax error is never refused: it contributes the parser's
recovered rows (none on a fatal error), with no diagnostic, as the compiler API
extractor behaves.";

#[derive(Default)]
struct Options {
    root: Option<PathBuf>,
    db: Option<PathBuf>,
    files_list: Option<PathBuf>,
    symbols: Option<PathBuf>,
    edges: Option<PathBuf>,
    docs: Option<PathBuf>,
    rules: Option<PathBuf>,
    pitfalls: Option<PathBuf>,
    docs_root: Option<String>,
    ctx: Option<PathBuf>,
    module: Option<String>,
    drawer: Option<PathBuf>,
    out: Option<PathBuf>,
    files: Vec<PathBuf>,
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
    if rest.iter().any(|arg| arg == "-h" || arg == "--help") {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    match verb.as_str() {
        "index" => index(rest),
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

fn index(args: &[String]) -> ExitCode {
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
    if let Err(error) = write(&graph, &db) {
        eprintln!("ast-doc-graph: {error}");
        return ExitCode::from(2);
    }
    println!("@graph_loaded");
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
        if let Some((name, value)) = arg.split_once('=') {
            set_option(&mut options, name, value)?;
        } else if arg.starts_with("--") {
            let name = arg.as_str();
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
        "--root" => options.root = Some(PathBuf::from(value)),
        "--db" => options.db = Some(PathBuf::from(value)),
        "--files" => options.files_list = Some(PathBuf::from(value)),
        "--symbols" => options.symbols = Some(PathBuf::from(value)),
        "--edges" => options.edges = Some(PathBuf::from(value)),
        "--docs" => options.docs = Some(PathBuf::from(value)),
        "--rules" => options.rules = Some(PathBuf::from(value)),
        "--pitfalls" => options.pitfalls = Some(PathBuf::from(value)),
        "--docs-root" => options.docs_root = Some(value.to_string()),
        "--ctx" => options.ctx = Some(PathBuf::from(value)),
        "--module" => options.module = Some(value.to_string()),
        "--drawer" => options.drawer = Some(PathBuf::from(value)),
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

fn environ_db() -> Option<PathBuf> {
    env::var_os("GRAPH_DB").map(PathBuf::from)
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
