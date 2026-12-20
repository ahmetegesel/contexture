//! The change-aware check: the completeness, freshness, untracked-claimant and dead-source
//! judgments the shell's `docs-check.awk` made over a decoded delta and the selected corpus.
//! The rule is the same: a source claims a path by the shared glob rule, a changed governed
//! file must have a claiming doc among the delta's doc paths, an untracked claimant leaves the
//! reconciliation to the process, and a deleted path a glob alone claimed is a dead source.
//!
//! `docs-glob.awk`'s rule lives in `glob`; this module carries the engine and its words.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use crate::corpus::{self, Item};
use crate::delta::{self, Delta};
use crate::glob;
use crate::model::Doc;

/// The code extensions the governed set counts, case-sensitively, as the shell's ERE did.
const CODE_EXTENSIONS: &[&[u8]] = &[
    b".awk",
    b".cs",
    b".js",
    b".cjs",
    b".mjs",
    b".jsx",
    b".ts",
    b".tsx",
    b".vue",
    b".svelte",
    b".astro",
    b".dart",
    b".py",
    b".rb",
    b".php",
    b".java",
    b".kt",
    b".kts",
    b".go",
    b".rs",
    b".swift",
    b".c",
    b".h",
    b".cc",
    b".cpp",
    b".hpp",
    b".sh",
    b".bash",
    b".zsh",
    b".sql",
    b".proto",
    b".graphql",
    b".gql",
    b".html",
    b".css",
    b".scss",
    b".sass",
    b".less",
    b".lua",
    b".pl",
    b".r",
    b".ex",
    b".exs",
    b".erl",
    b".hs",
    b".cshtml",
];

/// One check run: the exact stdout and stderr the shell engine printed and its exit code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// The answer, as the engine wrote standard output.
    pub stdout: Vec<u8>,
    /// The diagnostics, as the engine wrote standard error.
    pub stderr: Vec<u8>,
    /// The exit code: 0 clean, 1 a finding, 2 a read failure.
    pub rc: i32,
}

/// The check's inputs.
pub struct Spec<'a> {
    /// The selected corpus docs, in the store's order.
    pub docs: &'a [Item],
    /// The decoded delta.
    pub delta: &'a Delta,
    /// The extensionless delta paths the verb vouched for: whether each is a shebang script.
    pub shebangs: &'a [(bool, Vec<u8>)],
    /// The dead-glob universe when the delta deletes a path.
    pub universe: Option<&'a delta::Universe>,
    /// The declared corpus root (the shell's `corpus_root`; empty reads as `docs`).
    pub corpus_root: &'a [u8],
    /// Whether a doc rides at its logical address too (a caller's list).
    pub logical_rides: bool,
    /// The workspace root, for the claimant trackedness probe.
    pub root: &'a Path,
    /// The universe notice's label: `[CHECK NOTICE]` for the check, `[GATE NOTICE]` for the gate.
    pub notice_label: &'a str,
}

#[derive(Clone)]
struct Candidate {
    repo: Vec<u8>,
    slug: Vec<u8>,
    glob: Vec<u8>,
    least: Vec<u8>,
    count: usize,
}

struct Affected {
    repo: Vec<u8>,
    doc: Vec<u8>,
    files: Vec<Vec<u8>>,
    fresh: bool,
    real_fresh: bool,
    arch_only: bool,
}

