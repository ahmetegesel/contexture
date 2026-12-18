//! The command line tests' one harness: a minimal drawer under the cargo target's temp folder,
//! the workspace's built ctx binary answering the storage resolver and silent hook children, and
//! the engine called in process with fixed inputs and a capture sink, so a moved case reads the
//! verb's two texts and its exit code without a started program or a shell.

#![cfg(test)]
#![allow(
    dead_code,
    reason = "the shared harness serves the command line tests, each using its own subset"
)]

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard, Once};

use ctx_engine::inputs::{Config, ConfigText, Inputs};
use ctx_engine::listing::Drawer;
use ctx_engine::stream::Output;
use ctx_storage::sys::{os_bytes, q};

static ONCE: Once = Once::new();
static NEXT: AtomicUsize = AtomicUsize::new(0);
static SERIAL: Mutex<()> = Mutex::new(());

fn workspace() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

fn unit_data() -> PathBuf {
    workspace().join("base/.contexture/modules/unit/data")
}

/// The built ctx binary, whose `driver-resolver` entry answers the storage gates and whose
/// `_hooks` entry answers the task-landing point silently. Only the workspace's own build is
/// accepted: the sibling of the test profile (`cargo test --workspace` builds it),
/// `target/release`, or the explicit `CTX_ENGINE_CTX`. A ctx found on the PATH is refused, since
/// an installed binary from another tree would answer for a storage change this harness must
/// prove; a run of the engine crate alone names the build instead.
fn ctx_binary() -> PathBuf {
    if let Some(p) = std::env::var_os("CTX_ENGINE_CTX") {
        let p = PathBuf::from(p);
        panic_unless_binary(&p, "CTX_ENGINE_CTX names no ctx binary");
        return p;
    }
    let exe = std::env::current_exe().expect("the test executable's path");
    let profile = exe
        .parent()
        .and_then(Path::parent)
        .expect("the test executable's profile folder");
    let name = if cfg!(windows) { "ctx.exe" } else { "ctx" };
    let mut tried = Vec::new();
    for candidate in [
        profile.join(name),
        profile
            .parent()
            .map(|target| target.join("release").join(name))
            .unwrap_or_default(),
    ] {
        if candidate.is_file() {
            return candidate;
        }
        tried.push(candidate);
    }
    panic!(
        "the workspace's ctx binary is absent beside the test profile ({}), and CTX_ENGINE_CTX \
         is unset: build it with `cargo build -p ctx` or `cargo test --workspace`, or name the \
         built binary in CTX_ENGINE_CTX; a ctx on the PATH is never accepted, since it is not \
         the tree under test",
        tried
            .iter()
            .map(|p| p.display().to_string())
            .collect::<Vec<_>>()
            .join(", ")
    );
}

/// A named or defaulted candidate must be a file; the panic names the source, never a fallback.
fn panic_unless_binary(p: &Path, why: &str) {
    if !p.is_file() {
        panic!("{why}: {}", p.display());
    }
}

/// One entry named `driver-resolver`, so the engine store's resolver call reaches the same
/// binary with the entry name its dispatch reads.
fn resolver() -> PathBuf {
    static PATH: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    PATH.get_or_init(|| {
        let src = ctx_binary();
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("command-line-resolver-{}", std::process::id()));
        fs::create_dir_all(&dir).expect("the resolver folder");
        let name = if cfg!(windows) {
            "driver-resolver.exe"
        } else {
            "driver-resolver"
        };
        let dest = dir.join(name);
        // The mode set below covers both the hard link and the copy, so the fresh check is
        // evaluated once and both steps key off it (the Windows target drops the mode block,
        // so a nested form would read as a collapsible_if there).
        let fresh = !dest.is_file();
        if fresh && fs::hard_link(&src, &dest).is_err() {
            fs::copy(&src, &dest).expect("the resolver copy");
        }
        #[cfg(unix)]
        if fresh {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&dest, fs::Permissions::from_mode(0o755))
                .expect("the resolver mode");
        }
        dest
    })
    .clone()
}

/// The process-wide resolver seam: one value, set before any engine call. The roots a case
/// makes stay per case, so the shared value carries no case state.
pub fn wire() {
    ONCE.call_once(|| {
        std::env::set_var("CTX_STORE_RESOLVER", resolver());
    });
}

/// The record format the minimal drawer writes. The storage gate reads an absent or 1
/// `record.format` as the current format and refuses anything higher, so 1 is the only shape
/// this binary serves.
const RECORD_FORMAT: u64 = 1;

/// The tests share one process folder and one storage resolver seam, and the engine's module
/// dispatch enters the workspace root, so a case holds the serial guard from start to finish.
pub fn serial() -> MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(|e| e.into_inner())
}

/// One case's fresh minimal drawer, its fixed inputs, and the direct call helpers.
pub struct Case {
    pub root: PathBuf,
    pub root_bytes: Vec<u8>,
    pub drawer: Drawer,
}

