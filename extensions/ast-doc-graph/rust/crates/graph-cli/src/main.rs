//! The ast-doc-graph binary. Phase 0 serves three commands: `index` writes the
//! derived JSON store, `stats` reads it back, and `compare` runs the exact
//! parity comparator against the TypeScript extractor's reference JSONL.

use std::collections::BTreeMap;
use std::env;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use graph::{compare, default_path, extract_graph, read, read_file_list, write, Graph};

const USAGE: &str = "usage:
  ast-doc-graph index --root <root> [--db <path>] [--files <list>] [<file>...]
  ast-doc-graph stats [--root <root>] [--db <path>]
  ast-doc-graph compare --root <root> --symbols <reference-symbols.jsonl> --edges <reference-edges.jsonl> [--files <list>] [<file>...]

index extracts the named files and writes the derived JSON store.
stats reads a store whole and prints its counts; with no --db or GRAPH_DB it reads
the default store under --root, else the working folder.
compare extracts the same files and checks every symbol field and edge exactly.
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