/// Run the check, as `docs-check.awk` ran behind its verb.
#[must_use]
pub fn run(spec: &Spec<'_>) -> Report {
    let declared = if spec.corpus_root.is_empty() {
        b"docs".to_vec()
    } else {
        spec.corpus_root.to_vec()
    };
    let mut root_with_slash = declared.clone();
    root_with_slash.push(b'/');

    let mut touched: Vec<Vec<u8>> = Vec::new();
    let mut touched_set: HashSet<Vec<u8>> = HashSet::new();
    let mut deleted: HashSet<Vec<u8>> = HashSet::new();
    let mut touched_docs: HashSet<Vec<u8>> = HashSet::new();
    let mut arch_touched: Vec<Vec<u8>> = Vec::new();
    let mut touched_count = 0usize;

    for line in &spec.delta.lines {
        match (line.status, line.paths.as_slice()) {
            (Some(b'R'), [old, new]) => {
                deleted.insert(old.clone());
                push_unique(&mut touched, &mut touched_set, old.clone());
                touched_count += 1;
                push_unique(&mut touched, &mut touched_set, new.clone());
                touched_count += 1;
                doc_touch(
                    new,
                    &root_with_slash,
                    spec.logical_rides,
                    &mut touched_docs,
                    &mut arch_touched,
                );
            }
            (status, [path]) => {
                if status == Some(b'D') {
                    deleted.insert(path.clone());
                }
                push_unique(&mut touched, &mut touched_set, path.clone());
                touched_count += 1;
                doc_touch(
                    path,
                    &root_with_slash,
                    spec.logical_rides,
                    &mut touched_docs,
                    &mut arch_touched,
                );
            }
            _ => {}
        }
    }

    let mut vouched: HashMap<Vec<u8>, bool> = HashMap::new();
    for (shebang, path) in spec.shebangs {
        vouched.insert(path.clone(), *shebang);
    }
    let mut listed: HashSet<Vec<u8>> = HashSet::new();
    let mut claimed: HashSet<Vec<u8>> = HashSet::new();
    let mut file_claimants: HashMap<Vec<u8>, Vec<u8>> = HashMap::new();
    let mut claimant_paths: HashMap<Vec<u8>, Vec<Vec<u8>>> = HashMap::new();
    let mut file_fresh: HashSet<Vec<u8>> = HashSet::new();
    let mut file_real_fresh: HashSet<Vec<u8>> = HashSet::new();
    let mut arch_only: Vec<Vec<u8>> = Vec::new();
    let mut arch_only_set: HashSet<Vec<u8>> = HashSet::new();
    let mut claimant_cache: HashMap<Vec<u8>, bool> = HashMap::new();
    let mut affected: Vec<Vec<u8>> = Vec::new();
    let mut affected_set: HashSet<Vec<u8>> = HashSet::new();
    let mut affected_info: HashMap<Vec<u8>, Affected> = HashMap::new();
    let mut candidates: Vec<Candidate> = Vec::new();
    let mut cand_at: HashMap<Vec<u8>, usize> = HashMap::new();
    let mut claim_seen: HashSet<Vec<u8>> = HashSet::new();
    let mut dead_exact: Vec<(Vec<u8>, Vec<u8>, Vec<u8>)> = Vec::new();
    let mut dead_exact_set: HashSet<Vec<u8>> = HashSet::new();
    let mut checked_docs: HashSet<Vec<u8>> = HashSet::new();

    for item in spec.docs {
        let label = corpus::address(&item.key);
        if !checked_docs.insert(label.clone().into_bytes()) {
            continue;
        }
        let doc = Doc::open(&item.bytes);
        let mut slug: Vec<u8> = Vec::new();
        if let Some(first) = doc.line(0) {
            let words = crate::model::fields(first);
            if words.first() == Some(&b"@doc".as_slice()) {
                slug = words.get(2).map_or_else(Vec::new, |w| w.to_vec());
            }
        }
        let mut curr_repo: Vec<u8> = Vec::new();
        let mut curr_sources: Vec<u8> = Vec::new();
        for (i, line) in doc.lines.iter().enumerate() {
            if i < 15 && line.starts_with(b"  repo:") {
                curr_repo = strip_field(line, b"  repo:");
            }
            if i < 20 && line.starts_with(b"  sources:") {
                curr_sources = source_list(line);
            }
        }
        if curr_sources.is_empty() {
            continue;
        }
        process_doc(
            &label.into_bytes(),
            &slug,
            &curr_repo,
            &curr_sources,
            &touched,
            &deleted,
            &touched_docs,
            &arch_touched,
            &mut listed,
            &mut claimed,
            &mut file_claimants,
            &mut claimant_paths,
            &mut file_fresh,
            &mut file_real_fresh,
            &mut arch_only,
            &mut arch_only_set,
            &mut affected,
            &mut affected_set,
            &mut affected_info,
            &mut candidates,
            &mut cand_at,
            &mut claim_seen,
            &mut dead_exact,
            &mut dead_exact_set,
        );
    }

    let mut out = Vec::new();
    let mut err = Vec::new();
    if touched_count == 0 {
        out.extend_from_slice(b"docs-check: 0 modified files provided on stdin.\n");
        return Report {
            stdout: out,
            stderr: err,
            rc: 0,
        };
    }

    out.extend_from_slice(b"--- TOUCHED DOCUMENTATION ---\n");
    if affected.is_empty() {
        out.extend_from_slice(b"none (no documented files modified)\n");
    } else {
        for slug in &affected {
            let Some(info) = affected_info.get(slug) else {
                continue;
            };
            out.extend_from_slice(b"AFFECTED: ");
            out.extend_from_slice(slug);
            out.extend_from_slice(b" [");
            out.extend_from_slice(&info.repo);
            out.extend_from_slice(b"] -> ");
            out.extend_from_slice(&info.doc);
            out.push(b'\n');
            out.extend_from_slice(b"  files: ");
            join_into(&mut out, &info.files, b", ");
            out.push(b'\n');
        }
    }
    out.push(b'\n');

    let mut uncovered = 0usize;
    out.extend_from_slice(b"--- COVERAGE AUDIT (COMPLETENESS) ---\n");
    for path in &touched {
        if deleted.contains(path) {
            continue;
        }
        if !governed(path, &claimed, &vouched, &listed) {
            continue;
        }
        if !claimed.contains(path) {
            out.extend_from_slice(b"UNCOVERED: ");
            out.extend_from_slice(path);
            out.push(b'\n');
            uncovered += 1;
        }
    }
    if uncovered == 0 {
        out.extend_from_slice(b"CLEAN: all touched code files are covered by sources globs.\n");
    }
    out.push(b'\n');

    out.extend_from_slice(b"--- FRESHNESS AUDIT ---\n");
    let mut stale = 0usize;
    let mut untracked_claimants = 0usize;
    for path in &touched {
        let guide = governed_guide(path, &claimed);
        if !governed(path, &claimed, &vouched, &listed) && !guide {
            continue;
        }
        if !claimed.contains(path) || file_fresh.contains(path) {
            continue;
        }
        let claimants = claimant_paths.get(path).map_or(&[][..], Vec::as_slice);
        if !any_claimant_tracked(spec.root, &declared, claimants, &mut claimant_cache) {
            out.extend_from_slice(b"UNTRACKED CLAIMANT: ");
            if let Some(names) = file_claimants.get(path) {
                out.extend_from_slice(names);
            }
            out.extend_from_slice(b" (governed file ");
            out.extend_from_slice(path);
            out.extend_from_slice(
                b" changed; its claimants are untracked and cannot ride a tracked delta)\n",
            );
            out.extend_from_slice(b"  file: ");
            out.extend_from_slice(path);
            out.push(b'\n');
            out.extend_from_slice(b"  claimant: ");
            join_into(&mut out, claimants, b", ");
            out.push(b'\n');
            out.extend_from_slice(b"  reconciliation: process-owned via the docs-drift flow\n");
            untracked_claimants += 1;
            continue;
        }
        let action: &[u8] = if guide {
            if deleted.contains(path) {
                b"guide deleted without corpus update"
            } else {
                b"guide modified without corpus update"
            }
        } else if deleted.contains(path) {
            b"code deleted without doc update"
        } else {
            b"code modified without doc update"
        };
        out.extend_from_slice(b"STALE DOC: ");
        if let Some(names) = file_claimants.get(path) {
            out.extend_from_slice(names);
        }
        out.extend_from_slice(b" (");
        out.extend_from_slice(action);
        out.extend_from_slice(b")\n  file: ");
        out.extend_from_slice(path);
        out.push(b'\n');
        stale += 1;
    }
    for slug in &affected {
        let Some(info) = affected_info.get(slug) else {
            continue;
        };
        if !info.fresh {
            continue;
        }
        if info.arch_only && !info.real_fresh {
            out.extend_from_slice(b"FRESH (BLANKET): ");
            out.extend_from_slice(&info.repo);
            out.extend_from_slice(b" > ");
            out.extend_from_slice(slug);
            out.extend_from_slice(b" (counted fresh only because an architecture/overview/workspace doc was touched)\n");
        } else {
            out.extend_from_slice(b"FRESH: ");
            out.extend_from_slice(&info.repo);
            out.extend_from_slice(b" > ");
            out.extend_from_slice(slug);
            out.extend_from_slice(b" (doc updated in change delta)\n");
        }
    }
    let arch_count = arch_only
        .iter()
        .filter(|path| !file_real_fresh.contains(*path))
        .count();
    if arch_count > 0 {
        out.extend_from_slice(
            format!(
                "ARCH-COVERED: {arch_count} file(s) counted fresh ONLY because an architecture/overview/workspace doc was touched, not because their own claiming doc rode the change.\n"
            )
            .as_bytes(),
        );
        out.extend_from_slice(
            b"  This is a blanket, not evidence. Verify those docs directly before reading the verdict as clean.\n",
        );
    }
    if stale == 0 && !affected.is_empty() {
        out.extend_from_slice(b"CLEAN: all affected code files have corresponding doc updates.\n");
    } else if affected.is_empty() {
        out.extend_from_slice(b"CLEAN: no documented units affected.\n");
    }
    out.push(b'\n');

    let dead_globs = judge_globs(spec.universe, &candidates, &mut err, spec.notice_label);
    let dead_count = dead_exact.len() + dead_globs.len();
    if dead_count > 0 {
        out.extend_from_slice(b"--- DEAD SOURCES AUDIT ---\n");
        for (path, repo, slug) in &dead_exact {
            out.extend_from_slice(b"DEAD SOURCE: ");
            out.extend_from_slice(repo);
            out.push(b'/');
            out.extend_from_slice(slug);
            out.extend_from_slice(b" still explicitly lists deleted file '");
            out.extend_from_slice(path);
            out.extend_from_slice(b"' in sources: (cleanup required)\n");
        }
        for (candidate, more) in dead_globs {
            out.extend_from_slice(b"DEAD SOURCE: ");
            out.extend_from_slice(&candidate.repo);
            out.push(b'/');
            out.extend_from_slice(&candidate.slug);
            out.extend_from_slice(b" lists glob '");
            out.extend_from_slice(&candidate.glob);
            out.extend_from_slice(b"' that no longer matches any file after deleting '");
            out.extend_from_slice(&candidate.least);
            out.push(b'\'');
            if more > 0 {
                out.extend_from_slice(format!(" and {more} more").as_bytes());
            }
            out.extend_from_slice(b" (cleanup required)\n");
        }
        out.push(b'\n');
    }

    let rc = if uncovered > 0 || stale > 0 || dead_count > 0 {
        if uncovered > 0 {
            err.extend_from_slice(
                format!(
                    "docs-check: FAILED: {uncovered} code file(s) are uncovered by any documentation.\n"
                )
                .as_bytes(),
            );
        }
        if stale > 0 {
            err.extend_from_slice(
                format!("docs-check: FAILED: {stale} file(s) are stale (changed without a doc update).\n")
                    .as_bytes(),
            );
        }
        if dead_count > 0 {
            err.extend_from_slice(
                format!(
                    "docs-check: FAILED: {dead_count} dead source(s): a deleted file still explicitly listed in doc sources, or a glob source no file matches after the delta.\n"
                )
                .as_bytes(),
            );
        }
        1
    } else if untracked_claimants > 0 {
        out.extend_from_slice(
            format!(
                "docs-check: CLEAN (PROCESS-OWNED): {untracked_claimants} governed file(s) carry untracked claimants; the delta cannot verify them; reconciliation is process-owned via the docs-drift flow.\n"
            )
            .as_bytes(),
        );
        0
    } else {
        out.extend_from_slice(
            b"docs-check: CLEAN: all touched code files are covered and fresh.\n",
        );
        0
    };
    Report {
        stdout: out,
        stderr: err,
        rc,
    }
}

