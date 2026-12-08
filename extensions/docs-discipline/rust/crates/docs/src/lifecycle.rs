//! The docs module's lifecycle surface behind `bin/docs lifecycle <kind>`: the two point hooks
//! (task-landing and load-end) that call the module's own nudge verb, the install root move
//! guard, the uninstall claim, and the readiness probe the install hook reports. The module
//! manifest names the four hooks at this program; the probe is read here, never by a manifest
//! line, since a probe line takes one program with no arguments and a prebuilt binary is
//! always runnable.

use std::ffi::{OsStr, OsString};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const USAGE: &[u8] = b"usage: docs lifecycle task-landing|load-end|install|uninstall|probe\n";

const INSTALL_CTX_ROOT: &[u8] =
    b"docs install: CTX_ROOT is not set (the package installer exports it)\n";
const UNINSTALL_CTX_ROOT: &[u8] =
    b"docs uninstall: CTX_ROOT is not set (the package installer exports it)\n";
const OLD_PLACE: &str = "docs/<repo>/";
const PROBE_GIT_MISSING: &str = "git not found on PATH; audit, query, and writes work, while change-aware check and gate require git";
const PROBE_READY: &str = "git available in repository; full docs audit, check, and gate ready";
const PROBE_NOT_REPO: &str = "git installed, workspace is not a git repository; audit, query, and writes work, while change-aware check and gate require git";

pub fn run(argv: &[OsString]) -> i32 {
    match argv.first().map(|a| a.to_string_lossy().into_owned()) {
        Some(kind) if kind == "task-landing" => hook_nudge(true),
        Some(kind) if kind == "load-end" => hook_nudge(false),
        Some(kind) if kind == "install" => install(),
        Some(kind) if kind == "uninstall" => uninstall(),
        Some(kind) if kind == "probe" => probe(),
        _ => {
            write_err(USAGE);
            1
        }
    }
}

