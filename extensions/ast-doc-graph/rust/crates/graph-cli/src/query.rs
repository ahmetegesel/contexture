//! The `query` verb: the seven clean-dialect answers over the derived JSON
//! store, ported from the shell's `graph-query` before the 1.8.0 cutover.
//!
//! The grammar is the shell's: seven subcommands, `--db` and `--depth` in both
//! the space and `=` forms, `--no-sync`, the target as the first positional
//! word after the subcommand, and the same refusals. Every query first runs the
//! zero-daemon freshness check, exactly as the shell's `graph-query` did before the cutover.

use std::env;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use graph::{
    callees, callers, check_and_sync, default_path, format_score, pitfalls, read, rules, search,
    symbol, JitRequest, Stats, DEFAULT_DEPTH,
};

const USAGE: &str = "ast-doc-graph query: the graph retrieval CLI
The seven graph queries over the derived JSON store

Usage:
  ast-doc-graph query symbol <name> [--depth N] [--db <path>] [--no-sync]
  ast-doc-graph query search \"<query>\" [--db <path>] [--no-sync]
  ast-doc-graph query callers <name> [--depth N] [--db <path>] [--no-sync]
  ast-doc-graph query callees <name> [--depth N] [--db <path>] [--no-sync]
  ast-doc-graph query rules <name> [--db <path>] [--no-sync]
  ast-doc-graph query pitfalls <name> [--db <path>] [--no-sync]
  ast-doc-graph query stats [--db <path>] [--no-sync]

Subcommands:
  symbol    Display symbol definition, callers, callees, docs, rules, and pitfalls
  search    Dual search across documentation rules and code symbols
  callers   Recursive upstream call graph query up to depth N
  callees   Recursive downstream call graph query up to depth N
  rules     Display contract rules governing the symbol
  pitfalls  Display documented pitfalls and anti-patterns for the symbol
  stats     Display aggregate store entity and relationship counts

Options:
  --db <path>    Path to the graph store (default: $GRAPH_DB or
                 .contexture/cache/ast-doc-graph/graph.json under the working folder)
  --depth N      Traversal depth limit for recursive queries (default: 5)
  --no-sync      Bypass the freshness check and its inline delta
  --help, -h     Display this usage manual";

const SUBCOMMANDS: [&str; 7] = [
    "symbol", "search", "callers", "callees", "rules", "pitfalls", "stats",
];

struct Options {
    command: Option<String>,
    target: Option<String>,
    db: Option<PathBuf>,
    depth: usize,
    depth_label: String,
    no_sync: bool,
}

