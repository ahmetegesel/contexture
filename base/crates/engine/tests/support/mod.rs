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
use ctx_storage::front::{EnvPaths, FrontEdge, Opened};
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
        // The declaration reader stands beside the resolver, as an installed drawer places it.
        let store_data = dir.join(if cfg!(windows) {
            "store-data.exe"
        } else {
            "store-data"
        });
        link_file(&src, &store_data);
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

/// The record format the minimal drawer writes: the current format 2.
const RECORD_FORMAT: u64 = 2;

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
        ".contexture/modules/unit/scripts",
        ".contexture/modules/store",
        ".contexture/units",
        ".contexture/tmp/entry",
        ".contexture/storage/scripts",
        ".contexture/storage/drivers/posix",
    ] {
        fs::create_dir_all(dir.join(sub)).expect("the scratch drawer");
    }
    // The minimal drawer stands at the format-1 record shape: the shipped declaration no longer
    // carries the old document unsearched lines, so the fixture adds them for the old verbs.
    let mut unit_decl = fs::read(unit_data()).expect("the unit module's data declaration");
    if !unit_decl
        .windows(b"unsearched:".len())
        .any(|w| w == b"unsearched:")
    {
        unit_decl.extend_from_slice(
            b"unsearched: <unit>/state\n\
              unsearched: <unit>/backlog\n\
              unsearched: <unit>/knowledge\n\
              unsearched: <unit>/journal\n\
              unsearched: <unit>/lanes/<lane>/recipe\n\
              unsearched: <unit>/lanes/<lane>/journal\n\
              unsearched: <unit>/lanes/<lane>/report\n",
        );
    }
    fs::write(dir.join(".contexture/modules/unit/data"), unit_decl)
        .expect("the unit module's data declaration");
    fs::copy(
        workspace().join("base/.contexture/modules/unit/module"),
        dir.join(".contexture/modules/unit/module"),
    )
    .expect("the unit module manifest");
    fs::copy(
        workspace().join("base/.contexture/modules/store/data"),
        dir.join(".contexture/modules/store/data"),
    )
    .expect("the store module's data declaration");
    fs::copy(
        workspace().join("base/.contexture/modules/store/module"),
        dir.join(".contexture/modules/store/module"),
    )
    .expect("the store module manifest");
    fs::copy(
        workspace().join("base/.contexture/storage/config"),
        dir.join(".contexture/storage/config"),
    )
    .expect("the storage schema file");
    let config = format!("record.format: {RECORD_FORMAT}\n");
    fs::write(dir.join(".contexture/config"), config).expect("the drawer config");
    let ctx_name = if cfg!(windows) { "ctx.exe" } else { "ctx" };
    let driver_name = if cfg!(windows) {
        "driver.exe"
    } else {
        "driver"
    };
    // The drawer's engine entry lives in a folder of its own under scratch, never at the
    // drawer's root: a `.contexture/ctx` entry marks the drawer shell era (record format 0) for
    // every child that looks the drawer up, while a silent `_hooks` child needs a format 1
    // drawer. The engine's `engine_bin` reads the entry from the folder handed as the drawer.
    link_ctx(&dir.join(".contexture/tmp/entry").join(ctx_name));
    link_ctx(
        &dir.join(".contexture/storage/drivers/posix")
            .join(driver_name),
    );
    let resolver_name = if cfg!(windows) {
        "driver-resolver.exe"
    } else {
        "driver-resolver"
    };
    link_ctx(&dir.join(".contexture/storage/scripts").join(resolver_name));
    let store_data_name = if cfg!(windows) {
        "store-data.exe"
    } else {
        "store-data"
    };
    link_ctx(
        &dir.join(".contexture/storage/scripts")
            .join(store_data_name),
    );
    let data_name = if cfg!(windows) { "data.exe" } else { "data" };
    link_ctx(&dir.join(".contexture/modules/unit/scripts").join(data_name));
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

/// The built binary under an entry name a dispatch reads.
fn link_ctx(dest: &Path) {
    link_file(&ctx_binary(), dest);
}

fn link_file(src: &Path, dest: &Path) {
    if dest.is_file() {
        return;
    }
    if fs::hard_link(src, dest).is_err() {
        fs::copy(src, dest).expect("the entry copy");
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(dest, fs::Permissions::from_mode(0o755)).expect("the entry mode");
    }
}

/// A compiled empty program answering the hook children silently on every platform.
fn noop_entry() -> PathBuf {
    static PATH: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    PATH.get_or_init(|| {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("command-line-noop-{}", std::process::id()));
        fs::create_dir_all(&dir).expect("the noop folder");
        let source = dir.join("noop.rs");
        let out = dir.join(format!("noop{}", std::env::consts::EXE_SUFFIX));
        if !out.is_file() {
            fs::write(&source, "fn main() {}\n").expect("the noop source");
            let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| OsString::from("rustc"));
            let status = std::process::Command::new(rustc)
                .arg("--edition=2021")
                .arg("-o")
                .arg(&out)
                .arg(&source)
                .status()
                .expect("rustc compiles the noop entry");
            assert!(status.success(), "the noop entry compiled");
        }
        out
    })
    .clone()
}

/// A compiled drawer-root ctx stand-in answering the reference walk's owner class and get
/// probes for the direct minimal drawer: unit and store have a get, run has none, and every
/// other owner is not installed; every get child fails, so a missing target walks as missing.
fn walk_entry() -> PathBuf {
    static PATH: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    PATH.get_or_init(|| {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("command-line-walkctx-{}", std::process::id()));
        fs::create_dir_all(&dir).expect("the walk stand-in folder");
        let source = dir.join("walkctx.rs");
        let out = dir.join(format!("walkctx{}", std::env::consts::EXE_SUFFIX));
        if !out.is_file() {
            fs::write(
                &source,
                r##"fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let one = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
    match one(0) {
        "_owner" => match one(1) {
            "unit" | "store" => println!("has"),
            "run" => println!("noget"),
            _ => println!("none"),
        },
        _ => std::process::exit(1),
    }
}
"##,
            )
            .expect("the walk stand-in source");
            let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| OsString::from("rustc"));
            let status = std::process::Command::new(rustc)
                .arg("--edition=2021")
                .arg("-o")
                .arg(&out)
                .arg(&source)
                .status()
                .expect("rustc compiles the walk stand-in");
            assert!(status.success(), "the walk stand-in compiled");
        }
        out
    })
    .clone()
}

