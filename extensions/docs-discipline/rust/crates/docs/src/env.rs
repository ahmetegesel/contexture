//! The verbs' shared edge: the module's own name, the workspace root, the ctx runtime, the
//! verb's scratch folder, and the refusal lines every verb words the same way.

use std::env;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use docs_core::grammar::Grammar;
use docs_core::scratch::Scratch;
use docs_core::wire::{self, Doorway, Refusal};

/// The installed module's folder: the engine's CTX_MODULE_DIR.
pub fn module_dir() -> Option<PathBuf> {
    let dir = env::var_os("CTX_MODULE_DIR").filter(|v| !v.is_empty())?;
    Some(PathBuf::from(dir))
}

/// The module's folder whether or not the engine named it: the dispatch's folder, else the
/// program's own place, `<module>/bin/docs`, as the shell engine read its script's folder.
pub fn module_path() -> Option<PathBuf> {
    if let Some(dir) = module_dir() {
        return Some(dir);
    }
    let exe = env::current_exe().ok()?;
    let bin = exe.parent()?;
    bin.parent().map(Path::to_path_buf)
}

/// The installed name, the module's folder's, so an install under an alias names itself.
pub fn module_name() -> String {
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

/// The verb's name in every message: `ctx <module> <verb>`.
pub fn verb(name: &str) -> String {
    format!("ctx {} {name}", module_name())
}

/// The workspace root: DOCS_WORKSPACE_ROOT, then CTX_ROOT, then the drawer above the module,
/// then the program's own place three folders up (the shell's fallback).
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

/// The checks every verb makes before it reads: the ctx runtime, the workspace root, and the
/// module's own tag. The verb words each refusal.
pub struct Required {
    /// The verb's name in messages.
    pub verb_name: String,
    /// The ctx runtime.
    pub ctx: PathBuf,
    /// The workspace root, canonical.
    pub root: PathBuf,
    /// The module's folder.
    pub module: PathBuf,
}

impl Required {
    /// Make the verb's scratch folder and open the private data doorway.
    ///
    /// # Errors
    ///
    /// The refusal's exit code, its line already printed.
    pub fn open(self) -> Result<Env, i32> {
        let scratch = match Scratch::create(&self.root) {
            Ok(scratch) => scratch,
            Err(_) => {
                return Err(refuse_line(
                    &self.verb_name,
                    2,
                    "cannot make its scratch folder (ERR_STORAGE_WRITE)",
                ))
            }
        };
        let doorway = Doorway::new(self.ctx.clone(), self.root.clone());
        Ok(Env {
            module: self.module,
            scratch,
            doorway,
        })
    }
}

/// The module manifest's `# data-format:` number, when it declares one.
pub fn module_data_format(module: &Path) -> Option<u64> {
    let text = fs::read_to_string(module.join("module")).ok()?;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("# data-format:") {
            return rest.trim().parse::<u64>().ok();
        }
    }
    None
}

/// The install record's recorded data-format for an installed module, found by scanning the
/// extension install records for the module line.
pub fn install_recorded_format(root: &Path, module_name: &str) -> Option<u64> {
    let state = root.join(".contexture/extensions/.state");
    let entries = fs::read_dir(&state).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("files") {
            continue;
        }
        let Ok(text) = fs::read_to_string(&path) else {
            continue;
        };
        let mut format: Option<u64> = None;
        for line in text.lines() {
            let fields: Vec<&str> = line.split_whitespace().collect();
            if fields.len() == 3 && fields[0] == "data-format" && fields[1] == module_name {
                format = fields[2].parse::<u64>().ok();
            }
        }
        if let Some(format) = format {
            return Some(format);
        }
    }
    None
}

/// Whether migration is owed for the installed module: its install record's data format is
/// behind its manifest's.
pub fn migrate_owed(root: &Path, module: &Path, module_name: &str) -> bool {
    let Some(declared) = module_data_format(module) else {
        return false;
    };
    let Some(recorded) = install_recorded_format(root, module_name) else {
        return false;
    };
    recorded < declared
}

