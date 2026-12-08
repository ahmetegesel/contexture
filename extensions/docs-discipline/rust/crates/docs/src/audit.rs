//! `ctx docs audit`: the corpus grammar and integrity audit over the selected docs, the one
//! phase A verb, now over the shared corpus reader.

use std::ffi::OsString;
use std::io::Write;
use std::path::PathBuf;

use docs_core::args;
use docs_core::audit;
use docs_core::corpus::{self, LoadError};
use docs_core::grammar::Grammar;

use crate::env;

pub fn run(argv: &[OsString]) -> i32 {
    let verb_name = env::verb("audit");
    let required = match env::require("audit") {
        Ok(required) => required,
        Err(rc) => return rc,
    };
    let env = match required.open() {
        Ok(env) => env,
        Err(rc) => return rc,
    };
    let items = match corpus::scan(&env.doorway) {
        Ok(items) => items,
        Err(e) => return load_refusal(&verb_name, &e),
    };
    let keys: Vec<Vec<u8>> = items.iter().map(|item| item.key.clone()).collect();
    let args: Vec<String> = argv
        .iter()
        .map(|a| a.to_string_lossy().into_owned())
        .collect();
    let selected = match args::select(&keys, &args) {
        Ok(selected) => selected,
        Err(e) => return env::refuse_line(&verb_name, e.rc, &e.message),
    };
    // the grammar is read after the corpus selection, as the shell's wrapper read it after
    // docs_args: a bad argument is refused before a damaged grammar names itself
    let grammar = match env::grammar(&verb_name, &env.module) {
        Ok(grammar) => grammar,
        Err(rc) => return rc,
    };
    let root = match corpus::stage(&env.scratch, &items, &selected) {
        Ok(root) => root,
        Err(_) => {
            return env::refuse_line(&verb_name, 2, "cannot stage the corpus (ERR_STORAGE_WRITE)")
        }
    };
    let here = std::env::current_dir().ok();
    if std::env::set_current_dir(&root).is_err() {
        return env::refuse_line(&verb_name, 2, "cannot stage the corpus (ERR_STORAGE_WRITE)");
    }
    let paths: Vec<PathBuf> = selected
        .iter()
        .map(|key| PathBuf::from(format!("docs/{}.md", String::from_utf8_lossy(key))))
        .collect();
    let refs: Vec<&std::path::Path> = paths.iter().map(PathBuf::as_path).collect();
    let report = audit::audit_files(&refs, &grammar);
    if let Some(here) = here {
        let _ = std::env::set_current_dir(here);
    }
    let _ = std::io::stderr().write_all(&report.stderr);
    report.rc
}

/// The private engine path the suite and the differential drive: the audit over named files,
/// with no storage and no scratch, exactly as the shell engine read them.
pub fn engine(argv: &[OsString]) -> i32 {
    match argv
        .first()
        .map(|a| a.to_string_lossy().into_owned())
        .as_deref()
    {
        Some("audit") => {
            let Some(grammar_path) = argv.get(1) else {
                return usage();
            };
            let Ok(grammar_text) = std::fs::read_to_string(grammar_path) else {
                let _ = writeln!(
                    std::io::stderr(),
                    "docs-audit: cannot read {}",
                    grammar_path.to_string_lossy()
                );
                return 2;
            };
            let grammar = match Grammar::parse(&grammar_text) {
                Ok(grammar) => grammar,
                Err(e) => {
                    let _ = writeln!(std::io::stderr(), "docs-audit: {e}");
                    return 2;
                }
            };
            let paths: Vec<PathBuf> = argv[2..].iter().map(PathBuf::from).collect();
            let refs: Vec<&std::path::Path> = paths.iter().map(PathBuf::as_path).collect();
            let report = audit::audit_files(&refs, &grammar);
            let _ = std::io::stderr().write_all(&report.stderr);
            report.rc
        }
        _ => usage(),
    }
}

fn usage() -> i32 {
    let _ = writeln!(
        std::io::stderr(),
        "usage: docs _engine audit <grammar> <file>..."
    );
    2
}

fn load_refusal(verb_name: &str, error: &LoadError) -> i32 {
    env::load_error(verb_name, error)
}