/// A compiled ctx stand-in answering the reference walk's extension-owner probes: docs is
/// installed and serves get, every other owner is none, and every invocation logs its arguments
/// into the file CTX_FAKE_CTX_LOG names.
pub fn fake_owner_ctx() -> PathBuf {
    static PATH: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    PATH.get_or_init(|| {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("command-line-ownerctx-{}", std::process::id()));
        fs::create_dir_all(&dir).expect("the owner ctx folder");
        let source = dir.join("ownerctx.rs");
        let out = dir.join(format!("ownerctx{}", std::env::consts::EXE_SUFFIX));
        if !out.is_file() {
            fs::write(
                &source,
                r##"use std::io::Write;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Ok(log) = std::env::var("CTX_FAKE_CTX_LOG") {
        if !log.is_empty() {
            if let Ok(mut f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&log)
            {
                let _ = writeln!(f, "{}", args.join(" "));
            }
        }
    }
    let one = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
    match one(0) {
        "_owner" => match one(1) {
            "docs" => println!("has"),
            _ => println!("none"),
        },
        "docs" if one(1) == "get" => println!("the docs body"),
        _ => std::process::exit(1),
    }
}
"##,
            )
            .expect("the owner ctx source");
            let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| OsString::from("rustc"));
            let status = std::process::Command::new(rustc)
                .arg("--edition=2021")
                .arg("-o")
                .arg(&out)
                .arg(&source)
                .status()
                .expect("rustc compiles the owner ctx");
            assert!(status.success(), "the owner ctx compiled");
        }
        out
    })
    .clone()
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

    /// Install the compiled extension driver that the wrapper helpers select through
    /// CTX_STORAGE_DRIVER=fault: it passes every call to the real posix driver and injects the
    /// configured failure, log, or leftover mutation.
    fn ensure_fault_driver(&self) {
        let conf = fs::read(self.root.join(".contexture/config")).unwrap_or_default();
        if !String::from_utf8_lossy(&conf)
            .lines()
            .any(|l| l.trim() == "storage.driver: fault")
        {
            return;
        }
        let dir = self
            .root
            .join(".contexture/extensions/storage/drivers/fault");
        let dest = dir.join(format!("driver{}", std::env::consts::EXE_SUFFIX));
        if !dest.is_file() {
            fs::create_dir_all(&dir).expect("the fault driver folder");
            link_file(&wrapper_resolver(), &dest);
        }
    }

    /// The command's fixed inputs: the fixed day, second, stamp, seed, and caller, the drawer's
    /// configuration text read as the record format line, no driver override, and no legacy
    /// configuration.
    pub fn inputs(&self) -> Inputs {
        self.ensure_fault_driver();
        let drawer = q(&[&self.drawer.dir, b"/tmp/entry"]);
        let ctx_bin = if ctx_storage::drawer::runtime_entry(&self.drawer.dir).is_some() {
            ctx_storage::drawer::engine_bin(&self.drawer.dir)
        } else {
            ctx_storage::drawer::engine_bin(&drawer)
        };
        let opened = Opened::new(
            self.root_bytes.clone(),
            self.drawer.dir.clone(),
            ctx_storage::posix::fallback_tmp_value(b"", b""),
            ctx_storage::posix::Waits::product(),
            Vec::new(),
        );
        let edge = FrontEdge {
            pwd: self.root_bytes.clone(),
            me: ctx_bin.clone(),
            help: false,
            env_driver: ctx_storage::sys::env_bytes("CTX_STORAGE_DRIVER"),
            scratch_root: Vec::new(),
            stop: ctx_storage::stop::Stop::none(),
            move_token: Vec::new(),
            pid: b"4242".to_vec(),
            start_token: None,
            local_time: ctx_storage::sys::local_time,
            env_paths: EnvPaths::default(),
            nonce_seed: 1,
        };
        Inputs {
            root: self.root_bytes.clone(),
            drawer,
            opened,
            edge,
            ctx_bin,
            now: b"2026-09-27T00:00:00.000000Z".to_vec(),
            date: b"2026-09-27".to_vec(),
            epoch: b"1790467200".to_vec(),
            datetime: b"20260927-000000".to_vec(),
            seed: 1,
            who: 4242,
            storage_driver: ctx_storage::sys::env_bytes("CTX_STORAGE_DRIVER"),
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
        self.ensure_fault_driver();
        let argv0 = OsString::from("ctx");
        let args: Vec<OsString> = words.iter().map(OsString::from).collect();
        let mut out = Output::capture();
        let rc = ctx_engine::ctx::run_in(&self.drawer, RECORD_FORMAT, &argv0, &args, &mut out);
        (out.out_text().to_vec(), out.err_text().to_vec(), rc)
    }

    /// The command line's outermost entry over this case's drawer, located from the case root:
    /// the help forms, discovery, the no-drawer refusal, and every top-level target in process.
    pub fn cli_main(&self, words: &[&str]) -> (Vec<u8>, Vec<u8>, i32) {
        std::env::set_current_dir(&self.root).expect("the case root cwd");
        let root = String::from_utf8(self.root_bytes.clone()).expect("the case root bytes");
        let _pwd = set_env("PWD", &root);
        let _ceil = set_env("CTX_CEILING_DIRECTORIES", &root);
        let _ctx_dir = unset_env("CTX_DIR");
        let argv0 = OsString::from("ctx");
        let args: Vec<OsString> = words.iter().map(OsString::from).collect();
        let mut out = Output::capture();
        let rc = ctx_engine::ctx::main(&argv0, &args, &mut out);
        (out.out_text().to_vec(), out.err_text().to_vec(), rc)
    }

    /// The fixed inputs over the configuration files as they stand on disk: the same fixed day,
    /// second, seed, and caller, with the drawer's config and legacy storage.conf read fresh.
    pub fn live_inputs(&self) -> Inputs {
        let mut inputs = self.inputs();
        inputs.config.text = live_config_text(&self.drawer.dir, b"/config");
        inputs.legacy = live_config_text(&self.drawer.dir, b"/storage.conf");
        inputs
    }

    /// The `ctx config` builtin called in process with the fixed inputs and the capture sink.
    pub fn config(&self, args: &[&str]) -> (Vec<u8>, Vec<u8>, i32) {
        let mut words = vec!["config"];
        words.extend_from_slice(args);
        self.cli(&words)
    }

    /// One module's `config` verb called in process through the engine's dispatch.
    pub fn module_config(&self, module: &str, args: &[&str]) -> (Vec<u8>, Vec<u8>, i32) {
        let mut words = vec![module, "config"];
        words.extend_from_slice(args);
        self.cli(&words)
    }

    /// `ctx store config` called in process through the engine's dispatch: help, subcommands, and
    /// the configuration owner over the drawer.
    pub fn store_config(&self, args: &[&str]) -> (Vec<u8>, Vec<u8>, i32) {
        let mut words = vec!["store", "config"];
        words.extend_from_slice(args);
        self.cli(&words)
    }

    /// One store verb's own function called in process with the fixed inputs and capture sink.
    pub fn store(&self, verb: &str, args: &[&str]) -> (Vec<u8>, Vec<u8>, i32) {
        self.store_raw(verb, &word_args(args))
    }

    /// One store verb called in process with raw byte arguments, for values that are not UTF-8.
    pub fn store_raw(&self, verb: &str, args: &[Vec<u8>]) -> (Vec<u8>, Vec<u8>, i32) {
        let f: fn(&Inputs, &[Vec<u8>], &mut Output) -> i32 = match verb {
            "get" => ctx_engine::store_verbs::records::get,
            "list" => ctx_engine::store_verbs::records::list,
            "put" => ctx_engine::store_verbs::records::put,
            "set" => ctx_engine::store_verbs::records::set,
            "delete" => ctx_engine::store_verbs::records::delete,
            "search" => ctx_engine::store_verbs::search::run,
            "check" => ctx_engine::store_verbs::check::run,
            other => panic!("unknown store verb: {other}"),
        };
        let inputs = self.inputs();
        let mut out = Output::capture();
        let rc = f(&inputs, args, &mut out);
        (out.out_text().to_vec(), out.err_text().to_vec(), rc)
    }

    /// The private `_data` doorway called in process for one module's own programs, with the
    /// caller's module and folder handed in its environment as the dispatch exports them.
    pub fn data(&self, module: &str, args: &[&str]) -> (Vec<u8>, Vec<u8>, i32) {
        self.data_raw(module, &word_args(args))
    }

    /// The private `_data` doorway called with raw argument bytes.
    pub fn data_raw(&self, module: &str, args: &[Vec<u8>]) -> (Vec<u8>, Vec<u8>, i32) {
        self.ensure_fault_driver();
        let dir = self.root.join(".contexture/modules").join(module);
        let dir_bytes = os_bytes(dir.as_os_str());
        let dir_text = String::from_utf8(dir_bytes).expect("the module folder bytes");
        let _module = set_env("CTX_MODULE", module);
        let _module_dir = set_env("CTX_MODULE_DIR", &dir_text);
        let os_args: Vec<OsString> = args
            .iter()
            .map(|a| OsString::from(String::from_utf8_lossy(a).into_owned()))
            .collect();
        let mut out = Output::capture();
        let app = ctx_engine::inputs::app(&self.drawer);
        let rc = ctx_engine::data::main(&self.drawer, &app, &os_args, &mut out);
        (out.out_text().to_vec(), out.err_text().to_vec(), rc)
    }

    /// Point the drawer's hook children at a compiled no-op: the reading verbs start their hook
    /// children from `engine_bin` over the drawer, where an in-process test would otherwise spawn
    /// the test binary itself. The drawer's own engine entry and the scratch entry both answer 0
    /// silently, so a load or refresh runs without installing hooks; the storage resolver, the
    /// posix driver, and the unit data program stay the built ctx binary.
    pub fn use_noop_hooks(&self) {
        let name = if cfg!(windows) { "ctx.exe" } else { "ctx" };
        let noop = noop_entry();
        for dest in [
            self.root.join(".contexture/tmp/entry").join(name),
            self.root.join(".contexture").join(name),
        ] {
            if dest.is_file() {
                fs::remove_file(&dest).expect("the old engine entry");
            }
            link_file(&noop, &dest);
        }
    }

    /// Point only the drawer's own engine entry at a compiled no-op, keeping the scratch entry the
    /// direct verbs hand to the shared loop as the built ctx: the load, refresh, and record points
    /// that read `engine_bin(root/.contexture)` run silently, while the address walk and the task
    /// hooks still reach the built binary through the scratch entry.
    pub fn use_noop_drawer_hook(&self) {
        let name = if cfg!(windows) { "ctx.exe" } else { "ctx" };
        let noop = noop_entry();
        let dest = self.root.join(".contexture").join(name);
        if dest.is_file() {
            fs::remove_file(&dest).expect("the old drawer engine entry");
        }
        link_file(&noop, &dest);
    }

    /// Point the drawer's own engine entry at the compiled walk stand-in, so a direct in-process
    /// call that reaches `refs_wire::exist` resolves its drawer-root child instead of the test
    /// binary and the owner walk answers the direct minimal drawer's classes.
    pub fn use_walk_drawer_ctx(&self) {
        let name = if cfg!(windows) { "ctx.exe" } else { "ctx" };
        let dest = self.root.join(".contexture").join(name);
        if dest.is_file() {
            fs::remove_file(&dest).expect("the old drawer engine entry");
        }
        link_file(&walk_entry(), &dest);
    }

    /// Remove the drawer's own engine entry, so the built context's lookup keeps the current
    /// record format.
    pub fn clear_drawer_hook(&self) {
        for name in ["ctx", "ctx.exe"] {
            let dest = self.root.join(".contexture").join(name);
            if dest.is_file() {
                fs::remove_file(&dest).expect("the drawer engine entry");
            }
        }
    }

    /// Write one unit artifact under the record root by its logical name: `state`, `backlog`,
    /// `knowledge`, `journal`, or `lanes/<lane>/<recipe|journal|report>`.
    pub fn plant(&self, unit: &str, artifact: &str, text: &str) {
        let path = self
            .root
            .join(".contexture/units")
            .join(unit)
            .join(format!("{artifact}.md"));
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("the artifact folder");
        }
        fs::write(path, text).expect("the artifact text");
    }

    /// Write one lane artifact under the unit's lanes folder.
    pub fn plant_lane(&self, unit: &str, lane: &str, artifact: &str, text: &str) {
        self.plant(unit, &format!("lanes/{lane}/{artifact}"), text);
    }

    /// Write the drawer configuration file as given.
    pub fn set_config(&self, text: &str) {
        fs::write(self.root.join(".contexture/config"), text).expect("the drawer config");
    }

    /// Move one unit's folder out of the record root into the deprecated fallback root.
    pub fn move_to_fallback(&self, unit: &str) {
        let fallback = self.root.join(".contexture/sessions");
        fs::create_dir_all(&fallback).expect("the deprecated root");
        fs::rename(
            self.root.join(".contexture/units").join(unit),
            fallback.join(unit),
        )
        .expect("the moved unit folder");
    }

    fn inputs_with_config(&self, config: Option<&str>) -> Inputs {
        let mut inputs = self.inputs();
        if let Some(text) = config {
            inputs.config.text = ConfigText::Text(text.as_bytes().to_vec());
        }
        inputs
    }

    /// One unit verb called in process with the fixed inputs.
    pub fn list(&self, args: &[&str]) -> (Vec<u8>, Vec<u8>, i32) {
        run_verb(ctx_engine::unit_verbs::list::run, &self.inputs(), args)
    }

    /// One unit migrate verb called in process with the fixed inputs.
    pub fn migrate(&self, args: &[&str]) -> (Vec<u8>, Vec<u8>, i32) {
        run_verb(ctx_engine::unit_verbs::migrate::run, &self.inputs(), args)
    }

    /// One unit get verb called in process with the fixed inputs.
    pub fn get(&self, args: &[&str]) -> (Vec<u8>, Vec<u8>, i32) {
        run_verb(ctx_engine::unit_verbs::get::run, &self.inputs(), args)
    }

    /// One unit load verb called in process with the fixed inputs.
    pub fn load(&self, args: &[&str]) -> (Vec<u8>, Vec<u8>, i32) {
        run_verb(ctx_engine::unit_verbs::load::run, &self.inputs(), args)
    }

    /// One unit refresh verb called in process with the fixed inputs.
    pub fn refresh(&self, args: &[&str]) -> (Vec<u8>, Vec<u8>, i32) {
        run_verb(ctx_engine::unit_verbs::refresh::run, &self.inputs(), args)
    }

    /// One unit board verb called in process with the fixed inputs.
    pub fn board(&self, args: &[&str]) -> (Vec<u8>, Vec<u8>, i32) {
        run_verb(ctx_engine::unit_verbs::board::run, &self.inputs(), args)
    }

    /// One unit audit verb called in process with the fixed inputs.
    pub fn audit(&self, args: &[&str]) -> (Vec<u8>, Vec<u8>, i32) {
        run_verb(ctx_engine::unit_verbs::audit::run, &self.inputs(), args)
    }

    /// One unit search verb called in process with the fixed inputs.
    pub fn search(&self, args: &[&str]) -> (Vec<u8>, Vec<u8>, i32) {
        run_verb(ctx_engine::unit_verbs::search::run, &self.inputs(), args)
    }

    /// One unit diagnose verb called in process with the fixed inputs.
    pub fn diagnose(&self, args: &[&str]) -> (Vec<u8>, Vec<u8>, i32) {
        run_verb(ctx_engine::unit_verbs::diagnose::run, &self.inputs(), args)
    }

    /// One unit diagnose verb called in process over the given configuration text.
    pub fn diagnose_config(&self, config: &str, args: &[&str]) -> (Vec<u8>, Vec<u8>, i32) {
        run_verb(
            ctx_engine::unit_verbs::diagnose::run,
            &self.inputs_with_config(Some(config)),
            args,
        )
    }

    /// One unit refs-to verb called in process with the fixed inputs.
    pub fn refs_to(&self, args: &[&str]) -> (Vec<u8>, Vec<u8>, i32) {
        run_verb(ctx_engine::unit_verbs::refs_to::run, &self.inputs(), args)
    }

    /// One unit transfer verb called in process with the fixed inputs.
    pub fn transfer(&self, args: &[&str]) -> (Vec<u8>, Vec<u8>, i32) {
        run_verb(ctx_engine::unit_verbs::transfer::run, &self.inputs(), args)
    }

    /// One store check verb called in process with the fixed inputs.
    pub fn store_check(&self, args: &[&str]) -> (Vec<u8>, Vec<u8>, i32) {
        run_verb(ctx_engine::store_verbs::check::run, &self.inputs(), args)
    }

    /// One lane verb called in process with the fixed inputs: create, record, report, or show.
    pub fn lane(&self, verb: &str, args: &[&str]) -> (Vec<u8>, Vec<u8>, i32) {
        let words: Vec<Vec<u8>> = args.iter().map(|a| a.as_bytes().to_vec()).collect();
        self.lane_raw(verb, &words)
    }

    /// One lane verb called in process with raw byte arguments, for values that are not UTF-8.
    pub fn lane_raw(&self, verb: &str, args: &[Vec<u8>]) -> (Vec<u8>, Vec<u8>, i32) {
        let inputs = self.inputs();
        let mut out = Output::capture();
        let rc = lane_verb(verb)(&inputs, args, &mut out);
        (out.out_text().to_vec(), out.err_text().to_vec(), rc)
    }

    /// One lane create verb called in process with raw byte arguments.
    pub fn lane_create_raw(&self, args: &[Vec<u8>]) -> (Vec<u8>, Vec<u8>, i32) {
        self.lane_raw("create", args)
    }

    /// One lane record verb called in process with raw byte arguments.
    pub fn lane_record_raw(&self, args: &[Vec<u8>]) -> (Vec<u8>, Vec<u8>, i32) {
        self.lane_raw("record", args)
    }

    /// One lane report verb called in process with raw byte arguments.
    pub fn lane_report_raw(&self, args: &[Vec<u8>]) -> (Vec<u8>, Vec<u8>, i32) {
        self.lane_raw("report", args)
    }

    /// One unit record verb called in process with raw byte arguments.
    pub fn record_raw(&self, args: &[Vec<u8>]) -> (Vec<u8>, Vec<u8>, i32) {
        run_raw(ctx_engine::unit_verbs::record::run, &self.inputs(), args)
    }

    /// One task verb called in process with raw byte arguments, starting at its subcommand.
    pub fn task_raw(&self, args: &[Vec<u8>]) -> (Vec<u8>, Vec<u8>, i32) {
        run_raw(ctx_engine::unit_verbs::task::run, &self.inputs(), args)
    }

    /// One finding verb called in process with raw byte arguments, starting at its subcommand.
    pub fn finding_raw(&self, args: &[Vec<u8>]) -> (Vec<u8>, Vec<u8>, i32) {
        run_raw(ctx_engine::unit_verbs::finding::run, &self.inputs(), args)
    }

    /// One entry verb called in process with raw byte arguments, starting at its subcommand.
    pub fn entry_raw(&self, args: &[Vec<u8>]) -> (Vec<u8>, Vec<u8>, i32) {
        run_raw(ctx_engine::unit_verbs::entry::run, &self.inputs(), args)
    }

    /// One unit bootstrap verb called in process with raw byte arguments.
    pub fn bootstrap_raw(&self, args: &[Vec<u8>]) -> (Vec<u8>, Vec<u8>, i32) {
        run_raw(ctx_engine::unit_verbs::bootstrap::run, &self.inputs(), args)
    }

    /// One unit objective verb called in process with raw byte arguments.
    pub fn objective_raw(&self, args: &[Vec<u8>]) -> (Vec<u8>, Vec<u8>, i32) {
        run_raw(ctx_engine::unit_verbs::objective::run, &self.inputs(), args)
    }

    /// One unit stamp verb called in process with raw byte arguments.
    pub fn stamp_raw(&self, args: &[Vec<u8>]) -> (Vec<u8>, Vec<u8>, i32) {
        run_raw(ctx_engine::unit_verbs::stamp::run, &self.inputs(), args)
    }

    /// One unit close verb called in process with raw byte arguments.
    pub fn close_raw(&self, args: &[Vec<u8>]) -> (Vec<u8>, Vec<u8>, i32) {
        run_raw(ctx_engine::unit_verbs::close::run, &self.inputs(), args)
    }

    /// One unit reopen verb called in process with raw byte arguments.
    pub fn reopen_raw(&self, args: &[Vec<u8>]) -> (Vec<u8>, Vec<u8>, i32) {
        run_raw(ctx_engine::unit_verbs::reopen::run, &self.inputs(), args)
    }

    /// One unit refs verb called in process with raw byte arguments.
    pub fn refs_raw(&self, args: &[Vec<u8>]) -> (Vec<u8>, Vec<u8>, i32) {
        run_raw(ctx_engine::unit_verbs::refs::run, &self.inputs(), args)
    }

    /// One unit search verb called in process with raw byte arguments.
    pub fn search_raw(&self, args: &[Vec<u8>]) -> (Vec<u8>, Vec<u8>, i32) {
        run_raw(ctx_engine::unit_verbs::search::run, &self.inputs(), args)
    }

    /// One rhythm verb called in process with the fixed inputs: current, list, or show.
    pub fn rhythm(&self, verb: &str, args: &[&str]) -> (Vec<u8>, Vec<u8>, i32) {
        let inputs = self.inputs();
        let mut out = Output::capture();
        let rc = rhythm_verb(verb)(&inputs, &word_args(args), &mut out);
        (out.out_text().to_vec(), out.err_text().to_vec(), rc)
    }

    /// Plant one module manifest in the drawer's modules folder, as an installed drawer holds it.
    pub fn plant_module(&self, name: &str) {
        let src = workspace()
            .join("base/.contexture/modules")
            .join(name)
            .join("module");
        let dir = self.root.join(".contexture/modules").join(name);
        fs::create_dir_all(&dir).expect("the module folder");
        fs::copy(src, dir.join("module")).expect("the module manifest");
    }

    /// Plant the lane module manifest, so the command line's lane help forms dispatch.
    pub fn plant_lane_module(&self) {
        self.plant_module("lane");
    }

    /// Plant the rhythm module manifest and its data declaration: the board, a stamped write,
    /// and the rhythm verbs read their records with them.
    pub fn plant_rhythm_module(&self) {
        self.plant_module("rhythm");
        let dir = self.root.join(".contexture/modules/rhythm");
        fs::create_dir_all(&dir).expect("the rhythm module folder");
        fs::copy(
            workspace().join("base/.contexture/modules/rhythm/data"),
            dir.join("data"),
        )
        .expect("the rhythm module's data declaration");
    }

    /// Remove the rhythm module manifest and folder, leaving the board and writes without it.
    pub fn remove_rhythm_module(&self) {
        let _ = fs::remove_dir_all(self.root.join(".contexture/modules/rhythm"));
    }

    /// Write one file under the case's drawer root, making its parent folders first.
    pub fn write(&self, relative: &str, bytes: &[u8]) {
        let path = self.root.join(relative);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("the written file's folder");
        }
        fs::write(path, bytes).expect("the written file");
    }

    /// Remove one folder under the case's drawer root and everything in it, absent tolerated.
    pub fn remove_dir(&self, relative: &str) {
        let _ = fs::remove_dir_all(self.root.join(relative));
    }

    /// One lane's stored artifacts under the unit's lanes folder: recipe, journal, and report,
    /// each its bytes or absent when the file does not exist.
    pub fn lane_files(&self, unit: &str, lane: &str) -> Vec<(&'static str, Option<Vec<u8>>)> {
        ["recipe", "journal", "report"]
            .into_iter()
            .map(|art| {
                let path = self
                    .root
                    .join(".contexture/units")
                    .join(unit)
                    .join("lanes")
                    .join(lane)
                    .join(format!("{art}.md"));
                (art, fs::read(path).ok())
            })
            .collect()
    }

    /// Every regular file under one folder of the case, sorted by its relative path, with its
    /// bytes: the before-and-after picture a case asserts nothing was written on.
    pub fn snapshot_files(&self, relative: &str) -> Vec<(String, Vec<u8>)> {
        let base = self.root.join(relative);
        let mut out = Vec::new();
        if base.is_dir() {
            walk_files(&base, &base, &mut out);
        }
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }
}

