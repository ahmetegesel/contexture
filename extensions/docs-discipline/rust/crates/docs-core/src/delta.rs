//! The change delta and the git surface the change-aware verbs read, ported from the shell's
//! `docs-io.sh` delta helpers and the gate's aggregation: the status-prefixed list decoded, the
//! control-character paths left out and named, the shebang list, the child repositories, the
//! dead-glob universe, the untracked corpus count, and the trackedness probe. This is the one
//! module that starts `git`; no other module reaches a repository.
//!
//! The decode follows the shell byte for byte: a path git quotes is read as its bytes, a field
//! holding a control character cannot ride a status line and is left out for a notice, a rename
//! with one such side keeps its other side, and a copy keeps its new path. The universe and the
//! untracked lists are the shell's git calls with the same options and the same ceiling rule.

use std::collections::HashSet;
use std::env;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// How many claimant trackedness probes this process has run; a test counts them to hold the
/// engine's memoization, the shell's `tracked_cache` (test builds only).
#[cfg(test)]
pub(crate) static CLAIMANT_PROBES: std::sync::atomic::AtomicUsize =
    std::sync::atomic::AtomicUsize::new(0);

/// One decoded delta line: the status letter when it carried one, and the path or paths.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeltaLine {
    /// The status letter (`M`, `A`, `D`, `R`, `C`, `U`, `?`, `!`), or `None` for a bare path.
    pub status: Option<u8>,
    /// One path, or a rename's old and new paths.
    pub paths: Vec<Vec<u8>>,
}

impl DeltaLine {
    /// The line as the gate stages it after `sort -u`: the status and its paths joined by tabs.
    #[must_use]
    pub fn render(&self) -> Vec<u8> {
        let mut out = Vec::new();
        if let Some(status) = self.status {
            out.push(status);
            out.extend_from_slice(b"\t");
        }
        for (i, path) in self.paths.iter().enumerate() {
            if i > 0 {
                out.push(b'\t');
            }
            out.extend_from_slice(path);
        }
        out
    }
}

/// One decoded delta: the lines and the control-character spellings the decode left out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Delta {
    /// The lines in the order they arrived.
    pub lines: Vec<DeltaLine>,
    /// The raw fields, after the caller's prefix, a notice names.
    pub unread: Vec<Vec<u8>>,
}

impl Delta {
    /// Whether the delta carries no path.
    #[must_use]
    pub fn empty(&self) -> bool {
        self.lines.is_empty()
    }

    /// Whether any line deletes or renames a path away (the dead-glob test's trigger).
    #[must_use]
    pub fn deletes(&self) -> bool {
        self.lines
            .iter()
            .any(|line| matches!(line.status, Some(b'D' | b'R')))
    }

    /// Append another delta's lines and unread spellings.
    pub fn extend(&mut self, other: Self) {
        self.lines.extend(other.lines);
        self.unread.extend(other.unread);
    }
}

/// Decode a status-prefixed delta, as `docs_delta_decode` did: a quoted path's escapes read to
/// its bytes, a control-character field left out under `prefix`, and a rename with one such
/// side kept as its other side.
#[must_use]
pub fn decode(input: &[u8], prefix: &[u8]) -> Delta {
    let mut delta = Delta::default();
    for raw in input.split(|&b| b == b'\n') {
        let line = trim_blanks(raw);
        if line.is_empty() {
            continue;
        }
        let (status, rest) = split_status(line);
        let code = status;
        let tab = rest.iter().position(|&b| b == b'\t');
        if matches!(code, Some(b'R' | b'C')) {
            if let Some(at) = tab {
                let (old, new) = (&rest[..at], &rest[at + 1..]);
                let (old_bad, old_val) = unquote(old);
                let (new_bad, new_val) = unquote(new);
                if old_bad {
                    delta.unread.push(join(prefix, old));
                }
                if new_bad {
                    delta.unread.push(join(prefix, new));
                }
                if old_bad && !new_bad {
                    delta.lines.push(DeltaLine {
                        status: Some(b'A'),
                        paths: vec![new_val],
                    });
                } else if new_bad && !old_bad && code == Some(b'R') {
                    delta.lines.push(DeltaLine {
                        status: Some(b'D'),
                        paths: vec![old_val],
                    });
                } else if !old_bad && !new_bad {
                    if code == Some(b'R') {
                        delta.lines.push(DeltaLine {
                            status: Some(b'R'),
                            paths: vec![old_val, new_val],
                        });
                    } else {
                        // a copy rides as the shell's combined field the check never splits
                        let mut path = old_val;
                        path.push(b'\t');
                        path.extend_from_slice(&new_val);
                        delta.lines.push(DeltaLine {
                            status: Some(b'C'),
                            paths: vec![path],
                        });
                    }
                }
                continue;
            }
        }
        let (bad, value) = unquote(rest);
        if bad {
            delta.unread.push(join(prefix, rest));
            continue;
        }
        delta.lines.push(DeltaLine {
            status,
            paths: vec![value],
        });
    }
    delta
}

