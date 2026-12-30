//! Test support shared by the resolver gate and door tests: a staged drawer, the resolver child
//! helper, a real or planted posix driver entry, and the held-stdin and fake-driver helpers.
//! Kept outside the test files themselves so the closed list reads the tests' own declarations,
//! not this support module.

use std::ffi::OsString;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

pub const START: &[u8] = b"\x1eGATE_START\x1e\n";
pub const END: &[u8] = b"\x1eGATE_END\x1e\n";

static NEXT: AtomicUsize = AtomicUsize::new(0);

pub fn ctx_binary() -> PathBuf {
    for var in [
        "CTX_TEST_BINARY",
        "CTX_STORAGE_CTX",
        "CTX_RECORD_CTX",
        "CTX_ENGINE_CTX",
    ] {
        if let Some(v) = std::env::var_os(var) {
            let p = PathBuf::from(v);
            if p.is_file() {
                return p;
            }
            panic!("{var} names no ctx binary: {}", p.display());
        }
    }
    let exe = std::env::current_exe().expect("test setup or child");
    let profile = exe
        .parent()
        .and_then(Path::parent)
        .expect("test setup or child");
    let name = if cfg!(windows) { "ctx.exe" } else { "ctx" };
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .canonicalize()
        .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.."));
    for candidate in [
        profile.join(name),
        profile
            .parent()
            .map(|target| target.join("release").join(name))
            .unwrap_or_default(),
        repo.join("target/release").join(name),
    ] {
        if candidate.is_file() {
            return candidate;
        }
    }
    panic!("no ctx binary for the posix driver: set CTX_TEST_BINARY or build it");
}

fn driver_entry() -> &'static PathBuf {
    static ENTRY: OnceLock<PathBuf> = OnceLock::new();
    ENTRY.get_or_init(|| {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("gate-precedence-bin-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("test setup or child");
        let dest = dir.join(format!("driver{}", std::env::consts::EXE_SUFFIX));
        if !dest.is_file() {
            let src = ctx_binary();
            std::fs::copy(&src, &dest).expect("test setup or child");
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&dest, std::fs::Permissions::from_mode(0o755))
                    .expect("test setup or child");
            }
        }
        dest
    })
}

pub fn scratch(label: &str) -> PathBuf {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "gate-precedence-{label}-{}-{n}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    for dir in [
        ".contexture/modules/note",
        ".contexture/modules/unit",
        ".contexture/modules/pair",
        ".contexture/tmp",
        ".contexture/storage/drivers/posix",
    ] {
        std::fs::create_dir_all(root.join(dir)).expect("test setup or child");
    }
    std::fs::write(root.join(".contexture/config"), "record.format: 1\n")
        .expect("test setup or child");
    std::fs::write(
        root.join(".contexture/modules/note/data"),
        "key: <id>\nbogus: x\n",
    )
    .expect("test setup or child");
    std::fs::write(root.join(".contexture/modules/unit/data"), "key: <id>\n")
        .expect("test setup or child");
    std::fs::write(root.join(".contexture/modules/pair/data"), "key: <a>/<b>\n")
        .expect("test setup or child");
    root
}

pub fn data_file(sb: &Path, ns: &str, text: &str) -> PathBuf {
    let dir = sb.join(".contexture/modules").join(ns);
    std::fs::create_dir_all(&dir).expect("test setup or child");
    let p = dir.join("data");
    std::fs::write(&p, text).expect("test setup or child");
    p
}

pub fn real_posix(sb: &Path) {
    let dir = sb.join(".contexture/storage/drivers/posix");
    std::fs::create_dir_all(&dir).expect("test setup or child");
    let p = dir.join(format!("driver{}", std::env::consts::EXE_SUFFIX));
    let _ = std::fs::remove_file(&p);
    std::fs::copy(driver_entry(), &p).expect("test setup or child");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755))
            .expect("test setup or child");
    }
}