fn walk_files(base: &Path, dir: &Path, out: &mut Vec<(String, Vec<u8>)>) {
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)
        .expect("the snapshot folder")
        .filter_map(Result::ok)
        .map(|e| e.path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            walk_files(base, &path, out);
        } else {
            let rel = path
                .strip_prefix(base)
                .expect("the snapshot relative path")
                .to_string_lossy()
                .into_owned();
            let bytes = fs::read(&path).expect("the snapshot file bytes");
            out.push((rel, bytes));
        }
    }
}

/// The UTF-8 arguments as the raw byte words the in-process verbs take.
pub fn word_args(args: &[&str]) -> Vec<Vec<u8>> {
    args.iter().map(|a| a.as_bytes().to_vec()).collect()
}

fn run_raw(
    f: fn(&Inputs, &[Vec<u8>], &mut Output) -> i32,
    inputs: &Inputs,
    args: &[Vec<u8>],
) -> (Vec<u8>, Vec<u8>, i32) {
    let mut out = Output::capture();
    let rc = f(inputs, args, &mut out);
    (out.out_text().to_vec(), out.err_text().to_vec(), rc)
}

/// One lane verb's in-process run function.
fn lane_verb(verb: &str) -> fn(&Inputs, &[Vec<u8>], &mut Output) -> i32 {
    match verb {
        "create" => ctx_engine::lane_verbs::create::run,
        "record" => ctx_engine::lane_verbs::record::run,
        "report" => ctx_engine::lane_verbs::report::run,
        "show" => ctx_engine::lane_verbs::show::run,
        other => panic!("unknown lane verb: {other}"),
    }
}

