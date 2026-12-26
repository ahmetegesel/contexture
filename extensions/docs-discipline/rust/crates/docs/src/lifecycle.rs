//! The docs module's lifecycle surface behind `bin/docs lifecycle <kind>`: the five hooks the
//! manifest names at this program (scope-in-hand and load-end call the module's own nudge verb;
//! install runs the readiness check and the root move guard; uninstall claims its context; the
//! upgrade hook reads the old corpus and hands its record writes back), and the readiness probe
//! the install hook reports. The probe is read here, never by a manifest line, since a probe
//! line takes one program with no arguments and a prebuilt binary is always runnable.

use std::ffi::{OsStr, OsString};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use docs_core::convert;
use docs_core::corpus;
use docs_core::wire::{self, Doorway};

const USAGE: &[u8] =
    b"usage: docs lifecycle scope-in-hand|load-end|install|uninstall|upgrade|probe\n";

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
        Some(kind) if kind == "scope-in-hand" => {
            hook_nudge(Some(std::env::var("CTX_SCOPE").unwrap_or_default()))
        }
        Some(kind) if kind == "load-end" => hook_nudge(None),
        Some(kind) if kind == "install" => install(),
        Some(kind) if kind == "uninstall" => uninstall(),
        Some(kind) if kind == "upgrade" => upgrade(),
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