pub fn gate_scratch(label: &str) -> PathBuf {
    let sb = scratch(label);
    real_posix(&sb);
    sb
}

const FAKE_POSIX_SOURCE: &str = r#"use std::ffi::OsString;
use std::fs;
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::process;

fn data_dir() -> PathBuf {
    let Ok(exe) = std::env::current_exe() else {
        process::exit(2);
    };
    let Some(parent) = exe.parent() else {
        process::exit(2);
    };
    let name = exe
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let suffix = std::env::consts::EXE_SUFFIX;
    let base = name.strip_suffix(suffix).unwrap_or(&name).to_string();
    parent.join(format!("{base}.d"))
}

fn run(d: &PathBuf, m: &str) -> ! {
    if let Ok(bytes) = fs::read(d.join(format!("{m}.out"))) {
        let _ = io::stdout().write_all(&bytes);
        let _ = io::stdout().flush();
    }
    if let Ok(bytes) = fs::read(d.join(format!("{m}.err"))) {
        let _ = io::stderr().write_all(&bytes);
        let _ = io::stderr().flush();
    }
    if let Ok(text) = fs::read_to_string(d.join(format!("{m}.rc"))) {
        let rc = text.trim().parse::<i32>().unwrap_or(2);
        process::exit(rc);
    }
    process::exit(0);
}

fn main() {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let method = args
        .first()
        .map(|a| a.to_string_lossy().into_owned())
        .unwrap_or_default();
    let d = data_dir();
    match method.as_str() {
        "capability" | "store.list" | "store.scan" | "storage.health" => run(&d, &method),
        "store.search" => {
            let mut text = String::new();
            for a in &args {
                text.push_str(&a.to_string_lossy());
                text.push('\n');
            }
            fs::write(d.join("store.search.args"), text.as_bytes()).expect("test setup or child");
            let mut input = Vec::new();
            let _ = io::stdin().read_to_end(&mut input);
            fs::write(d.join("store.search.stdin"), &input).expect("test setup or child");
            run(&d, &method);
        }
        _ => {
            let _ = writeln!(io::stderr(), "unexpected {method}");
            process::exit(2);
        }
    }
}
"#;

/// Compile the fake posix driver once per test process under the cargo target's temp folder.
fn fake_posix_helper() -> PathBuf {
    static HELPER: Mutex<Option<PathBuf>> = Mutex::new(None);
    let mut guard = HELPER.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(p) = guard.as_ref() {
        return p.clone();
    }
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "gate-precedence-fake-driver-{}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).expect("test setup or child");
    let out = dir.join(format!("driver{}", ctx_storage::sys::EXE_SUFFIX));
    let src = dir.join("driver.rs");
    std::fs::write(&src, FAKE_POSIX_SOURCE).expect("test setup or child");
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| OsString::from("rustc"));
    let status = Command::new(rustc)
        .arg("--edition=2021")
        .arg("-o")
        .arg(&out)
        .arg(&src)
        .status()
        .expect("test setup or child");
    assert!(status.success(), "the fake posix driver compiled");
    *guard = Some(out.clone());
    out
}

pub fn fake_posix(sb: &Path, files: &[(&str, &[u8])]) {
    let dir = sb.join(".contexture/extensions/storage/drivers/fake");
    let data = sb.join(".contexture/extensions/storage/drivers/fake/driver.d");
    std::fs::create_dir_all(&dir).expect("test setup or child");
    std::fs::create_dir_all(&data).expect("test setup or child");
    for (name, bytes) in files {
        std::fs::write(data.join(name), bytes).expect("test setup or child");
    }
    std::fs::write(
        sb.join(".contexture/config"),
        "record.format: 1\nstorage.driver: fake\n",
    )
    .expect("test setup or child");
    let p = dir.join(format!("driver{}", ctx_storage::sys::EXE_SUFFIX));
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let tmp = dir.join(format!(".driver.tmp.{}.{n}", std::process::id()));
    std::fs::copy(fake_posix_helper(), &tmp).expect("test setup or child");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755))
            .expect("test setup or child");
    }
    #[cfg(windows)]
    {
        let _ = std::fs::remove_file(&p);
    }
    std::fs::rename(&tmp, &p).expect("test setup or child");
}

