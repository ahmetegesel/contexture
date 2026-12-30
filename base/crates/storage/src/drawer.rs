//! The drawer lookup: one answer for the record, the configuration, the modules, the storage
//! freeze, the driver, and every child. A drawer is a folder named `.contexture` holding the
//! workspace configuration file, found by walking up from the process's logical working folder
//! (the shell's `pwd`) and testing each ancestor, the filesystem root included as the last one;
//! a folder named by `CTX_CEILING_DIRECTORIES` is itself tested and the walk stops there. An
//! inherited `CTX_ROOT` is never read for the lookup, and a `CTX_DIR` that names another drawer
//! refuses rather than answers.
//!
//! The format gate reads the drawer's shape: a `.contexture/ctx` or `.contexture/ctx.exe`
//! entry marks format 0 whatever `record.format` says, an absent `record.format` reads current
//! (format 2, the one-wave record format this binary reads), an explicit 1 reads format 1, and a
//! number above 2 is newer than this binary. The engine serves format 0 to `ctx migrate` alone;
//! the storage tools read the same drawer and answer format 0.

use crate::conf;
use crate::sys::{dirname, enter, env_bytes, is_file, is_root, os_bytes, q, same_dir, shell_pwd};

/// The entry names a drawer may carry: the in-drawer shell era runtime and its Windows copy.
const ENTRIES: [&[u8]; 2] = [b"/ctx", b"/ctx.exe"];

/// The drawer a lookup found and the record format it reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// the drawer folder, `<workspace>/.contexture`
    pub dir: Vec<u8>,
    /// `record.format`, with an engine entry reading 0 and an absent value reading the current 2
    pub format: u64,
}

/// Why a lookup found no usable drawer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LookupError {
    /// no ancestor below the ceiling holds a configuration file
    NoDrawer {
        /// the logical working folder the walk started from
        cwd: Vec<u8>,
        /// the ceilings in force, empty when the variable is unset
        ceilings: Vec<Vec<u8>>,
    },
    /// `CTX_DIR` names a folder other than the walked drawer
    CtxDirMismatch {
        /// the logical working folder the walk started from
        cwd: Vec<u8>,
        /// the drawer the walk found
        walked: Vec<u8>,
        /// the drawer `CTX_DIR` named
        ctx_dir: Vec<u8>,
    },
    /// `CTX_DIR` names a path shape the one spelling refuses
    BadPath {
        /// the value as the environment holds it
        path: Vec<u8>,
        /// the shape it carries
        why: crate::sys::BadPath,
    },
    /// the configuration file cannot be read as text
    Unreadable {
        /// the configuration file's path
        config: Vec<u8>,
    },
    /// `record.format` holds a value that is not a non negative integer
    BadFormat {
        /// the configuration file's path
        config: Vec<u8>,
        /// the value as the file holds it
        value: Vec<u8>,
    },
    /// `record.format` is newer than this binary reads
    Newer {
        /// the number the file holds
        format: u64,
        /// the ctx version that stamped it, when the drawer records one
        written_by: Option<Vec<u8>>,
        /// the highest record format the reading ctx knows
        reads: u64,
    },
}

impl LookupError {
    /// The exit code the refusal ends a call with: 2 for a configuration read, else 1.
    pub fn rc(&self) -> i32 {
        match self {
            LookupError::Unreadable { .. } => 2,
            _ => 1,
        }
    }