/// Run the `query` verb with the words after it.
pub fn run(args: &[String]) -> ExitCode {
    let options = match parse(args) {
        Ok(options) => options,
        Err(message) => return refuse(&message),
    };
    if options.command.is_none() && options.target.is_some() {
        let target = options.target.as_deref().unwrap_or_default();
        return refuse(&format!(
            "unknown subcommand: {target} (known: {})",
            SUBCOMMANDS.join(", ")
        ));
    }
    let Some(command) = options.command.as_deref() else {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    };
    if command == "--help" || command == "-h" {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    let db = options
        .db
        .clone()
        .or_else(|| {
            env::var_os("GRAPH_DB")
                .filter(|value| !value.is_empty())
                .map(PathBuf::from)
        })
        .unwrap_or_else(|| default_path(&working_folder()));
    if !db.is_file() {
        return refuse(&format!(
            "graph store not found at: {}. Specify --db <path> or set GRAPH_DB.",
            db.display()
        ));
    }
    let graph = match read(&db) {
        Ok(graph) => graph,
        Err(error) => {
            eprintln!("ast-doc-graph: {error}");
            return ExitCode::from(2);
        }
    };
    let cwd = working_folder();
    let ctx = env::var_os("CTX_BIN")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("ctx"));
    let ctx_root = env::var_os("CTX_ROOT")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from);
    let jit = check_and_sync(&JitRequest {
        graph: &graph,
        db: &db,
        cwd: &cwd,
        ctx: &ctx,
        ctx_root: ctx_root.as_deref(),
        module: None,
        no_sync: options.no_sync,
    });
    for notice in &jit.notices {
        eprintln!("{notice}");
    }
    let graph = jit.answer(&graph);
    let target = options.target.as_deref().unwrap_or_default();
    match command {
        "symbol" => {
            if target.is_empty() {
                return refuse("symbol requires a target symbol name or qname.");
            }
            match symbol(graph, target, options.depth) {
                Some(answer) => {
                    print!("{}", render_symbol(&answer, &options.depth_label));
                    ExitCode::SUCCESS
                }
                None => {
                    println!("@symbol {target}");
                    println!("  status: NOT_FOUND");
                    ExitCode::from(1)
                }
            }
        }
        "callers" => {
            if target.is_empty() {
                return refuse("callers requires a target symbol name or qname.");
            }
            let answer = callers(graph, target, options.depth);
            print!(
                "{}",
                render_traversal(&answer.target, &answer.calls, &options.depth_label, true)
            );
            ExitCode::SUCCESS
        }
        "callees" => {
            if target.is_empty() {
                return refuse("callees requires a target symbol name or qname.");
            }
            let answer = callees(graph, target, options.depth);
            print!(
                "{}",
                render_traversal(&answer.target, &answer.calls, &options.depth_label, false)
            );
            ExitCode::SUCCESS
        }
        "rules" => {
            if target.is_empty() {
                return refuse("rules requires a target symbol name or qname.");
            }
            let answer = rules(graph, target);
            print!("{}", render_rules(&answer.target, &answer.rules));
            ExitCode::SUCCESS
        }
        "pitfalls" => {
            if target.is_empty() {
                return refuse("pitfalls requires a target symbol name or qname.");
            }
            let answer = pitfalls(graph, target);
            print!("{}", render_pitfalls(&answer.target, &answer.pitfalls));
            ExitCode::SUCCESS
        }
        "search" => {
            if target.is_empty() {
                return refuse("search requires a query string.");
            }
            let answer = search(graph, target);
            print!("{}", render_search(target, &answer));
            ExitCode::SUCCESS
        }
        "stats" => {
            print!("{}", render_stats(&Stats::of(graph), &db));
            ExitCode::SUCCESS
        }
        other => refuse(&format!(
            "unknown subcommand: {other} (known: {})",
            SUBCOMMANDS.join(", ")
        )),
    }
}

fn working_folder() -> PathBuf {
    env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

fn refuse(message: &str) -> ExitCode {
    eprintln!("Error: {message}");
    ExitCode::from(1)
}

fn parse(args: &[String]) -> Result<Options, String> {
    let mut options = Options {
        command: None,
        target: None,
        db: None,
        depth: DEFAULT_DEPTH,
        depth_label: DEFAULT_DEPTH.to_string(),
        no_sync: false,
    };
    let mut index = 0;
    while index < args.len() {
        let arg = &args[index];
        if let Some(value) = arg.strip_prefix("--db=") {
            // an empty value falls back to $GRAPH_DB or the default, as the shell did
            options.db = (!value.is_empty()).then(|| PathBuf::from(value));
            index += 1;
            continue;
        }
        if arg == "--db" {
            let Some(value) = args.get(index + 1) else {
                return Err("--db requires a path argument".to_string());
            };
            options.db = (!value.is_empty()).then(|| PathBuf::from(value));
            index += 2;
            continue;
        }
        if let Some(value) = arg.strip_prefix("--depth=") {
            options.depth = parse_depth(value)?;
            options.depth_label = value.to_string();
            index += 1;
            continue;
        }
        if arg == "--depth" {
            let Some(value) = args.get(index + 1) else {
                return Err("--depth requires an integer argument".to_string());
            };
            options.depth = parse_depth(value)?;
            options.depth_label = value.clone();
            index += 2;
            continue;
        }
        if arg == "--no-sync" {
            options.no_sync = true;
            index += 1;
            continue;
        }
        if options.command.is_none()
            && (SUBCOMMANDS.contains(&arg.as_str()) || arg == "--help" || arg == "-h")
        {
            options.command = Some(arg.clone());
        } else if options.target.is_none() {
            options.target = Some(arg.clone());
        }
        index += 1;
    }
    Ok(options)
}

/// Parse the shell's depth grammar: a positive integer with no leading zero.
/// The shell accepts any number of digits; a value past `usize` bounds the walk
/// at the largest depth and keeps its text for the heading.
fn parse_depth(value: &str) -> Result<usize, String> {
    let valid = !value.is_empty()
        && value
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_digit() && c != '0')
        && value.chars().all(|c| c.is_ascii_digit());
    if !valid {
        return Err("--depth must be a positive integer.".to_string());
    }
    Ok(value.parse::<usize>().unwrap_or(usize::MAX))
}

