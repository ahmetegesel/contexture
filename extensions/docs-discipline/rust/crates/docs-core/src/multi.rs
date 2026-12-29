//! The multi-doc write pipeline and the one-doc removal over declared records: `replace` and
//! `ids` sweep a scope, edit every doc from its assembled markdown, audit every touched repo,
//! check the replace count, split each edited doc back into whole changed records, and land one
//! `ctx _data record-write` list with the repo version conditions; a conflict retries the whole
//! attempt, bounded. The removal lands the doc's and its pieces' removal items with the reason.

use std::collections::BTreeMap;
use std::fs;

use crate::audit;
use crate::corpus::{self, LoadError, RepoSnapshot};
use crate::edit::{self, Outcome, Request};
use crate::grammar::Grammar;
use crate::model::key_valid;
use crate::scratch::Scratch;
use crate::split;
use crate::wire::{self, Doorway};
use crate::write::{self, Failure};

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
    /// Stop before the landing and print the changed lines.
    pub dry: bool,
}

/// One doc's removal.
pub struct Removal<'a> {
    /// The doc's repo.
    pub repo: &'a str,
    /// The doc's slug.
    pub slug: &'a str,
    /// The required removal reason.
    pub reason: &'a str,
    /// Stop before the removal and print the doc.
    pub dry: bool,
}

/// One doc the sweep changed, with the engine's outcome and count.
struct ChangedDoc {
    repo: usize,
    doc: usize,
    count: u64,
    outcome: Outcome,
    split: split::SplitDoc,
}

/// Run a sweep, retried bounded on a conflict.
///
/// # Errors
///
/// A refusal at any step: the read, the edit, the audit, the count check, or the landing; the
/// five-attempt bound ends as the corpus-kept-changing refusal.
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

fn load_failure(error: LoadError) -> Failure {
    write::load_failure(error)
}

fn snapshot_repos(
    grammar: &Grammar,
    doorway: &Doorway,
    sweep: &Sweep<'_>,
) -> Result<Vec<RepoSnapshot>, Failure> {
    if !sweep.repo.is_empty() {
        if !key_valid(sweep.repo.as_bytes()) {
            return Err(write::fail(
                1,
                format!("malformed repo: {} (ERR_INVALID_ARGUMENT)", sweep.repo),
            ));
        }
        let snapshot = corpus::load_repo(doorway, grammar, sweep.repo).map_err(load_failure)?;
        return Ok(vec![snapshot]);
    }
    // one listing of the whole store groups keys by repo, then one batched read answers every
    // repo's docs, pieces, and repo_version record in one program start
    let all_keys = corpus::list_prefix(doorway, None).map_err(load_failure)?;
    let mut repos: Vec<String> = Vec::new();
    let mut keys_by_repo: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for key in all_keys {
        let Some((repo, _)) = key.split_once('/') else {
            continue;
        };
        if repo == "repo_version" || !key_valid(repo.as_bytes()) {
            continue;
        }
        let repo = repo.to_string();
        if !keys_by_repo.contains_key(&repo) {
            repos.push(repo.clone());
        }
        keys_by_repo.entry(repo).or_default().push(key);
    }
    let mut wanted: Vec<String> = Vec::new();
    for repo in &repos {
        if let Some(keys) = keys_by_repo.get_mut(repo) {
            let version_key = corpus::repo_version_key_of(repo);
            if !keys.contains(&version_key) {
                keys.push(version_key);
            }
            wanted.extend(keys.iter().cloned());
        }
    }
    let values = corpus::get_many(doorway, &wanted).map_err(load_failure)?;
    let mut snapshots = Vec::new();
    for repo in repos {
        let Some(keys) = keys_by_repo.get(&repo) else {
            continue;
        };
        let snapshot =
            corpus::snapshot_from(&repo, keys, &values, grammar).map_err(load_failure)?;
        snapshots.push(snapshot);
    }
    Ok(snapshots)
}