    /// The contract code the refusal names.
    pub fn code(&self) -> &'static str {
        match self {
            LookupError::NoDrawer { .. } => "ERR_ENTITY_NOT_FOUND",
            LookupError::CtxDirMismatch { .. }
            | LookupError::BadPath { .. }
            | LookupError::BadFormat { .. } => "ERR_INVALID_ARGUMENT",
            LookupError::Unreadable { .. } => "ERR_STORAGE_READ",
            LookupError::Newer { .. } => "ERR_INVALID_TRANSITION",
        }
    }

    /// The refusal's message, without its label, code, or newline.
    pub fn message(&self) -> Vec<u8> {
        match self {
            LookupError::NoDrawer { cwd, ceilings } => {
                let mut o = q(&[b"no drawer found from ", cwd, b" "]);
                if ceilings.is_empty() {
                    o.extend_from_slice(
                        b"to the filesystem root (CTX_CEILING_DIRECTORIES is unset)",
                    );
                } else {
                    o.extend_from_slice(b"up to ");
                    for (i, c) in ceilings.iter().enumerate() {
                        if i > 0 {
                            o.push(b':');
                        }
                        o.extend_from_slice(c);
                    }
                }
                o.extend_from_slice(b"; run ctx init to set up a workspace");
                o
            }
            LookupError::CtxDirMismatch {
                cwd,
                walked,
                ctx_dir,
            } => q(&[
                b"CTX_DIR names ",
                ctx_dir,
                b" but the drawer found from ",
                cwd,
                b" is ",
                walked,
                b"; unset CTX_DIR or point it at the walked drawer",
            ]),
            LookupError::BadPath { path, why } => q(&[b"CTX_DIR: ", &why.refusal(path)]),
            LookupError::Unreadable { config } => q(&[
                b"cannot read the workspace configuration at ",
                config,
                b"; fix its permissions or contents",
            ]),
            LookupError::BadFormat { config, value } => q(&[
                b"the workspace configuration at ",
                config,
                b" holds a malformed record.format '",
                value,
                b"'; set it to 1 or run ctx init in a fresh workspace",
            ]),
            LookupError::Newer {
                format,
                written_by,
                reads,
            } => {
                let n = format.to_string();
                let r = reads.to_string();
                match written_by {
                    Some(ctx) => q(&[
                        b"this drawer's record.format is ",
                        n.as_bytes(),
                        b", written by ctx ",
                        ctx,
                        b", newer than this ctx reads (",
                        r.as_bytes(),
                        b"); update ctx to a version that reads it",
                    ]),
                    None => q(&[
                        b"this drawer's record.format is ",
                        n.as_bytes(),
                        b", newer than this ctx reads (",
                        r.as_bytes(),
                        b"); update ctx to a version that reads it",
                    ]),
                }
            }
        }
    }

    /// The refusal line without its `ctx: ` label or its newline: the message and its code.
    pub fn line(&self) -> Vec<u8> {
        q(&[&self.message(), b" (", self.code().as_bytes(), b")"])
    }
}

impl std::fmt::Display for LookupError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&String::from_utf8_lossy(&self.line()))
    }
}

impl std::error::Error for LookupError {}

/// `CTX_CEILING_DIRECTORIES`, split on `:`, each folder entered when it can be; a ceiling is
/// inclusive. A Windows drive prefix keeps its own colon: `C:/a` is one folder, while
/// `C:/a:D:/b` is two.
pub fn ceilings() -> Vec<Vec<u8>> {
    let raw = env_bytes("CTX_CEILING_DIRECTORIES");
    split_ceilings(&raw)
        .into_iter()
        .filter(|p| !p.is_empty())
        .map(|p| enter(&p).unwrap_or_else(|| p.to_vec()))
        .collect()
}

/// The ceiling list's folders: `:` separates them, except a colon after a lone drive letter and
/// before a separator, which belongs to the drive.
fn split_ceilings(raw: &[u8]) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i < raw.len() {
        if raw[i] == b':' && !drive_colon(raw, start, i) {
            out.push(raw[start..i].to_vec());
            start = i + 1;
        }
        i += 1;
    }
    out.push(raw[start..].to_vec());
    out
}

#[cfg(windows)]
fn drive_colon(raw: &[u8], start: usize, at: usize) -> bool {
    at == start + 1 && raw[start].is_ascii_alphabetic() && raw.get(at + 1) == Some(&b'/')
}

