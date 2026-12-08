//! The one-doc write pipeline: read one repo's docs and fingerprints through the doorway, run
//! the edit engine, audit the repo over the read tree, re-list its keys, and commit one
//! conditioned batch that puts every doc read, retried bounded on a conflict. A refusal writes
//! nothing; `--dry-run` stops before the batch; no lock spans calls.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::audit;
use crate::corpus;
use crate::edit::{self, EditError, Outcome, Request};
use crate::grammar::Grammar;
use crate::scratch::Scratch;
use crate::wire::{self, Action, Doorway};

const RETRIES: usize = 5;

static SEED_COUNTER: AtomicU64 = AtomicU64::new(0);

/// A pipeline refusal: the exit code, any raw stderr to print before the line (the audit's
/// own output), and the line after the verb's name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    /// 1 a semantic refusal, 2 a storage or engine failure.
    pub rc: i32,
    /// Bytes to print before the verb's line, verbatim.
    pub raw: Vec<u8>,
    /// The message after the verb's name, when there is one.
    pub line: Option<String>,
}

pub(crate) fn fail(rc: i32, line: impl Into<String>) -> Failure {
    Failure {
        rc,
        raw: Vec::new(),
        line: Some(line.into()),
    }
}

pub(crate) struct RepoRead {
    pub(crate) keys: Vec<Vec<u8>>,
    pub(crate) fingerprints: Vec<(Vec<u8>, Vec<u8>)>,
    pub(crate) tree: PathBuf,
}

/// The pipelines's one answer: the bytes to print on stdout on success.
///
/// # Errors
///
/// A refusal at any step: the read, the edit, the audit, the re-list, or the batch.
pub fn run(
    grammar: &Grammar,
    doorway: &Doorway,
    scratch: &Scratch,
    verb_name: &str,
    label: &str,
    request: &Request,
) -> Result<Vec<u8>, Failure> {
    let mut attempt = 0;
    loop {
        attempt += 1;
        match once(grammar, doorway, scratch, verb_name, label, request) {
            Ok(Some(answer)) => return Ok(answer),
            Ok(None) => {
                if attempt >= RETRIES {
                    return Err(fail(1, "the corpus kept changing; retry (ERR_CONFLICT)"));
                }
            }
            Err(failure) => return Err(failure),
        }
    }
}