fn push_unique(list: &mut Vec<Vec<u8>>, set: &mut HashSet<Vec<u8>>, value: Vec<u8>) {
    if set.insert(value.clone()) {
        list.push(value);
    }
}

fn join_into(out: &mut Vec<u8>, parts: &[Vec<u8>], sep: &[u8]) {
    for (i, part) in parts.iter().enumerate() {
        if i > 0 {
            out.extend_from_slice(sep);
        }
        out.extend_from_slice(part);
    }
}

/// The value after a header marker and its spaces; trailing bytes kept as the shell kept them.
fn strip_field(line: &[u8], marker: &[u8]) -> Vec<u8> {
    let rest = &line[marker.len().min(line.len())..];
    let trimmed = rest.iter().skip_while(|&&b| b == b' ').copied().collect();
    trimmed
}

/// The `sources:` header's value exactly as `docs-check.awk` read it: the bracketed list's inside
/// when a `[` follows the prefix, else the whole line with a trailing `]` and spaces removed.
fn source_list(line: &[u8]) -> Vec<u8> {
    let marker = b"  sources:";
    let rest = &line[marker.len().min(line.len())..];
    let after_spaces = rest
        .iter()
        .skip_while(|&&b| b == b' ')
        .copied()
        .collect::<Vec<u8>>();
    let mut value = if after_spaces.first() == Some(&b'[') {
        after_spaces[1..].to_vec()
    } else {
        line.to_vec()
    };
    if let Some(at) = value.iter().rposition(|&b| b == b']') {
        if value[at + 1..].iter().all(|&b| b == b' ') {
            value.truncate(at);
        }
    }
    value
}