#[cfg(not(windows))]
fn drive_colon(_raw: &[u8], _start: usize, _at: usize) -> bool {
    false
}

/// The drawer's engine entry: `.contexture/ctx` or `.contexture/ctx.exe`, when present.
pub fn runtime_entry(dir: &[u8]) -> Option<Vec<u8>> {
    ENTRIES
        .iter()
        .map(|name| q(&[dir, name]))
        .find(|p| is_file(p))
}

/// The walk from `start`, testing each ancestor and stopping after a ceiling or at the root:
/// the nearest ancestor holding `.contexture/config`, never a `.contexture` without it.
pub fn locate(start: &[u8]) -> Option<Vec<u8>> {
    let base = start_dir(start);
    let dir = walk(&base, &ceilings())?;
    Some(dir)
}

/// The nearest workspace root holding a drawer above `target`, never `target` itself, through the
/// shared ceiling walk: a target that is itself a ceiling has no enclosing drawer, and the walk
/// above it stops at a ceiling or at the root.
pub fn enclosing_root(target: &[u8]) -> Option<Vec<u8>> {
    let base = start_dir(target);
    let ceilings = ceilings();
    if ceilings.iter().any(|c| is_ceiling(c, &base)) {
        return None;
    }
    let parent = dirname(&base);
    if parent == base || parent.is_empty() {
        return None;
    }
    let dir = walk(&parent, &ceilings)?;
    Some(workspace_root(&dir))
}

/// The shared draw answer without the format gate: the walked drawer, with a `CTX_DIR` that
/// names another drawer refused.
///
/// # Errors
///
/// [`LookupError::NoDrawer`] when the walk finds none, and [`LookupError::CtxDirMismatch`] when
/// `CTX_DIR` is set to a folder other than the walked drawer; the error carries the cwd, the
/// ceilings, and both drawings for its line.
pub fn find(start: &[u8]) -> Result<Vec<u8>, LookupError> {
    let cwd = start_dir(start);
    let ceilings = ceilings();
    let Some(dir) = walk(&cwd, &ceilings) else {
        return Err(LookupError::NoDrawer { cwd, ceilings });
    };
    let raw = env_bytes("CTX_DIR");
    if !raw.is_empty() {
        #[cfg(windows)]
        if let Some(why) = crate::sys::bad_path(&raw) {
            return Err(LookupError::BadPath { path: raw, why });
        }
        let named = enter(&raw).unwrap_or(raw);
        // the spellings may differ (a link, the drive case, a short name) while naming one folder,
        // so the comparison reads the identity, not the bytes
        if !same_dir(&named, &dir) {
            return Err(LookupError::CtxDirMismatch {
                cwd,
                walked: dir,
                ctx_dir: named,
            });
        }
    }
    Ok(dir)
}

/// The highest record format this ctx reads.
const READS_FORMAT: u64 = 2;

/// The drawer and its record format, refusing a format newer than this binary reads.
///
/// # Errors
///
/// [`LookupError`] from [`find`] and [`format()`].
pub fn lookup(start: &[u8]) -> Result<Found, LookupError> {
    lookup_reads(start, READS_FORMAT)
}

/// The drawer lookup with the highest format a caller reads made explicit, so a direct test can
/// pin what an older ctx reads on a newer drawer.
fn lookup_reads(start: &[u8], reads: u64) -> Result<Found, LookupError> {
    let dir = find(start)?;
    let format = format(&dir)?;
    if format > reads {
        let written_by = conf::get_file(&q(&[&dir, b"/config"]), b"record.written-by")
            .ok()
            .flatten()
            .filter(|v| !v.is_empty());
        return Err(LookupError::Newer {
            format,
            written_by,
            reads,
        });
    }
    Ok(Found { dir, format })
}

