//! The docs module's one program: `bin/docs <verb>`, dispatching today's audit verb and the
//! private engine path the suite drives. Phase A keeps every other verb on its shell program.

#![forbid(unsafe_code)]

use std::env;
use std::ffi::OsString;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use docs_core::args;
use docs_core::audit;
use docs_core::grammar::Grammar;
use docs_core::model::key_valid;
use docs_core::scratch::Scratch;
use docs_core::wire::{self, Doorway, Refusal};

fn main() {
    let args: Vec<OsString> = env::args_os().skip(1).collect();
    let code = match args.first().map(|a| a.to_string_lossy().into_owned()) {
        Some(verb) if verb == "audit" => audit_verb(&args[1..]),
        Some(verb) if verb == "_engine" => engine(&args[1..]),
        _ => {
            let _ = writeln!(
                std::io::stderr(),
                "usage: docs audit [<repo>...] | docs _engine audit <grammar> <file>..."
            );
            1
        }
    };
    std::process::exit(code);
}

/// The module's installed name: its folder's, so an install under an alias names itself. The
/// folder is the engine's CTX_MODULE_DIR; a direct run of the program (no engine) reads it from
/// the program's own place, <module>/bin/docs, as the shell engine read its script's folder.
fn module_dir() -> Option<PathBuf> {
    let dir = env::var_os("CTX_MODULE_DIR").filter(|v| !v.is_empty())?;
    Some(PathBuf::from(dir))
}

/// The module's folder whether or not the engine named it: the dispatch's folder, else the
/// program's own, so the workspace walk finds the drawer a direct run sits in.
fn module_path() -> Option<PathBuf> {
    if let Some(dir) = module_dir() {
        return Some(dir);
    }
    let exe = env::current_exe().ok()?;
    let bin = exe.parent()?;
    bin.parent().map(Path::to_path_buf)
}

fn module_name() -> String {
    if let Some(dir) = module_path() {
        if let Some(name) = dir.file_name() {
            return name.to_string_lossy().into_owned();
        }
    }
    env::var("CTX_MODULE")
        .ok()
        .filter(|m| !m.is_empty())
        .unwrap_or_else(|| "docs".to_string())
}

fn verb() -> String {
    format!("ctx {} audit", module_name())
}

