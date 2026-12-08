//! Reading the docs corpus: through the installed docs module's read verb, or
//! over the repository's markdown when no docs module answers.
//!
//! The read mode is the oracle's contract: the verb's `--hash` form answers one
//! logical address `docs/<repo>/<slug>.md` and the sha256 of the stored bytes per
//! line, and its bytes form answers exactly the stored bytes. The walk mode is
//! the fallback, the repository's `docs/` folder when it exists, else the
//! repository root, with the shell index's exclusion folders pruned and `*.md`
//! read from disk.
//!
//! The docs module is found the way the shell index finds it: the install
//! record's `module <installed> <original>` lines under the drawer's
//! `.contexture/extensions/.state`, the original name `docs`, and a `help read`
//! probe through ctx. The drawer is the workspace root, never the repository
//! root a repository below it may be indexed from. A probe that does not answer
//! yields no module, and the caller's mode choice owns the walk fallback.

use std::collections::BTreeSet;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};

/// One logical doc address and the storage layer's hash of its stored bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocHash {
    pub address: String,
    pub sha256: String,
}

/// A read verb or file-system refusal.
#[derive(Debug)]
pub enum DocsReadError {
    Spawn {
        program: PathBuf,
        error: io::Error,
    },
    Verb {
        address: Option<String>,
        code: Option<i32>,
        message: String,
    },
    Protocol {
        line: String,
    },
    UnsafeAddress {
        address: String,
    },
    Io {
        path: PathBuf,
        error: io::Error,
    },
}

impl fmt::Display for DocsReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DocsReadError::Spawn { program, error } => {
                write!(f, "cannot run {}: {error}", program.display())
            }
            DocsReadError::Verb {
                address,
                code,
                message,
            } => {
                let target = match address {
                    Some(address) => format!(" '{address}'"),
                    None => String::new(),
                };
                match code {
                    Some(code) => write!(
                        f,
                        "the docs read verb failed{target} (rc {code}): {message}"
                    ),
                    None => write!(f, "the docs read verb failed{target}: {message}"),
                }
            }
            DocsReadError::Protocol { line } => {
                write!(
                    f,
                    "the docs read verb answered a line without an address and a hash: {line}"
                )
            }
            DocsReadError::UnsafeAddress { address } => {
                write!(
                    f,
                    "the docs read verb answered an address outside the corpus mount: {address}"
                )
            }
            DocsReadError::Io { path, error } => write!(f, "{}: {error}", path.display()),
        }
    }
}

impl std::error::Error for DocsReadError {}

/// A docs reader over one installed module in one drawer.
#[derive(Debug, Clone)]
pub struct DocsReader {
    ctx: PathBuf,
    module: String,
    drawer: PathBuf,
}

impl DocsReader {
    /// A reader for `ctx <module> read` run from `drawer`, the workspace root
    /// the install record and the docs module live under.
    pub fn new(
        ctx: impl Into<PathBuf>,
        module: impl Into<String>,
        drawer: impl Into<PathBuf>,
    ) -> Self {
        Self {
            ctx: ctx.into(),
            module: module.into(),
            drawer: drawer.into(),
        }
    }

    /// The installed name of the docs module this reader speaks to.
    pub fn module(&self) -> &str {
        &self.module
    }

    /// Every doc's logical address and stored-byte hash, in the verb's order.
    /// An empty corpus answers rc 1, which is an empty list.
    pub fn hashes(&self) -> Result<Vec<DocHash>, DocsReadError> {
        let output = self.run(&["read", "--hash"])?;
        let code = output.status.code();
        if code == Some(1) {
            return Ok(Vec::new());
        }
        if code != Some(0) {
            return Err(self.verb_error(None, code, &output.stderr));
        }
        parse_hashes(&String::from_utf8_lossy(&output.stdout))
    }

    /// The exact stored bytes of one doc at its logical address.
    pub fn bytes(&self, address: &str) -> Result<Vec<u8>, DocsReadError> {
        let output = self.run(&["read", address])?;
        if output.status.code() != Some(0) {
            return Err(self.verb_error(
                Some(address.to_string()),
                output.status.code(),
                &output.stderr,
            ));
        }
        Ok(output.stdout)
    }

    /// Write every doc's bytes under `<out>/docs/<repo>/<slug>.md`, the mount
    /// the extractor reads. Addresses outside `docs/` are skipped, as the shell
    /// index skips them.
    pub fn materialize(&self, addresses: &[String], out: &Path) -> Result<usize, DocsReadError> {
        let mut written = 0;
        for address in addresses {
            if !address.starts_with("docs/") {
                continue;
            }
            let relative = safe_relative(address)?;
            let destination = out.join(relative);
            if let Some(parent) = destination.parent() {
                fs::create_dir_all(parent).map_err(|error| DocsReadError::Io {
                    path: parent.to_path_buf(),
                    error,
                })?;
            }
            let bytes = self.bytes(address)?;
            fs::write(&destination, bytes).map_err(|error| DocsReadError::Io {
                path: destination,
                error,
            })?;
            written += 1;
        }
        Ok(written)
    }

