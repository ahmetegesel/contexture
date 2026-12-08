//! The corpus arguments a verb was handed, resolved against the stored key list: a repo name,
//! a doc's logical address, the two glob spellings, or no argument for the whole corpus. The
//! selection keeps the store's order and prints nothing; the verb words every refusal.

use crate::model::key_valid;

/// A refusal the verb words: the exit code and the message after the verb's name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectError {
    /// 1 for a semantic refusal, 2 for a storage failure.
    pub rc: i32,
    /// The line the verb prints after its own name.
    pub message: String,
}

/// The keys a verb's arguments select, in store order, as the shell's `docs_args` read them.
///
/// # Errors
///
/// An argument naming no doc or repo, or a corpus with nothing to answer.
pub fn select(all: &[Vec<u8>], args: &[String]) -> Result<Vec<Vec<u8>>, SelectError> {
    let mut selected: Vec<Vec<u8>> = Vec::new();
    if args.is_empty() {
        selected.extend(all.iter().cloned());
        return finish(selected);
    }
    for arg in args {
        if arg.contains('/') || arg.ends_with(".md") {
            let (rest, name) = arg.rsplit_once('/').unwrap_or(("", arg));
            let (up, repo) = rest.rsplit_once('/').unwrap_or(("", rest));
            let docs = up.rsplit('/').next().unwrap_or_default();
            if docs != "docs" || repo.is_empty() {
                return Err(not_a_doc(arg));
            }
            if repo == "*" && name == "*.md" {
                selected.extend(all.iter().cloned());
            } else if name == "*.md" && key_valid(repo.as_bytes()) {
                let repo_keys = repo_selection(all, repo);
                if repo_keys.is_empty() {
                    return Err(SelectError {
                        rc: 1,
                        message: format!("no such repo: {repo}"),
                    });
                }
                selected.extend(repo_keys);
            } else {
                let Some(slug) = name.strip_suffix(".md") else {
                    return Err(not_a_doc(arg));
                };
                if !key_valid(repo.as_bytes()) || !key_valid(slug.as_bytes()) {
                    return Err(not_a_doc(arg));
                }
                let key = format!("{repo}/{slug}").into_bytes();
                if !all.contains(&key) {
                    return Err(SelectError {
                        rc: 1,
                        message: format!("no such doc: {repo}/{slug}"),
                    });
                }
                selected.push(key);
            }
        } else {
            if !key_valid(arg.as_bytes()) {
                return Err(not_a_doc(arg));
            }
            let repo_keys = repo_selection(all, arg);
            if repo_keys.is_empty() {
                return Err(SelectError {
                    rc: 1,
                    message: format!("no such repo: {arg}"),
                });
            }
            selected.extend(repo_keys);
        }
    }
    finish(selected)
}

fn finish(selected: Vec<Vec<u8>>) -> Result<Vec<Vec<u8>>, SelectError> {
    if selected.is_empty() {
        return Err(SelectError {
            rc: 1,
            message: "the corpus is empty".to_string(),
        });
    }
    Ok(selected)
}

fn not_a_doc(arg: &str) -> SelectError {
    SelectError {
        rc: 1,
        message: format!(
            "not a corpus doc: {arg} (name a repo, docs/<repo>/<slug>.md, or docs/*/*.md)"
        ),
    }
}

/// One repo's keys, in store order.
#[must_use]
pub fn repo_selection(all: &[Vec<u8>], repo: &str) -> Vec<Vec<u8>> {
    let prefix = format!("{repo}/");
    all.iter()
        .filter(|k| k.starts_with(prefix.as_bytes()))
        .cloned()
        .collect()
}

/// A doc's logical address `docs/<repo>/<slug>.md`, any prefix before the `docs` component.
#[must_use]
pub fn address(arg: &str) -> Option<(String, String)> {
    if !arg.contains("docs/") || !arg.ends_with(".md") {
        return None;
    }
    let (rest, name) = arg.rsplit_once('/')?;
    let (up, repo) = rest.rsplit_once('/').unwrap_or(("", rest));
    if up.rsplit('/').next().unwrap_or_default() != "docs" || repo.is_empty() {
        return None;
    }
    let slug = name.strip_suffix(".md")?;
    if !key_valid(repo.as_bytes()) || !key_valid(slug.as_bytes()) {
        return None;
    }
    Some((repo.to_string(), slug.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all() -> Vec<Vec<u8>> {
        vec![b"alpha/a".to_vec(), b"alpha/b".to_vec(), b"beta/c".to_vec()]
    }

    #[test]
    fn no_argument_selects_the_whole_corpus_in_store_order() {
        assert_eq!(select(&all(), &[]).expect("all"), all());
        assert_eq!(
            select(&[], &[]).expect_err("empty"),
            SelectError {
                rc: 1,
                message: "the corpus is empty".to_string()
            }
        );
    }

    #[test]
    fn a_repo_and_a_doc_address_select_in_store_order() {
        assert_eq!(
            select(&all(), &["alpha".to_string()]).expect("repo"),
            vec![b"alpha/a".to_vec(), b"alpha/b".to_vec()]
        );
        assert_eq!(
            select(&all(), &["docs/alpha/b.md".to_string()]).expect("doc"),
            vec![b"alpha/b".to_vec()]
        );
        assert_eq!(
            select(&all(), &["x/docs/beta/*.md".to_string()]).expect("pattern"),
            vec![b"beta/c".to_vec()]
        );
        assert_eq!(
            select(&all(), &["docs/*/*.md".to_string()]).expect("all pattern"),
            all()
        );
    }

    #[test]
    fn a_miss_names_what_it_looked_for() {
        assert_eq!(
            select(&all(), &["gamma".to_string()]).expect_err("repo"),
            SelectError {
                rc: 1,
                message: "no such repo: gamma".to_string()
            }
        );
        assert_eq!(
            select(&all(), &["docs/alpha/z.md".to_string()]).expect_err("doc"),
            SelectError {
                rc: 1,
                message: "no such doc: alpha/z".to_string()
            }
        );
        assert!(select(&all(), &["alpha/z.md".to_string()]).is_err());
        assert!(select(&all(), &["docs/alpha".to_string()]).is_err());
    }

    #[test]
    fn a_logical_address_is_read_from_any_prefix() {
        assert_eq!(
            address("docs/alpha/a.md"),
            Some(("alpha".to_string(), "a".to_string()))
        );
        assert_eq!(
            address("x/docs/alpha/a.md"),
            Some(("alpha".to_string(), "a".to_string()))
        );
        assert_eq!(address("alpha/a.md"), None);
        assert_eq!(address("docs/alpha/a"), None);
    }
}