/// Add one delta path's doc touch: a doc at `docs/<repo>/<slug>.md` under the declared root, or
/// at its logical address in a caller's list.
fn doc_touch(
    path: &[u8],
    root_with_slash: &[u8],
    logical_rides: bool,
    touched_docs: &mut HashSet<Vec<u8>>,
    arch_touched: &mut Vec<Vec<u8>>,
) {
    let logical = if let Some(rest) = path.strip_prefix(root_with_slash) {
        let mut d = b"docs/".to_vec();
        d.extend_from_slice(rest);
        d
    } else if logical_rides {
        path.to_vec()
    } else {
        return;
    };
    let Some((repo, slug)) = split_logical_doc(&logical) else {
        return;
    };
    let mut key = repo.to_vec();
    key.push(0);
    key.extend_from_slice(slug);
    touched_docs.insert(key);
    if (slug == b"architecture" || slug == b"overview" || repo == b"workspace")
        && !arch_touched.iter().any(|r| r == repo)
    {
        arch_touched.push(repo.to_vec());
    }
}

fn split_logical_doc(path: &[u8]) -> Option<(&[u8], &[u8])> {
    let rest = path.strip_prefix(b"docs/")?;
    let mut parts = rest.split(|&b| b == b'/');
    let (Some(repo), Some(slug), None) = (parts.next(), parts.next(), parts.next()) else {
        return None;
    };
    if repo.is_empty() || slug.is_empty() || !slug.ends_with(b".md") || slug.len() <= 3 {
        return None;
    }
    Some((repo, &slug[..slug.len() - 3]))
}

