//! The corpus argument selection the check and nudge wrappers share, ported from the shell's
//! `docs_args`: a repo name, a doc at `docs/<repo>/<slug>.md` with any prefix, the patterns
//! `docs/*/*.md` and `docs/<repo>/*.md`, or no argument (the whole corpus when the verb allows
//! it, none otherwise). Every view prints the logical address; a selection that resolves to
//! nothing refuses.

use docs_core::corpus::{self, Item};
use docs_core::model::key_valid;

use crate::env::Env;

/// Select the docs a verb was handed. `bare` is the shell's first argument: whether no
/// argument selects the whole corpus.
///
/// # Errors
///
/// The refusal's exit code, its line already printed.
pub fn select(verb_name: &str, state: &Env, bare: bool, args: &[String]) -> Result<Vec<Item>, i32> {
    let items = match corpus::scan(&state.doorway) {
        Ok(items) => items,
        Err(e) => return Err(crate::env::load_error(verb_name, &e)),
    };
    if args.is_empty() {
        return if bare { Ok(items) } else { Ok(Vec::new()) };
    }
    let keys: Vec<Vec<u8>> = items.iter().map(|item| item.key.clone()).collect();
    let mut selected: Vec<Vec<u8>> = Vec::new();
    for arg in args {
        if arg.contains('/') || arg.ends_with(".md") {
            let (repo, slug, all) = split_doc_arg(arg).ok_or_else(|| not_a_doc(verb_name, arg))?;
            if all {
                selected.extend(keys.iter().cloned());
                continue;
            }
            let repo = repo.ok_or_else(|| not_a_doc(verb_name, arg))?;
            if !key_valid(repo.as_bytes()) {
                return Err(not_a_doc(verb_name, arg));
            }
            if let Some(slug) = slug {
                if !key_valid(slug.as_bytes()) {
                    return Err(not_a_doc(verb_name, arg));
                }
                let mut key = repo.as_bytes().to_vec();
                key.push(b'/');
                key.extend_from_slice(slug.as_bytes());
                if !keys.contains(&key) {
                    return Err(crate::env::refuse_line(
                        verb_name,
                        1,
                        &format!("no such doc: {repo}/{slug} (ERR_ENTITY_NOT_FOUND)"),
                    ));
                }
                selected.push(key);
            } else {
                let mut found = false;
                for key in &keys {
                    if corpus::in_repo(key, repo.as_bytes()) {
                        selected.push(key.clone());
                        found = true;
                    }
                }
                if !found {
                    return Err(no_such_repo(verb_name, repo));
                }
            }
            continue;
        }
        if !key_valid(arg.as_bytes()) {
            return Err(not_a_doc(verb_name, arg));
        }
        let mut found = false;
        for key in &keys {
            if corpus::in_repo(key, arg.as_bytes()) {
                selected.push(key.clone());
                found = true;
            }
        }
        if !found {
            return Err(no_such_repo(verb_name, arg));
        }
    }
    if selected.is_empty() {
        return Err(crate::env::refuse_line(verb_name, 1, "the corpus is empty"));
    }
    Ok(selected
        .into_iter()
        .filter_map(|key| items.iter().find(|item| item.key == key).cloned())
        .collect())
}

fn no_such_repo(verb_name: &str, repo: &str) -> i32 {
    crate::env::refuse_line(
        verb_name,
        1,
        &format!("no such repo: {repo} (ERR_ENTITY_NOT_FOUND)"),
    )
}

fn not_a_doc(verb_name: &str, arg: &str) -> i32 {
    crate::env::refuse_line(
        verb_name,
        1,
        &format!("not a corpus doc: {arg} (name a repo, docs/<repo>/<slug>.md, or docs/*/*.md)"),
    )
}

/// A doc argument: `Some((repo, slug, all))`; `repo` absent when the spelling does not carry
/// the `docs/<repo>/` shape. `all` is the `docs/*/*.md` pattern.
fn split_doc_arg(arg: &str) -> Option<(Option<&str>, Option<&str>, bool)> {
    let at = arg.rfind('/')?;
    let (rest, last) = (&arg[..at], &arg[at + 1..]);
    let repo_at = rest.rfind('/');
    let repo = repo_at.map_or(rest, |p| &rest[p + 1..]);
    let up = repo_at.map_or("", |p| &rest[..p]);
    let dir = up.rsplit('/').next().unwrap_or("");
    if dir != "docs" || repo.is_empty() {
        return None;
    }
    if repo == "*" && last == "*.md" {
        return Some((None, None, true));
    }
    if last == "*.md" {
        return Some((Some(repo), None, false));
    }
    let slug = last.strip_suffix(".md")?;
    Some((Some(repo), Some(slug), false))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_doc_spelling_splits_at_the_declared_docs_folder() {
        assert_eq!(
            split_doc_arg("x/y/docs/demo/order-flow.md"),
            Some((Some("demo"), Some("order-flow"), false))
        );
        assert_eq!(split_doc_arg("docs/*/*.md"), Some((None, None, true)));
        assert_eq!(
            split_doc_arg("docs/demo/*.md"),
            Some((Some("demo"), None, false))
        );
        assert_eq!(split_doc_arg("demo.md"), None);
        assert_eq!(split_doc_arg("pkg/demo.md"), None);
    }
}
