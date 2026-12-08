//! The multi-doc write pipeline and the one-doc removal: `replace` and `ids` sweep a scope,
//! edit every doc from the docs and fingerprints read, audit every touched repo, check the
//! replace count, and commit one conditioned batch putting every doc of every touched repo; a
//! conflict or a repo key set changed since the read retries the whole attempt, bounded. The
//! removal deletes one doc under the fingerprint read, retried bounded on a conflict. A refusal
//! writes nothing, and no lock spans calls.

use std::fs;

use crate::audit;
use crate::corpus;
use crate::edit::{self, Outcome, Request};
use crate::grammar::Grammar;
use crate::model::key_valid;
use crate::scratch::Scratch;
use crate::wire::{self, Action, Doorway};
use crate::write::{self, Failure, RepoRead};

const RETRIES: usize = 5;

/// One multi-doc sweep: `replace` (old/new and the exact count) or `ids` (no edit input).
pub struct Sweep<'a> {
    /// The verb's op: `replace` or `ids`.
    pub op: &'a str,
    /// The scope's repo, empty for the whole corpus.
    pub repo: &'a str,
    /// The scope's slug, empty for the repo's every doc.
    pub slug: &'a str,
    /// The replace sweep's old text.
    pub old: &'a [u8],
    /// The replace sweep's new text.
    pub new: &'a [u8],
    /// The count `--count` names.
    pub count: u64,
    /// The count as the caller spelled it, for the refusal line.
    pub count_text: &'a str,
    /// Stop before the batch and print the changed lines.
    pub dry: bool,
}

/// One doc's removal.
pub struct Removal<'a> {
    /// The doc's repo.
    pub repo: &'a str,
    /// The doc's slug.
    pub slug: &'a str,
    /// Stop before the delete and print the stored doc.
    pub dry: bool,
}

/// One doc the sweep changed, with the engine's outcome and count.
struct ChangedDoc {
    key: Vec<u8>,
    count: u64,
    outcome: Outcome,
}

/// Run a sweep, retried bounded on a conflict or a repo key set changed since the read.
///
/// # Errors
///
/// A refusal at any step: the read, the edit, the audit, the count check, the re-list, or the
/// batch; the five-attempt bound ends as the corpus-kept-changing refusal.
pub fn run_sweep(
    grammar: &Grammar,
    doorway: &Doorway,
    scratch: &Scratch,
    verb_name: &str,
    label: &str,
    sweep: &Sweep<'_>,
) -> Result<Vec<u8>, Failure> {
    let mut attempt = 0;
    loop {
        attempt += 1;
        match sweep_once(grammar, doorway, scratch, verb_name, label, sweep) {
            Ok(Some(answer)) => return Ok(answer),
            Ok(None) => {
                if attempt >= RETRIES {
                    return Err(write::fail(
                        1,
                        "the corpus kept changing; retry (ERR_CONFLICT)",
                    ));
                }
            }
            Err(failure) => return Err(failure),
        }
    }
}