fn clean(value: &str) -> String {
    value.replace(['\n', '\t'], " ")
}

fn render_symbol(answer: &graph::SymbolAnswer<'_>, depth: &str) -> String {
    let symbol = answer.symbol;
    let mut out = String::new();
    let _ = writeln!(out, "@symbol {}", symbol.qname);
    let _ = writeln!(out, "  ID: {}", symbol.id);
    let _ = writeln!(out, "  KIND: {}", symbol.kind);
    let _ = writeln!(
        out,
        "  LOCATION: {}:{}-{}",
        symbol.file, symbol.line_start, symbol.line_end
    );
    if let Some(signature) = symbol
        .signature
        .as_deref()
        .filter(|value| !value.is_empty())
    {
        let _ = writeln!(out, "  SIGNATURE: {signature}");
    }
    if let Some(docstring) = symbol
        .docstring
        .as_deref()
        .filter(|value| !value.is_empty())
    {
        let _ = writeln!(out, "  DOCSTRING: {docstring}");
    }
    let _ = writeln!(out);
    let _ = writeln!(out, "@callers (depth: {depth})");
    render_calls(&mut out, &answer.callers);
    let _ = writeln!(out);
    let _ = writeln!(out, "@callees (depth: {depth})");
    render_calls(&mut out, &answer.callees);
    let _ = writeln!(out);
    let _ = writeln!(out, "@governing_docs");
    if answer.docs.is_empty() {
        let _ = writeln!(out, "  none");
    } else {
        for doc in &answer.docs {
            let _ = writeln!(out, "  doc: {} ({}, repo: {})", doc.id, doc.kind, doc.repo);
            let _ = writeln!(out, "    SUMMARY: {}", clean(&doc.summary));
        }
    }
    let _ = writeln!(out);
    let _ = writeln!(out, "@governing_rules");
    if answer.rules.is_empty() {
        let _ = writeln!(out, "  none");
    } else {
        for rule in &answer.rules {
            let _ = writeln!(out, "  rule: {} (doc: {})", rule.id, rule.doc_id);
            let _ = writeln!(out, "    STATEMENT: {}", clean(&rule.statement));
            if let Some(detail) = rule.detail.as_deref().filter(|value| !value.is_empty()) {
                let _ = writeln!(out, "    DETAIL: {}", clean(detail));
            }
            if let Some(anti) = rule.anti.as_deref().filter(|value| !value.is_empty()) {
                let _ = writeln!(out, "    ANTI: {}", clean(anti));
            }
            if let Some(good) = rule.good.as_deref().filter(|value| !value.is_empty()) {
                let _ = writeln!(out, "    GOOD: {}", clean(good));
            }
        }
    }
    let _ = writeln!(out);
    let _ = writeln!(out, "@associated_pitfalls");
    if answer.pitfalls.is_empty() {
        let _ = writeln!(out, "  none");
    } else {
        for pitfall in &answer.pitfalls {
            let _ = writeln!(
                out,
                "  pitfall: {} [severity: {}, type: {}] (doc: {})",
                pitfall.id, pitfall.severity, pitfall.pitfall_type, pitfall.doc_id
            );
            let _ = writeln!(out, "    STATEMENT: {}", clean(&pitfall.statement));
            if let Some(trigger) = pitfall.trigger.as_deref().filter(|value| !value.is_empty()) {
                let _ = writeln!(out, "    TRIGGER: {}", clean(trigger));
            }
        }
    }
    out
}

fn render_calls(out: &mut String, calls: &[graph::Call]) {
    if calls.is_empty() {
        let _ = writeln!(out, "  none");
        return;
    }
    for call in calls {
        match (&call.file, call.line) {
            (Some(file), Some(line)) if !file.is_empty() && line != 0 => {
                let _ = writeln!(out, "  [{}] {} ({}:{})", call.depth, call.qname, file, line);
            }
            _ => {
                let _ = writeln!(out, "  [{}] {}", call.depth, call.qname);
            }
        }
    }
}