    fn run(&self, args: &[&str]) -> Result<std::process::Output, DocsReadError> {
        let mut command = Command::new(&self.ctx);
        command.arg(&self.module).args(args);
        command.current_dir(&self.drawer);
        command.stdin(Stdio::null());
        command.output().map_err(|error| DocsReadError::Spawn {
            program: self.ctx.clone(),
            error,
        })
    }

    fn verb_error(
        &self,
        address: Option<String>,
        code: Option<i32>,
        stderr: &[u8],
    ) -> DocsReadError {
        let message = String::from_utf8_lossy(stderr)
            .lines()
            .next()
            .unwrap_or("")
            .trim()
            .to_string();
        DocsReadError::Verb {
            address,
            code,
            message,
        }
    }
}

fn parse_hashes(text: &str) -> Result<Vec<DocHash>, DocsReadError> {
    let mut hashes = Vec::new();
    for line in text.lines() {
        let line = line.strip_suffix('\r').unwrap_or(line);
        if line.is_empty() {
            continue;
        }
        let Some((address, sha256)) = line.split_once('\t') else {
            return Err(DocsReadError::Protocol {
                line: line.to_string(),
            });
        };
        if address.is_empty() {
            return Err(DocsReadError::Protocol {
                line: line.to_string(),
            });
        }
        hashes.push(DocHash {
            address: address.to_string(),
            sha256: sha256.trim().to_string(),
        });
    }
    Ok(hashes)
}

fn safe_relative(address: &str) -> Result<PathBuf, DocsReadError> {
    let mut path = PathBuf::new();
    for component in Path::new(address).components() {
        match component {
            Component::Normal(part) => path.push(part),
            _ => {
                return Err(DocsReadError::UnsafeAddress {
                    address: address.to_string(),
                })
            }
        }
    }
    Ok(path)
}

/// The installed docs module's name, by its original name and a read probe over
/// the install record under `drawer`.
pub fn discover_docs_module(ctx: &Path, drawer: &Path) -> Option<String> {
    for candidate in docs_module_candidates(drawer) {
        let mut command = Command::new(ctx);
        command.args([candidate.as_str(), "help", "read"]);
        command.current_dir(drawer);
        command.stdin(Stdio::null());
        command.stdout(Stdio::null());
        command.stderr(Stdio::null());
        let answers = command
            .status()
            .map(|status| status.success())
            .unwrap_or(false);
        if answers {
            return Some(candidate);
        }
    }
    None
}

/// The `module <installed> <original>` lines naming the docs module, in the
/// drawer's install record order.
pub fn docs_module_candidates(drawer: &Path) -> Vec<String> {
    let state = drawer.join(".contexture/extensions/.state");
    let entries = match fs::read_dir(&state) {
        Ok(entries) => entries,
        Err(_) => return Vec::new(),
    };
    let mut files = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "files")
        })
        .collect::<Vec<_>>();
    files.sort();
    let mut candidates = Vec::new();
    for file in files {
        let Ok(text) = fs::read_to_string(&file) else {
            continue;
        };
        for line in text.lines() {
            let fields = line.split_whitespace().collect::<Vec<_>>();
            if fields.len() >= 3 && fields[0] == "module" && fields[2] == "docs" {
                candidates.push(fields[1].to_string());
            }
        }
    }
    candidates
}

/// The folders the shell index prunes from a repository-root walk. It applies
/// them only when no `docs/` folder exists, so a docs folder is read whole.
pub(crate) const EXCLUDED_FOLDERS: [&str; 12] = [
    "node_modules",
    "dist",
    "build",
    "archive",
    ".git",
    ".contexture",
    ".work",
    ".idea",
    "tests",
    "test",
    "__tests__",
    ".worktrees",
];

/// The docs side's walk: the repository's `docs/` folder whole when it exists,
/// else the repository root with the exclusion folders pruned, every `*.md`
/// sorted. The shell index prunes only the root fallback, so a `.md` under
/// `docs/tests` or `docs/node_modules` is part of the corpus it reads.
pub fn walk_corpus(root: &Path) -> Vec<PathBuf> {
    let docs = root.join("docs");
    let (scan_root, prune) = if docs.is_dir() {
        (docs, false)
    } else {
        (root.to_path_buf(), true)
    };
    let mut found = Vec::new();
    let mut pending = vec![scan_root];
    let mut visited = BTreeSet::new();
    while let Some(folder) = pending.pop() {
        if !visited.insert(folder.clone()) {
            continue;
        }
        let Ok(entries) = fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            if file_type.is_dir() {
                let name = entry.file_name();
                if prune && EXCLUDED_FOLDERS.iter().any(|excluded| name == *excluded) {
                    continue;
                }
                pending.push(path);
            } else if file_type.is_file() {
                let name = entry.file_name();
                if name.to_string_lossy().ends_with(".md") {
                    found.push(path);
                }
            }
        }
    }
    found.sort();
    found
}