fn join(prefix: &[u8], value: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(prefix.len() + value.len());
    out.extend_from_slice(prefix);
    out.extend_from_slice(value);
    out
}

fn trim_blanks(line: &[u8]) -> &[u8] {
    let start = line
        .iter()
        .position(|b| !b.is_ascii_whitespace())
        .unwrap_or(line.len());
    let end = line
        .iter()
        .rposition(|b| !b.is_ascii_whitespace())
        .map_or(start, |at| at + 1);
    &line[start..end]
}

/// The status letter and the rest of the line, as the shell's `^[MADRCU?!][0-9]*[ \t]+` read.
fn split_status(line: &[u8]) -> (Option<u8>, &[u8]) {
    let Some(&first) = line.first() else {
        return (None, line);
    };
    if !matches!(first, b'M' | b'A' | b'D' | b'R' | b'C' | b'U' | b'?' | b'!') {
        return (None, line);
    }
    let mut at = 1;
    while line.get(at).is_some_and(u8::is_ascii_digit) {
        at += 1;
    }
    let space = at;
    while line.get(at).is_some_and(|b| *b == b' ' || *b == b'\t') {
        at += 1;
    }
    if at == space {
        return (None, line);
    }
    (Some(first), &line[at..])
}

/// A git field read as its bytes: a quoted field's escapes decoded; a field with an escape the
/// shell's reader cannot place (or a control byte) comes back marked bad.
fn unquote(field: &[u8]) -> (bool, Vec<u8>) {
    let Some(inner) = field
        .strip_prefix(b"\"")
        .and_then(|f| f.strip_suffix(b"\""))
    else {
        return (false, field.to_vec());
    };
    let mut out = Vec::with_capacity(inner.len());
    let mut i = 0;
    while i < inner.len() {
        let c = inner[i];
        i += 1;
        if c != b'\\' {
            out.push(c);
            continue;
        }
        let Some(&escaped) = inner.get(i) else {
            return (true, field.to_vec());
        };
        if escaped == b'"' || escaped == b'\\' {
            out.push(escaped);
            i += 1;
            continue;
        }
        let mut value: u32 = 0;
        let mut digits = 0;
        for _ in 0..3 {
            let Some(&digit) = inner.get(i) else {
                break;
            };
            if !(b'0'..=b'7').contains(&digit) {
                break;
            }
            value = value * 8 + u32::from(digit - b'0');
            i += 1;
            digits += 1;
        }
        if digits == 0 || value < 32 || value == 127 || value > 255 {
            return (true, field.to_vec());
        }
        out.push(value as u8);
    }
    (false, out)
}

/// Every path of a git listing read as the shell's `git_path` read it: the quote and backslash
/// escapes decoded, any other escape left as git spelled it (the corpus trackedness reads).
/// The dead-glob universe reads `decode_listing` instead.
#[must_use]
pub fn decode_paths(input: &[u8]) -> Vec<Vec<u8>> {
    raw_paths(input)
        .into_iter()
        .map(|path| git_path(&path))
        .collect()
}

/// The non-empty lines of a git listing as git spelled them, trailing blanks trimmed; the
/// caller's own decode reads them once (`docs_untracked_half`'s output, the child crawl).
#[must_use]
pub fn raw_paths(input: &[u8]) -> Vec<Vec<u8>> {
    input
        .split(|&b| b == b'\n')
        .filter_map(|line| {
            let trimmed = trim_blanks(line);
            (!trimmed.is_empty()).then(|| trimmed.to_vec())
        })
        .collect()
}

/// Every path of a git listing read as the shell's `docs_delta_decode` read a statusless line:
/// a quoted field's escapes decoded, the whole field left out when an escape names a control
/// byte (or cannot be placed). The dead-glob universe reads its lists this way.
#[must_use]
pub fn decode_listing(input: &[u8]) -> Vec<Vec<u8>> {
    input
        .split(|&b| b == b'\n')
        .filter_map(|line| {
            let trimmed = trim_blanks(line);
            if trimmed.is_empty() {
                return None;
            }
            let (bad, value) = unquote(trimmed);
            (!bad).then_some(value)
        })
        .collect()
}