/// One rhythm verb's in-process run function.
fn rhythm_verb(verb: &str) -> fn(&Inputs, &[Vec<u8>], &mut Output) -> i32 {
    match verb {
        "current" => ctx_engine::rhythm_verbs::current::run,
        "list" => ctx_engine::rhythm_verbs::list::run,
        "remove" => ctx_engine::rhythm_verbs::remove::run,
        "show" => ctx_engine::rhythm_verbs::show::run,
        "write" => ctx_engine::rhythm_verbs::write::run,
        other => panic!("unknown rhythm verb: {other}"),
    }
}

fn run_verb(
    f: fn(&Inputs, &[Vec<u8>], &mut Output) -> i32,
    inputs: &Inputs,
    args: &[&str],
) -> (Vec<u8>, Vec<u8>, i32) {
    let words: Vec<Vec<u8>> = args.iter().map(|a| a.as_bytes().to_vec()).collect();
    let mut out = Output::capture();
    let rc = f(inputs, &words, &mut out);
    (out.out_text().to_vec(), out.err_text().to_vec(), rc)
}

/// Set one process environment variable for the guard's lifetime, restoring the prior value.
pub struct EnvGuard {
    name: &'static str,
    prior: Option<OsString>,
}

impl Drop for EnvGuard {
    fn drop(&mut self) {
        match &self.prior {
            Some(value) => std::env::set_var(self.name, value),
            None => std::env::remove_var(self.name),
        }
    }
}