#[expect(
    clippy::too_many_arguments,
    reason = "the shell engine's state is threaded explicitly; one table per parameter keeps the port one-to-one"
)]
fn process_doc(
    label: &[u8],
    slug: &[u8],
    repo: &[u8],
    sources: &[u8],
    touched: &[Vec<u8>],
    deleted: &HashSet<Vec<u8>>,
    touched_docs: &HashSet<Vec<u8>>,
    arch_touched: &[Vec<u8>],
    listed: &mut HashSet<Vec<u8>>,
    claimed: &mut HashSet<Vec<u8>>,
    file_claimants: &mut HashMap<Vec<u8>, Vec<u8>>,
    claimant_paths: &mut HashMap<Vec<u8>, Vec<Vec<u8>>>,
    file_fresh: &mut HashSet<Vec<u8>>,
    file_real_fresh: &mut HashSet<Vec<u8>>,
    arch_only: &mut Vec<Vec<u8>>,
    arch_only_set: &mut HashSet<Vec<u8>>,
    affected: &mut Vec<Vec<u8>>,
    affected_set: &mut HashSet<Vec<u8>>,
    affected_info: &mut HashMap<Vec<u8>, Affected>,
    candidates: &mut Vec<Candidate>,
    cand_at: &mut HashMap<Vec<u8>, usize>,
    claim_seen: &mut HashSet<Vec<u8>>,
    dead_exact: &mut Vec<(Vec<u8>, Vec<u8>, Vec<u8>)>,
    dead_exact_set: &mut HashSet<Vec<u8>>,
) {
    let globs = glob::split_sources(sources);
    for path in touched {
        let normalized = if repo == b"workspace" {
            path.clone()
        } else {
            let with_product = prefixed(b"projects/", repo, path);
            if let Some(rest) = with_product {
                rest.to_vec()
            } else if let Some(rest) = prefixed(repo, b"", path) {
                rest.to_vec()
            } else {
                continue;
            }
        };
        let mut matched = false;
        let mut exact = false;
        for source in &globs {
            if normalized == *source {
                matched = true;
                exact = true;
            } else if (!matched || deleted.contains(path))
                && glob::source_matches(&normalized, source)
            {
                matched = true;
                if deleted.contains(path) {
                    claim_glob(repo, slug, source, path, candidates, cand_at, claim_seen);
                }
            }
        }
        if !matched {
            continue;
        }
        if exact {
            listed.insert(path.clone());
        }
        claimed.insert(path.clone());
        let name = {
            let mut n = repo.to_vec();
            n.push(b'/');
            n.extend_from_slice(slug);
            n
        };
        let entry = file_claimants.entry(path.clone()).or_default();
        if !entry.is_empty() {
            entry.extend_from_slice(b", ");
        }
        entry.extend_from_slice(&name);
        claimant_paths
            .entry(path.clone())
            .or_default()
            .push(label.to_vec());
        if affected_set.insert(slug.to_vec()) {
            affected.push(slug.to_vec());
            affected_info.insert(
                slug.to_vec(),
                Affected {
                    repo: repo.to_vec(),
                    doc: label.to_vec(),
                    files: Vec::new(),
                    fresh: false,
                    real_fresh: false,
                    arch_only: false,
                },
            );
        }
        if let Some(info) = affected_info.get_mut(slug) {
            info.files.push(normalized);
        }
        let mut doc_key = repo.to_vec();
        doc_key.push(0);
        doc_key.extend_from_slice(slug);
        let touched_doc = touched_docs.contains(&doc_key);
        let arch_doc = arch_touched.iter().any(|r| r == repo || r == b"workspace");
        if touched_doc {
            file_fresh.insert(path.clone());
            file_real_fresh.insert(path.clone());
            if let Some(info) = affected_info.get_mut(slug) {
                info.fresh = true;
                info.real_fresh = true;
            }
        } else if arch_doc {
            file_fresh.insert(path.clone());
            if arch_only_set.insert(path.clone()) {
                arch_only.push(path.clone());
            }
            if let Some(info) = affected_info.get_mut(slug) {
                info.fresh = true;
                info.arch_only = true;
            }
        }
        if deleted.contains(path) && exact {
            let mut key = path.clone();
            key.push(0);
            key.extend_from_slice(repo);
            key.push(0);
            key.extend_from_slice(slug);
            if dead_exact_set.insert(key) {
                dead_exact.push((path.clone(), repo.to_vec(), slug.to_vec()));
            }
        }
    }
}

/// `path` with `<prefix><repo>/` stripped, if it starts with it.
fn prefixed<'a>(prefix: &[u8], repo: &[u8], path: &'a [u8]) -> Option<&'a [u8]> {
    let mut start = prefix.to_vec();
    start.extend_from_slice(repo);
    start.push(b'/');
    path.strip_prefix(start.as_slice())
}

fn claim_glob(
    repo: &[u8],
    slug: &[u8],
    source: &[u8],
    path: &[u8],
    candidates: &mut Vec<Candidate>,
    cand_at: &mut HashMap<Vec<u8>, usize>,
    claim_seen: &mut HashSet<Vec<u8>>,
) {
    let mut key = repo.to_vec();
    key.push(0);
    key.extend_from_slice(slug);
    key.push(0);
    key.extend_from_slice(source);
    let mut seen = key.clone();
    seen.push(0);
    seen.extend_from_slice(path);
    if !claim_seen.insert(seen) {
        return;
    }
    let index = match cand_at.get(&key) {
        Some(&index) => index,
        None => {
            let index = candidates.len();
            cand_at.insert(key, index);
            candidates.push(Candidate {
                repo: repo.to_vec(),
                slug: slug.to_vec(),
                glob: source.to_vec(),
                least: path.to_vec(),
                count: 0,
            });
            index
        }
    };
    if let Some(candidate) = candidates.get_mut(index) {
        if path < candidate.least.as_slice() {
            candidate.least = path.to_vec();
        }
        candidate.count += 1;
    }
}

fn is_excluded(path: &[u8]) -> bool {
    contains(path, b".spec.")
        || contains(path, b"/spec/")
        || path.starts_with(b"spec/")
        || contains(path, b".Test")
        || contains(path, b".Tests")
        || contains(path, b".min.")
        || contains(path, b".generated.")
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty() && haystack.windows(needle.len()).any(|w| w == needle)
}

