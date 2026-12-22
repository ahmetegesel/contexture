//! Contract 5 conformance at the resolver and driver: the card's contract number, version,
//! six store names in fixed order, search modes exact first with optional faster modes after,
//! optional tokens, the handshake refusal tails naming 5, and the driver's plain health facts.

#![cfg(test)]

use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

static NEXT: AtomicUsize = AtomicUsize::new(0);
const START: &[u8] = b"\x1eDOOR_START\x1e\n";
const END: &[u8] = b"\x1eDOOR_END\x1e\n";
const POSIX_CARD: &str = r#"{"driver":"posix","version":"5.0.0","contract":"5","store":["list","get","put","delete","batch","scan"],"search_modes":[{"name":"exact","description":"a case-insensitive substring of one line, the first matching line as the snippet, alike on every driver"}],"optional":["store","store.promote","store.cond"]}"#;

fn scratch(label: &str) -> PathBuf {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("contract5-{label}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join(".contexture/modules")).expect("test setup or child");
    std::fs::create_dir_all(root.join(".contexture/tmp")).expect("test setup or child");
    std::fs::create_dir_all(root.join(".contexture/extensions/storage/drivers"))
        .expect("test setup or child");
    std::fs::write(root.join(".contexture/config"), "record.format: 1\n")
        .expect("test setup or child");
    root
}

#[test]
fn child_helper() {
    let Ok(raw) = std::env::var("CTX_CHILD_ARGS") else {
        return;
    };
    let mode = std::env::var("CTX_CHILD_MODE").unwrap_or_default();
    let args: Vec<OsString> = if raw.is_empty() {
        Vec::new()
    } else {
        raw.split('\n').map(OsString::from).collect()
    };
    let mut out = std::io::stdout();
    let _ = out.write_all(START);
    let _ = out.flush();
    let rc = if mode == "posix" {
        ctx_storage::posix::main(&args)
    } else {
        ctx_storage::resolver::main(&OsString::from("driver-resolver"), &args)
    };
    let _ = out.write_all(END);
    let _ = out.flush();
    std::process::exit(rc);
}

fn between(out: &[u8]) -> Vec<u8> {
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

fn child(sb: &Path, mode: &str, args: &[&str], input: &[u8]) -> (i32, Vec<u8>, Vec<u8>) {
    let mut cmd = Command::new(std::env::current_exe().expect("test setup or child"));
    cmd.args(["--exact", "child_helper", "--quiet", "--nocapture"])
        .current_dir(sb)
        .env("CTX_CHILD_MODE", mode)
        .env("CTX_CHILD_ARGS", args.join("\n"))
        .env("CTX_CEILING_DIRECTORIES", env!("CARGO_TARGET_TMPDIR"))
        .env("TMPDIR", sb.join(".contexture/tmp"))
        .env_remove("CTX_DIR")
        .env_remove("CTX_STORE_WORKSPACE")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut c = cmd.spawn().expect("test setup or child");
    if let Some(mut s) = c.stdin.take() {
        let _ = s.write_all(input);
    }
    let o = c.wait_with_output().expect("test setup or child");
    (o.status.code().unwrap_or(-1), between(&o.stdout), o.stderr)
}

fn s(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

const PLANTED_DRIVER_SOURCE: &str = r#"use std::io::Write;

fn main() {
    if std::env::args().nth(1).as_deref() == Some("capability") {
        let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())) else {
            std::process::exit(2);
        };
        let Ok(bytes) = std::fs::read(dir.join("card")) else {
            std::process::exit(2);
        };
        let mut out = std::io::stdout();
        let _ = out.write_all(&bytes);
        let _ = out.flush();
    } else {
        std::process::exit(2);
    }
}
"#;

/// Compile the planted driver once per test process under the cargo target's temp folder.
fn planted_helper() -> PathBuf {
    static HELPER: Mutex<Option<PathBuf>> = Mutex::new(None);
    let mut guard = HELPER.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(p) = guard.as_ref() {
        return p.clone();
    }
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("contract5-driver-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("test setup or child");
    let out = dir.join(format!("driver{}", ctx_storage::sys::EXE_SUFFIX));
    let src = dir.join("driver.rs");
    std::fs::write(&src, PLANTED_DRIVER_SOURCE).expect("test setup or child");
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| OsString::from("rustc"));
    let status = Command::new(rustc)
        .arg("--edition=2021")
        .arg("-o")
        .arg(&out)
        .arg(&src)
        .status()
        .expect("test setup or child");
    assert!(status.success(), "the planted driver compiled");
    *guard = Some(out.clone());
    out
}

fn planted_driver(sb: &Path, card: &str) {
    let dir = sb.join(".contexture/extensions/storage/drivers/w");
    std::fs::create_dir_all(&dir).expect("test setup or child");
    std::fs::write(dir.join("card"), format!("{card}\n")).expect("test setup or child");
    let p = dir.join(format!("driver{}", ctx_storage::sys::EXE_SUFFIX));
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let tmp = dir.join(format!(".driver.tmp.{}.{n}", std::process::id()));
    std::fs::copy(planted_helper(), &tmp).expect("test setup or child");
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

const SIX: &str = r#"["list","get","put","delete","batch","scan"]"#;
const EXACT: &str = r#"[{"name":"exact","description":"d"}]"#;

// C5-01 [the-engine-r15, the-engine-r19] the posix card declares contract 5, version 5.0.0, six names, exact first
#[test]
fn posix_capability_declares_contract_5_version_5_0_0() {
    let sb = scratch("card");
    let (rc, out, err) = child(&sb, "posix", &["capability"], b"");
    assert_eq!(rc, 0);
    assert_eq!(err, b"");
    assert_eq!(s(&out), format!("{POSIX_CARD}\n"));
    let _ = std::fs::remove_dir_all(&sb);
}

// C5-02 [the-engine-r15, the-engine-r19] the resolver serves the contract 5 card and allows faster modes after exact
#[test]
fn resolver_serves_contract_5_card_and_accepts_faster_modes_after_exact() {
    let sb = scratch("capability");
    planted_driver(&sb, POSIX_CARD);
    let (rc, out, err) = child(&sb, "resolver", &["capability", "w"], b"");
    assert_eq!(rc, 0);
    assert_eq!(err, b"");
    assert_eq!(s(&out), format!("{POSIX_CARD}\n"));
    let card = format!(
        r#"{{"driver":"w","version":"5.0.0","contract":"5","store":{SIX},"search_modes":[{{"name":"exact","description":"d"}},{{"name":"hybrid","description":"faster"}}],"optional":["store","store.promote","store.cond"]}}"#
    );
    planted_driver(&sb, &card);
    let (rc, out, err) = child(&sb, "resolver", &["capability", "w"], b"");
    assert_eq!(rc, 0);
    assert_eq!(err, b"");
    assert_eq!(s(&out), format!("{card}\n"));
    let _ = std::fs::remove_dir_all(&sb);
}

// C5-03 [the-engine-r15] the handshake refusal tails name contract 5 and its rules
#[test]
fn handshake_refusal_tails_name_contract_5() {
    for (card, tail) in [
        (
            format!(r#"{{"driver":"w","version":"4.0.0","contract":"4","store":{SIX},"search_modes":{EXACT}}}"#),
            "declares contract '4', not 5",
        ),
        (
            format!(
                r#"{{"driver":"w","version":"5.0.0","contract":"5","store":{SIX},"functions":["session.list"],"search_modes":{EXACT}}}"#
            ),
            "declares a record function family, which contract 5 does not carry",
        ),
        (
            r#"{"driver":"w","version":"5.0.0","contract":"5","store":[],"search_modes":[{"name":"exact","description":"d"}]}"#.to_string(),
            "declares no store family; contract 5 serves the store family alone",
        ),
        (
            r#"{"driver":"w","version":"5.0.0","contract":"5","store":["list","get","put","delete","batch","scan"],"search_modes":[{"name":"hybrid","description":"x"}]}"#.to_string(),
            "declares the search modes [hybrid], not the exact mode first",
        ),
    ] {
        let sb = scratch("handshake");
        planted_driver(&sb, &card);
        let (rc, out, err) = child(&sb, "resolver", &["capability", "w"], b"");
        assert_eq!(rc, 2);
        assert!(out.is_empty());
        assert_eq!(
            s(&err),
            format!("driver-resolver: ERROR: driver 'w' {tail} (ERR_DRIVER_PROTOCOL)\n")
        );
        let _ = std::fs::remove_dir_all(&sb);
    }
}

// C5-04 [the-engine-r24] the posix driver reports only the plain facts of its store, never a verdict
#[test]
fn posix_driver_reports_plain_health_facts() {
    let sb = scratch("health-facts");
    let dir = sb.join(".contexture/modules/notes");
    std::fs::create_dir_all(&dir).expect("test setup or child");
    std::fs::write(dir.join("data"), "key: <id>\n").expect("test setup or child");
    let (rc, out, err) = child(&sb, "posix", &["storage.health", "notes"], b"");
    assert_eq!(rc, 0);
    assert_eq!(err, b"");
    assert_eq!(
        s(&out),
        "{\"driver\":\"posix\",\"namespace\":\"notes\",\"made\":false,\"readable\":true,\"writable\":true,\"present\":false,\"locked\":false}\n"
    );
    let root = sb.join("notes");
    std::fs::create_dir_all(&root).expect("test setup or child");
    std::fs::write(root.join("a"), "value\n").expect("test setup or child");
    let (rc, out, err) = child(&sb, "posix", &["storage.health", "notes"], b"");
    assert_eq!(rc, 0);
    assert_eq!(err, b"");
    assert_eq!(
        s(&out),
        "{\"driver\":\"posix\",\"namespace\":\"notes\",\"made\":true,\"readable\":true,\"writable\":true,\"present\":true,\"locked\":false}\n"
    );
    let _ = std::fs::remove_dir_all(&sb);
}