/// Set one environment variable and hand back the guard that restores it.
pub fn set_env(name: &'static str, value: &str) -> EnvGuard {
    let prior = std::env::var_os(name);
    std::env::set_var(name, value);
    EnvGuard { name, prior }
}

/// Remove one environment variable and hand back the guard that restores it.
pub fn unset_env(name: &'static str) -> EnvGuard {
    let prior = std::env::var_os(name);
    std::env::remove_var(name);
    EnvGuard { name, prior }
}

/// One configuration file as the shared reader sees it: an absent or non-regular file is absent,
/// read otherwise.
fn live_config_text(dir: &[u8], name: &[u8]) -> ConfigText {
    let path = ctx_storage::sys::path_of(&q(&[dir, name]));
    match fs::read(path) {
        Ok(bytes) => ConfigText::Text(bytes),
        Err(_) => ConfigText::Absent,
    }
}

/// The two framing markers the child data door wraps its two captured streams in, so the test
/// harness's own lines around the child run never reach the bytes a case compares.
pub const DATA_START: &[u8] = b"\x1eDATA_START\x1e\n";
pub const DATA_END: &[u8] = b"\x1eDATA_END\x1e\n";

fn between_markers(bytes: &[u8]) -> Vec<u8> {
    let Some(start) = bytes
        .windows(DATA_START.len())
        .position(|w| w == DATA_START)
    else {
        return bytes.to_vec();
    };
    let rest = &bytes[start + DATA_START.len()..];
    match rest.windows(DATA_END.len()).position(|w| w == DATA_END) {
        Some(end) => rest[..end].to_vec(),
        None => rest.to_vec(),
    }
}