fn once(
    grammar: &Grammar,
    doorway: &Doorway,
    scratch: &Scratch,
    verb_name: &str,
    label: &str,
    request: &Request,
) -> Result<Option<Vec<u8>>, Failure> {
    let repo = request.repo.as_bytes().to_vec();
    let key = format!("{}/{}", request.repo, request.slug).into_bytes();
    let read = read_repo(doorway, scratch, &repo)?;
    let exists = read.keys.contains(&key);
    let old = if exists {
        fs::read(read.tree.join(corpus::address(&key)))
            .map_err(|_| fail(2, "cannot read the doc it just staged (ERR_STORAGE_READ)"))?
    } else {
        Vec::new()
    };
    let mut create = false;
    match request.op.as_str() {
        "new" => {
            if exists {
                return Err(fail(
                    1,
                    format!(
                        "{}/{} already exists (ERR_ENTITY_EXISTS)",
                        request.repo, request.slug
                    ),
                ));
            }
            create = true;
        }
        "write" => {
            if exists {
                if !request.replace {
                    return Err(fail(
                        1,
                        format!(
                            "{}/{} already exists; --replace rewrites it whole (ERR_ENTITY_EXISTS)",
                            request.repo, request.slug
                        ),
                    ));
                }
            } else if request.replace {
                return Err(fail(
                    1,
                    format!(
                        "no such doc: {}/{}; --replace rewrites an existing doc (ERR_ENTITY_NOT_FOUND)",
                        request.repo, request.slug
                    ),
                ));
            } else {
                create = true;
            }
        }
        _ => {
            if !exists {
                return Err(fail(
                    1,
                    format!(
                        "no such doc: {}/{} (ERR_ENTITY_NOT_FOUND)",
                        request.repo, request.slug
                    ),
                ));
            }
        }
    }
    let input = match request.op.as_str() {
        "new" => Vec::new(),
        "write" => request.payload.clone(),
        _ => old.clone(),
    };
    let mut attempt = request.clone();
    if request.op == "entry" || request.op == "ids" {
        attempt.seed = Some(id_seed());
    }
    attempt.no_eol = input.last().is_some_and(|&b| b != b'\n');
    let outcome = edit::run(&attempt, grammar, &input).map_err(|e| fail(1, e.message))?;
    if exists && outcome.stdout == old {
        return Ok(Some(
            format!(
                "{label}: {}/{} unchanged (nothing written)\n",
                request.repo, request.slug
            )
            .into_bytes(),
        ));
    }
    if request.dry {
        let mut answer = say(label, &request.repo, &request.slug, &outcome);
        answer.extend_from_slice(format!("{verb_name}: dry run, nothing written\n").as_bytes());
        return Ok(Some(answer));
    }
    let edited = read.tree.join(corpus::address(&key));
    if let Some(parent) = edited.parent() {
        fs::create_dir_all(parent)
            .map_err(|_| fail(2, "cannot make its write scratch (ERR_STORAGE_WRITE)"))?;
    }
    fs::write(&edited, &outcome.stdout)
        .map_err(|_| fail(2, "cannot stage the edited doc (ERR_STORAGE_WRITE)"))?;
    let mut audit_keys = read.keys.clone();
    if create && !audit_keys.contains(&key) {
        audit_keys.push(key.clone());
    }
    let audit_files = audit_paths(&read.tree, &audit_keys, &repo);
    let report = audit::audit_named(&audit_files, grammar);
    if !report.clean() {
        return Err(Failure {
            rc: 1,
            raw: report.stderr,
            line: Some(format!(
                "the result fails the grammar audit of repo {}; nothing written (ERR_SCHEMA_VIOLATION)",
                request.repo
            )),
        });
    }
    let now = list_repo(doorway, &request.repo)?;
    if now != read.keys {
        return Ok(None);
    }
    let mut actions = Vec::with_capacity(read.keys.len() + 1);
    for key in &read.keys {
        let value = fs::read(read.tree.join(corpus::address(key)))
            .map_err(|_| fail(2, "cannot read the staged doc (ERR_STORAGE_READ)"))?;
        actions.push(Action::Put {
            key: key.clone(),
            condition: fingerprint(&read, key)?,
            value,
        });
    }
    if create {
        actions.push(Action::Put {
            key: key.clone(),
            condition: b"absent".to_vec(),
            value: outcome.stdout.clone(),
        });
    }
    match doorway.call(&[b"batch"], &wire::batch_wire(&actions)) {
        Ok(_) => Ok(Some(say(label, &request.repo, &request.slug, &outcome))),
        Err(refusal) => {
            let line = wire::refusal_line(&refusal.stderr)
                .map_or_else(String::new, |l| String::from_utf8_lossy(&l).into_owned());
            if line.contains("(ERR_CONFLICT)") {
                Ok(None)
            } else if line.contains("(ERR_ENTITY_EXISTS)") {
                // the shell words every create conflict but new's with the --replace line
                let message = if request.op == "new" {
                    format!(
                        "{}/{} already exists (ERR_ENTITY_EXISTS)",
                        request.repo, request.slug
                    )
                } else {
                    format!(
                        "{}/{} already exists; --replace rewrites it whole (ERR_ENTITY_EXISTS)",
                        request.repo, request.slug
                    )
                };
                Err(fail(1, message))
            } else if line.is_empty() {
                Err(Failure {
                    rc: refusal.rc,
                    raw: refusal.stderr,
                    line: None,
                })
            } else {
                Err(fail(refusal.rc, line))
            }
        }
    }
}

pub(crate) fn read_repo(
    doorway: &Doorway,
    scratch: &Scratch,
    repo: &[u8],
) -> Result<RepoRead, Failure> {
    let tree = scratch.path().join("write");
    let _ = fs::remove_dir_all(&tree);
    let dir = tree
        .join("docs")
        .join(String::from_utf8_lossy(repo).as_ref());
    fs::create_dir_all(&dir)
        .map_err(|_| fail(2, "cannot make its write scratch (ERR_STORAGE_WRITE)"))?;
    let keys = list_repo(doorway, &String::from_utf8_lossy(repo))?;
    let mut fingerprints = Vec::with_capacity(keys.len());
    for key in &keys {
        let raw = doorway
            .call(&[b"get", key, b"--raw"], b"")
            .map_err(|refusal| {
                if refusal.rc == 1 {
                    fail(
                        1,
                        format!(
                            "no such doc: {} (ERR_ENTITY_NOT_FOUND)",
                            String::from_utf8_lossy(key)
                        ),
                    )
                } else {
                    refusal_failure(&refusal)
                }
            })?;
        let split = raw.iter().position(|&b| b == b'\n');
        let Some(at) = split else {
            return Err(fail(
                2,
                format!(
                    "cannot read the fingerprint of {} (ERR_STORAGE_READ)",
                    String::from_utf8_lossy(key)
                ),
            ));
        };
        let first = &raw[..at];
        let Some(fp) = first.strip_prefix(b"fingerprint: ") else {
            return Err(fail(
                2,
                format!(
                    "cannot read the fingerprint of {} (ERR_STORAGE_READ)",
                    String::from_utf8_lossy(key)
                ),
            ));
        };
        let Some((repo_key, slug)) = corpus::split_key(key) else {
            return Err(fail(2, "cannot stage the repo (ERR_STORAGE_WRITE)"));
        };
        let _ = repo_key;
        let path = tree
            .join("docs")
            .join(String::from_utf8_lossy(repo).as_ref())
            .join(format!("{}.md", String::from_utf8_lossy(slug)));
        fs::write(&path, &raw[at + 1..])
            .map_err(|_| fail(2, "cannot stage the repo (ERR_STORAGE_WRITE)"))?;
        fingerprints.push((key.clone(), fp.to_vec()));
    }
    Ok(RepoRead {
        keys,
        fingerprints,
        tree,
    })
}