/// A path git quoted for a double quote or a backslash read as its bytes; another escape leaves
/// the spelling as git gave it, as the shell's `git_path` did.
#[must_use]
pub fn git_path(path: &[u8]) -> Vec<u8> {
    let Some(inner) = path.strip_prefix(b"\"").and_then(|p| p.strip_suffix(b"\"")) else {
        return path.to_vec();
    };
    let mut out = Vec::with_capacity(inner.len());
    let mut i = 0;
    while i < inner.len() {
        let c = inner[i];
        i += 1;
        if c == b'\\' {
            let Some(&escaped) = inner.get(i) else {
                return path.to_vec();
            };
            if escaped != b'"' && escaped != b'\\' {
                return path.to_vec();
            }
            out.push(escaped);
            i += 1;
        } else {
            out.push(c);
        }
    }
    out
}

/// Whether a path holds a dot-dot segment (`/../`, the shebang read's refusal).
#[must_use]
pub fn has_parent_segment(path: &[u8]) -> bool {
    let mut wrapped = Vec::with_capacity(path.len() + 2);
    wrapped.push(b'/');
    wrapped.extend_from_slice(path);
    wrapped.push(b'/');
    wrapped.windows(4).any(|w| w == b"/../")
}

/// The workspace's git HEAD, or `None` outside a repository with a commit (`docs_head`).
#[must_use]
pub fn head(root: &Path) -> Option<Vec<u8>> {
    let out = git(root, &[b"rev-parse", b"--verify", b"-q", b"HEAD"])?;
    let text = trim_blanks(&out).to_vec();
    (!text.is_empty()).then_some(text)
}

/// Why `since` could not resolve: the workspace has no commit, or the revision is unknown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SinceError {
    /// No repository or no commit.
    NoHead,
    /// The revision does not name a commit.
    Unknown,
}

/// The commit a `--since` revision names (`docs_since_rev`).
///
/// # Errors
///
/// The workspace has no commit, or the revision is unknown.
pub fn since(root: &Path, rev: &[u8]) -> Result<Vec<u8>, SinceError> {
    if head(root).is_none() {
        return Err(SinceError::NoHead);
    }
    let mut spec = rev.to_vec();
    spec.extend_from_slice(b"^{commit}");
    let out = git(root, &[b"rev-parse", b"--verify", b"-q", &spec]).ok_or(SinceError::Unknown)?;
    let text = trim_blanks(&out).to_vec();
    if text.is_empty() {
        return Err(SinceError::Unknown);
    }
    Ok(text)
}

/// A byte argument as the host spells it: its bytes on unix, its UTF-8 reading elsewhere.
fn os_arg(arg: &[u8]) -> OsString {
    #[cfg(unix)]
    {
        use std::ffi::OsStr;
        use std::os::unix::ffi::OsStrExt;
        OsStr::from_bytes(arg).to_os_string()
    }
    #[cfg(not(unix))]
    {
        OsString::from(String::from_utf8_lossy(arg).into_owned())
    }
}

/// A root and a relative byte path joined: its bytes on unix, its UTF-8 reading elsewhere.
fn under(root: &Path, rel: &[u8]) -> PathBuf {
    root.join(os_arg(rel))
}

/// A successful git call's stdout; a failed call reads as `None` (the shell's `|| true`).
#[must_use]
pub fn git(root: &Path, args: &[&[u8]]) -> Option<Vec<u8>> {
    run(root, args)
}

/// `git -c core.quotePath=false diff --name-status` (with extra args) under a root; a failure
/// reads empty.
#[must_use]
pub fn diff(root: &Path, extra: &[&[u8]]) -> Vec<u8> {
    let mut args: Vec<Vec<u8>> = vec![
        b"-c".to_vec(),
        b"core.quotePath=false".to_vec(),
        b"diff".to_vec(),
        b"--name-status".to_vec(),
    ];
    for arg in extra {
        args.push(arg.to_vec());
    }
    let borrowed: Vec<&[u8]> = args.iter().map(Vec::as_slice).collect();
    run(root, &borrowed).unwrap_or_default()
}

/// `git -c core.quotePath=false ls-files --others --exclude-standard` under a root.
#[must_use]
pub fn untracked(root: &Path) -> Vec<u8> {
    run(
        root,
        &[
            b"-c",
            b"core.quotePath=false",
            b"ls-files",
            b"--others",
            b"--exclude-standard",
        ],
    )
    .unwrap_or_default()
}

/// `git -c core.quotePath=false ls-files -- :(literal)<path>` under a root.
#[must_use]
pub fn tracked_under(root: &Path, path: &[u8]) -> Vec<u8> {
    let mut spec = b":(literal)".to_vec();
    spec.extend_from_slice(path);
    run(
        root,
        &[b"-c", b"core.quotePath=false", b"ls-files", b"--", &spec],
    )
    .unwrap_or_default()
}

fn run(root: &Path, args: &[&[u8]]) -> Option<Vec<u8>> {
    let mut command = Command::new("git");
    command.current_dir(root);
    for arg in args {
        command.arg(os_arg(arg));
    }
    let output = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    output.status.success().then_some(output.stdout)
}