/// Run the private `_data` doorway for a case in a child of this test binary, so a batch's wire
/// reaches the door's own standard input reader; the calling test file defines `data_batch_child`
/// as the child entry. Both captured streams come back between the framing markers.
pub fn data_door_child(
    case: &Case,
    module: &str,
    args: &[&str],
    input: &[u8],
) -> (Vec<u8>, Vec<u8>, i32) {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let dir = case.root.join(".contexture/modules").join(module);
    let root_text = String::from_utf8_lossy(&case.root_bytes).into_owned();
    let dir_text = String::from_utf8_lossy(&os_bytes(dir.as_os_str())).into_owned();
    let tmp = case.root.join(".contexture/tmp");
    let mut cmd = Command::new(std::env::current_exe().expect("the test executable"));
    cmd.args(["--exact", "data_batch_child", "--quiet", "--nocapture"])
        .current_dir(&case.root)
        .env("CTX_ENGINE_DATA_ROOT", &root_text)
        .env("CTX_MODULE", module)
        .env("CTX_MODULE_DIR", &dir_text)
        .env("CTX_ENGINE_DATA_ARGS", args.join("\n"))
        .env("CTX_STORE_RESOLVER", resolver())
        .env("TZ", "UTC")
        .env("LC_ALL", "C")
        .env("CTX_CEILING_DIRECTORIES", &case.root)
        .env("TMPDIR", &tmp)
        .env("TEMP", &tmp)
        .env("TMP", &tmp)
        .env("CTX_CACHE", tmp.join("cache"))
        .env_remove("CTX_DIR")
        .env_remove("CTX_STORE_WORKSPACE")
        .env_remove("CTX_STORAGE_DRIVER")
        .env_remove("CTX_HELP")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().expect("the data door child");
    if let Some(mut s) = child.stdin.take() {
        let _ = s.write_all(input);
    }
    let out = child.wait_with_output().expect("the data door child");
    (
        between_markers(&out.stdout),
        between_markers(&out.stderr),
        out.status.code().unwrap_or(-1),
    )
}