/// The module's installed name: the dispatch's folder, else the program's own place, as the
/// shell hook read its script's folder.
fn module_name() -> String {
    if let Some(dir) = env_path("CTX_MODULE_DIR") {
        if let Some(name) = dir.file_name() {
            return name.to_string_lossy().into_owned();
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(name) = exe
            .parent()
            .and_then(Path::parent)
            .and_then(Path::file_name)
        {
            return name.to_string_lossy().into_owned();
        }
    }
    std::env::var("CTX_MODULE")
        .ok()
        .filter(|m| !m.is_empty())
        .unwrap_or_else(|| "docs".to_string())
}

fn env_path(var: &str) -> Option<PathBuf> {
    std::env::var_os(var)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

fn ctx_bin() -> Option<PathBuf> {
    env_path("CTX_BIN").or_else(|| Some(PathBuf::from("ctx")))
}

fn executable(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        path.metadata()
            .is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        true
    }
}

/// A task-landing or load-end hook: the module's own nudge verb, reached by its installed name,
/// exactly as the shell handler exec'd it.
fn hook_nudge(task_landing: bool) -> i32 {
    let act = std::env::var("CTX_ACT").unwrap_or_default();
    if task_landing && act != "start" {
        return 0;
    }
    let unit = std::env::var("CTX_UNIT").unwrap_or_default();
    if unit.is_empty() {
        return 0;
    }
    let slug = std::env::var("CTX_SLUGS").unwrap_or_default();
    if task_landing && slug.is_empty() {
        return 0;
    }
    let Some(ctx) = ctx_bin().filter(|p| executable(p)) else {
        return 0;
    };
    let mut command = Command::new(ctx);
    command.arg(module_name()).arg("nudge").arg(&unit);
    if task_landing {
        command.arg(format!("--task={slug}"));
    }
    command.stdin(Stdio::null());
    if let Some(root) = env_path("CTX_ROOT") {
        command.current_dir(root);
    }
    match command.status() {
        Ok(status) => status.code().unwrap_or(1),
        Err(_) => 127,
    }
}

/// The install part hook: the one time corpus root move guard, and the readiness warning that
/// replaces the retired manifest probe line.
fn install() -> i32 {
    let Some(root) = env_path("CTX_ROOT") else {
        write_err(INSTALL_CTX_ROOT);
        return 2;
    };
    // The retired manifest probe line ran at install and printed its partial answer as a
    // warning; the part hook carries that answer now, since a probe line takes one program with
    // no arguments and cannot name the installed bin/docs.
    let (ready, line) = readiness(&root);
    if ready == 3 {
        write_err(
            format!(
                "warning: the extension's readiness probe answers partial: {line} (installing)\n"
            )
            .as_bytes(),
        );
    }
    if driver(&root) != "posix" {
        return 0;
    }
    let module = module_name();
    let (rc, answer) = ctx_output(&root, &[&module, "query", "--index"]);
    if rc == 0 && find(&answer, b"index complete: ").is_some() {
        return 0;
    }
    let trimmed = trim_end(&answer);
    if rc == 1 && ends_with(trimmed, b": the corpus is empty") {
        return old_place_guard(&root);
    }
    write_err(
        format!(
            "docs install: cannot read the corpus index (ctx {module} query --index rc {rc})\n"
        )
        .as_bytes(),
    );
    2
}

/// The driver setting: `ctx store config get driver`, posix when it cannot answer.
fn driver(root: &Path) -> String {
    let Some(ctx) = ctx_bin() else {
        return "posix".to_string();
    };
    let output = Command::new(ctx)
        .args(["store", "config", "get", "driver"])
        .current_dir(root)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .output();
    match output {
        Ok(out) if out.status.success() => String::from_utf8_lossy(&out.stdout).trim().to_string(),
        _ => "posix".to_string(),
    }
}

/// `ctx <module> query --index`: stdout and stderr joined as the shell's `2>&1` read them.
fn ctx_output(root: &Path, args: &[&str]) -> (i32, Vec<u8>) {
    let Some(ctx) = ctx_bin() else {
        return (127, Vec::new());
    };
    let output = Command::new(ctx)
        .args(args)
        .current_dir(root)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output();
    match output {
        Ok(out) => {
            let mut both = out.stdout;
            both.extend_from_slice(&out.stderr);
            (out.status.code().unwrap_or(1), both)
        }
        Err(_) => (127, Vec::new()),
    }
}

/// The old place: a stored `docs/<repo>/<slug>.md` beside an empty corpus, its first line an
/// `@doc <kind> <slug>` naming its own slug.
fn old_place_guard(root: &Path) -> i32 {
    let repos = old_place_repos(root);
    if repos.is_empty() {
        return 0;
    }
    let mut joined = Vec::new();
    for (at, repo) in repos.iter().enumerate() {
        if at > 0 {
            joined.extend_from_slice(b", ");
        }
        joined.extend_from_slice(repo);
    }
    let list = String::from_utf8_lossy(&joined).into_owned();
    write_err(
        format!(
            "docs install: the corpus still sits at its old place ({OLD_PLACE} for {list}) while the corpus this module serves holds no doc; move each of those folders once, as docs/adoption.md (Updating) shows, then install again\n"
        )
        .as_bytes(),
    );
    1
}

/// The repos whose stored doc still sits at the old place, byte-sorted and unique.
fn old_place_repos(root: &Path) -> Vec<Vec<u8>> {
    let mut repos: Vec<Vec<u8>> = Vec::new();
    let docs = root.join("docs");
    let Ok(entries) = std::fs::read_dir(&docs) else {
        return repos;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let Some(repo) = path.file_name().map(OsStr::as_encoded_bytes) else {
            continue;
        };
        if !segment(repo) {
            continue;
        }
        let Ok(docs_in) = std::fs::read_dir(&path) else {
            continue;
        };
        for doc in docs_in.flatten() {
            let file = doc.path();
            if !file.is_file() {
                continue;
            }
            let Some(name) = file.file_name().map(OsStr::as_encoded_bytes) else {
                continue;
            };
            let Some(slug) = name.strip_suffix(b".md") else {
                continue;
            };
            if !segment(slug) {
                continue;
            }
            let Ok(bytes) = std::fs::read(&file) else {
                continue;
            };
            let line = bytes.split(|&b| b == b'\n').next().unwrap_or_default();
            let fields: Vec<&[u8]> = line
                .split(|&b| b == b' ' || b == b'\t')
                .filter(|f| !f.is_empty())
                .collect();
            if fields.len() >= 3 && fields[0] == &b"@doc"[..] && fields[2] == slug {
                repos.push(repo.to_vec());
            }
        }
    }
    repos.sort();
    repos.dedup();
    repos
}

/// The module name rule's segment: alphanumeric start, then letters, digits, dot, underscore,
/// dash, as the shell case read it.
fn segment(name: &[u8]) -> bool {
    match name.first() {
        Some(&c) if c.is_ascii_alphanumeric() => {}
        _ => return false,
    }
    name.iter()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-'))
}

/// The uninstall part hook: the corpus is user data the core keeps or deletes on the human's
/// answer, so the hook claims nothing beyond its context.
fn uninstall() -> i32 {
    if env_path("CTX_ROOT").is_none() {
        write_err(UNINSTALL_CTX_ROOT);
        return 2;
    }
    0
}

/// The readiness probe: ready in a git work tree, partial without git or outside a repository.
fn probe() -> i32 {
    let root = env_path("CTX_ROOT").unwrap_or_else(|| PathBuf::from("."));
    let (rc, line) = readiness(&root);
    write_err(format!("{line}\n").as_bytes());
    rc
}

fn readiness(root: &Path) -> (i32, &'static str) {
    let run = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["rev-parse", "--is-inside-work-tree"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    match run {
        Err(_) => (3, PROBE_GIT_MISSING),
        Ok(status) if status.success() => (0, PROBE_READY),
        Ok(_) => (3, PROBE_NOT_REPO),
    }
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() {
        return None;
    }
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

fn ends_with(haystack: &[u8], needle: &[u8]) -> bool {
    haystack.ends_with(needle)
}

fn trim_end(mut bytes: &[u8]) -> &[u8] {
    while let Some((&last, rest)) = bytes.split_last() {
        if last.is_ascii_whitespace() {
            bytes = rest;
        } else {
            break;
        }
    }
    bytes
}

fn write_err(bytes: &[u8]) {
    let _ = std::io::stderr().write_all(bytes);
}

#[cfg(test)]
mod tests {
    use super::*;

    // the crate's own scratch under rust/target, never the extension's .contexture: a stray
    // entry there refuses the extension install
    fn scratch(name: &str) -> PathBuf {
        let root = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/tmp"))
            .join(format!("lifecycle-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("docs/wtest")).expect("dirs");
        root
    }

    #[test]
    fn the_old_place_scan_reads_an_at_doc_line_and_dedupes_repos() {
        let root = scratch("dedupe");
        std::fs::write(
            root.join("docs/wtest/unit.md"),
            "@doc capability unit\n  repo: wtest\n",
        )
        .expect("doc");
        std::fs::write(
            root.join("docs/wtest/notes.md"),
            "@doc capability notes\n  repo: wtest\n",
        )
        .expect("doc");
        std::fs::write(root.join("docs/wtest/plain.md"), "not a doc\n").expect("doc");
        assert_eq!(old_place_repos(&root), vec![b"wtest".to_vec()]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_old_place_scan_leaves_a_foreign_repo_name_out() {
        let root = scratch("bad");
        std::fs::create_dir_all(root.join("docs/bad repo")).expect("dirs");
        std::fs::write(root.join("docs/bad repo/unit.md"), "@doc capability unit\n").expect("doc");
        assert!(old_place_repos(&root).is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }
}