/// The product folder setting read as the shell's `${DOCS_PRODUCT_REPOS_DIR:-projects}` read it:
/// an unset or empty value is `projects`.
fn product_dir_from(value: Option<String>) -> String {
    value
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "projects".to_string())
}

/// The child repositories the gate scans and the universe lists (`docs_children`): the folders
/// under `DOCS_PRODUCT_REPOS_DIR` (default `projects`) when that folder exists, else the root's
/// direct children, each a folder holding a `.git` folder; with `root_form`, the workspace root
/// itself first as `.` when it is a repository.
#[must_use]
pub fn children(root: &Path, root_form: bool) -> Vec<Vec<u8>> {
    let dir = product_dir_from(env::var("DOCS_PRODUCT_REPOS_DIR").ok());
    let mut out = Vec::new();
    let base = if dir != "." && root.join(&dir).is_dir() {
        Some(dir)
    } else {
        None
    };
    // the flat root is listed only when the product folder is absent: the shell's elif reached
    // the root check only when no product folder stood in its way
    if root_form && base.is_none() && root.join(".git").exists() {
        out.push(b".".to_vec());
    }
    let scan = match &base {
        Some(dir) => root.join(dir),
        None => root.to_path_buf(),
    };
    let Ok(entries) = fs::read_dir(&scan) else {
        return out;
    };
    let mut names: Vec<Vec<u8>> = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.join(".git").is_dir() {
            continue;
        }
        if let Some(name) = path.file_name() {
            let name = name.to_string_lossy();
            // the shell's folder glob never matches a name starting with a dot
            if name.starts_with('.') {
                continue;
            }
            names.push(name.as_bytes().to_vec());
        }
    }
    names.sort();
    for name in names {
        let mut prefix = Vec::new();
        if let Some(dir) = &base {
            prefix.extend_from_slice(dir.as_bytes());
            prefix.push(b'/');
        }
        prefix.extend_from_slice(&name);
        out.push(prefix);
    }
    out
}

/// One repository's lines of the dead-glob universe (`docs_universe_repo`): `listed` or
/// `unlisted` and its prefix, then one `path` line per non-ignored working-tree path, deleted
/// paths left out.
#[must_use]
pub fn universe_repo(root: &Path, prefix: &[u8]) -> Vec<u8> {
    let dir = if prefix == b"." {
        root.to_path_buf()
    } else {
        under(root, prefix)
    };
    let Some(parent) = dir.parent().and_then(|p| fs::canonicalize(p).ok()) else {
        return line(b"unlisted", prefix);
    };
    let Some(current) = fs::canonicalize(&dir).ok() else {
        return line(b"unlisted", prefix);
    };
    let ceiling = parent.to_string_lossy().into_owned();
    let listed = git_ceiling(
        &current,
        &ceiling,
        &[
            b"-c",
            b"core.quotePath=false",
            b"ls-files",
            b"-co",
            b"--exclude-standard",
        ],
    );
    let deleted = git_ceiling(
        &current,
        &ceiling,
        &[b"-c", b"core.quotePath=false", b"ls-files", b"-d"],
    );
    let (Some(listed), Some(deleted)) = (listed, deleted) else {
        return line(b"unlisted", prefix);
    };
    let gone: HashSet<Vec<u8>> = decode_listing(&deleted).into_iter().collect();
    let mut out = line(b"listed", prefix);
    let mut path_prefix = Vec::new();
    if prefix != b"." {
        path_prefix.extend_from_slice(prefix);
        path_prefix.push(b'/');
    }
    for path in decode_listing(&listed) {
        if path.is_empty() || path.ends_with(b"/") || gone.contains(&path) {
            continue;
        }
        let mut full = path_prefix.clone();
        full.extend_from_slice(&path);
        out.extend_from_slice(&line(b"path", &full));
    }
    out
}

fn git_ceiling(dir: &Path, ceiling: &str, args: &[&[u8]]) -> Option<Vec<u8>> {
    let mut command = Command::new("git");
    command
        .current_dir(dir)
        .env("GIT_CEILING_DIRECTORIES", ceiling);
    for arg in args {
        command.arg(os_arg(arg));
    }
    let output = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    output.status.success().then_some(output.stdout)
}

fn line(kind: &[u8], value: &[u8]) -> Vec<u8> {
    let mut out = kind.to_vec();
    out.push(b'\t');
    out.extend_from_slice(value);
    out.push(b'\n');
    out
}