pub fn between(out: &[u8]) -> Vec<u8> {
    let Some(s) = out.windows(START.len()).position(|w| w == START) else {
        return out.to_vec();
    };
    let rest = &out[s + START.len()..];
    if let Some(e) = rest.windows(END.len()).position(|w| w == END) {
        rest[..e].to_vec()
    } else {
        rest.to_vec()
    }
}

pub fn s(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

pub fn resolver(sb: &Path, args: &[&str], input: &[u8]) -> (i32, Vec<u8>, Vec<u8>) {
    let mut cmd = Command::new(std::env::current_exe().expect("test setup or child"));
    cmd.args(["--exact", "gate_child", "--quiet", "--nocapture"])
        .current_dir(sb)
        .env("CTX_GATE_ARGS", args.join("\n"))
        .env("TZ", "UTC")
        .env("CTX_CEILING_DIRECTORIES", env!("CARGO_TARGET_TMPDIR"))
        .env("TMPDIR", sb.join(".contexture/tmp"))
        .env("CTX_SCRATCH_ROOT", sb.join(".contexture/tmp"))
        .env_remove("CTX_DIR")
        .env_remove("CTX_STORE_WORKSPACE")
        .env_remove("CTX_STORAGE_DRIVER")
        .env_remove("CTX_HELP")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().expect("test setup or child");
    if let Some(mut s) = child.stdin.take() {
        let _ = s.write_all(input);
    }
    let out = child.wait_with_output().expect("test setup or child");
    (
        out.status.code().unwrap_or(-1),
        between(&out.stdout),
        out.stderr,
    )
}

pub fn refused(sb: &Path, args: &[&str], input: &[u8], line: &str) {
    let (rc, out, err) = resolver(sb, args, input);
    assert_eq!(rc, 1, "{args:?}: stderr {}", s(&err));
    assert!(out.is_empty(), "{args:?}: stdout {}", s(&out));
    assert_eq!(s(&err), format!("{line}\n"), "{args:?}");
}

pub fn resolver_with_held_stdin(
    sb: &Path,
    args: &[&str],
    timeout: Duration,
) -> Option<(i32, Vec<u8>, Vec<u8>)> {
    let mut cmd = Command::new(std::env::current_exe().expect("test setup or child"));
    cmd.args(["--exact", "gate_child", "--quiet", "--nocapture"])
        .current_dir(sb)
        .env("CTX_GATE_ARGS", args.join("\n"))
        .env("CTX_CEILING_DIRECTORIES", env!("CARGO_TARGET_TMPDIR"))
        .env("TMPDIR", sb.join(".contexture/tmp"))
        .env_remove("CTX_DIR")
        .env_remove("CTX_STORE_WORKSPACE")
        .env_remove("CTX_STORAGE_DRIVER")
        .env_remove("CTX_HELP")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = cmd.spawn().expect("test setup or child");
    let held = child.stdin.take();
    let deadline = Instant::now() + timeout;
    let status = loop {
        if let Some(st) = child.try_wait().expect("test setup or child") {
            break st;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return None;
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    drop(held);
    let mut out = Vec::new();
    if let Some(mut r) = child.stdout.take() {
        let _ = r.read_to_end(&mut out);
    }
    let mut err = Vec::new();
    if let Some(mut r) = child.stderr.take() {
        let _ = r.read_to_end(&mut err);
    }
    Some((status.code().unwrap_or(-1), between(&out), err))
}

pub fn os_args(raw: &str) -> Vec<OsString> {
    if raw.is_empty() {
        Vec::new()
    } else {
        raw.split('\n').map(OsString::from).collect()
    }
}