/// A fresh minimal drawer: the unit module's folder and store declaration, the record root, the
/// scratch folder, the current record format, the built binary placed as the drawer's ctx entry,
/// and the posix driver entry. Every case owns its root and never shares one.
pub fn case(label: &str) -> Case {
    wire();
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("command-line-{label}-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    for sub in [
        ".contexture/modules/unit",
        ".contexture/units",
        ".contexture/tmp/entry",
        ".contexture/storage/drivers/posix",
    ] {
        fs::create_dir_all(dir.join(sub)).expect("the scratch drawer");
    }
    fs::copy(unit_data(), dir.join(".contexture/modules/unit/data"))
        .expect("the unit module's data declaration");
    let config = format!("record.format: {RECORD_FORMAT}\n");
    fs::write(dir.join(".contexture/config"), config).expect("the drawer config");
    let ctx_name = if cfg!(windows) { "ctx.exe" } else { "ctx" };
    let driver_name = if cfg!(windows) {
        "driver.exe"
    } else {
        "driver"
    };
    // the drawer's engine entry lives in a folder of its own under scratch, never at the
    // drawer's root: a `.contexture/ctx` entry marks the drawer shell era (record format 0) for
    // every child that looks the drawer up, while a silent `_hooks` child needs a format 1
    // drawer. The engine's `engine_bin` reads the entry from the folder handed as the drawer.
    link_ctx(&dir.join(".contexture/tmp/entry").join(ctx_name));
    link_ctx(
        &dir.join(".contexture/storage/drivers/posix")
            .join(driver_name),
    );
    let root_bytes = os_bytes(dir.as_os_str());
    let drawer = Drawer {
        dir: q(&[&root_bytes, b"/.contexture"]),
        root: root_bytes.clone(),
    };
    Case {
        root: dir,
        root_bytes,
        drawer,
    }
}

/// The built binary under the entry name a dispatch reads: the drawer's `ctx` entry answering
/// silent `_hooks` children, the posix `driver` answering the storage calls.
fn link_ctx(dest: &Path) {
    let src = ctx_binary();
    if dest.is_file() {
        return;
    }
    if fs::hard_link(&src, dest).is_err() {
        fs::copy(&src, dest).expect("the ctx entry copy");
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(dest, fs::Permissions::from_mode(0o755)).expect("the entry mode");
    }
}

impl Case {
    /// A unit's fresh state, backlog, knowledge, and journal, as the record stores them, so the
    /// verbs under test read and land real artifacts without a bootstrap's version-control
    /// question.
    pub fn unit(&self, unit: &str) {
        let dir = self.root.join(".contexture/units").join(unit);
        fs::create_dir_all(&dir).expect("the unit folder");
        let state = format!(
            "status: ACTIVE\ncurrent_anchor: A1\nobjective: \"The command line test unit {unit}\"\nrepos: []\n"
        );
        fs::write(dir.join("state.md"), state).expect("the unit state");
        for artifact in ["backlog.md", "knowledge.md", "journal.md"] {
            fs::write(dir.join(artifact), "").expect("the empty artifact");
        }
    }

    /// The command's fixed inputs: the fixed day, second, stamp, seed, and caller, the drawer's
    /// configuration text read as the record format line, no driver override, and no legacy
    /// configuration.
    pub fn inputs(&self) -> Inputs {
        Inputs {
            root: self.root_bytes.clone(),
            drawer: q(&[&self.drawer.dir, b"/tmp/entry"]),
            date: b"2026-09-27".to_vec(),
            epoch: b"1790467200".to_vec(),
            datetime: b"20260927-000000".to_vec(),
            seed: 1,
            who: 4242,
            storage_driver: Vec::new(),
            config: Config {
                file: q(&[&self.drawer.dir, b"/config"]),
                text: ConfigText::Text(format!("record.format: {RECORD_FORMAT}\n").into_bytes()),
            },
            legacy: ConfigText::Absent,
        }
    }

    /// One task verb called in process, its arguments after the verb word, reading its stdout
    /// text, stderr text, and exit code from the capture sink.
    pub fn task(&self, args: &[&str]) -> (Vec<u8>, Vec<u8>, i32) {
        let inputs = self.inputs();
        let words: Vec<Vec<u8>> = args.iter().map(|a| a.as_bytes().to_vec()).collect();
        let mut out = Output::capture();
        let rc = ctx_engine::unit_verbs::task::run(&inputs, &words, &mut out);
        (out.out_text().to_vec(), out.err_text().to_vec(), rc)
    }

    /// One record verb called in process, its arguments after the verb word, reading its stdout
    /// text, stderr text, and exit code from the capture sink.
    pub fn record(&self, args: &[&str]) -> (Vec<u8>, Vec<u8>, i32) {
        let inputs = self.inputs();
        let words: Vec<Vec<u8>> = args.iter().map(|a| a.as_bytes().to_vec()).collect();
        let mut out = Output::capture();
        let rc = ctx_engine::unit_verbs::record::run(&inputs, &words, &mut out);
        (out.out_text().to_vec(), out.err_text().to_vec(), rc)
    }