fn sweep_once(
    grammar: &Grammar,
    doorway: &Doorway,
    scratch: &Scratch,
    verb_name: &str,
    label: &str,
    sweep: &Sweep<'_>,
) -> Result<Option<Vec<u8>>, Failure> {
    let all = list_all(doorway)?;
    let mut keys = all;
    if !sweep.repo.is_empty() {
        if !key_valid(sweep.repo.as_bytes()) {
            return Err(write::fail(
                1,
                format!("malformed repo: {} (ERR_INVALID_ARGUMENT)", sweep.repo),
            ));
        }
        keys.retain(|key| corpus::in_repo(key, sweep.repo.as_bytes()));
        if keys.is_empty() {
            return Err(write::fail(
                1,
                format!("no such repo: {} (ERR_ENTITY_NOT_FOUND)", sweep.repo),
            ));
        }
    }
    if !sweep.slug.is_empty() {
        if !key_valid(sweep.slug.as_bytes()) {
            return Err(write::fail(
                1,
                format!("malformed slug: {} (ERR_INVALID_ARGUMENT)", sweep.slug),
            ));
        }
        let wanted = format!("{}/{}", sweep.repo, sweep.slug).into_bytes();
        if !keys.contains(&wanted) {
            return Err(write::fail(
                1,
                format!(
                    "no such doc: {}/{} (ERR_ENTITY_NOT_FOUND)",
                    sweep.repo, sweep.slug
                ),
            ));
        }
        keys = vec![wanted];
    }
    if keys.is_empty() {
        return Err(write::fail(1, "the corpus is empty"));
    }
    let repos = repos_of(&keys);
    let mut changed: Vec<ChangedDoc> = Vec::new();
    let mut touched: Vec<Vec<u8>> = Vec::new();
    let mut read_keys: Vec<Vec<Vec<u8>>> = Vec::with_capacity(repos.len());
    let mut wire_bytes = Vec::new();
    let mut total: u64 = 0;
    for repo in &repos {
        let read = write::read_repo(doorway, scratch, repo)?;
        let mut changed_here: Vec<ChangedDoc> = Vec::new();
        for key in &keys {
            if !corpus::in_repo(key, repo) {
                continue;
            }
            let old = fs::read(read.tree.join(corpus::address(key)))
                .map_err(|_| write::fail(2, "cannot read the staged doc (ERR_STORAGE_READ)"))?;
            let Some((_, slug)) = corpus::split_key(key) else {
                return Err(write::fail(2, "cannot stage the repo (ERR_STORAGE_WRITE)"));
            };
            let mut request = Request {
                op: sweep.op.to_string(),
                repo: String::from_utf8_lossy(repo).into_owned(),
                slug: String::from_utf8_lossy(slug).into_owned(),
                old: sweep.old.to_vec(),
                new: sweep.new.to_vec(),
                dry: sweep.dry,
                ..Request::default()
            };
            if sweep.op == "ids" {
                request.seed = Some(write::id_seed());
            }
            request.no_eol = old.last().is_some_and(|&b| b != b'\n');
            let outcome = edit::run(&request, grammar, &old)
                .map_err(|error| write::fail(1, error.message))?;
            let count = note_count(&outcome.note);
            if count > 0 {
                total += count;
                changed_here.push(ChangedDoc {
                    key: key.clone(),
                    count,
                    outcome,
                });
            }
        }
        if !changed_here.is_empty() {
            touched.push(repo.clone());
            for doc in &changed_here {
                let path = read.tree.join(corpus::address(&doc.key));
                fs::write(&path, &doc.outcome.stdout).map_err(|_| {
                    write::fail(2, "cannot stage the edited doc (ERR_STORAGE_WRITE)")
                })?;
            }
            let files = write::audit_paths(&read.tree, &read.keys, repo);
            let report = audit::audit_named(&files, grammar);
            if !report.clean() {
                return Err(Failure {
                    rc: 1,
                    raw: report.stderr,
                    line: Some(format!(
                        "the result fails the grammar audit of repo {}; nothing written (ERR_SCHEMA_VIOLATION)",
                        String::from_utf8_lossy(repo)
                    )),
                });
            }
            let actions = plan(&read)?;
            wire_bytes.extend_from_slice(&wire::batch_wire(&actions));
        }
        read_keys.push(read.keys);
        changed.extend(changed_here);
    }
    if sweep.op == "replace" && total != sweep.count {
        let mut raw = Vec::new();
        for doc in &changed {
            raw.extend_from_slice(
                format!("  {}: {}\n", String::from_utf8_lossy(&doc.key), doc.count).as_bytes(),
            );
        }
        return Err(Failure {
            rc: 1,
            raw,
            line: Some(format!(
                "{total} occurrences in scope, --count says {}; nothing written (ERR_INVALID_ARGUMENT)",
                sweep.count_text
            )),
        });
    }
    let docs = changed.len();
    if sweep.dry {
        let mut answer = Vec::new();
        for doc in &changed {
            answer.extend_from_slice(&say_doc(label, doc));
        }
        answer.extend_from_slice(
            format!("{verb_name}: dry run: {total} in {docs} docs, nothing written\n").as_bytes(),
        );
        return Ok(Some(answer));
    }
    if docs == 0 {
        return Ok(Some(summary(label, sweep.op, total, docs)));
    }
    for repo in &repos {
        if !touched.iter().any(|t| t == repo) {
            continue;
        }
        let now = write::list_repo(doorway, &String::from_utf8_lossy(repo))?;
        let saved = read_keys
            .get(repos.iter().position(|r| r == repo).unwrap_or(usize::MAX))
            .ok_or_else(|| write::fail(2, "cannot read the corpus answer (ERR_STORAGE_READ)"))?;
        if now != *saved {
            return Ok(None);
        }
    }
    match doorway.call(&[b"batch"], &wire_bytes) {
        Ok(_) => {
            let mut answer = Vec::new();
            for doc in &changed {
                answer.extend_from_slice(first_line(&say_doc(label, doc)));
                answer.push(b'\n');
            }
            answer.extend_from_slice(&summary(label, sweep.op, total, docs));
            Ok(Some(answer))
        }
        Err(refusal) => {
            let line = wire::refusal_line(&refusal.stderr)
                .map(|l| String::from_utf8_lossy(&l).into_owned());
            match line {
                Some(line) if line.contains("(ERR_CONFLICT)") => Ok(None),
                Some(line) if line.contains("(ERR_ENTITY_EXISTS)") => Err(write::fail(
                    1,
                    "a doc was created while the batch was forming; retry (ERR_CONFLICT)",
                )),
                Some(line) if !line.is_empty() => Err(write::fail(refusal.rc, line)),
                _ => Err(Failure {
                    rc: refusal.rc,
                    raw: refusal.stderr,
                    line: None,
                }),
            }
        }
    }
}

