//! `ctx docs search "<term>" [--repo=<repo>] [--type=<type>] [--mode=exact] [--limit=N]
//! [--json]`: the corpus entities by one exact rule, one row per matching entity.

use std::ffi::OsString;

use docs_core::corpus;
use docs_core::entity;

use crate::env;

const USAGE: &str = "Usage: ctx docs search \"<term>\" [--repo=<repo>] [--type=<type>] [--mode=exact] [--limit=N] [--json]";

const TYPES: &[&str] = &[
    "rule",
    "responsibility",
    "contract",
    "pitfall",
    "caveat",
    "entry",
    "doc",
];

struct Args {
    query: String,
    set: bool,
    repo: String,
    ty: String,
    mode: String,
    limit: String,
    json: bool,
}

pub fn run(argv: &[OsString]) -> i32 {
    let verb_name = env::verb("search");
    let Some(args) = parse(&verb_name, argv) else {
        return 1;
    };
    if !args.set {
        write_err(USAGE);
        return 1;
    }
    let mut none = false;
    let fanout = std::env::var("CTX_SEARCH_FANOUT").is_ok_and(|v| v == "1");
    if !TYPES.contains(&args.ty.as_str()) && !args.ty.is_empty() {
        if fanout {
            none = true;
        } else {
            return refuse(
                &verb_name,
                &format!("unknown type '{}' (rule, responsibility, contract, pitfall, caveat, entry, doc)", args.ty),
            );
        }
    }
    let mode = args.mode.clone();
    if mode != "exact" {
        if mode.is_empty()
            || !mode.chars().next().is_some_and(|c| c.is_ascii_lowercase())
            || !mode
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '-')
        {
            return refuse(&verb_name, &format!("malformed mode '{mode}'"));
        }
        if !fanout {
            return env::refuse_line(
                &verb_name,
                1,
                &format!(
                    "mode '{mode}' cannot be answered by the docs search; answerable modes: exact (ERR_CAPABILITY_UNSUPPORTED)"
                ),
            );
        }
    }
    // the shell's order: the query, the limit, the type, the mode, then the repo
    if !args.repo.is_empty() && !docs_core::model::key_valid(args.repo.as_bytes()) {
        return refuse(&verb_name, &format!("malformed repo: {}", args.repo));
    }
    let limit = match args.limit.parse::<usize>() {
        Ok(limit) => limit,
        Err(_) => usize::MAX,
    };
    let grammar = match env::grammar(&verb_name, &env_module()) {
        Ok(grammar) => grammar,
        Err(rc) => return rc,
    };
    let required = match env::require("search") {
        Ok(required) => required,
        Err(rc) => return rc,
    };
    let state = match required.open() {
        Ok(state) => state,
        Err(rc) => return rc,
    };
    let items = match corpus::scan(&state.doorway, &grammar) {
        Ok(items) => items,
        Err(e) => return env::load_error(&verb_name, &e),
    };
    let selected: Vec<corpus::Item> = if args.repo.is_empty() {
        items
    } else {
        items
            .into_iter()
            .filter(|item| corpus::in_repo(&item.key, args.repo.as_bytes()))
            .collect()
    };
    if !args.repo.is_empty() && selected.is_empty() {
        return env::refuse_line(
            &verb_name,
            1,
            &format!("no such repo: {} (ERR_ENTITY_NOT_FOUND)", args.repo),
        );
    }
    if selected.is_empty() {
        none = true;
    }
    let docs: Vec<(Vec<u8>, Vec<u8>)> = if none {
        Vec::new()
    } else {
        selected
            .into_iter()
            .map(|item| (item.key, item.bytes))
            .collect()
    };
    let module = env::module_name();
    let found = entity::search(
        &docs,
        &grammar,
        args.query.as_bytes(),
        args.ty.as_bytes(),
        limit,
        module.as_bytes(),
    );
    let out = if args.json {
        entity::render_json(&found, args.query.as_bytes())
    } else {
        entity::render_text(&found, args.query.as_bytes(), module.as_bytes())
    };
    env::out(&out);
    0
}

fn env_module() -> std::path::PathBuf {
    env::module_path().unwrap_or_default()
}

fn parse(verb_name: &str, argv: &[OsString]) -> Option<Args> {
    let mut out = Args {
        query: String::new(),
        set: false,
        repo: String::new(),
        ty: String::new(),
        mode: "exact".to_string(),
        limit: "20".to_string(),
        json: false,
    };
    for arg in argv.iter().map(|a| a.to_string_lossy().into_owned()) {
        let arg = arg.as_str();
        if let Some(v) = arg.strip_prefix("--repo=") {
            out.repo = v.to_string();
        } else if let Some(v) = arg.strip_prefix("--type=") {
            out.ty = v.to_string();
        } else if let Some(v) = arg.strip_prefix("--mode=") {
            out.mode = v.to_string();
        } else if let Some(v) = arg.strip_prefix("--limit=") {
            out.limit = v.to_string();
        } else if arg == "--json" {
            out.json = true;
        } else if arg.starts_with('-') {
            refuse(
                verb_name,
                &format!("unknown option '{arg}' (the --flag=value forms: --repo=, --type=, --mode=, --limit=, and --json)"),
            );
            return None;
        } else if out.set {
            refuse(
                verb_name,
                &format!("unexpected argument '{arg}' (one query)"),
            );
            return None;
        } else {
            out.query = arg.to_string();
            out.set = true;
        }
    }
    if !out.set {
        return Some(out);
    }
    if out.query.contains('\r') {
        refuse(verb_name, "a carriage return in the query");
        return None;
    }
    if out.query.contains('\n') {
        refuse(verb_name, "a newline in the query (one line)");
        return None;
    }
    if out.query.chars().all(is_space) {
        refuse(verb_name, "empty query");
        return None;
    }
    if out.limit.is_empty()
        || !out.limit.chars().all(|c| c.is_ascii_digit())
        || out.limit.starts_with('0')
    {
        refuse(
            verb_name,
            &format!("--limit takes a positive whole number: '{}'", out.limit),
        );
        return None;
    }
    Some(out)
}

fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\u{0b}' | '\u{0c}' | '\r')
}

fn refuse(verb_name: &str, message: &str) -> i32 {
    env::refuse_line(verb_name, 1, &format!("{message} (ERR_INVALID_ARGUMENT)"))
}

fn write_err(line: &str) {
    let _ = std::io::Write::write_all(&mut std::io::stderr(), format!("{line}\n").as_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_blank_query_reads_only_spaces() {
        assert!(is_space(' '));
        assert!(is_space('\u{0b}'));
        assert!(!is_space('x'));
    }
}