/// A tiny compiled storage driver answering the capability handshake with the contract's card,
/// an empty key listing for every namespace, and an empty place for every namespace, so the
/// store config hook can ask whether an installed driver holds data and the private door's root
/// read reaches a driver keeping no files, without a shell or a script.
pub fn empty_driver() -> PathBuf {
    static PATH: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    PATH.get_or_init(|| {
        const SOURCE: &str = r###"
use std::io::Write;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let method = args.get(1).map(String::as_str).unwrap_or("");
    if method == "capability" {
        println!("{{\"version\":\"6.0.0\",\"contract\":\"6\",\"store\":[\"list\",\"get\",\"put\",\"delete\",\"batch\",\"scan\"],\"search_modes\":[{{\"name\":\"exact\",\"description\":\"exact match\"}}]}}");
        return;
    }
    if method == "store.list" {
        let ns = args.get(2).map(String::as_str).unwrap_or("");
        let _ = writeln!(std::io::stdout(), "{{\"namespace\":\"{}\",\"keys\":[]}}", ns);
    }
    if method == "storage.place" {
        let ns = args.get(2).map(String::as_str).unwrap_or("");
        let _ = writeln!(std::io::stdout(), "{{\"namespace\":\"{}\",\"root\":\"\"}}", ns);
    }
}
"###;
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("command-line-empty-driver-{}", std::process::id()));
        fs::create_dir_all(&dir).expect("the driver folder");
        let source = dir.join("driver.rs");
        let out = dir.join(format!("driver{}", std::env::consts::EXE_SUFFIX));
        if !out.is_file() {
            fs::write(&source, SOURCE).expect("the driver source");
            let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| OsString::from("rustc"));
            let status = std::process::Command::new(rustc)
                .arg("--edition=2021")
                .arg("-o")
                .arg(&out)
                .arg(&source)
                .status()
                .expect("rustc compiles the driver");
            assert!(status.success(), "the driver compiled");
        }
        out
    })
    .clone()
}

/// A tiny compiled program printing one line, so a declared module command can be resolved and
/// run without a shell on every platform.
pub fn own_config_program() -> PathBuf {
    static PATH: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    PATH.get_or_init(|| {
        const SOURCE: &str = "fn main() { println!(\"own config\"); }\n";
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("command-line-own-config-{}", std::process::id()));
        fs::create_dir_all(&dir).expect("the own config folder");
        let source = dir.join("own.rs");
        let out = dir.join(format!("own{}", std::env::consts::EXE_SUFFIX));
        if !out.is_file() {
            fs::write(&source, SOURCE).expect("the own config source");
            let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| OsString::from("rustc"));
            let status = std::process::Command::new(rustc)
                .arg("--edition=2021")
                .arg("-o")
                .arg(&out)
                .arg(&source)
                .status()
                .expect("rustc compiles the own config program");
            assert!(status.success(), "the own config program compiled");
        }
        out
    })
    .clone()
}