/// Run one removal, retried bounded on a conflict.
///
/// # Errors
///
/// The doc is absent, the delete refuses, or the five-attempt bound ends as the
/// corpus-kept-changing refusal.
pub fn run_remove(
    doorway: &Doorway,
    scratch: &Scratch,
    verb_name: &str,
    removal: &Removal<'_>,
) -> Result<Vec<u8>, Failure> {
    let mut attempt = 0;
    loop {
        attempt += 1;
        match remove_once(doorway, scratch, verb_name, removal) {
            Ok(Some(answer)) => return Ok(answer),
            Ok(None) => {
                if attempt >= RETRIES {
                    return Err(write::fail(
                        1,
                        "the corpus kept changing; retry (ERR_CONFLICT)",
                    ));
                }
            }
            Err(failure) => return Err(failure),
        }
    }
}

fn remove_once(
    doorway: &Doorway,
    scratch: &Scratch,
    verb_name: &str,
    removal: &Removal<'_>,
) -> Result<Option<Vec<u8>>, Failure> {
    let key = format!("{}/{}", removal.repo, removal.slug).into_bytes();
    let read = write::read_repo(doorway, scratch, removal.repo.as_bytes())?;
    if !read.keys.contains(&key) {
        return Err(write::fail(
            1,
            format!(
                "no such doc: {}/{} (ERR_ENTITY_NOT_FOUND)",
                removal.repo, removal.slug
            ),
        ));
    }
    if removal.dry {
        let bytes = fs::read(read.tree.join(corpus::address(&key)))
            .map_err(|_| write::fail(2, "cannot read the staged doc (ERR_STORAGE_READ)"))?;
        let mut answer =
            format!("docs remove: {}/{} removed\n", removal.repo, removal.slug).into_bytes();
        answer.extend_from_slice(&bytes);
        answer.extend_from_slice(format!("{verb_name}: dry run, nothing written\n").as_bytes());
        return Ok(Some(answer));
    }
    let fingerprint = write::fingerprint(&read, &key)?;
    let mut condition = b"--if-match=".to_vec();
    condition.extend_from_slice(&fingerprint);
    match doorway.call(&[b"delete", &key, &condition], b"") {
        Ok(_) => Ok(Some(
            format!("docs remove: {}/{} removed\n", removal.repo, removal.slug).into_bytes(),
        )),
        Err(refusal) => {
            let line = wire::refusal_line(&refusal.stderr)
                .map(|l| String::from_utf8_lossy(&l).into_owned());
            match line {
                Some(line) if line.contains("(ERR_CONFLICT)") => Ok(None),
                Some(line) if !line.is_empty() => Err(write::fail(refusal.rc, line)),
                _ => Err(Failure {
                    rc: refusal.rc,
                    raw: refusal.stderr,
                    line: None,
                }),
            }
        }
    }
}

