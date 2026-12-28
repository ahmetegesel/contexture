//! `ctx docs get <repo>/<slug>/<key>`: one corpus entity whole, by its path.

use std::ffi::OsString;

use docs_core::corpus;
use docs_core::entity::{Answer, Entities};

use crate::env;

const USAGE: &str = "Usage: ctx docs get <repo>/<slug>/<key>";

pub fn run(argv: &[OsString]) -> i32 {
    let verb_name = env::verb("get");
    if argv.len() != 1 {
        let _ = std::io::Write::write_all(&mut std::io::stderr(), format!("{USAGE}\n").as_bytes());
        return 1;
    }
    let path = argv[0].to_string_lossy().into_owned();
    if path.starts_with('-') {
        return env::refuse_line(
            &verb_name,
            1,
            &format!(
                "unknown option '{path}' (ctx docs get <repo>/<slug>/<key>) (ERR_INVALID_ARGUMENT)"
            ),
        );
    }
    let Some((repo, slug, key)) = split_path(&path) else {
        return env::refuse_line(
            &verb_name,
            1,
            &format!("malformed path '{path}' (<repo>/<slug>/<key>) (ERR_INVALID_ARGUMENT)"),
        );
    };
    if !docs_core::model::key_valid(repo.as_bytes()) {
        return env::refuse_line(
            &verb_name,
            1,
            &format!("malformed repo: {repo} (ERR_INVALID_ARGUMENT)"),
        );
    }
    if !docs_core::model::key_valid(slug.as_bytes()) {
        return env::refuse_line(
            &verb_name,
            1,
            &format!("malformed slug: {slug} (ERR_INVALID_ARGUMENT)"),
        );
    }
    let required = match env::require("get") {
        Ok(required) => required,
        Err(rc) => return rc,
    };
    let state = match required.open() {
        Ok(state) => state,
        Err(rc) => return rc,
    };
    // the grammar is checked before the doc is read, as the shell's docs_get read its template
    let grammar = match env::grammar(&verb_name, &state.module) {
        Ok(grammar) => grammar,
        Err(rc) => return rc,
    };
    let doc_key = format!("{repo}/{slug}");
    let bytes = match corpus::get_answer(&state.doorway, &grammar, doc_key.as_bytes()) {
        Ok(corpus::GetDoc::Doc(bytes)) => bytes,
        Ok(corpus::GetDoc::Removed(removed)) => {
            return env::refuse_line(
                &verb_name,
                1,
                &format!(
                    "no such doc: {repo}/{slug} (removed: {}) (ERR_ENTITY_NOT_FOUND)",
                    removed.why
                ),
            )
        }
        Ok(corpus::GetDoc::Missing) => {
            return env::refuse_line(
                &verb_name,
                1,
                &format!("no such doc: {repo}/{slug} (ERR_ENTITY_NOT_FOUND)"),
            )
        }
        Err(e) => return env::load_error(&verb_name, &e),
    };
    let entities = Entities::parse(&bytes, &grammar);
    let answer = entities.get(key.as_bytes());
    let lines: Vec<usize> = match answer {
        Answer::Header(lines) => lines,
        Answer::Span(start, end) => (start..=end).collect(),
        Answer::None => {
            let old_address = format!("docs#{repo}/{slug}/{key}");
            if let Ok(Some(record_name)) =
                corpus::resolve_old_record(&state.doorway, &grammar, &old_address)
            {
                if let Ok(corpus::GetDoc::Removed(removed)) =
                    corpus::record_get(&state.doorway, &record_name)
                {
                    return env::refuse_line(
                        &verb_name,
                        1,
                        &format!(
                            "no entity '{key}' in {repo}/{slug} (removed: {}) (ERR_ENTITY_NOT_FOUND)",
                            removed.why
                        ),
                    );
                }
            }
            if let Ok(Some(removed)) = corpus::resolve_old_removed(&state.doorway, &old_address) {
                return env::refuse_line(
                    &verb_name,
                    1,
                    &format!(
                        "no entity '{key}' in {repo}/{slug} (removed: {}) (ERR_ENTITY_NOT_FOUND)",
                        removed.why
                    ),
                );
            }
            return env::refuse_line(
                &verb_name,
                1,
                &format!("no entity '{key}' in {repo}/{slug} (ERR_ENTITY_NOT_FOUND)"),
            );
        }
    };
    let mut out = Vec::new();
    for at in lines {
        if let Some(line) = entities.lines.get(at) {
            out.extend_from_slice(line);
            out.push(b'\n');
        }
    }
    env::out(&out);
    0
}

fn split_path(path: &str) -> Option<(&str, &str, &str)> {
    let mut parts = path.splitn(3, '/');
    let repo = parts.next()?;
    let slug = parts.next()?;
    let key = parts.next()?;
    if repo.is_empty() || slug.is_empty() || key.is_empty() {
        return None;
    }
    Some((repo, slug, key))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_splits_into_its_three_forms() {
        assert_eq!(
            split_path("demo/orders/run/Install%20x"),
            Some(("demo", "orders", "run/Install%20x"))
        );
        assert_eq!(split_path("demo/orders"), None);
        assert_eq!(split_path("demo//x"), None);
        assert_eq!(split_path("demo/orders/"), None);
    }
}