/// The drawer's record format: an engine entry reads 0, an absent `record.format` reads the
/// current format 2, and a stored number reads itself.
///
/// # Errors
///
/// [`LookupError::Unreadable`] when the configuration file cannot be read as text and
/// [`LookupError::BadFormat`] when `record.format` is no non negative integer.
pub fn format(dir: &[u8]) -> Result<u64, LookupError> {
    if runtime_entry(dir).is_some() {
        return Ok(0);
    }
    let config = q(&[dir, b"/config"]);
    match conf::get_file(&config, b"record.format") {
        Ok(None) => Ok(READS_FORMAT),
        Ok(Some(value)) => {
            let Ok(text) = std::str::from_utf8(&value) else {
                return Err(LookupError::BadFormat { config, value });
            };
            match text.trim().parse::<u64>() {
                Ok(n) => Ok(n),
                Err(_) => Err(LookupError::BadFormat { config, value }),
            }
        }
        Err(_) => Err(LookupError::Unreadable { config }),
    }
}

/// The program a drawer's child starts: its engine entry when present, else the running binary.
pub fn engine_bin(dir: &[u8]) -> Vec<u8> {
    if let Some(entry) = runtime_entry(dir) {
        return entry;
    }
    std::env::current_exe()
        .map(|p| os_bytes(p.as_os_str()))
        .unwrap_or_else(|_| b"ctx".to_vec())
}

/// The workspace root a drawer folder belongs to: the parent of `.contexture`, with the root
/// and a Windows drive root spelled as a logical cd reads them.
pub fn workspace_root(dir: &[u8]) -> Vec<u8> {
    if let Some(r) = dir.strip_suffix(b"/.contexture") {
        if r.is_empty() {
            return b"/".to_vec();
        }
        if r.len() == 2 && r[1] == b':' {
            return q(&[r, b"/"]);
        }
        if is_root(r) && r.last() != Some(&b'/') {
            return q(&[r, b"/"]);
        }
        return r.to_vec();
    }
    enter(&q(&[dir, b"/.."])).unwrap_or_else(|| {
        let r = env_bytes("CTX_ROOT");
        if r.is_empty() {
            shell_pwd()
        } else {
            r
        }
    })
}

fn start_dir(start: &[u8]) -> Vec<u8> {
    let base = if start.is_empty() {
        shell_pwd()
    } else {
        start.to_vec()
    };
    enter(&base).unwrap_or(base)
}

/// Whether the walk's current ancestor is a ceiling: the same bytes on unix; on Windows one
/// folder under another spelling (the short name, the drive case, the separators, a trailing
/// separator).
#[cfg(unix)]
fn is_ceiling(c: &[u8], cur: &[u8]) -> bool {
    c == cur
}

#[cfg(not(unix))]
fn is_ceiling(c: &[u8], cur: &[u8]) -> bool {
    same_dir(c, cur)
}

/// One name under a folder with a single separator: a folder already ending in `/` (a drive
/// root `X:/`, `/`, or a UNC share root) takes the name directly, so the drawer at a drive root
/// reads `X:/.contexture` and never `X://.contexture`; every other folder gains the separator.
pub fn under(dir: &[u8], name: &[u8]) -> Vec<u8> {
    if dir.ends_with(b"/") {
        q(&[dir, name])
    } else {
        q(&[dir, b"/", name])
    }
}