/// The governed set: the code extensions, an extensionless file the verb vouched for, a path a
/// header source lists exactly, and (for the guide test) a depth-one `docs/*.md` a doc claims.
fn governed(
    path: &[u8],
    claimed: &HashSet<Vec<u8>>,
    vouched: &HashMap<Vec<u8>, bool>,
    listed: &HashSet<Vec<u8>>,
) -> bool {
    if is_excluded(path) {
        return false;
    }
    if path.starts_with(b".contexture/") && !claimed.contains(path) {
        return false;
    }
    if CODE_EXTENSIONS.iter().any(|ext| path.ends_with(ext)) {
        return true;
    }
    let base = path.rsplit(|&b| b == b'/').next().unwrap_or(path);
    if !base.is_empty() && base.get(1..).is_some_and(|rest| rest.contains(&b'.')) {
        return false;
    }
    if let Some(shebang) = vouched.get(path) {
        return *shebang;
    }
    listed.contains(path)
}

fn governed_guide(path: &[u8], claimed: &HashSet<Vec<u8>>) -> bool {
    let Some(rest) = path.strip_prefix(b"docs/") else {
        return false;
    };
    if rest.is_empty() || rest.contains(&b'/') || !rest.ends_with(b".md") || rest.len() <= 3 {
        return false;
    }
    !is_excluded(path) && claimed.contains(path)
}

/// Whether one of a file's claimants is tracked at the declared root (memoized per path, as the
/// shell's `tracked_cache` was: one git probe per claimant for the whole run, not per file).
fn any_claimant_tracked(
    root: &Path,
    declared: &[u8],
    claimants: &[Vec<u8>],
    cache: &mut HashMap<Vec<u8>, bool>,
) -> bool {
    claimants.iter().any(|claimant| {
        *cache
            .entry(claimant.clone())
            .or_insert_with(|| delta::claimant_is_tracked(root, declared, claimant))
    })
}

/// The dead-glob test over the universe; returns the dead candidates and their extra counts,
/// and writes the unlisted-repository notice to `err`.
fn judge_globs(
    universe: Option<&delta::Universe>,
    candidates: &[Candidate],
    err: &mut Vec<u8>,
    label: &str,
) -> Vec<(Candidate, usize)> {
    let Some(universe) = universe else {
        return Vec::new();
    };
    if candidates.is_empty() || universe.is_empty() {
        return Vec::new();
    }
    let mut dead = Vec::new();
    let mut skipped = 0usize;
    let mut skip_list: Vec<Vec<u8>> = Vec::new();
    let mut seen_home: HashSet<Vec<u8>> = HashSet::new();
    let mut homes: Vec<Vec<u8>> = Vec::new();
    for candidate in candidates {
        let home = candidate_home(candidate, universe);
        let listed = universe
            .repos
            .iter()
            .find(|(repo, _)| *repo == home)
            .is_some_and(|(_, listed)| *listed);
        if !listed {
            skipped += 1;
            let mut entry = candidate.repo.clone();
            entry.push(b'/');
            entry.extend_from_slice(&candidate.slug);
            entry.extend_from_slice(b" '");
            entry.extend_from_slice(&candidate.glob);
            entry.push(b'\'');
            skip_list.push(entry);
            if seen_home.insert(home.clone()) {
                homes.push(home);
            }
        } else if !glob_survives(candidate, universe) {
            dead.push((candidate.clone(), 0usize));
        }
    }
    if skipped > 0 {
        err.extend_from_slice(label.as_bytes());
        err.push(b' ');
        err.extend_from_slice(format!("{skipped} glob source(s) claimed a deleted path in a repository git lists nothing for (").as_bytes());
        for (i, home) in homes.iter().enumerate() {
            if i > 0 {
                err.extend_from_slice(b", ");
            }
            if home == b"." {
                err.extend_from_slice(b"the workspace root");
            } else {
                err.extend_from_slice(home);
            }
        }
        err.extend_from_slice(b"); the check does not judge them: ");
        for (i, entry) in skip_list.iter().enumerate() {
            if i > 0 {
                err.extend_from_slice(b", ");
            }
            err.extend_from_slice(entry);
        }
        err.push(b'\n');
    }
    dead.into_iter()
        .map(|(candidate, _)| {
            let more = candidate.count.saturating_sub(1);
            (candidate, more)
        })
        .collect()
}

fn candidate_home(candidate: &Candidate, universe: &delta::Universe) -> Vec<u8> {
    let scope = if candidate.repo == b"workspace" {
        glob::source_prefix(&candidate.glob)
    } else {
        candidate.least.clone()
    };
    for (repo, _) in &universe.repos {
        if repo == b"." {
            continue;
        }
        let mut prefix = repo.clone();
        prefix.push(b'/');
        if scope.starts_with(prefix.as_slice()) {
            return repo.clone();
        }
    }
    b".".to_vec()
}