    /// One entry verb called in process, its arguments after the verb word, reading its stdout
    /// text, stderr text, and exit code from the capture sink.
    pub fn entry(&self, args: &[&str]) -> (Vec<u8>, Vec<u8>, i32) {
        let inputs = self.inputs();
        let words: Vec<Vec<u8>> = args.iter().map(|a| a.as_bytes().to_vec()).collect();
        let mut out = Output::capture();
        let rc = ctx_engine::unit_verbs::entry::run(&inputs, &words, &mut out);
        (out.out_text().to_vec(), out.err_text().to_vec(), rc)
    }

    /// One finding verb called in process, its arguments after the verb word, reading its stdout
    /// text, stderr text, and exit code from the capture sink.
    pub fn finding(&self, args: &[&str]) -> (Vec<u8>, Vec<u8>, i32) {
        let inputs = self.inputs();
        let words: Vec<Vec<u8>> = args.iter().map(|a| a.as_bytes().to_vec()).collect();
        let mut out = Output::capture();
        let rc = ctx_engine::unit_verbs::finding::run(&inputs, &words, &mut out);
        (out.out_text().to_vec(), out.err_text().to_vec(), rc)
    }

    /// One command through the engine's own entry over this case's drawer, as an engine test
    /// reaches the help forms and dispatch in process.
    pub fn cli(&self, words: &[&str]) -> (Vec<u8>, Vec<u8>, i32) {
        let argv0 = OsString::from("ctx");
        let args: Vec<OsString> = words.iter().map(OsString::from).collect();
        let mut out = Output::capture();
        let rc = ctx_engine::ctx::run_in(&self.drawer, RECORD_FORMAT, &argv0, &args, &mut out);
        (out.out_text().to_vec(), out.err_text().to_vec(), rc)
    }
}

/// A wrapper resolver compiled once into the cargo target's temp folder from a small Rust program,
/// so a store.batch refusal runs on every platform without a shell: store.batch exits 2 with the
/// mode's line and every other call passes through to the workspace's real resolver.
pub fn wrapper_resolver() -> PathBuf {
    static PATH: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    PATH.get_or_init(|| {
        const SOURCE: &str = r#"
use std::process::Command;

fn main() {
    let mut args = std::env::args_os();
    let _argv0 = args.next();
    let rest: Vec<_> = args.collect();
    let first = rest
        .first()
        .map(|a| a.to_string_lossy().into_owned())
        .unwrap_or_default();
    if first == "store.batch" {
        match std::env::var("CTX_WRAP_MODE").unwrap_or_default().as_str() {
            "foreign" => {
                let named = std::env::var("CTX_WRAP_NAMED").unwrap_or_default();
                eprintln!("probe: a foreign line naming {named}");
            }
            "own" => {
                let line = std::env::var("CTX_WRAP_LINE").unwrap_or_default();
                eprintln!("{line}");
            }
            _ => {}
        }
        std::process::exit(2);
    }
    let real = std::env::var_os("CTX_WRAP_REAL").expect("the real resolver");
    let status = Command::new(real)
        .args(rest)
        .status()
        .expect("the real resolver runs");
    std::process::exit(status.code().unwrap_or(1));
}
"#;
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("command-line-wrapper-{}", std::process::id()));
        fs::create_dir_all(&dir).expect("the wrapper folder");
        let source = dir.join("wrapper.rs");
        let out = dir.join(format!("wrapper{}", std::env::consts::EXE_SUFFIX));
        if !out.is_file() {
            fs::write(&source, SOURCE).expect("the wrapper source");
            let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| OsString::from("rustc"));
            let status = std::process::Command::new(rustc)
                .arg("--edition=2021")
                .arg("-o")
                .arg(&out)
                .arg(&source)
                .status()
                .expect("rustc compiles the wrapper resolver");
            assert!(status.success(), "the wrapper resolver compiled");
        }
        out
    })
    .clone()
}

/// The wrapper resolver's environment, restored when the guard drops.
pub struct WrapperGuard {
    prior: Option<OsString>,
}

impl Drop for WrapperGuard {
    fn drop(&mut self) {
        match &self.prior {
            Some(value) => std::env::set_var("CTX_STORE_RESOLVER", value),
            None => std::env::remove_var("CTX_STORE_RESOLVER"),
        }
    }
}

/// Point the record store's resolver at the wrapper in one of its three store.batch refusal
/// modes, giving it the real resolver, the own line, or the folder a foreign line names.
pub fn wrapper_mode(mode: &str, line: Option<&str>, named: &Path) -> WrapperGuard {
    let prior = std::env::var_os("CTX_STORE_RESOLVER");
    std::env::set_var("CTX_STORE_RESOLVER", wrapper_resolver());
    std::env::set_var("CTX_WRAP_MODE", mode);
    std::env::set_var("CTX_WRAP_REAL", resolver());
    std::env::set_var("CTX_WRAP_LINE", line.unwrap_or(""));
    std::env::set_var("CTX_WRAP_NAMED", named.as_os_str());
    WrapperGuard { prior }
}
