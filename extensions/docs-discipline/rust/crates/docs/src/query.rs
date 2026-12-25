//! `ctx docs query`: the retrieval CLI over the corpus, the index, a projection, a section, the
//! owner, the rules, the pitfalls, the edges, or one entry's raw lines (`--entry`).

use std::ffi::OsString;

use docs_core::corpus;
use docs_core::edit;
use docs_core::model::key_valid;
use docs_core::query::{self, Spec};

use crate::env;

/// The wrapper's own messages, hardcoded as the shell wrapper worded them.
const LABEL: &str = "ctx docs query";

const USAGE: &[&str] = &[
    "Usage: ctx docs query <repo> <slug> | --file <path> | --rules | --pitfalls | --index",
    "help: ctx docs help query",
];

#[derive(Default)]
struct Args {
    mode: String,
    repo: String,
    slug: String,
    section: String,
    file: String,
    category: String,
    severity: String,
    channel: String,
    entry: String,
}

pub fn run(argv: &[OsString]) -> i32 {
    let verb_name = env::verb("query");
    let args = argv
        .iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    if args.is_empty() {
        for line in USAGE {
            raw(line);
        }
        return 1;
    }
    let Some(parsed) = parse(&args) else {
        return 1;
    };
    if !parsed.repo.is_empty() && !key_valid(parsed.repo.as_bytes()) {
        hard(&format!("no such repo: {}", parsed.repo));
        return 1;
    }
    if parsed.mode == "entry" {
        return entry(&verb_name, &parsed);
    }
    project(&verb_name, &parsed)
}

fn parse(args: &[String]) -> Option<Args> {
    let mut out = Args::default();
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        match arg {
            "--index" => {
                out.mode = "index".to_string();
                i += 1;
            }
            "--file" => {
                out.file = value(args, i, "--file")?;
                out.mode = "file".to_string();
                i += 2;
            }
            "--search" => {
                hard("--search is retired: use ctx docs search \"<term>\" [--repo=<repo>]");
                return None;
            }
            "--rules" => {
                out.mode = "rules".to_string();
                i += 1;
                if let Some(next) = args.get(i).filter(|a| !a.starts_with("--")) {
                    out.category = next.clone();
                    i += 1;
                }
            }
            "--pitfalls" => {
                out.mode = "pitfalls".to_string();
                i += 1;
            }
            "--severity" => {
                out.severity = value(args, i, "--severity")?;
                i += 2;
            }
            "--section" => {
                out.section = value(args, i, "--section")?;
                i += 2;
            }
            "--edge" | "--edges" => {
                out.channel = value(args, i, "--edge")?;
                out.mode = "edge".to_string();
                i += 2;
            }
            "--entry" => {
                out.entry = value(args, i, "--entry")?;
                out.mode = "entry".to_string();
                i += 2;
            }
            // the shell wrapper's `case` reads only a leading `--` as an option; a single-dash
            // word is a positional repo, and its key check names it
            other if other.starts_with("--") => {
                hard(&format!("unknown option: {other}"));
                return None;
            }
            other => {
                if out.repo.is_empty() {
                    out.repo = other.to_string();
                } else if out.slug.is_empty() {
                    out.slug = other.to_string();
                }
                i += 1;
            }
        }
    }
    Some(out)
}

/// The value after a value-taking flag, or the shell's "needs a value" line.
fn value(args: &[String], at: usize, flag: &str) -> Option<String> {
    match args.get(at + 1) {
        Some(value) => Some(value.clone()),
        None => {
            hard(&format!("{flag} needs a value"));
            None
        }
    }
}

/// `--entry <block>/<key>`: the addressed entry's raw lines.
fn entry(verb_name: &str, args: &Args) -> i32 {
    if args.repo.is_empty() || args.slug.is_empty() {
        raw("Usage: ctx docs query <repo> <slug> --entry <block>/<key>");
        return 1;
    }
    if !key_valid(args.slug.as_bytes()) {
        return env::refuse_line(
            verb_name,
            1,
            &format!("malformed slug: {} (ERR_INVALID_ARGUMENT)", args.slug),
        );
    }
    let Some(entry) = split_entry(&args.entry) else {
        hard(&format!(
            "--entry takes <block>/<key> (got {}) (ERR_INVALID_ARGUMENT)",
            args.entry
        ));
        return 1;
    };
    let (block, key) = entry;
    if key.starts_with('#') {
        return env::refuse_line(
            verb_name,
            1,
            &format!(
                "addressing an entry by its place '{key}' is gone; address it by its id or key (ERR_INVALID_ARGUMENT)"
            ),
        );
    }
    let required = match env::require("query") {
        Ok(required) => required,
        Err(rc) => return rc,
    };
    let state = match required.open() {
        Ok(state) => state,
        Err(rc) => return rc,
    };
    let grammar = match env::grammar(verb_name, &state.module) {
        Ok(grammar) => grammar,
        Err(rc) => return rc,
    };
    let doc_key = format!("{}/{}", args.repo, args.slug);
    let bytes = match corpus::get_answer(&state.doorway, &grammar, doc_key.as_bytes()) {
        Ok(corpus::GetDoc::Doc(bytes)) => bytes,
        Ok(corpus::GetDoc::Removed(removed)) => {
            return env::refuse_line(
                verb_name,
                1,
                &format!(
                    "no such doc: {}/{} (removed: {}) (ERR_ENTITY_NOT_FOUND)",
                    args.repo, args.slug, removed.why
                ),
            )
        }
        Ok(corpus::GetDoc::Missing) => {
            return env::refuse_line(
                verb_name,
                1,
                &format!(
                    "no such doc: {}/{} (ERR_ENTITY_NOT_FOUND)",
                    args.repo, args.slug
                ),
            )
        }
        Err(e) => return env::load_error(verb_name, &e),
    };
    match edit::show(
        &args.repo,
        &args.slug,
        &bytes,
        &grammar,
        block.as_bytes(),
        key.as_bytes(),
    ) {
        Ok(out) => {
            env::out(&out);
            0
        }
        Err(e) => env::refuse_line(verb_name, e.rc, &e.message),
    }
}