fn render_traversal(target: &str, calls: &[graph::Call], depth: &str, upstream: bool) -> String {
    let mut out = String::new();
    let heading = if upstream { "@callers" } else { "@callees" };
    let _ = writeln!(out, "{heading} {target} (depth: {depth})");
    render_calls(&mut out, calls);
    out
}

fn render_rules(target: &str, rules: &[&graph::DocRule]) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "@rules {target}");
    if rules.is_empty() {
        let _ = writeln!(out, "  none");
    } else {
        for rule in rules {
            let _ = writeln!(out, "  rule: {} (doc: {})", rule.id, rule.doc_id);
            let _ = writeln!(out, "    STATEMENT: {}", clean(&rule.statement));
            if let Some(detail) = rule.detail.as_deref().filter(|value| !value.is_empty()) {
                let _ = writeln!(out, "    DETAIL: {}", clean(detail));
            }
            if let Some(anti) = rule.anti.as_deref().filter(|value| !value.is_empty()) {
                let _ = writeln!(out, "    ANTI: {}", clean(anti));
            }
            if let Some(good) = rule.good.as_deref().filter(|value| !value.is_empty()) {
                let _ = writeln!(out, "    GOOD: {}", clean(good));
            }
        }
    }
    out
}

fn render_pitfalls(target: &str, pitfalls: &[&graph::DocPitfall]) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "@pitfalls {target}");
    if pitfalls.is_empty() {
        let _ = writeln!(out, "  none");
    } else {
        for pitfall in pitfalls {
            let _ = writeln!(
                out,
                "  pitfall: {} [severity: {}, type: {}] (doc: {})",
                pitfall.id, pitfall.severity, pitfall.pitfall_type, pitfall.doc_id
            );
            let _ = writeln!(out, "    STATEMENT: {}", clean(&pitfall.statement));
            if let Some(trigger) = pitfall.trigger.as_deref().filter(|value| !value.is_empty()) {
                let _ = writeln!(out, "    TRIGGER: {}", clean(trigger));
            }
        }
    }
    out
}

fn render_search(query: &str, answer: &graph::SearchAnswer<'_>) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "@search_results (query: \"{query}\")");
    let _ = writeln!(out);
    let _ = writeln!(out, "@doc_matches");
    if answer.docs.is_empty() {
        let _ = writeln!(out, "  none");
    } else {
        for hit in &answer.docs {
            let _ = writeln!(
                out,
                "  [{}] {} (doc: {}, score: {})",
                hit.entity_type,
                hit.entity_id,
                hit.doc_id,
                format_score(hit.score)
            );
            let _ = writeln!(out, "    TITLE: {}", hit.title);
            if !hit.snippet.is_empty() {
                let _ = writeln!(out, "    SNIPPET: {}", hit.snippet);
            }
            if !hit.linked.is_empty() {
                let _ = writeln!(out, "    LINKED_SYMBOLS: {}", hit.linked.join(", "));
            }
        }
    }
    let _ = writeln!(out);
    let _ = writeln!(out, "@symbol_matches");
    if answer.symbols.is_empty() {
        let _ = writeln!(out, "  none");
    } else {
        for hit in &answer.symbols {
            let symbol = hit.symbol;
            let _ = writeln!(
                out,
                "  {} ({}, {}:{})",
                symbol.qname, symbol.kind, symbol.file, symbol.line_start
            );
            if let Some(signature) = symbol
                .signature
                .as_deref()
                .filter(|value| !value.is_empty())
            {
                let _ = writeln!(out, "    SIGNATURE: {signature}");
            }
            if !hit.governed_by.is_empty() {
                let _ = writeln!(out, "    GOVERNED_BY: {}", hit.governed_by.join(", "));
            }
        }
    }
    out
}

fn render_stats(stats: &Stats, db: &Path) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "@graph_stats");
    let _ = writeln!(out, "  DATABASE: {}", db.display());
    let _ = writeln!(out, "  SYMBOLS: {}", stats.symbols);
    let _ = writeln!(out, "  EDGES: {}", stats.edges);
    for (kind, count) in &stats.edge_kinds {
        let _ = writeln!(out, "    {kind}: {count}");
    }
    let _ = writeln!(out, "  DOCS: {}", stats.docs);
    let _ = writeln!(out, "  RULES: {}", stats.rules);
    let _ = writeln!(out, "  PITFALLS: {}", stats.pitfalls);
    out
}