/// The dead-glob universe over the working tree (`docs_delta_universe`): every repository's
/// lines, the delta's deleted and renamed-away paths removed, its added and renamed-to paths
/// added. `None` when the delta deletes nothing.
#[must_use]
pub fn universe(root: &Path, delta: &Delta) -> Option<Universe> {
    if !delta.deletes() {
        return None;
    }
    let mut raw = universe_repo(root, b".");
    for child in children(root, false) {
        raw.extend_from_slice(&universe_repo(root, &child));
    }
    let mut gone: HashSet<Vec<u8>> = HashSet::new();
    let mut added: HashSet<Vec<u8>> = HashSet::new();
    for item in &delta.lines {
        match item.status {
            Some(b'D') => {
                for path in &item.paths {
                    gone.insert(path.clone());
                }
            }
            Some(b'R') => {
                if let [old, new] = item.paths.as_slice() {
                    gone.insert(old.clone());
                    added.insert(new.clone());
                }
            }
            Some(b'A') => {
                for path in &item.paths {
                    added.insert(path.clone());
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    let mut seen: HashSet<Vec<u8>> = HashSet::new();
    for entry in raw.split(|&b| b == b'\n') {
        if entry.is_empty() {
            continue;
        }
        if let Some(path) = entry.strip_prefix(b"path\t") {
            if gone.contains(path) && !added.contains(path) {
                continue;
            }
            seen.insert(path.to_vec());
        }
        out.extend_from_slice(entry);
        out.push(b'\n');
    }
    for path in added {
        if !seen.contains(&path) {
            out.extend_from_slice(&line(b"path", &path));
        }
    }
    Some(Universe::parse(&out))
}

/// The universe a check judges a glob source against: each repository's listedness and the
/// working-tree paths, in the order the shell's list held them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Universe {
    /// One entry per repository: its prefix and whether git listed a working tree there.
    pub repos: Vec<(Vec<u8>, bool)>,
    /// The paths, the workspace's and each child's under its prefix.
    pub paths: Vec<Vec<u8>>,
}

impl Universe {
    /// Read the `listed`, `unlisted`, and `path` lines.
    #[must_use]
    pub fn parse(text: &[u8]) -> Self {
        let mut out = Self::default();
        for entry in text.split(|&b| b == b'\n') {
            if let Some(value) = entry.strip_prefix(b"listed\t") {
                out.repos.push((value.to_vec(), true));
            } else if let Some(value) = entry.strip_prefix(b"unlisted\t") {
                out.repos.push((value.to_vec(), false));
            } else if let Some(value) = entry.strip_prefix(b"path\t") {
                out.paths.push(value.to_vec());
            }
        }
        out
    }

    /// Whether the list carried nothing, which skips the dead-glob test as an absent list did.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.repos.is_empty() && self.paths.is_empty()
    }
}

/// The governed-set first-line read (`docs_delta_shebangs`): every extensionless delta path
/// that is a readable regular file under the root, never a symbolic link and never through a
/// `..` segment, with whether its first line opens with `#!`.
#[must_use]
pub fn shebangs(root: &Path, delta: &Delta) -> Vec<(bool, Vec<u8>)> {
    let mut out = Vec::new();
    let mut seen: HashSet<Vec<u8>> = HashSet::new();
    for item in &delta.lines {
        for path in &item.paths {
            if !seen.insert(path.clone()) {
                continue;
            }
            let Some(base) = path.rsplit(|&b| b == b'/').next() else {
                continue;
            };
            if base.is_empty() || base.get(1..).is_some_and(|rest| rest.contains(&b'.')) {
                continue;
            }
            if has_parent_segment(path) {
                continue;
            }
            let full = under(root, path);
            let Ok(meta) = fs::symlink_metadata(&full) else {
                continue;
            };
            if meta.file_type().is_symlink() || !meta.is_file() {
                continue;
            }
            // only the first two bytes decide the vouch; the shell read the first line, but a
            // whole-file read would hold a large binary that rides a delta in memory for nothing
            let mut head = [0u8; 2];
            let Ok(mut file) = fs::File::open(&full) else {
                continue;
            };
            let read = std::io::Read::read(&mut file, &mut head).unwrap_or(0);
            out.push((read == 2 && &head == b"#!", path.clone()));
        }
    }
    out
}

/// The workspace root's untracked files as `A` lines, the corpus docs under the declared root
/// left out (`docs_untracked_half`).
#[must_use]
pub fn untracked_half(corpus_root: &[u8], input: &[u8]) -> Vec<Vec<u8>> {
    let mut root = corpus_root.to_vec();
    root.push(b'/');
    // the corpus filter reads the decoded path, the kept line stays as git spelled it so the
    // caller's one delta decode is the only one (a quoted-looking name keeps its quotes)
    raw_paths(input)
        .into_iter()
        .filter(|line| !is_corpus(&git_path(line), &root))
        .collect()
}

/// Whether a git path names a corpus doc under the declared root: its logical address is
/// `docs/<repo>/<slug>.md` (`corpus(p)` in `DOCS_CORPUS_AWK`).
#[must_use]
pub fn is_corpus(path: &[u8], root_with_slash: &[u8]) -> bool {
    let Some(rest) = path.strip_prefix(root_with_slash) else {
        return false;
    };
    logical_is_doc(rest)
}

fn logical_is_doc(rest: &[u8]) -> bool {
    let mut parts = rest.split(|&b| b == b'/');
    let (Some(repo), Some(slug), None) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    !repo.is_empty() && !slug.is_empty() && slug.ends_with(b".md") && slug.len() > 3
}

/// The declared corpus root's git spelling, or `docs` when the declaration names none; the
/// empty answer of a driver answering no place is the absolute sentinel that matches no workspace path.
#[must_use]
pub fn corpus_root_or_sentinel(answer: Option<&[u8]>) -> Vec<u8> {
    match answer {
        Some(root) if !root.is_empty() => root.to_vec(),
        _ => b"/.no-corpus".to_vec(),
    }
}

/// The corpus docs the root's repository does not track at the declared root, and the whole
/// count (`docs_corpus_untracked`).
#[must_use]
pub fn corpus_untracked(
    root: &Path,
    corpus_root: &[u8],
    items: &[crate::corpus::Item],
) -> (usize, usize) {
    let declared = if corpus_root == b"/.no-corpus" {
        b"/.no-corpus".to_vec()
    } else if corpus_root.is_empty() {
        b"docs".to_vec()
    } else {
        corpus_root.to_vec()
    };
    let tracked = decode_paths(&tracked_under(root, &declared));
    let mut root_with_slash = declared.clone();
    root_with_slash.push(b'/');
    let logical: HashSet<Vec<u8>> = tracked
        .iter()
        .filter_map(|path| {
            path.strip_prefix(root_with_slash.as_slice()).map(|rest| {
                let mut address = b"docs/".to_vec();
                address.extend_from_slice(rest);
                address
            })
        })
        .collect();
    let untracked = items
        .iter()
        .filter(|item| !logical.contains(&crate::corpus::address(&item.key).into_bytes()))
        .count();
    (untracked, items.len())
}

/// Whether a claimant doc is tracked at the declared root (`claimant_is_tracked`): a logical
/// `docs/<repo>/<slug>.md` asks git for the path at the declared folder, any other spelling as
/// it is, as a literal pathspec.
#[must_use]
pub fn claimant_is_tracked(root: &Path, corpus_root: &[u8], claimant: &[u8]) -> bool {
    #[cfg(test)]
    CLAIMANT_PROBES.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let declared = if corpus_root.is_empty() {
        b"docs".to_vec()
    } else {
        corpus_root.to_vec()
    };
    let gpath = if let Some(rest) = claimant.strip_prefix(b"docs/") {
        let mut path = declared;
        path.push(b'/');
        path.extend_from_slice(rest);
        path
    } else {
        claimant.to_vec()
    };
    let mut spec = b":(literal)".to_vec();
    spec.extend_from_slice(&gpath);
    git(root, &[b"ls-files", b"--error-unmatch", b"--", &spec]).is_some()
}

/// A root's git repository state for the drift warnings: the branch and how far it is behind
/// the upstream main (or master).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Drift {
    /// The branch name, empty when detached or no repository.
    pub branch: Vec<u8>,
    /// The upstream ref's name when it resolves, empty otherwise.
    pub remote: Vec<u8>,
    /// How many commits the branch is behind the upstream.
    pub behind: u64,
}

/// Read one repository's drift state (`check_drift_warnings`).
#[must_use]
pub fn drift(root: &Path) -> Drift {
    let branch = git(root, &[b"branch", b"--show-current"])
        .map(|out| trim_blanks(&out).to_vec())
        .unwrap_or_default();
    let (remote, behind) = match git(root, &[b"rev-parse", b"--verify", b"origin/main"]) {
        Some(_) => main_behind(root, b"origin/main"),
        None => match git(root, &[b"rev-parse", b"--verify", b"origin/master"]) {
            Some(_) => main_behind(root, b"origin/master"),
            None => (Vec::new(), 0),
        },
    };
    Drift {
        branch,
        remote,
        behind,
    }
}

fn main_behind(root: &Path, remote: &[u8]) -> (Vec<u8>, u64) {
    let mut range = b"HEAD..".to_vec();
    range.extend_from_slice(remote);
    let count = git(root, &[b"rev-list", b"--count", &range])
        .map(|out| {
            String::from_utf8_lossy(&out)
                .trim()
                .parse::<u64>()
                .unwrap_or(0)
        })
        .unwrap_or(0);
    (remote.to_vec(), count)
}

/// A path's repository prefix for a flat topology: `.` names the workspace root itself.
#[must_use]
pub fn child_dir(root: &Path, prefix: &[u8]) -> PathBuf {
    if prefix == b"." {
        root.to_path_buf()
    } else {
        under(root, prefix)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plain_and_a_quoted_delta_decode_to_their_bytes() {
        let delta = decode(b"M\tsrc/a.ts\nA\t\"src/caf\\303\\251.sh\"\n", b"");
        assert_eq!(
            delta.lines,
            vec![
                DeltaLine {
                    status: Some(b'M'),
                    paths: vec![b"src/a.ts".to_vec()]
                },
                DeltaLine {
                    status: Some(b'A'),
                    paths: vec!["src/café.sh".as_bytes().to_vec()]
                }
            ]
        );
        assert!(delta.unread.is_empty());
    }

    #[test]
    fn a_control_character_field_is_left_out_and_a_rename_keeps_its_other_side() {
        let delta = decode(
            b"A\t\"tools/t\\tb.sh\"\nR100\t\"tools/n\\nl.sh\"\ttools/renamed.sh\nR100\told.sh\t\"new\\tb.sh\"\n",
            b"p/",
        );
        assert_eq!(
            delta.lines,
            vec![
                DeltaLine {
                    status: Some(b'A'),
                    paths: vec![b"tools/renamed.sh".to_vec()]
                },
                DeltaLine {
                    status: Some(b'D'),
                    paths: vec![b"old.sh".to_vec()]
                }
            ]
        );
        assert_eq!(
            delta.unread,
            vec![
                b"p/\"tools/t\\tb.sh\"".to_vec(),
                b"p/\"tools/n\\nl.sh\"".to_vec(),
                b"p/\"new\\tb.sh\"".to_vec()
            ]
        );
    }

    #[test]
    fn a_statusless_line_is_one_path_and_a_copy_stays_combined() {
        let delta = decode(b"docs/a/b.md\nC100\told.sh\tnew.sh\n", b"");
        assert_eq!(
            delta.lines,
            vec![
                DeltaLine {
                    status: None,
                    paths: vec![b"docs/a/b.md".to_vec()]
                },
                DeltaLine {
                    status: Some(b'C'),
                    paths: vec![b"old.sh\tnew.sh".to_vec()]
                }
            ]
        );
    }

    #[test]
    fn the_universe_lines_split_into_repositories_and_paths() {
        let u = Universe::parse(b"listed\t.\npath\tREADME.txt\nunlisted\tbroken\n");
        assert_eq!(
            u.repos,
            vec![(b".".to_vec(), true), (b"broken".to_vec(), false)]
        );
        assert_eq!(u.paths, vec![b"README.txt".to_vec()]);
        assert!(!u.is_empty());
        assert!(Universe::default().is_empty());
    }

    #[test]
    fn a_corpus_path_reads_under_its_declared_root_only() {
        assert!(is_corpus(b".contexture/docs/r/a.md", b".contexture/docs/"));
        assert!(!is_corpus(b"pkg/docs/r/a.md", b".contexture/docs/"));
        assert!(!is_corpus(b".contexture/docs/r/a.md", b"docs/"));
    }

    #[test]
    fn a_rendered_line_round_trips_through_the_check_readers() {
        let delta = decode(b"R100\told\tnew\nA\tx\n", b"");
        let text: Vec<u8> = delta
            .lines
            .iter()
            .flat_map(|l| {
                let mut out = l.render();
                out.push(b'\n');
                out
            })
            .collect();
        let again = decode(&text, b"");
        assert_eq!(again.lines, delta.lines);
    }

    #[test]
    fn an_untracked_path_is_left_as_git_spelled_it() {
        // git spells a path that starts and ends with a quote as a quoted field; the half passes
        // that spelling on and the delta decode reads it once, so the quotes survive
        let raw = b"\"\\\"x.ts\\\"\"\n";
        assert_eq!(
            untracked_half(b".contexture/docs", raw),
            vec![raw[..raw.len() - 1].to_vec()]
        );
        let delta = decode(b"A\t\"\\\"x.ts\\\"\"\n", b"");
        assert_eq!(delta.lines[0].paths, vec![b"\"x.ts\"".to_vec()]);
        assert!(untracked_half(b".contexture/docs", b".contexture/docs/a/b.md\n").is_empty());
    }

    #[test]
    fn a_listing_decodes_an_octal_path_and_leaves_out_a_control_one() {
        let raw = b"\"a\\tb.ts\"\n\"caf\\303\\251.ts\"\nplain.ts\n";
        assert_eq!(
            decode_listing(raw),
            vec!["café.ts".as_bytes().to_vec(), b"plain.ts".to_vec()]
        );
    }

    #[cfg(unix)]
    #[test]
    fn the_universe_leaves_out_a_control_character_path() {
        let root = test_scratch("universe-control");
        fs::write(root.join("a\tb.ts"), b"x").expect("a control path");
        assert!(git(&root, &[b"init", b"-q"]).is_some());
        assert!(git(&root, &[b"add", b"-A"]).is_some());
        let listed = universe_repo(&root, b".");
        let text = String::from_utf8_lossy(&listed);
        assert!(!text.contains("\\t"), "{text}");
        assert!(text.contains("listed\t."), "{text}");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_hidden_folder_is_no_child_repository() {
        // the shell's folder glob never matches a name starting with a dot
        let root = test_scratch("children-hidden");
        fs::create_dir_all(root.join("child/.git")).expect("a child");
        fs::create_dir_all(root.join(".hidden/.git")).expect("a hidden child");
        assert_eq!(children(&root, false), vec![b"child".to_vec()]);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn an_empty_product_folder_variable_reads_as_projects() {
        assert_eq!(product_dir_from(None), "projects");
        assert_eq!(product_dir_from(Some(String::new())), "projects");
        assert_eq!(product_dir_from(Some("projects".to_string())), "projects");
        assert_eq!(product_dir_from(Some("docs".to_string())), "docs");
        assert_eq!(product_dir_from(Some(".".to_string())), ".");
    }

    #[test]
    fn corpus_root_or_sentinel_reads_a_folder_an_alias_and_none() {
        assert_eq!(
            corpus_root_or_sentinel(Some(b".contexture/docs")),
            b".contexture/docs".to_vec()
        );
        assert_eq!(corpus_root_or_sentinel(Some(b"kb")), b"kb".to_vec());
        assert_eq!(corpus_root_or_sentinel(Some(b"")), b"/.no-corpus".to_vec());
        assert_eq!(corpus_root_or_sentinel(None), b"/.no-corpus".to_vec());
    }

    #[test]
    fn untracked_half_filters_only_the_docs_under_the_answered_root() {
        let raw = b".contexture/docs/demo/widgets.md\nkb/demo/widgets.md\ndocs/workspace/old.md\nsrc/a.ts\n";
        assert_eq!(
            untracked_half(b".contexture/docs", raw),
            vec![
                b"kb/demo/widgets.md".to_vec(),
                b"docs/workspace/old.md".to_vec(),
                b"src/a.ts".to_vec()
            ]
        );
        assert_eq!(
            untracked_half(b"kb", raw),
            vec![
                b".contexture/docs/demo/widgets.md".to_vec(),
                b"docs/workspace/old.md".to_vec(),
                b"src/a.ts".to_vec()
            ]
        );
        let none = corpus_root_or_sentinel(Some(b""));
        assert_eq!(
            untracked_half(&none, raw),
            vec![
                b".contexture/docs/demo/widgets.md".to_vec(),
                b"kb/demo/widgets.md".to_vec(),
                b"docs/workspace/old.md".to_vec(),
                b"src/a.ts".to_vec()
            ]
        );
    }

    #[test]
    fn corpus_untracked_reads_the_answered_folder_alias_and_sentinel() {
        let root = test_scratch("corpus-untracked");
        assert!(git(&root, &[b"init", b"-q"]).is_some());
        fs::create_dir_all(root.join(".contexture/docs/demo")).expect("dirs");
        fs::write(root.join(".contexture/docs/demo/widgets.md"), b"doc").expect("doc");
        fs::create_dir_all(root.join("kb/demo")).expect("dirs");
        fs::write(root.join("kb/demo/widgets.md"), b"doc").expect("doc");
        let add: [&[u8]; 3] = [
            b"add",
            b".contexture/docs/demo/widgets.md",
            b"kb/demo/widgets.md",
        ];
        assert!(git(&root, &add).is_some());
        let items = [crate::corpus::Item {
            key: b"demo/widgets".to_vec(),
            bytes: b"doc".to_vec(),
        }];
        assert_eq!(corpus_untracked(&root, b".contexture/docs", &items), (0, 1));
        assert_eq!(corpus_untracked(&root, b"kb", &items), (0, 1));
        assert_eq!(corpus_untracked(&root, b"/.no-corpus", &items), (1, 1));
        let absent = [crate::corpus::Item {
            key: b"demo/other".to_vec(),
            bytes: b"doc".to_vec(),
        }];
        assert_eq!(
            corpus_untracked(&root, b".contexture/docs", &absent),
            (1, 1)
        );
        assert_eq!(corpus_untracked(&root, b"kb", &absent), (1, 1));
        let _ = fs::remove_dir_all(&root);
    }

    fn test_scratch(name: &str) -> PathBuf {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/test-scratch")
            .join(format!("delta-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).expect("a scratch folder");
        root
    }
}
