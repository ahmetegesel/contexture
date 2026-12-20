//! Test support for the storage.place cases alone: a staged drawer, the resolver child helper,
//! a real or planted driver entry, the posix driver entry run in a child of this test binary,
//! and the held-driver and call-log helpers. Kept out of the test file so the closed list reads
//! the tests' own declarations, not this support module.

use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;

pub const START: &[u8] = b"\x1ePLACE_START\x1e\n";
pub const END: &[u8] = b"\x1ePLACE_END\x1e\n";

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
            .join(format!("place-driver-bin-{}", std::process::id()));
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
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("storage-place-{label}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for dir in [
        ".contexture/modules",
        ".contexture/tmp",
        ".contexture/storage/drivers/posix",
        ".contexture/extensions/storage/drivers",
    ] {
        std::fs::create_dir_all(root.join(dir)).expect("test setup or child");
    }
    std::fs::write(root.join(".contexture/config"), "record.format: 1\n")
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

pub fn os_args(raw: &str) -> Vec<OsString> {
    if raw.is_empty() {
        Vec::new()
    } else {
        raw.split('\n').map(OsString::from).collect()
    }
}

/// A planted external driver at `<extension root>/storage/drivers/<name>/driver`: answers its
/// capability from the card given, logs each call's arguments into `calls`, and answers any
/// method from its `out`/`err`/`rc` files in `<driver>.d`; a missing file answers nothing, rc 0.
pub fn external_driver(sb: &Path, name: &str, card: &str, files: &[(&str, &[u8])]) {
    let dir = sb.join(".contexture/extensions/storage/drivers").join(name);
    let data = dir.join("driver.d");
    std::fs::create_dir_all(&data).expect("test setup or child");
    std::fs::write(data.join("card"), format!("{card}\n")).expect("test setup or child");
    for (file, bytes) in files {
        std::fs::write(data.join(file), bytes).expect("test setup or child");
    }
    let script = b"#!/bin/sh\nd=\"$0.d\"\nm=\"$1\"\nprintf '%s\\n' \"$@\" >> \"$d/calls\"\nif [ \"$m\" = capability ]; then cat \"$d/card\"; exit 0; fi\n[ -f \"$d/$m.out\" ] && cat \"$d/$m.out\"\n[ -f \"$d/$m.err\" ] && cat \"$d/$m.err\" >&2\n[ -f \"$d/$m.rc\" ] && exit \"$(cat \"$d/$m.rc\")\"\nexit 0\n";
    let p = dir.join("driver");
    std::fs::write(&p, script).expect("test setup or child");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755))
            .expect("test setup or child");
    }
}

/// The posix driver's entry run in a child of this test binary, since its entry exits the
/// process; the calling test file defines `posix_child_helper`.
pub fn posix_child(sb: &Path, args: &[&str], input: &[u8]) -> (i32, Vec<u8>, Vec<u8>) {
    let mut cmd = Command::new(std::env::current_exe().expect("test setup or child"));
    cmd.args(["--exact", "posix_child_helper", "--quiet", "--nocapture"])
        .current_dir(sb)
        .env("CTX_POSIX_ARGS", args.join("\n"))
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