/// A scope-in-hand or load-end hook: the module's own nudge verb, reached by its installed name.
fn hook_nudge(scope: Option<String>) -> i32 {
    let unit = std::env::var("CTX_UNIT").unwrap_or_default();
    if unit.is_empty() {
        return 0;
    }
    let Some(ctx) = ctx_bin().filter(|p| executable(p)) else {
        return 0;
    };
    let mut command = Command::new(ctx);
    command.arg(module_name()).arg("nudge").arg(&unit);
    if let Some(scope) = scope.filter(|s| !s.is_empty()) {
        command.arg(format!("--task={scope}"));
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

/// The upgrade hook: read the old format-1 corpus through the private data doorway's reads,
/// convert it, and print one record-write request list per doc on stdout for migrate to land.
fn upgrade() -> i32 {
    let Some(root) = env_path("CTX_ROOT") else {
        write_err(b"docs upgrade: CTX_ROOT is not set (the package installer exports it)\n");
        return 2;
    };
    let Some(module) = env_path("CTX_MODULE_DIR").or_else(crate::env::module_path) else {
        write_err(b"docs upgrade: CTX_MODULE_DIR is not set (ctx migrate exports it)\n");
        return 2;
    };
    let grammar = match crate::env::grammar("docs upgrade", &module) {
        Ok(grammar) => grammar,
        Err(rc) => return rc,
    };
    let Some(ctx) = ctx_bin() else {
        write_err(b"docs upgrade: no ctx runtime serves the module (ERR_DRIVER_NOT_FOUND)\n");
        return 2;
    };
    let doorway = Doorway::new(ctx, root);
    let items = match corpus::scan_raw(&doorway) {
        Ok(items) => items,
        Err(error) => {
            match error {
                corpus::LoadError::Refusal(refusal) => {
                    if !refusal.stderr.is_empty() {
                        write_err(&refusal.stderr);
                    }
                }
                _ => write_err(b"docs upgrade: cannot read the old corpus (ERR_STORAGE_READ)\n"),
            }
            return 1;
        }
    };
    let conversion = convert::convert(&grammar, &items);
    let preview = std::env::var("CTX_MIGRATE_DRY_RUN").is_ok_and(|value| !value.is_empty());
    for issue in &conversion.issues {
        write_err(format!("docs upgrade: {}\n", issue.line()).as_bytes());
    }
    if preview {
        if !conversion.renames.is_empty() {
            let mut renames = String::from("docs upgrade: renames:\n");
            for (old, new) in &conversion.renames {
                renames.push_str(&format!("      {old} -> {new}\n"));
            }
            write_err(renames.as_bytes());
        }
        let _ = std::io::stdout().flush();
        return 0;
    }
    let mut summary = String::new();
    for (container, count) in &conversion.counts.containers {
        summary.push_str(&format!("        {container}: {count}\n"));
    }
    summary.push_str(&format!(
        "    drops: comments {}; blank lines (including structural separators) {}; bare markers {}; author order {}; non-canonical {}\n",
        conversion.counts.comments,
        conversion.counts.blank_lines,
        conversion.counts.bare_markers,
        conversion.counts.author_order,
        conversion.counts.non_canonical
    ));
    if !conversion.renames.is_empty() {
        summary.push_str("    renames:\n");
        for (old, new) in &conversion.renames {
            summary.push_str(&format!("      {old} -> {new}\n"));
        }
    }
    if !conversion.untouched.is_empty() {
        summary.push_str("    untouched non-doc files:\n");
        for key in &conversion.untouched {
            summary.push_str(&format!("      {key}\n"));
        }
    }
    write_err(format!("docs upgrade: conversion counts:\n{summary}").as_bytes());
    let mut out = Vec::new();
    for (i, doc) in conversion.wires.iter().enumerate() {
        if i > 0 {
            out.push(b'\n');
        }
        out.extend_from_slice(&doc.wire);
    }
    let _ = std::io::stdout().write_all(&out);
    let _ = std::io::stdout().flush();
    0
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
    if install_place(&root).is_none() {
        return 0;
    }
    let module = module_name();
    if let Some(dir) = env_path("CTX_MODULE_DIR").or_else(crate::env::module_path) {
        if crate::env::migrate_owed(&root, &dir, &module) {
            write_err(
                b"docs install: the docs corpus is at its old data format; ctx migrate is owed to convert it\n",
            );
            return 0;
        }
    }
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

/// Whether the install root-move guard applies: only when the driver answers a folder.
fn guard_applies(place: &[u8]) -> bool {
    !place.is_empty()
}

/// The folder the driver answers from the private doorway's `root` answer: the `root` field when
/// it names a folder, else none.
fn place_from_answer(answer: &[u8]) -> Option<Vec<u8>> {
    let root = wire::json_field(answer, "root").unwrap_or_default();
    guard_applies(&root).then_some(root)
}

/// The module's place through the private doorway in the workspace root: the driver's folder, or
/// `None` when no runtime answers, the doorway refuses, or the driver serves no folder.
fn install_place(root: &Path) -> Option<Vec<u8>> {
    let ctx = ctx_bin()?;
    let doorway = Doorway::new(ctx, root.to_path_buf());
    let answer = doorway.call(&[b"root"], b"").ok()?;
    place_from_answer(&answer)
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

    #[cfg(unix)]
    static ENV_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[cfg(unix)]
    fn with_env<T>(vars: Vec<(String, Option<OsString>)>, run: impl FnOnce() -> T) -> T {
        let mut saved: Vec<(String, Option<OsString>)> = Vec::new();
        for (name, value) in vars {
            saved.push((name.clone(), std::env::var_os(&name)));
            match value {
                Some(value) => std::env::set_var(&name, value),
                None => std::env::remove_var(&name),
            }
        }
        let out = run();
        for (name, value) in saved.into_iter().rev() {
            match value {
                Some(value) => std::env::set_var(&name, value),
                None => std::env::remove_var(&name),
            }
        }
        out
    }

    #[test]
    fn guard_applies_only_when_the_answer_names_a_folder() {
        assert!(guard_applies(b".contexture/docs"));
        assert!(guard_applies(b"kb"));
        assert!(!guard_applies(b""));
        assert_eq!(
            place_from_answer(br#"{"namespace":"docs","root":".contexture/docs"}"#),
            Some(b".contexture/docs".to_vec())
        );
        assert_eq!(
            place_from_answer(br#"{"namespace":"kb","root":"kb"}"#),
            Some(b"kb".to_vec())
        );
        assert_eq!(
            place_from_answer(br#"{"namespace":"docs","root":""}"#),
            None
        );
        assert_eq!(place_from_answer(b"not json\n"), None);
    }

    #[cfg(unix)]
    #[test]
    fn install_asks_the_doorway_root_and_queries_the_index_only_with_a_folder() {
        use std::os::unix::fs::PermissionsExt;

        const WRAPPER: &str = r#"#!/bin/sh
printf '%s\n' "$*" >> "$WRAP_LOG"
if [ "$1" = "_data" ] && [ "$2" = "root" ]; then
  case "$WRAP_MODE" in
    folder) printf '%s\n' '{"namespace":"docs","root":".contexture/docs"}' ;;
    empty) printf '%s\n' '{"namespace":"docs","root":""}' ;;
    refusal)
      printf '%s\n' "ctx _data: error: driver-resolver: ERROR: storage driver 'ghost' is neither the core driver nor an installed driver package (ERR_DRIVER_NOT_FOUND)" >&2
      exit 2
      ;;
  esac
  exit 0
fi
if [ "$1" = "docs" ] && [ "$2" = "query" ] && [ "$3" = "--index" ]; then
  printf '%s\n' 'index complete: 1 entries'
  exit 0
fi
printf '%s\n' "unexpected call: $*" >&2
exit 1
"#;

        let _guard = ENV_LOCK.lock().expect("the env lock");
        let base = scratch("install-place");
        let root = base.join("root");
        let module = root.join("mod/docs");
        std::fs::create_dir_all(&module).expect("dirs");
        let wrapper = base.join("ctx-wrapper.sh");
        let log = base.join("calls.log");
        std::fs::write(&wrapper, WRAPPER).expect("wrapper");
        let mut perms = std::fs::metadata(&wrapper).expect("meta").permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(&wrapper, perms).expect("chmod");

        let env = |mode: &str, ctx_bin: &Path| -> Vec<(String, Option<OsString>)> {
            vec![
                (
                    "CTX_ROOT".to_string(),
                    Some(root.as_os_str().to_os_string()),
                ),
                (
                    "CTX_BIN".to_string(),
                    Some(ctx_bin.as_os_str().to_os_string()),
                ),
                (
                    "CTX_MODULE_DIR".to_string(),
                    Some(module.as_os_str().to_os_string()),
                ),
                ("CTX_MODULE".to_string(), Some(OsString::from("docs"))),
                ("WRAP_LOG".to_string(), Some(log.as_os_str().to_os_string())),
                ("WRAP_MODE".to_string(), Some(OsString::from(mode))),
            ]
        };

        // a folder: the place names it, and install starts the index query with no setting query
        let _ = std::fs::remove_file(&log);
        let place = with_env(env("folder", &wrapper), || install_place(&root));
        assert_eq!(place, Some(b".contexture/docs".to_vec()));
        let _ = std::fs::remove_file(&log);
        let rc = with_env(env("folder", &wrapper), install);
        assert_eq!(rc, 0);
        let calls = std::fs::read_to_string(&log).expect("log");
        assert_eq!(calls, "_data root\ndocs query --index\n");

        // an empty root: no folder, and the index query never runs
        let _ = std::fs::remove_file(&log);
        let place = with_env(env("empty", &wrapper), || install_place(&root));
        assert_eq!(place, None);
        let _ = std::fs::remove_file(&log);
        let rc = with_env(env("empty", &wrapper), install);
        assert_eq!(rc, 0);
        let calls = std::fs::read_to_string(&log).expect("log");
        assert_eq!(calls, "_data root\n");

        // a refusal: no folder, and the index query never runs
        let _ = std::fs::remove_file(&log);
        let place = with_env(env("refusal", &wrapper), || install_place(&root));
        assert_eq!(place, None);
        let _ = std::fs::remove_file(&log);
        let rc = with_env(env("refusal", &wrapper), install);
        assert_eq!(rc, 0);
        let calls = std::fs::read_to_string(&log).expect("log");
        assert_eq!(calls, "_data root\n");

        // an absent runtime: no folder, and the wrapper never runs
        let _ = std::fs::remove_file(&log);
        let missing = base.join("no-such-ctx");
        let place = with_env(env("folder", &missing), || install_place(&root));
        assert_eq!(place, None);
        let rc = with_env(env("folder", &missing), install);
        assert_eq!(rc, 0);
        assert!(!log.exists());

        let _ = std::fs::remove_dir_all(&base);
    }
}