fn sweep_once(
    grammar: &Grammar,
    doorway: &Doorway,
    scratch: &Scratch,
    verb_name: &str,
    label: &str,
    sweep: &Sweep<'_>,
) -> Result<Option<Vec<u8>>, Failure> {
    let snapshots = snapshot_repos(grammar, doorway, sweep)?;
    if !sweep.repo.is_empty() && snapshots.iter().all(|s| s.docs.is_empty()) {
        return Err(write::fail(
            1,
            format!("no such repo: {} (ERR_ENTITY_NOT_FOUND)", sweep.repo),
        ));
    }
    if !sweep.slug.is_empty() && !key_valid(sweep.slug.as_bytes()) {
        return Err(write::fail(
            1,
            format!("malformed slug: {} (ERR_INVALID_ARGUMENT)", sweep.slug),
        ));
    }
    if !sweep.slug.is_empty() {
        let found = snapshots
            .iter()
            .any(|s| s.docs.iter().any(|d| d.slug == sweep.slug));
        if !found {
            return Err(write::fail(
                1,
                format!(
                    "no such doc: {}/{} (ERR_ENTITY_NOT_FOUND)",
                    sweep.repo, sweep.slug
                ),
            ));
        }
    }
    let total_docs: usize = snapshots
        .iter()
        .map(|s| {
            if sweep.slug.is_empty() {
                s.docs.len()
            } else {
                s.docs.iter().filter(|d| d.slug == sweep.slug).count()
            }
        })
        .sum();
    if total_docs == 0 {
        return Err(write::fail(1, "the corpus is empty"));
    }
    let mut changed: Vec<ChangedDoc> = Vec::new();
    let mut touched: Vec<usize> = Vec::new();
    let mut total: u64 = 0;
    for (repo_at, snapshot) in snapshots.iter().enumerate() {
        for (doc_at, doc) in snapshot.docs.iter().enumerate() {
            if !sweep.slug.is_empty() && doc.slug != sweep.slug {
                continue;
            }
            let mut request = Request {
                op: sweep.op.to_string(),
                repo: doc.repo.clone(),
                slug: doc.slug.clone(),
                old: sweep.old.to_vec(),
                new: sweep.new.to_vec(),
                dry: sweep.dry,
                ..Request::default()
            };
            let seed = if sweep.op == "ids" {
                Some(write::id_seed())
            } else {
                None
            };
            request.seed = seed.clone();
            request.no_eol = doc.markdown.last().is_some_and(|&b| b != b'\n');
            let outcome = edit::run(&request, grammar, &doc.markdown)
                .map_err(|error| write::fail(1, error.message))?;
            let count = note_count(&outcome.note);
            if count > 0 {
                total += count;
                let split_doc = split::parse_doc(
                    &doc.repo,
                    &doc.slug,
                    &outcome.stdout,
                    grammar,
                    &doc.pieces,
                    seed.as_deref(),
                    false,
                )
                .map_err(|message| write::fail(1, message))?;
                changed.push(ChangedDoc {
                    repo: repo_at,
                    doc: doc_at,
                    count,
                    outcome,
                    split: split_doc,
                });
                if !touched.contains(&repo_at) {
                    touched.push(repo_at);
                }
            }
        }
    }
    if sweep.op == "replace" && total != sweep.count {
        let mut raw = Vec::new();
        for doc in &changed {
            let snapshot = snapshots.get(doc.repo);
            let key = snapshot
                .and_then(|s| s.docs.get(doc.doc))
                .map(|d| d.key.clone())
                .unwrap_or_default();
            raw.extend_from_slice(format!("  {key}: {}\n", doc.count).as_bytes());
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
    if sweep.op != "ids" {
        for doc in &changed {
            if let Some(snapshot) = snapshots.get(doc.repo) {
                if let Some(old) = snapshot.docs.get(doc.doc) {
                    if !split::diff(Some(&old.record), &old.pieces, &doc.split)
                        .removed_pieces
                        .is_empty()
                    {
                        return Err(write::fail(
                            1,
                            "a removal needs its reason; say why (--reason=\"...\") (ERR_INVALID_ARGUMENT)",
                        ));
                    }
                }
            }
        }
    }
    for doc in &changed {
        if let Some(snapshot) = snapshots.get(doc.repo) {
            if let Some(old) = snapshot.docs.get(doc.doc) {
                let diff = split::diff(Some(&old.record), &old.pieces, &doc.split);
                write::check_planned_names(&old.key, &diff)?;
            }
        }
    }
    let docs = changed.len();
    if sweep.dry {
        let mut answer = Vec::new();
        for doc in &changed {
            answer.extend_from_slice(&say_doc(label, &snapshots, doc));
        }
        answer.extend_from_slice(
            format!("{verb_name}: dry run: {total} in {docs} docs, nothing written\n").as_bytes(),
        );
        return Ok(Some(answer));
    }
    if docs == 0 {
        return Ok(Some(summary(label, sweep.op, total, docs)));
    }
    // stage every touched repo's docs with the edited ones and audit them
    let tree = scratch.path().join("write");
    let _ = fs::remove_dir_all(&tree);
    for &repo_at in &touched {
        let Some(snapshot) = snapshots.get(repo_at) else {
            continue;
        };
        let dir = tree.join("docs").join(&snapshot.repo);
        fs::create_dir_all(&dir)
            .map_err(|_| write::fail(2, "cannot stage the repo (ERR_STORAGE_WRITE)"))?;
        for doc in &snapshot.docs {
            let edited = changed
                .iter()
                .find(|c| {
                    c.repo == repo_at && {
                        snapshot.docs.get(c.doc).is_some_and(|d| d.slug == doc.slug)
                    }
                })
                .map(|c| c.outcome.stdout.as_slice());
            let bytes = edited.unwrap_or(&doc.markdown);
            fs::write(dir.join(format!("{}.md", doc.slug)), bytes)
                .map_err(|_| write::fail(2, "cannot stage the edited doc (ERR_STORAGE_WRITE)"))?;
        }
        let keys: Vec<Vec<u8>> = snapshot
            .docs
            .iter()
            .map(|d| d.key.clone().into_bytes())
            .collect();
        let files = write::audit_paths(&tree, &keys, snapshot.repo.as_bytes());
        let report = audit::audit_named(&files, grammar);
        if !report.clean() {
            return Err(Failure {
                rc: 1,
                raw: report.stderr,
                line: Some(format!(
                    "the result fails the grammar audit of repo {}; nothing written (ERR_SCHEMA_VIOLATION)",
                    snapshot.repo
                )),
            });
        }
    }
    let reason = if sweep.op == "ids" {
        "keyed by ctx docs ids".to_string()
    } else {
        String::new()
    };
    let mut wire_bytes = Vec::new();
    for doc in &changed {
        let Some(snapshot) = snapshots.get(doc.repo) else {
            continue;
        };
        let Some(old) = snapshot.docs.get(doc.doc) else {
            continue;
        };
        let (bytes, _) = write::build_diff_wire(
            Some(&old.record),
            &old.pieces,
            &doc.split,
            &old.key,
            &reason,
        )?;
        wire_bytes.extend_from_slice(&bytes);
    }
    for &repo_at in &touched {
        let Some(snapshot) = snapshots.get(repo_at) else {
            continue;
        };
        wire_bytes.extend_from_slice(&write::repo_version_item(
            &snapshot.repo,
            &snapshot.repo_version,
        )?);
    }
    match corpus::write_records(doorway, &wire_bytes) {
        Ok(_) => {
            let mut answer = Vec::new();
            for doc in &changed {
                answer.extend_from_slice(first_line(&say_doc(label, &snapshots, doc)));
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
                Some(line)
                    if line.contains("(ERR_ENTITY_EXISTS)") && line.contains("repo_version/") =>
                {
                    Ok(None)
                }
                Some(line) if line.contains("(ERR_ENTITY_EXISTS)") => Err(write::fail(
                    1,
                    "a doc was created while the write list was forming; retry (ERR_CONFLICT)",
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
/// The doc is absent, its reason missing, the landing refuses, or the bound ends.
pub fn run_remove(
    grammar: &Grammar,
    doorway: &Doorway,
    verb_name: &str,
    removal: &Removal<'_>,
) -> Result<Vec<u8>, Failure> {
    let mut attempt = 0;
    loop {
        attempt += 1;
        match remove_once(grammar, doorway, verb_name, removal) {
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
    grammar: &Grammar,
    doorway: &Doorway,
    verb_name: &str,
    removal: &Removal<'_>,
) -> Result<Option<Vec<u8>>, Failure> {
    let key = format!("{}/{}", removal.repo, removal.slug);
    let snapshot = corpus::load_repo(doorway, grammar, removal.repo).map_err(load_failure)?;
    let Some(doc) = snapshot.docs.iter().find(|d| d.key == key) else {
        return Err(write::fail(
            1,
            format!(
                "no such doc: {}/{} (ERR_ENTITY_NOT_FOUND)",
                removal.repo, removal.slug
            ),
        ));
    };
    if removal.dry {
        write::check_planned_name(&key)?;
        for piece in &doc.pieces {
            write::check_planned_name(&piece.key)?;
        }
        let mut answer =
            format!("docs remove: {}/{} removed\n", removal.repo, removal.slug).into_bytes();
        answer.extend_from_slice(&doc.markdown);
        answer.extend_from_slice(format!("{verb_name}: dry run, nothing written\n").as_bytes());
        return Ok(Some(answer));
    }
    if removal.reason.trim().is_empty() {
        return Err(write::fail(
            1,
            "a removal needs its reason; say why (--reason=\"...\") (ERR_INVALID_ARGUMENT)",
        ));
    }
    let mut wire_bytes = Vec::new();
    write::emit_remove_item(&mut wire_bytes, "doc", &key, removal.reason);
    for piece in &doc.pieces {
        write::emit_remove_item(
            &mut wire_bytes,
            &write::wire_container(&piece.container),
            &piece.key,
            removal.reason,
        );
    }
    wire_bytes.extend_from_slice(&write::repo_version_item(
        removal.repo,
        &snapshot.repo_version,
    )?);
    match corpus::write_records(doorway, &wire_bytes) {
        Ok(_) => Ok(Some(
            format!("docs remove: {}/{} removed\n", removal.repo, removal.slug).into_bytes(),
        )),
        Err(refusal) => {
            let line = wire::refusal_line(&refusal.stderr)
                .map(|l| String::from_utf8_lossy(&l).into_owned());
            match line {
                Some(line) if line.contains("(ERR_CONFLICT)") => Ok(None),
                Some(line)
                    if line.contains("(ERR_ENTITY_EXISTS)") && line.contains("repo_version/") =>
                {
                    Ok(None)
                }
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

fn say_doc(label: &str, snapshots: &[RepoSnapshot], doc: &ChangedDoc) -> Vec<u8> {
    let Some(snapshot) = snapshots.get(doc.repo) else {
        return Vec::new();
    };
    let Some(stored) = snapshot.docs.get(doc.doc) else {
        return Vec::new();
    };
    write::say(label, &stored.repo, &stored.slug, &doc.outcome)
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