/// The three require checks, in the shell's order.
///
/// # Errors
///
/// The refusal's exit code, its line already printed.
pub fn require(name: &str) -> Result<Required, i32> {
    let verb_name = verb(name);
    let Some(ctx) = find_ctx() else {
        return Err(refuse_line(
            &verb_name,
            2,
            "no ctx runtime serves the module (need: ctx on the PATH) (ERR_DRIVER_NOT_FOUND)",
        ));
    };
    let Some(raw) = root() else {
        return Err(refuse_line(
            &verb_name,
            2,
            "the workspace root is not a folder (ERR_INVALID_ARGUMENT)",
        ));
    };
    let Ok(root) = fs::canonicalize(&raw) else {
        return Err(refuse_line(
            &verb_name,
            2,
            "the workspace root is not a folder (ERR_INVALID_ARGUMENT)",
        ));
    };
    if !root.is_dir() {
        return Err(refuse_line(
            &verb_name,
            2,
            "the workspace root is not a folder (ERR_INVALID_ARGUMENT)",
        ));
    }
    let (Some(module), Some(_tag)) = (
        module_dir(),
        env::var_os("CTX_MODULE").filter(|v| !v.is_empty()),
    ) else {
        return Err(refuse_line(
            &verb_name,
            2,
            "ctx did not start this program for a module (need: CTX_MODULE and CTX_MODULE_DIR) (ERR_INVALID_ARGUMENT)",
        ));
    };
    let module_name = module
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "docs".to_string());
    if migrate_owed(&root, &module, &module_name) {
        return Err(refuse_line(
            &verb_name,
            1,
            "the docs corpus is not migrated yet; run ctx migrate to convert it (ERR_INVALID_TRANSITION)",
        ));
    }
    Ok(Required {
        verb_name,
        ctx,
        root,
        module,
    })
}

/// The verb's scratch folder and doorway.
pub struct Env {
    /// The module's folder.
    pub module: PathBuf,
    /// The verb's scratch folder, removed when dropped.
    pub scratch: Scratch,
    /// The private data doorway.
    pub doorway: Doorway,
}

/// The corpus grammar asset, as the shell's `docs_template` read it: checked before a read the
/// engine needs it for, and read after the corpus selection where the shell read it after.
///
/// # Errors
///
/// The refusal's exit code, its line already printed.
pub fn grammar(verb_name: &str, module: &Path) -> Result<Grammar, i32> {
    let path = module.join("scripts").join("doc.grammar");
    let Ok(text) = fs::read_to_string(&path) else {
        return Err(refuse_line(
            verb_name,
            2,
            "the corpus grammar asset scripts/doc.grammar is missing; reinstall the docs module (ERR_DRIVER_NOT_FOUND)",
        ));
    };
    match Grammar::parse(&text) {
        Ok(grammar) => Ok(grammar),
        Err(e) => Err(refuse_line(
            verb_name,
            2,
            &format!("the grammar asset cannot be read: {e} (ERR_DRIVER_NOT_FOUND)"),
        )),
    }
}

/// A refusal as the verb prints it, the doorway's prefix stripped.
pub fn refuse(verb_name: &str, refusal: &Refusal) -> i32 {
    if let Some(line) = wire::refusal_line(&refusal.stderr) {
        let _ = writeln!(
            std::io::stderr(),
            "{verb_name}: {}",
            String::from_utf8_lossy(&line)
        );
    }
    refusal.rc
}

/// One refusal line, the verb's own.
pub fn refuse_line(verb_name: &str, rc: i32, message: &str) -> i32 {
    let _ = writeln!(std::io::stderr(), "{verb_name}: {message}");
    rc
}

pub fn load_error(verb_name: &str, error: &docs_core::corpus::LoadError) -> i32 {
    use docs_core::corpus::LoadError;
    match error {
        LoadError::Refusal(refusal) => refuse(verb_name, refusal),
        LoadError::Read => refuse_line(
            verb_name,
            2,
            "cannot read the corpus answer (ERR_STORAGE_READ)",
        ),
        LoadError::Stage => {
            refuse_line(verb_name, 2, "cannot stage the corpus (ERR_STORAGE_WRITE)")
        }
    }
}

/// The verb's answer on standard output, a refused write passed over.
pub fn out(bytes: &[u8]) {
    let mut stdout = std::io::stdout().lock();
    let _ = stdout.write_all(bytes);
    let _ = stdout.flush();
}