/// The block and key of an `--entry` value: everything after the first hash, both non-empty.
fn split_entry(value: &str) -> Option<(&str, &str)> {
    let at = value.find('/')?;
    let (block, key) = (&value[..at], &value[at + 1..]);
    if key.is_empty() {
        return None;
    }
    Some((block, key))
}

/// The retrieval modes over the corpus.
fn project(verb_name: &str, args: &Args) -> i32 {
    let required = match env::require("query") {
        Ok(required) => required,
        Err(rc) => return rc,
    };
    let state = match required.open() {
        Ok(state) => state,
        Err(rc) => return rc,
    };
    let grammar = match env::grammar(verb_name, &state.module) {
        Ok(grammar) => grammar,
        Err(rc) => return rc,
    };
    let items = match corpus::scan(&state.doorway, &grammar) {
        Ok(items) => items,
        Err(e) => return env::load_error(verb_name, &e),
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
        hard(&format!("no such repo: {}", args.repo));
        return 1;
    }
    if selected.is_empty() {
        hard("the corpus is empty");
        return 1;
    }
    let spec = Spec {
        mode: args.mode.as_bytes().to_vec(),
        repo: args.repo.as_bytes().to_vec(),
        slug: args.slug.as_bytes().to_vec(),
        section: args.section.as_bytes().to_vec(),
        file: args.file.as_bytes().to_vec(),
        category: args.category.as_bytes().to_vec(),
        severity: args.severity.as_bytes().to_vec(),
        channel: args.channel.as_bytes().to_vec(),
    };
    let out = query::run(&selected, &spec);
    let mut trimmed = out.as_slice();
    while trimmed.last() == Some(&b'\n') {
        trimmed = &trimmed[..trimmed.len() - 1];
    }
    if trimmed.is_empty() && args.mode != "index" {
        miss(args);
        return 1;
    }
    if trimmed.is_empty() {
        return 0;
    }
    let mut answer = trimmed.to_vec();
    answer.push(b'\n');
    env::out(&answer);
    0
}

/// A form that answered nothing is a miss, as the help says.
fn miss(args: &Args) {
    match args.mode.as_str() {
        "rules" => {
            if args.category.is_empty() {
                hard("no rules match");
            } else {
                hard(&format!("no rules match in category '{}'", args.category));
            }
        }
        "pitfalls" => {
            if args.severity.is_empty() {
                hard("no pitfalls match");
            } else {
                hard(&format!(
                    "no pitfalls match at severity '{}'",
                    args.severity
                ));
            }
        }
        "edge" => hard(&format!("no edges match channel '{}'", args.channel)),
        "file" => hard(&format!("no doc owns '{}'", args.file)),
        "" => {
            if args.section.is_empty() {
                hard(&format!("no doc matches {}/{}", args.repo, args.slug));
            } else {
                hard(&format!(
                    "no '{}' section in {}/{}",
                    args.section, args.repo, args.slug
                ));
            }
        }
        _ => hard("no match"),
    }
}

fn hard(line: &str) {
    let _ = std::io::Write::write_all(
        &mut std::io::stderr(),
        format!("{LABEL}: {line}\n").as_bytes(),
    );
}

/// A usage line the shell printed whole, with no wrapper label.
fn raw(line: &str) {
    let _ = std::io::Write::write_all(&mut std::io::stderr(), format!("{line}\n").as_bytes());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_takes_the_next_argument() {
        let args = vec!["--file".to_string(), "a/b".to_string()];
        assert_eq!(value(&args, 0, "--file"), Some("a/b".to_string()));
        assert_eq!(value(&args, 1, "--file"), None);
    }

    #[test]
    fn the_entry_form_takes_the_first_hash() {
        assert_eq!(split_entry("run/Install%20x"), Some(("run", "Install%20x")));
        assert_eq!(split_entry("rule/docs/x"), Some(("rule", "docs/x")));
        assert_eq!(split_entry("run/"), None);
        assert_eq!(split_entry("run"), None);
    }
}