/// A wrapper resolver compiled once into the cargo target's temp folder from a small Rust program,
/// so a store.batch refusal runs on every platform without a shell: store.batch exits 2 with the
/// mode's line and every other call passes through to the workspace's real resolver.
pub fn wrapper_resolver() -> PathBuf {
    static PATH: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    PATH.get_or_init(|| {
        const SOURCE: &str = r#"
use std::io::Write;
use std::process::{Command, Stdio};

fn main() {
    let rest: Vec<String> = std::env::args().skip(1).collect();
    let first = rest.first().map(String::as_str).unwrap_or("");
    if let Ok(log) = std::env::var("CTX_WRAP_LOG") {
        if !log.is_empty() {
            if let Ok(mut f) = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&log)
            {
                let _ = writeln!(f, "{first}");
            }
        }
    }
    if let Ok(method) = std::env::var("CTX_WRAP_FAIL_METHOD") {
        let want = std::env::var("CTX_WRAP_FAIL_ARG").unwrap_or_default();
        let arg_ok = want.is_empty() || rest.iter().skip(1).any(|a| a == &want);
        if !method.is_empty() && first == method && arg_ok {
            let line = std::env::var("CTX_WRAP_FAIL_LINE").unwrap_or_default();
            if !line.is_empty() {
                eprintln!("{line}");
            }
            let rc: i32 = std::env::var("CTX_WRAP_FAIL_RC")
                .ok()
                .and_then(|v| v.parse().ok())
                .unwrap_or(2);
            std::process::exit(rc);
        }
    }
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
    let cwd = std::env::current_dir().expect("the case root");
    let real = cwd
        .join(".contexture/storage/drivers/posix")
        .join(format!("driver{}", std::env::consts::EXE_SUFFIX));
    if first == "storage.leftovers" {
        let mode = std::env::var("CTX_WRAP_MUTATE_MODE").unwrap_or_default();
        if !mode.is_empty() {
            let out = Command::new(&real)
                .args(&rest)
                .stdin(Stdio::inherit())
                .output()
                .expect("the real driver runs");
            let stamp = std::env::var("CTX_WRAP_MUTATE_STAMP").unwrap_or_default();
            let text = std::env::var("CTX_WRAP_MUTATE_TEXT").unwrap_or_default();
            match mode.as_str() {
                "sweep_clear" => {
                    let _ = std::fs::write(
                        &stamp,
                        format!("{text} sweeping {}\n", std::process::id()),
                    );
                    let _ = std::fs::remove_file(&stamp);
                    if let Ok(notes) = std::env::var("CTX_WRAP_MUTATE_REMOVE") {
                        if !notes.is_empty() {
                            let _ = std::fs::remove_file(notes);
                        }
                    }
                }
                "claim" => {
                    let _ = std::fs::write(&stamp, format!("{text}\n"));
                }
                _ => {}
            }
            let _ = std::io::stdout().write_all(&out.stdout);
            let _ = std::io::stderr().write_all(&out.stderr);
            std::process::exit(out.status.code().unwrap_or(1));
        }
    }
    let status = Command::new(&real)
        .args(&rest)
        .status()
        .expect("the real driver runs");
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
    prior: Vec<(&'static str, Option<OsString>)>,
    config: Option<(PathBuf, Vec<u8>)>,
}

impl Drop for WrapperGuard {
    fn drop(&mut self) {
        for (name, prior) in &self.prior {
            match prior {
                Some(value) => std::env::set_var(name, value),
                None => std::env::remove_var(name),
            }
        }
        if let Some((path, bytes)) = &self.config {
            let _ = fs::write(path, bytes);
        }
    }
}

fn wrapper_env(root: &Path, vars: &[(&'static str, Option<OsString>)]) -> WrapperGuard {
    let names = [
        "CTX_STORE_RESOLVER",
        "CTX_STORAGE_DRIVER",
        "CTX_WRAP_MODE",
        "CTX_WRAP_REAL",
        "CTX_WRAP_LINE",
        "CTX_WRAP_NAMED",
        "CTX_WRAP_FAIL_METHOD",
        "CTX_WRAP_FAIL_LINE",
        "CTX_WRAP_FAIL_RC",
        "CTX_WRAP_FAIL_ARG",
        "CTX_WRAP_LOG",
        "CTX_WRAP_MUTATE_MODE",
        "CTX_WRAP_MUTATE_STAMP",
        "CTX_WRAP_MUTATE_TEXT",
        "CTX_WRAP_MUTATE_REMOVE",
    ];
    let guard = WrapperGuard {
        prior: names
            .iter()
            .map(|name| (*name, std::env::var_os(name)))
            .collect(),
        config: None,
    };
    let config_path = root.join(".contexture/config");
    let prior_config = fs::read(&config_path).unwrap_or_default();
    let text = String::from_utf8_lossy(&prior_config).into_owned();
    let mut kept: Vec<&str> = text
        .lines()
        .filter(|l| !l.trim_start().starts_with("storage.driver:"))
        .collect();
    kept.push("storage.driver: fault");
    let mut next = kept.join("\n");
    next.push('\n');
    fs::write(&config_path, next.as_bytes()).expect("the fault driver config");
    let mut guard = guard;
    guard.config = Some((config_path, prior_config));
    for name in names {
        match vars
            .iter()
            .find(|(k, _)| *k == name)
            .and_then(|(_, v)| v.as_ref())
        {
            Some(value) => std::env::set_var(name, value),
            None => std::env::remove_var(name),
        }
    }
    guard
}

/// Point the record store's resolver at the wrapper in one of its three store.batch refusal
/// modes, giving it the real resolver, the own line, or the folder a foreign line names.
pub fn wrapper_mode(root: &Path, mode: &str, line: Option<&str>, named: &Path) -> WrapperGuard {
    wrapper_env(
        root,
        &[
            ("CTX_WRAP_MODE", Some(OsString::from(mode))),
            ("CTX_WRAP_LINE", Some(OsString::from(line.unwrap_or("")))),
            ("CTX_WRAP_NAMED", Some(named.as_os_str().to_os_string())),
        ],
    )
}

/// Point the record store's resolver at the wrapper failing one named storage method with its
/// exit code and line, every other call passing through to the workspace's real resolver.
pub fn wrapper_fail(root: &Path, method: &str, line: &str, rc: i32) -> WrapperGuard {
    wrapper_env(
        root,
        &[
            ("CTX_WRAP_FAIL_METHOD", Some(OsString::from(method))),
            ("CTX_WRAP_FAIL_LINE", Some(OsString::from(line))),
            ("CTX_WRAP_FAIL_RC", Some(OsString::from(rc.to_string()))),
        ],
    )
}

/// Point the record store's resolver at the wrapper failing one named storage method with its
/// exit code and line only when one call carries the given argument, every other call passing
/// through to the workspace's real resolver.
pub fn wrapper_fail_on(root: &Path, method: &str, arg: &str, line: &str, rc: i32) -> WrapperGuard {
    wrapper_env(
        root,
        &[
            ("CTX_WRAP_FAIL_METHOD", Some(OsString::from(method))),
            ("CTX_WRAP_FAIL_ARG", Some(OsString::from(arg))),
            ("CTX_WRAP_FAIL_LINE", Some(OsString::from(line))),
            ("CTX_WRAP_FAIL_RC", Some(OsString::from(rc.to_string()))),
        ],
    )
}

/// Point the record store's resolver at the wrapper, which logs every call's method into the
/// given file and passes every call through to the workspace's real resolver.
pub fn wrapper_log(root: &Path, log: &Path) -> WrapperGuard {
    wrapper_env(
        root,
        &[("CTX_WRAP_LOG", Some(log.as_os_str().to_os_string()))],
    )
}

/// Point the record store's resolver at the wrapper failing one named storage method as
/// [`wrapper_fail`] does, logging every call's method into the given file as it goes.
pub fn wrapper_fail_log(
    root: &Path,
    method: &str,
    line: &str,
    rc: i32,
    log: &Path,
) -> WrapperGuard {
    wrapper_env(
        root,
        &[
            ("CTX_WRAP_FAIL_METHOD", Some(OsString::from(method))),
            ("CTX_WRAP_FAIL_LINE", Some(OsString::from(line))),
            ("CTX_WRAP_FAIL_RC", Some(OsString::from(rc.to_string()))),
            ("CTX_WRAP_LOG", Some(log.as_os_str().to_os_string())),
        ],
    )
}

/// Point the record store's resolver at the wrapper that, during each `storage.leftovers` call,
/// mutates the nudge's stamp after the real resolver answers: mode `sweep_clear` writes the
/// sweeping mark then removes it (and the given notes file when one is named), and mode `claim`
/// writes the given text as the stamp's first line, as another listing's claim.
pub fn wrapper_mutate_leftovers(
    root: &Path,
    stamp: &Path,
    mode: &str,
    text: &str,
    remove: Option<&Path>,
) -> WrapperGuard {
    wrapper_env(
        root,
        &[
            ("CTX_WRAP_MUTATE_MODE", Some(OsString::from(mode))),
            (
                "CTX_WRAP_MUTATE_STAMP",
                Some(stamp.as_os_str().to_os_string()),
            ),
            ("CTX_WRAP_MUTATE_TEXT", Some(OsString::from(text))),
            (
                "CTX_WRAP_MUTATE_REMOVE",
                remove.map(|p| p.as_os_str().to_os_string()),
            ),
        ],
    )
}