fn root() -> Option<PathBuf> {
    for var in ["DOCS_WORKSPACE_ROOT", "CTX_ROOT"] {
        if let Some(value) = env::var_os(var).filter(|v| !v.is_empty()) {
            return Some(PathBuf::from(value));
        }
    }
    let module = module_path()?;
    for ancestor in module.ancestors() {
        if ancestor.file_name().is_some_and(|n| n == ".contexture") {
            return ancestor.parent().map(Path::to_path_buf);
        }
    }
    // the shell's fallback when no drawer is above the module: three folders up the program
    module.ancestors().nth(3).map(Path::to_path_buf)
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

fn find_ctx() -> Option<PathBuf> {
    if let Some(bin) = env::var_os("CTX_BIN") {
        let path = PathBuf::from(bin);
        if executable(&path) {
            return Some(path);
        }
    }
    let name = if cfg!(windows) { "ctx.exe" } else { "ctx" };
    env::split_paths(&env::var_os("PATH")?).find_map(|dir| {
        let candidate = dir.join(name);
        executable(&candidate).then_some(candidate)
    })
}

fn audit_verb(argv: &[OsString]) -> i32 {
    let verb = verb();
    let Some(ctx) = find_ctx() else {
        let _ = writeln!(
            std::io::stderr(),
            "{verb}: no ctx runtime serves the module (need: ctx on the PATH) (ERR_DRIVER_NOT_FOUND)"
        );
        return 2;
    };
    let Some(raw_root) = root() else {
        return refuse_line(
            &verb,
            2,
            "the workspace root is not a folder (ERR_INVALID_ARGUMENT)",
        );
    };
    let Ok(root) = fs::canonicalize(&raw_root) else {
        return refuse_line(
            &verb,
            2,
            "the workspace root is not a folder (ERR_INVALID_ARGUMENT)",
        );
    };
    if !root.is_dir() {
        return refuse_line(
            &verb,
            2,
            "the workspace root is not a folder (ERR_INVALID_ARGUMENT)",
        );
    }
    let (Some(dir), Some(_tag)) = (
        module_dir(),
        env::var_os("CTX_MODULE").filter(|v| !v.is_empty()),
    ) else {
        return refuse_line(
            &verb,
            2,
            "ctx did not start this program for a module (need: CTX_MODULE and CTX_MODULE_DIR) (ERR_INVALID_ARGUMENT)",
        );
    };
    let scratch = match Scratch::create(&root) {
        Ok(scratch) => scratch,
        Err(_) => {
            return refuse_line(
                &verb,
                2,
                "cannot make its scratch folder (ERR_STORAGE_WRITE)",
            )
        }
    };
    let doorway = Doorway::new(ctx, root);
    let answer = match doorway.call(&[b"scan"], b"") {
        Ok(answer) => answer,
        Err(refusal) => return refuse(&verb, &refusal),
    };
    let items = match wire::scan_items(&answer) {
        Ok(items) => items,
        Err(_) => {
            return refuse_line(&verb, 2, "cannot read the corpus answer (ERR_STORAGE_READ)");
        }
    };
    let corpus = scratch.path().join("corpus");
    let mut keys = Vec::with_capacity(items.len());
    for item in items {
        let (key, value) = (item.key, item.value_b64);
        let Some(at) = key.iter().position(|&b| b == b'/') else {
            return refuse_line(&verb, 2, "cannot stage the corpus (ERR_STORAGE_WRITE)");
        };
        let (repo, slug) = (&key[..at], &key[at + 1..]);
        if repo.is_empty() || slug.contains(&b'/') || !key_valid(repo) || !key_valid(slug) {
            return refuse_line(&verb, 2, "cannot stage the corpus (ERR_STORAGE_WRITE)");
        }
        let Ok(bytes) = wire::b64_decode(&value) else {
            return refuse_line(&verb, 2, "cannot read the corpus answer (ERR_STORAGE_READ)");
        };
        let doc = corpus
            .join("docs")
            .join(String::from_utf8_lossy(repo).as_ref());
        if fs::create_dir_all(&doc).is_err() {
            return refuse_line(&verb, 2, "cannot stage the corpus (ERR_STORAGE_WRITE)");
        }
        if fs::write(
            doc.join(format!("{}.md", String::from_utf8_lossy(slug))),
            bytes,
        )
        .is_err()
        {
            return refuse_line(&verb, 2, "cannot stage the corpus (ERR_STORAGE_WRITE)");
        }
        keys.push(key);
    }
    let selected = match args::select(
        &keys,
        &argv
            .iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect::<Vec<_>>(),
    ) {
        Ok(selected) => selected,
        Err(e) => return refuse_line(&verb, e.rc, &e.message),
    };
    // the grammar is read after the corpus selection, as the shell's wrapper read it after
    // docs_args: a bad argument is refused before a damaged grammar names itself
    let grammar_path = dir.join("scripts").join("doc.grammar");
    let grammar_text = match fs::read_to_string(&grammar_path) {
        Ok(text) => text,
        Err(_) => {
            return refuse_line(
                &verb,
                2,
                "the corpus grammar asset scripts/doc.grammar is missing; reinstall the docs module (ERR_DRIVER_NOT_FOUND)",
            )
        }
    };
    let grammar = match Grammar::parse(&grammar_text) {
        Ok(grammar) => grammar,
        Err(e) => {
            return refuse_line(
                &verb,
                2,
                &format!("the grammar asset cannot be read: {e} (ERR_DRIVER_NOT_FOUND)"),
            )
        }
    };
    let here = env::current_dir().ok();
    if env::set_current_dir(&corpus).is_err() {
        return refuse_line(&verb, 2, "cannot stage the corpus (ERR_STORAGE_WRITE)");
    }
    let paths: Vec<PathBuf> = selected
        .iter()
        .map(|k| PathBuf::from(format!("docs/{}.md", String::from_utf8_lossy(k))))
        .collect();
    let refs: Vec<&Path> = paths.iter().map(PathBuf::as_path).collect();
    let report = audit::audit_files(&refs, &grammar);
    if let Some(here) = here {
        let _ = env::set_current_dir(here);
    }
    let _ = std::io::stderr().write_all(&report.stderr);
    report.rc
}

/// The private engine path the suite and the differential drive: the audit over named files,
/// with no storage and no scratch, exactly as the shell engine read them.
fn engine(argv: &[OsString]) -> i32 {
    match argv
        .first()
        .map(|a| a.to_string_lossy().into_owned())
        .as_deref()
    {
        Some("audit") => {
            let Some(grammar_path) = argv.get(1) else {
                let _ = writeln!(
                    std::io::stderr(),
                    "usage: docs _engine audit <grammar> <file>..."
                );
                return 2;
            };
            let grammar_text = match fs::read_to_string(grammar_path) {
                Ok(text) => text,
                Err(_) => {
                    let _ = writeln!(
                        std::io::stderr(),
                        "docs-audit: cannot read {}",
                        grammar_path.to_string_lossy()
                    );
                    return 2;
                }
            };
            let grammar = match Grammar::parse(&grammar_text) {
                Ok(grammar) => grammar,
                Err(e) => {
                    let _ = writeln!(std::io::stderr(), "docs-audit: {e}");
                    return 2;
                }
            };
            let paths: Vec<PathBuf> = argv[2..].iter().map(PathBuf::from).collect();
            let refs: Vec<&Path> = paths.iter().map(PathBuf::as_path).collect();
            let report = audit::audit_files(&refs, &grammar);
            let _ = std::io::stderr().write_all(&report.stderr);
            report.rc
        }
        _ => {
            let _ = writeln!(
                std::io::stderr(),
                "usage: docs _engine audit <grammar> <file>..."
            );
            2
        }
    }
}

fn refuse(verb: &str, refusal: &Refusal) -> i32 {
    if let Some(line) = wire::refusal_line(&refusal.stderr) {
        let _ = writeln!(
            std::io::stderr(),
            "{verb}: {}",
            String::from_utf8_lossy(&line)
        );
    }
    refusal.rc
}

fn refuse_line(verb: &str, rc: i32, message: &str) -> i32 {
    let _ = writeln!(std::io::stderr(), "{verb}: {message}");
    rc
}