fn walk(start: &[u8], ceilings: &[Vec<u8>]) -> Option<Vec<u8>> {
    let mut cur = start.to_vec();
    loop {
        let dir = under(&cur, b".contexture");
        if is_file(&q(&[&dir, b"/config"])) {
            return Some(dir);
        }
        if ceilings.iter().any(|c| is_ceiling(c, &cur)) || is_root(&cur) {
            return None;
        }
        let up = dirname(&cur);
        if up == cur || up.is_empty() {
            return None;
        }
        cur = up;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sys::path_of;
    use std::sync::{Mutex, MutexGuard};

    static ENV: Mutex<()> = Mutex::new(());
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

    struct Env {
        _lock: MutexGuard<'static, ()>,
    }

    impl Env {
        fn take() -> Env {
            let lock = ENV.lock().unwrap_or_else(|e| e.into_inner());
            for key in ["CTX_DIR", "CTX_ROOT", "CTX_CEILING_DIRECTORIES"] {
                std::env::remove_var(key);
            }
            Env { _lock: lock }
        }
    }

    impl Drop for Env {
        fn drop(&mut self) {
            for key in ["CTX_DIR", "CTX_ROOT", "CTX_CEILING_DIRECTORIES"] {
                std::env::remove_var(key);
            }
        }
    }

    struct Scratch(Vec<u8>);

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(path_of(&self.0));
        }
    }

    fn scratch(label: &str) -> Scratch {
        let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let root =
            std::env::temp_dir().join(format!("ctx-drawer-{}-{label}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("the test scratch is creatable");
        Scratch(os_bytes(root.as_os_str()))
    }

    fn make(root: &[u8], rel: &[u8]) -> Vec<u8> {
        let dir = if rel.is_empty() {
            root.to_vec()
        } else if rel.first() == Some(&b'/') {
            q(&[root, rel])
        } else {
            q(&[root, b"/", rel])
        };
        std::fs::create_dir_all(path_of(&dir)).expect("the test folder is creatable");
        dir
    }

    fn drawer(root: &[u8], rel: &[u8], format: Option<&[u8]>) -> Vec<u8> {
        let base = make(root, rel);
        let dir = q(&[&base, b"/.contexture"]);
        std::fs::create_dir_all(path_of(&dir)).expect("the drawer is creatable");
        if let Some(body) = format {
            std::fs::write(path_of(&q(&[&dir, b"/config"])), body)
                .expect("the configuration is writable");
        }
        dir
    }

    fn sub(root: &[u8], rel: &[u8]) -> Vec<u8> {
        make(root, rel)
    }

    fn text(bytes: &[u8]) -> String {
        String::from_utf8_lossy(bytes).into_owned()
    }

    #[test]
    fn a_ceiling_list_keeps_a_drive_prefix_whole() {
        assert_eq!(
            split_ceilings(b"/a:/b"),
            vec![b"/a".to_vec(), b"/b".to_vec()]
        );
        assert_eq!(split_ceilings(b"/a"), vec![b"/a".to_vec()]);
        assert_eq!(
            split_ceilings(b"a::b"),
            vec![b"a".to_vec(), Vec::new(), b"b".to_vec()]
        );
        #[cfg(windows)]
        {
            assert_eq!(split_ceilings(b"C:/a"), vec![b"C:/a".to_vec()]);
            assert_eq!(
                split_ceilings(b"C:/a:D:/b"),
                vec![b"C:/a".to_vec(), b"D:/b".to_vec()]
            );
        }
    }

    #[test]
    fn a_drive_root_join_keeps_one_separator() {
        assert_eq!(under(b"X:/", b".contexture"), b"X:/.contexture".to_vec());
        assert_eq!(under(b"/", b".contexture"), b"/.contexture".to_vec());
        assert_eq!(
            under(b"//server/share/", b".contexture"),
            b"//server/share/.contexture".to_vec()
        );
        assert_eq!(
            under(b"X:/ws", b".contexture"),
            b"X:/ws/.contexture".to_vec()
        );
        assert_eq!(under(b"/a/b", b"config"), b"/a/b/config".to_vec());
    }

    // the nearest and ceiling walk is asserted through the shipped lookup by
    // tests/engine/lookup-native; this crate keeps the drive-prefix and separator edges below.

    #[test]
    fn a_dot_contexture_without_the_configuration_is_no_drawer() {
        let _env = Env::take();
        let s = scratch("config");
        let dir = drawer(&s.0, b"", Some(b"record.format: 1\n"));
        let deep = sub(&s.0, b"a/b");
        let _ = make(&deep, b"/.contexture");
        assert_eq!(locate(&deep), Some(dir));
    }

    #[test]
    fn an_inherited_ctx_root_is_ignored() {
        let _env = Env::take();
        let s = scratch("root");
        let walked = drawer(&s.0, b"one", Some(b"record.format: 1\n"));
        let other = drawer(&s.0, b"two", Some(b"record.format: 1\n"));
        let deep = sub(&q(&[&s.0, b"/one"]), b"deep");
        std::env::set_var("CTX_ROOT", path_of(&q(&[&s.0, b"/two"])));
        assert_eq!(find(&deep), Ok(walked));
        assert_ne!(find(&deep), Ok(other));
    }

    #[test]
    fn ctx_dir_must_equal_the_walked_drawer() {
        let _env = Env::take();
        let s = scratch("ctxdir");
        let walked = drawer(&s.0, b"one", Some(b"record.format: 1\n"));
        let other = drawer(&s.0, b"two", Some(b"record.format: 1\n"));
        let deep = sub(&q(&[&s.0, b"/one"]), b"deep");
        std::env::set_var("CTX_DIR", path_of(&walked));
        assert_eq!(find(&deep), Ok(walked.clone()));

        std::env::set_var("CTX_DIR", path_of(&other));
        let err = find(&deep).expect_err("a mismatched CTX_DIR refuses");
        let line = text(&err.line());
        assert!(line.contains(&text(&walked)));
        assert!(line.contains(&text(&other)));
        assert!(line.contains("CTX_DIR"));
    }

    #[cfg(unix)]
    #[test]
    fn ctx_dir_through_a_link_names_the_one_walked_drawer() {
        let _env = Env::take();
        let s = scratch("ctxdir-link");
        let walked = drawer(&s.0, b"one", Some(b"record.format: 1\n"));
        let alias = q(&[&s.0, b"/alias"]);
        std::os::unix::fs::symlink(path_of(&walked), path_of(&alias))
            .expect("the alias link is writable");
        let deep = sub(&q(&[&s.0, b"/one"]), b"deep");
        std::env::set_var("CTX_DIR", path_of(&alias));
        assert_eq!(find(&deep), Ok(walked));
    }

    #[test]
    fn a_refused_ctx_dir_names_the_absolute_form() {
        let err = LookupError::BadPath {
            path: b"C:work".to_vec(),
            why: crate::sys::BadPath::DriveRelative,
        };
        let line = text(&err.line());
        assert!(line.contains("CTX_DIR"), "{line}");
        assert!(line.contains("C:/work"), "{line}");
        assert!(line.contains("ERR_INVALID_ARGUMENT"), "{line}");
        assert_eq!(err.rc(), 1);
    }

    #[test]
    fn the_format_reads_the_entry_then_the_number() {
        let _env = Env::take();
        let s = scratch("format");
        let dir = drawer(&s.0, b"", Some(b"record.format: 1\n"));
        assert_eq!(format(&dir), Ok(1));
        std::fs::write(path_of(&q(&[&dir, b"/config"])), b"record.format: 0\n")
            .expect("the configuration is writable");
        assert_eq!(format(&dir), Ok(0));
        std::fs::write(path_of(&q(&[&dir, b"/config"])), b"record.format: 2\n")
            .expect("the configuration is writable");
        assert_eq!(format(&dir), Ok(2));
        let engine = q(&[&dir, b"/ctx"]);
        std::fs::write(path_of(&engine), b"shell era\n").expect("the entry is writable");
        assert_eq!(format(&dir), Ok(0));
        std::fs::remove_file(path_of(&engine)).expect("the entry is removable");
        std::fs::write(path_of(&q(&[&dir, b"/config"])), b"record.format: 1\n")
            .expect("the configuration is writable");
        assert_eq!(find(&s.0), Ok(dir));
    }

    #[test]
    fn the_runtime_anchor_is_not_the_engine_entry() {
        let _env = Env::take();
        let s = scratch("anchor");
        let dir = drawer(&s.0, b"", Some(b"record.format: 1\n"));
        let bin = q(&[&s.0, b"/bin"]);
        std::fs::write(path_of(&bin), b"binary\n").expect("the planted binary is writable");
        let anchor = q(&[&dir, b"/runtime"]);
        #[cfg(unix)]
        std::os::unix::fs::symlink(path_of(&bin), path_of(&anchor))
            .expect("the anchor link is writable");
        #[cfg(not(unix))]
        std::fs::write(path_of(&anchor), b"a copied binary\n").expect("the anchor is writable");
        assert_eq!(format(&dir), Ok(1));
        assert_eq!(runtime_entry(&dir), None);
        let running = std::env::current_exe()
            .map(|p| os_bytes(p.as_os_str()))
            .unwrap_or_default();
        assert_eq!(engine_bin(&dir), running);
        let entry = q(&[&dir, b"/ctx"]);
        #[cfg(unix)]
        std::os::unix::fs::symlink(path_of(&bin), path_of(&entry))
            .expect("the engine entry link is writable");
        #[cfg(not(unix))]
        std::fs::write(path_of(&entry), b"engine\n").expect("the engine entry is writable");
        assert_eq!(format(&dir), Ok(0));
        assert_eq!(runtime_entry(&dir), Some(entry.clone()));
        assert_eq!(engine_bin(&dir), entry);
    }

    #[test]
    fn an_absent_format_reads_current_and_a_newer_one_refuses() {
        let _env = Env::take();
        let s = scratch("newer");
        let dir = drawer(&s.0, b"", Some(b""));
        assert_eq!(format(&dir), Ok(2));
        assert_eq!(
            lookup(&s.0),
            Ok(Found {
                dir: dir.clone(),
                format: 2
            })
        );
        std::fs::write(path_of(&q(&[&dir, b"/config"])), b"record.format: 1\n")
            .expect("the configuration is writable");
        assert_eq!(format(&dir), Ok(1));
        std::fs::write(path_of(&q(&[&dir, b"/config"])), b"record.format: 2\n")
            .expect("the configuration is writable");
        assert_eq!(
            lookup(&s.0),
            Ok(Found {
                dir: dir.clone(),
                format: 2
            })
        );
        std::fs::write(path_of(&q(&[&dir, b"/config"])), b"record.format: 3\n")
            .expect("the configuration is writable");
        assert_eq!(
            lookup(&s.0),
            Err(LookupError::Newer {
                format: 3,
                written_by: None,
                reads: 2,
            })
        );
        let line = text(&lookup(&s.0).expect_err("format 3 is newer").line());
        assert_eq!(
            format!("ctx: {line}\n"),
            "ctx: this drawer's record.format is 3, newer than this ctx reads (2); update ctx to a version that reads it (ERR_INVALID_TRANSITION)\n"
        );
    }

    #[test]
    fn an_older_ctx_reading_one_meets_format_two_with_the_pinned_line() {
        let _env = Env::take();
        let s = scratch("legacy-one");
        let dir = drawer(
            &s.0,
            b"",
            Some(b"record.format: 2\nrecord.written-by: 0.96.0\n"),
        );
        let err = lookup_reads(&s.0, 1).expect_err("an older reader refuses format 2");
        assert_eq!(
            err,
            LookupError::Newer {
                format: 2,
                written_by: Some(b"0.96.0".to_vec()),
                reads: 1,
            }
        );
        assert_eq!(
            format!("ctx: {}\n", text(&err.line())),
            "ctx: this drawer's record.format is 2, written by ctx 0.96.0, newer than this ctx reads (1); update ctx to a version that reads it (ERR_INVALID_TRANSITION)\n"
        );
        assert_eq!(lookup(&s.0), Ok(Found { dir, format: 2 }));
    }

    #[test]
    fn a_malformed_or_unreadable_configuration_is_named() {
        let _env = Env::take();
        let s = scratch("bad");
        let dir = drawer(&s.0, b"", Some(b"record.format: two\n"));
        assert_eq!(
            format(&dir),
            Err(LookupError::BadFormat {
                config: q(&[&dir, b"/config"]),
                value: b"two".to_vec(),
            })
        );
        std::fs::write(path_of(&q(&[&dir, b"/config"])), b"record.format: 1\0\n")
            .expect("the configuration is writable");
        assert_eq!(
            format(&dir),
            Err(LookupError::Unreadable {
                config: q(&[&dir, b"/config"]),
            })
        );
    }

    #[test]
    fn the_engine_entry_or_the_running_binary_is_the_child() {
        let _env = Env::take();
        let s = scratch("bin");
        let dir = drawer(&s.0, b"", Some(b"record.format: 1\n"));
        let running = std::env::current_exe()
            .map(|p| os_bytes(p.as_os_str()))
            .unwrap_or_default();
        assert_eq!(engine_bin(&dir), running);
        let entry = q(&[&dir, b"/ctx"]);
        std::fs::write(path_of(&entry), b"entry\n").expect("the entry is writable");
        assert_eq!(engine_bin(&dir), entry);
    }

    #[test]
    fn no_drawer_names_the_cwd_the_ceiling_and_init() {
        let _env = Env::take();
        let s = scratch("none");
        let deep = sub(&s.0, b"a/b");
        std::env::set_var("CTX_CEILING_DIRECTORIES", path_of(&q(&[&s.0, b"/a"])));
        let err = find(&deep).expect_err("no drawer is found");
        let line = text(&err.line());
        assert!(line.contains(&text(&deep)));
        assert!(line.contains(&text(&q(&[&s.0, b"/a"]))));
        assert!(line.contains("ctx init"));
        assert!(line.contains("ERR_ENTITY_NOT_FOUND"));
    }

    #[test]
    fn a_target_that_is_itself_a_ceiling_has_no_enclosing_drawer() {
        let _env = Env::take();
        let s = scratch("enclosing-ceiling");
        drawer(&s.0, b"", Some(b"record.format: 2\n"));
        let target = sub(&s.0, b"parent/child");
        std::env::set_var("CTX_CEILING_DIRECTORIES", path_of(&target));
        assert_eq!(
            enclosing_root(&target),
            None,
            "a ceiling on the target itself stops the enclosing walk above it"
        );
    }

    #[test]
    fn a_target_below_a_drawer_and_not_itself_a_ceiling_keeps_the_enclosing_root() {
        let _env = Env::take();
        let s = scratch("enclosing-below");
        drawer(&s.0, b"", Some(b"record.format: 2\n"));
        let target = sub(&s.0, b"a/b");
        assert_eq!(
            enclosing_root(&target),
            Some(s.0.clone()),
            "a target below a drawer refuses naming that drawer"
        );
        std::env::set_var("CTX_CEILING_DIRECTORIES", path_of(&q(&[&s.0, b"/a"])));
        assert_eq!(
            enclosing_root(&target),
            None,
            "a ceiling on the target's parent stops the walk there"
        );
    }

    #[test]
    fn an_initialized_target_that_is_itself_a_ceiling_keeps_its_own_answer() {
        let _env = Env::take();
        let s = scratch("enclosing-initialized");
        drawer(&s.0, b"", Some(b"record.format: 2\n"));
        let target = sub(&s.0, b"parent/child");
        drawer(&target, b"", Some(b"record.format: 2\n"));
        std::env::set_var("CTX_CEILING_DIRECTORIES", path_of(&target));
        assert_eq!(
            enclosing_root(&target),
            None,
            "an initialized target that is its own ceiling never reaches the outer drawer"
        );
    }
}