pub(crate) fn list_repo(doorway: &Doorway, repo: &str) -> Result<Vec<Vec<u8>>, Failure> {
    let mut prefix = repo.as_bytes().to_vec();
    prefix.push(b'/');
    let answer = doorway
        .call(&[b"list", &prefix], b"")
        .map_err(|refusal| refusal_failure(&refusal))?;
    wire::list_keys(&answer)
        .map_err(|_| fail(2, "cannot read the corpus answer (ERR_STORAGE_READ)"))
}

pub(crate) fn fingerprint(read: &RepoRead, key: &[u8]) -> Result<Vec<u8>, Failure> {
    read.fingerprints
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, fp)| fp.clone())
        .ok_or_else(|| {
            fail(
                2,
                format!(
                    "cannot read the fingerprint of {} (ERR_STORAGE_READ)",
                    String::from_utf8_lossy(key)
                ),
            )
        })
}

pub(crate) fn refusal_failure(refusal: &wire::Refusal) -> Failure {
    if let Some(line) = wire::refusal_line(&refusal.stderr) {
        Failure {
            rc: refusal.rc,
            raw: Vec::new(),
            line: Some(String::from_utf8_lossy(&line).into_owned()),
        }
    } else {
        Failure {
            rc: refusal.rc,
            raw: refusal.stderr.clone(),
            line: None,
        }
    }
}

pub(crate) fn audit_paths(tree: &Path, keys: &[Vec<u8>], repo: &[u8]) -> Vec<(PathBuf, String)> {
    let mut selected: Vec<(PathBuf, String)> = keys
        .iter()
        .filter(|key| corpus::in_repo(key, repo))
        .map(|key| {
            (
                tree.join(corpus::address(key)),
                format!("docs/{}.md", String::from_utf8_lossy(key)),
            )
        })
        .collect();
    // the shell's audit walks the glob docs/<repo>/*.md in C byte order, so the labels order
    // the audit, not the bare keys (a key that prefixes another sorts differently than its path)
    selected.sort_by(|a, b| a.1.as_bytes().cmp(b.1.as_bytes()));
    selected
}

pub(crate) fn say(label: &str, repo: &str, slug: &str, outcome: &Outcome) -> Vec<u8> {
    let mut note = outcome.note.clone();
    if let Some(listing) = &outcome.listing {
        note.push(b'\n');
        note.extend_from_slice(listing);
    }
    if let Some(show) = &outcome.show {
        note.push(b'\n');
        note.extend_from_slice(show);
    }
    let mut out = Vec::new();
    for (i, line) in note.split(|&b| b == b'\n').enumerate() {
        if i == 0 {
            out.extend_from_slice(format!("{label}: {repo}/{slug} ").as_bytes());
        }
        out.extend_from_slice(line);
        out.push(b'\n');
    }
    out
}

pub(crate) fn id_seed() -> String {
    if let Ok(seed) = std::env::var("DOCS_ID_SEED") {
        if !seed.is_empty() {
            return seed;
        }
    }
    #[cfg(unix)]
    {
        use std::io::Read;
        if let Ok(mut device) = fs::File::open("/dev/urandom") {
            let mut word = [0u8; 4];
            if device.read_exact(&mut word).is_ok() {
                return u32::from_ne_bytes(word).to_string();
            }
        }
    }
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let n = SEED_COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{}{nanos}{n}", std::process::id())
}

impl From<EditError> for Failure {
    fn from(error: EditError) -> Self {
        fail(1, error.message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_answer_prefixes_the_note_and_keeps_its_other_lines() {
        let outcome = Outcome {
            stdout: Vec::new(),
            note: b"header updated (description)".to_vec(),
            listing: None,
            show: None,
        };
        assert_eq!(
            String::from_utf8_lossy(&say("docs header", "r", "s", &outcome)),
            "docs header: r/s header updated (description)\n"
        );
    }

    #[test]
    fn a_dry_show_follows_the_note_line() {
        let outcome = Outcome {
            stdout: Vec::new(),
            note: b"entry/x added at the end".to_vec(),
            listing: None,
            show: Some(b"  - rule: \"x\"".to_vec()),
        };
        assert_eq!(
            String::from_utf8_lossy(&say("docs entry", "r", "s", &outcome)),
            "docs entry: r/s entry/x added at the end\n  - rule: \"x\"\n"
        );
    }

    #[test]
    fn the_audit_labels_order_as_the_shell_glob_does() {
        let keys = vec![b"r/foo".to_vec(), b"r/foo-bar".to_vec()];
        let paths = audit_paths(Path::new("/tree"), &keys, b"r");
        let labels: Vec<&str> = paths.iter().map(|(_, label)| label.as_str()).collect();
        assert_eq!(labels, vec!["docs/r/foo-bar.md", "docs/r/foo.md"]);
    }
}