fn glob_survives(candidate: &Candidate, universe: &delta::Universe) -> bool {
    let literal = glob::source_prefix(&candidate.glob);
    for path in &universe.paths {
        let candidate_path = if candidate.repo == b"workspace" {
            path.clone()
        } else {
            let product = prefixed(b"projects/", &candidate.repo, path);
            if let Some(rest) = product {
                rest.to_vec()
            } else if let Some(rest) = prefixed(&candidate.repo, b"", path) {
                rest.to_vec()
            } else {
                continue;
            }
        };
        if candidate_path.starts_with(literal.as_slice())
            && glob::source_matches(&candidate_path, &candidate.glob)
        {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::Ordering;
    use std::sync::Mutex;

    use super::*;

    // the claimant probe counter is process wide; the check runs that probe, so tests that run
    // the engine take this lock one at a time
    static CHECK_RUN: Mutex<()> = Mutex::new(());

    fn scratch(name: &str) -> PathBuf {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-scratch")
            .join(format!("check-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("a scratch folder");
        root
    }

    fn spaces_doc() -> Item {
        Item {
            key: b"demo/spaces".to_vec(),
            bytes: b"@doc capability spaces\n  repo: demo\n  description: \"The spaces.\"\n  sources: [lib/*.sh]\n"
                .to_vec(),
        }
    }

    #[test]
    fn a_rename_keeps_both_paths_when_a_name_holds_a_space() {
        let _guard = CHECK_RUN.lock().expect("the check lock");
        let root = scratch("rename-space");
        let delta = delta::decode(
            b"R100\tprojects/demo/lib/old name.sh\tprojects/demo/lib/new name.sh\n",
            b"",
        );
        let report = run(&Spec {
            docs: &[spaces_doc()],
            delta: &delta,
            shebangs: &[],
            universe: None,
            corpus_root: b"docs",
            logical_rides: false,
            root: &root,
            notice_label: "[CHECK NOTICE]",
        });
        let text = String::from_utf8_lossy(&report.stdout);
        assert!(text.contains("projects/demo/lib/old name.sh"), "{text}");
        assert!(text.contains("projects/demo/lib/new name.sh"), "{text}");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn the_claimant_trackedness_probe_runs_once_per_claimant_path() {
        let _guard = CHECK_RUN.lock().expect("the check lock");
        let root = scratch("claimant-cache");
        let delta = delta::decode(
            b"M\tprojects/demo/lib/a.sh\nM\tprojects/demo/lib/b.sh\n",
            b"",
        );
        delta::CLAIMANT_PROBES.store(0, Ordering::SeqCst);
        let _ = run(&Spec {
            docs: &[spaces_doc()],
            delta: &delta,
            shebangs: &[],
            universe: None,
            corpus_root: b"docs",
            logical_rides: false,
            root: &root,
            notice_label: "[CHECK NOTICE]",
        });
        assert_eq!(delta::CLAIMANT_PROBES.load(Ordering::SeqCst), 1);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_header_sources_value_reads_the_brackets_the_shell_read() {
        assert_eq!(source_list(b"  sources: [a/*, b]"), b"a/*, b".to_vec());
        assert_eq!(source_list(b"  sources: [a]  "), b"a".to_vec());
        // no bracket after the prefix: the whole line, its prefix included, as the shell kept it
        assert_eq!(source_list(b"  sources: a/*"), b"  sources: a/*".to_vec());
    }

    #[test]
    fn the_governed_set_excludes_the_specs_and_reads_the_extensions() {
        let none = HashSet::new();
        let mut vouched = HashMap::new();
        vouched.insert(b"tools/run".to_vec(), true);
        vouched.insert(b"tools/notes".to_vec(), false);
        let mut listed = HashSet::new();
        listed.insert(b"tools/conf".to_vec());
        assert!(!governed(b"a.spec.ts", &none, &vouched, &listed));
        assert!(!governed(b"spec/run", &none, &vouched, &listed));
        assert!(governed(b"src/a.ts", &none, &vouched, &listed));
        assert!(governed(b"tools/run", &none, &vouched, &listed));
        assert!(!governed(b"tools/notes", &none, &vouched, &listed));
        assert!(governed(b"tools/conf", &none, &vouched, &listed));
        assert!(!governed(b".contexture/ctx", &none, &vouched, &listed));
        assert!(!governed(b"README.md", &none, &vouched, &listed));
    }

    #[test]
    fn a_logical_doc_touch_takes_exactly_three_segments() {
        assert_eq!(
            split_logical_doc(b"docs/demo/order-flow.md"),
            Some((&b"demo"[..], &b"order-flow"[..]))
        );
        assert_eq!(split_logical_doc(b"docs/demo/a/b.md"), None);
        assert_eq!(split_logical_doc(b"docs/demo/a.txt"), None);
    }

    fn answer_doc() -> Item {
        Item {
            key: b"demo/widgets".to_vec(),
            bytes: b"@doc capability widgets\n  repo: demo\n  description: \"Widget catalog and rendering.\"\n  sources: [src/widgets/*.cs]\n  keywords: [widgets]\n"
                .to_vec(),
        }
    }

    fn committed_scratch(name: &str, folder: &str) -> PathBuf {
        let root = scratch(name);
        assert!(delta::git(&root, &[b"init", b"-q"]).is_some());
        let path = format!("{folder}/demo/widgets.md");
        let full = root.join(&path);
        fs::create_dir_all(full.parent().expect("parent")).expect("dirs");
        fs::write(&full, &answer_doc().bytes).expect("doc");
        let args: [&[u8]; 2] = [b"add", path.as_bytes()];
        assert!(delta::git(&root, &args).is_some());
        root
    }

    #[test]
    fn a_doc_touch_under_the_answered_folder_or_alias_reads_fresh() {
        let _guard = CHECK_RUN.lock().expect("the check lock");
        for (folder, physical) in [
            (".contexture/docs", ".contexture/docs/demo/widgets.md"),
            ("kb", "kb/demo/widgets.md"),
        ] {
            let root = committed_scratch("folder-fresh", folder);
            let mut raw = b"M\tprojects/demo/src/widgets/Widget.cs\nM\t".to_vec();
            raw.extend_from_slice(physical.as_bytes());
            raw.push(b'\n');
            let delta = delta::decode(&raw, b"");
            let items = [answer_doc()];
            let report = run(&Spec {
                docs: &items,
                delta: &delta,
                shebangs: &[],
                universe: None,
                corpus_root: folder.as_bytes(),
                logical_rides: false,
                root: &root,
                notice_label: "[CHECK NOTICE]",
            });
            let text = String::from_utf8_lossy(&report.stdout);
            assert_eq!(report.rc, 0, "{text}");
            assert!(text.contains("FRESH: demo > widgets"), "{text}");
            assert!(
                text.contains("CLEAN: all affected code files have corresponding doc updates."),
                "{text}"
            );
            let _ = fs::remove_dir_all(&root);
        }
    }

    #[test]
    fn a_logical_doc_touch_rides_the_delta_only_when_logical_rides_is_handed_true() {
        let _guard = CHECK_RUN.lock().expect("the check lock");
        let root = committed_scratch("logical-rides", ".contexture/docs");
        let delta = delta::decode(
            b"M\tprojects/demo/src/widgets/Widget.cs\nM\tdocs/demo/widgets.md\n",
            b"",
        );
        let items = [answer_doc()];
        let rides = run(&Spec {
            docs: &items,
            delta: &delta,
            shebangs: &[],
            universe: None,
            corpus_root: b".contexture/docs",
            logical_rides: true,
            root: &root,
            notice_label: "[CHECK NOTICE]",
        });
        let text = String::from_utf8_lossy(&rides.stdout);
        assert_eq!(rides.rc, 0, "{text}");
        assert!(text.contains("FRESH: demo > widgets"), "{text}");
        let no_rides = run(&Spec {
            docs: &items,
            delta: &delta,
            shebangs: &[],
            universe: None,
            corpus_root: b".contexture/docs",
            logical_rides: false,
            root: &root,
            notice_label: "[CHECK NOTICE]",
        });
        let text = String::from_utf8_lossy(&no_rides.stdout);
        assert_eq!(no_rides.rc, 1, "{text}");
        assert!(text.contains("STALE DOC:"), "{text}");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn an_untracked_claimant_under_the_answered_folder_or_alias_reads_process_owned() {
        let _guard = CHECK_RUN.lock().expect("the check lock");
        for folder in [".contexture/docs", "kb"] {
            let root = scratch("untracked-claimant");
            assert!(delta::git(&root, &[b"init", b"-q"]).is_some());
            let delta = delta::decode(b"M\tprojects/demo/src/widgets/Widget.cs\n", b"");
            let items = [answer_doc()];
            let report = run(&Spec {
                docs: &items,
                delta: &delta,
                shebangs: &[],
                universe: None,
                corpus_root: folder.as_bytes(),
                logical_rides: false,
                root: &root,
                notice_label: "[CHECK NOTICE]",
            });
            let text = String::from_utf8_lossy(&report.stdout);
            assert_eq!(report.rc, 0, "{text}");
            assert!(text.contains("UNTRACKED CLAIMANT: demo/widgets"), "{text}");
            assert!(
                text.contains(
                    "docs-check: CLEAN (PROCESS-OWNED): 1 governed file(s) carry untracked claimants"
                ),
                "{text}"
            );
            let _ = fs::remove_dir_all(&root);
        }
    }

    #[test]
    fn a_claimant_reads_tracked_at_the_answered_folder_and_alias_but_not_under_the_sentinel() {
        let _guard = CHECK_RUN.lock().expect("the check lock");
        let root = committed_scratch("claimant-place", ".contexture/docs");
        fs::create_dir_all(root.join("kb/demo")).expect("dirs");
        fs::write(root.join("kb/demo/widgets.md"), &answer_doc().bytes).expect("doc");
        let args: [&[u8]; 2] = [b"add", b"kb/demo/widgets.md"];
        assert!(delta::git(&root, &args).is_some());
        assert!(delta::claimant_is_tracked(
            &root,
            b".contexture/docs",
            b"docs/demo/widgets.md"
        ));
        assert!(delta::claimant_is_tracked(
            &root,
            b"kb",
            b"docs/demo/widgets.md"
        ));
        assert!(!delta::claimant_is_tracked(
            &root,
            b"/.no-corpus",
            b"docs/demo/widgets.md"
        ));
        assert!(!delta::claimant_is_tracked(
            &root,
            b"other",
            b"docs/demo/widgets.md"
        ));
        let _ = fs::remove_dir_all(&root);
    }
}