fn list_all(doorway: &Doorway) -> Result<Vec<Vec<u8>>, Failure> {
    let answer = doorway
        .call(&[b"list"], b"")
        .map_err(|refusal| write::refusal_failure(&refusal))?;
    wire::list_keys(&answer)
        .map_err(|_| write::fail(2, "cannot read the corpus answer (ERR_STORAGE_READ)"))
}

fn repos_of(keys: &[Vec<u8>]) -> Vec<Vec<u8>> {
    let mut repos: Vec<Vec<u8>> = Vec::new();
    for key in keys {
        let Some((repo, _)) = corpus::split_key(key) else {
            continue;
        };
        if !repos.iter().any(|r| r == repo) {
            repos.push(repo.to_vec());
        }
    }
    repos
}

fn plan(read: &RepoRead) -> Result<Vec<Action>, Failure> {
    let mut actions = Vec::with_capacity(read.keys.len());
    for key in &read.keys {
        let value = fs::read(read.tree.join(corpus::address(key)))
            .map_err(|_| write::fail(2, "cannot read the staged doc (ERR_STORAGE_READ)"))?;
        actions.push(Action::Put {
            key: key.clone(),
            condition: write::fingerprint(read, key)?,
            value,
        });
    }
    Ok(actions)
}

/// The count an engine note's first line's last field names, read as awk's `$NF + 0` read it.
fn note_count(note: &[u8]) -> u64 {
    let first = note.split(|&b| b == b'\n').next().unwrap_or_default();
    let last = first
        .split(|b| b.is_ascii_whitespace())
        .rfind(|field| !field.is_empty())
        .unwrap_or_default();
    let mut value: u64 = 0;
    for &byte in last {
        if !byte.is_ascii_digit() {
            break;
        }
        value = value
            .saturating_mul(10)
            .saturating_add(u64::from(byte - b'0'));
    }
    value
}

fn say_doc(label: &str, doc: &ChangedDoc) -> Vec<u8> {
    let Some((repo, slug)) = corpus::split_key(&doc.key) else {
        return Vec::new();
    };
    write::say(
        label,
        &String::from_utf8_lossy(repo),
        &String::from_utf8_lossy(slug),
        &doc.outcome,
    )
}

fn first_line(bytes: &[u8]) -> &[u8] {
    bytes.split(|&b| b == b'\n').next().unwrap_or_default()
}

fn summary(label: &str, op: &str, total: u64, docs: usize) -> Vec<u8> {
    if op == "replace" {
        format!("{label}: {total} replaced in {docs} docs\n").into_bytes()
    } else {
        format!("{label}: {total} entries keyed\n").into_bytes()
    }
}

/// The count `--count` names, read from the digits the caller spelled.
#[must_use]
pub fn count_value(text: &str) -> u64 {
    text.parse::<u64>().unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_count_reads_the_notes_last_field() {
        assert_eq!(note_count(b"replaced 2"), 2);
        assert_eq!(note_count(b"keyed 0\nwtest/unit contract #1 x"), 0);
        assert_eq!(note_count(b"keyed 4"), 4);
        assert_eq!(note_count(b""), 0);
    }

    #[test]
    fn the_count_value_saturates_a_number_past_u64() {
        assert_eq!(count_value("7"), 7);
        assert_eq!(count_value("99999999999999999999999"), u64::MAX);
    }

    #[test]
    fn repos_keep_the_corpus_order_once() {
        let keys = vec![b"a/one".to_vec(), b"b/two".to_vec(), b"a/three".to_vec()];
        assert_eq!(repos_of(&keys), vec![b"a".to_vec(), b"b".to_vec()]);
    }

    #[test]
    fn a_summary_names_the_verb_and_the_count() {
        assert_eq!(
            String::from_utf8_lossy(&summary("docs replace", "replace", 3, 2)),
            "docs replace: 3 replaced in 2 docs\n"
        );
        assert_eq!(
            String::from_utf8_lossy(&summary("docs ids", "ids", 4, 1)),
            "docs ids: 4 entries keyed\n"
        );
    }
}
