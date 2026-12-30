//! Resolver front-door tests: the four store rules applied at storage's one checkpoint for every
//! caller, before any driver runs, with today's exact bytes.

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

fn scratch(label: &str) -> PathBuf {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("resolver-door-{label}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join(".contexture/modules")).expect("test setup or child");
    std::fs::create_dir_all(root.join(".contexture/tmp")).expect("test setup or child");
    std::fs::create_dir_all(root.join(".contexture/extensions/storage/drivers"))
        .expect("test setup or child");
    std::fs::write(root.join(".contexture/config"), "record.format: 1\n")
        .expect("test setup or child");
    root
}

fn data_file(sb: &Path, ns: &str, text: &str) -> PathBuf {
    let dir = sb.join(".contexture/modules").join(ns);
    std::fs::create_dir_all(&dir).expect("test setup or child");
    let p = dir.join("data");
    std::fs::write(&p, text).expect("test setup or child");
    p
}

const FAKE_POSIX_SOURCE: &str = r#"use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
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
        "capability"
        | "store.list"
        | "store.scan"
        | "storage.health"
        | "storage.healths"
        | "store.get"
        | "store.put"
        | "store.delete"
        | "store.batch" => run(&d, &method),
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
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("resolver-door-fake-driver-{}", std::process::id()));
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

/// A fake extension driver answering the methods under test from files beside it, configured as
/// the workspace's driver so the resolver starts it as a child after its handshake.
fn fake_posix(sb: &Path, files: &[(&str, &[u8])]) {
    let dir = sb.join(".contexture/extensions/storage/drivers/fake");
    let data = sb.join(".contexture/extensions/storage/drivers/fake/driver.d");
    std::fs::create_dir_all(&dir).expect("test setup or child");
    std::fs::create_dir_all(&data).expect("test setup or child");
    std::fs::write(
        sb.join(".contexture/config"),
        "record.format: 1\nstorage.driver: fake\n",
    )
    .expect("test setup or child");
    if !files.iter().any(|(name, _)| *name == "capability.out") {
        std::fs::write(
            data.join("capability.out"),
            b"{\"driver\":\"fake\",\"version\":\"6.0.0\",\"contract\":\"6\",\"store\":[\"list\",\"get\",\"put\",\"delete\",\"batch\",\"scan\"],\"search_modes\":[{\"name\":\"exact\",\"description\":\"d\"}],\"optional\":[\"store\",\"store.promote\",\"store.cond\"]}\n",
        )
        .expect("test setup or child");
    }
    for (name, bytes) in files {
        std::fs::write(data.join(name), bytes).expect("test setup or child");
    }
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

#[test]
fn door_child() {
    let Ok(raw) = std::env::var("CTX_DOOR_ARGS") else {
        return;
    };
    let args: Vec<OsString> = if raw.is_empty() {
        Vec::new()
    } else {
        raw.split('\n').map(OsString::from).collect()
    };
    let mut out = std::io::stdout();
    let _ = out.write_all(START);
    let _ = out.flush();
    let rc = ctx_storage::resolver::main(&OsString::from("driver-resolver"), &args);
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

fn resolver(sb: &Path, args: &[&str], input: &[u8]) -> (i32, Vec<u8>, Vec<u8>) {
    let mut cmd = Command::new(std::env::current_exe().expect("test setup or child"));
    cmd.args(["--exact", "door_child", "--quiet", "--nocapture"])
        .current_dir(sb)
        .env("CTX_DOOR_ARGS", args.join("\n"))
        .env("CTX_CEILING_DIRECTORIES", env!("CARGO_TARGET_TMPDIR"))
        .env("TMPDIR", sb.join(".contexture/tmp"))
        .env_remove("CTX_DIR")
        .env_remove("CTX_STORE_WORKSPACE")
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

fn s(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

fn b64(v: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut o = String::new();
    for c in v.chunks(3) {
        let n = (u32::from(c[0]) << 16)
            | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
            | u32::from(*c.get(2).unwrap_or(&0));
        o.push(T[(n >> 18) as usize & 63] as char);
        o.push(T[(n >> 12) as usize & 63] as char);
        o.push(if c.len() > 1 {
            T[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        o.push(if c.len() > 2 {
            T[n as usize & 63] as char
        } else {
            '='
        });
    }
    o
}

// RD-01 [the-engine-r-kvr01, modules-r10] the key pattern gate refuses at the front door, malformed first
#[test]
fn the_key_pattern_gate_refuses_malformed_then_pattern() {
    let sb = scratch("key-pattern");
    data_file(&sb, "probe", "key: <a>/<b>\n");
    let (rc, out, err) = resolver(&sb, &["store.put", "probe", ".x"], b"v\n");
    assert_eq!(rc, 1);
    assert!(out.is_empty());
    assert_eq!(
        s(&err),
        "store.put: error: malformed key '.x' (ERR_INVALID_ARGUMENT)\n"
    );
    let (rc, out, err) = resolver(&sb, &["store.put", "probe", "a"], b"v\n");
    assert_eq!(rc, 1);
    assert!(out.is_empty());
    assert_eq!(
        s(&err),
        "store.put: error: key 'a' does not match the namespace pattern '<a>/<b>' (ERR_INVALID_ARGUMENT)\n"
    );
    // malformed before pattern across a batched get: the malformed key still refuses first
    let (rc, out, err) = resolver(&sb, &["store.get", "probe", "a", ".x"], b"");
    assert_eq!(rc, 1);
    assert!(out.is_empty());
    assert_eq!(
        s(&err),
        "store.get: error: malformed key '.x' (ERR_INVALID_ARGUMENT)\n"
    );
    let _ = std::fs::remove_dir_all(&sb);
}

// RD-02 [the-engine-r-kvr01] the batch gate frames the pattern refusal by its action
#[test]
fn the_batch_gate_frames_a_pattern_refusal() {
    let sb = scratch("batch-pattern");
    data_file(&sb, "probe", "key: <a>/<b>\n");
    let payload = b"action=put\nkey=a/b\nvalue_b64=eA==\naction=put\nkey=bad\nvalue_b64=eA==\n";
    let (rc, out, err) = resolver(&sb, &["store.batch", "probe"], payload);
    assert_eq!(rc, 1);
    assert!(out.is_empty());
    assert_eq!(
        s(&err),
        "store.batch: error: action 2 (put 'bad'): key 'bad' does not match the namespace pattern '<a>/<b>' (ERR_INVALID_ARGUMENT)\n"
    );
    // malformed before pattern across batch actions: the malformed action still refuses first
    let payload = b"action=put\nkey=bad\nvalue_b64=eA==\naction=put\nkey=.x\nvalue_b64=eA==\n";
    let (rc, out, err) = resolver(&sb, &["store.batch", "probe"], payload);
    assert_eq!(rc, 1);
    assert!(out.is_empty());
    assert_eq!(
        s(&err),
        "store.batch: error: action 2 (put '.x'): malformed key '.x' (ERR_INVALID_ARGUMENT)\n"
    );
    let _ = std::fs::remove_dir_all(&sb);
}

// RD-03 [modules-r10, the-engine-r24] the declaration gate refuses malformed, undeclared, and unreadable
#[test]
fn the_declaration_gate_refuses_its_lines() {
    let sb = scratch("declaration");
    data_file(&sb, "probe", "key: <a>/<b>\nmode: fast\n");
    let (rc, out, err) = resolver(&sb, &["store.list", "probe"], b"");
    assert_eq!(rc, 1);
    assert!(out.is_empty());
    assert_eq!(
        s(&err),
        "store.list: error: unknown field 'mode' in the data file (ERR_INVALID_ARGUMENT)\n"
    );
    let (rc, out, err) = resolver(&sb, &["store.list", "nosuch"], b"");
    assert_eq!(rc, 1);
    assert!(out.is_empty());
    assert_eq!(
        s(&err),
        "store.list: error: namespace 'nosuch' is declared by no module data file (ERR_ENTITY_NOT_FOUND)\n"
    );
    let (rc, out, err) = resolver(&sb, &["store.list", "Bad!"], b"");
    assert_eq!(rc, 1);
    assert!(out.is_empty());
    assert_eq!(
        s(&err),
        "store.list: error: malformed namespace 'Bad!' (ERR_INVALID_ARGUMENT)\n"
    );
    let _ = std::fs::remove_dir_all(&sb);
}

#[cfg(unix)]
// RD-04 [modules-r10, the-engine-r24] an unreadable declaration file refuses rc 2 ERR_STORAGE_READ
#[test]
fn the_declaration_gate_refuses_an_unreadable_file() {
    use std::os::unix::fs::PermissionsExt;
    let sb = scratch("declaration-unreadable");
    let p = data_file(&sb, "notes", "key: <id>\n");
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o000))
        .expect("test setup or child");
    let readable = std::fs::read(&p).is_ok();
    let r = resolver(&sb, &["store.list", "notes"], b"");
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o644))
        .expect("test setup or child");
    if !readable {
        assert_eq!(r.0, 2);
        assert!(r.1.is_empty());
        assert_eq!(
            s(&r.2),
            "store.list: error: the data file of namespace 'notes' cannot be read (ERR_STORAGE_READ)\n"
        );
    }
    let _ = std::fs::remove_dir_all(&sb);
}

// RD-05 [the-engine-r-kvr01, the-engine-r19] list and scan keys are filtered at the front door
#[test]
fn list_and_scan_filter_raw_keys_at_the_door() {
    let sb = scratch("list-scan");
    data_file(&sb, "docs", "root: docs\nsuffix: .md\nkey: <repo>/<slug>\n");
    fake_posix(
        &sb,
        &[
            (
                "store.list.out",
                b"{\"namespace\":\"docs\",\"keys\":[\"badkey\",\"workspace/a\",\"workspace/b\"]}\n",
            ),
            (
                "store.scan.out",
                b"{\"namespace\":\"docs\",\"items\":[{\"key\":\"badkey\",\"value_b64\":\"eA==\"},{\"key\":\"workspace/a\",\"value_b64\":\"eQ==\"}]}\n",
            ),
        ],
    );
    let (rc, out, err) = resolver(&sb, &["store.list", "docs"], b"");
    assert_eq!(rc, 0);
    assert_eq!(err, b"");
    assert_eq!(
        s(&out),
        "{\"namespace\":\"docs\",\"keys\":[\"workspace/a\",\"workspace/b\"]}\n"
    );
    let (rc, out, err) = resolver(&sb, &["store.scan", "docs"], b"");
    assert_eq!(rc, 0);
    assert_eq!(err, b"");
    assert_eq!(
        s(&out),
        "{\"namespace\":\"docs\",\"items\":[{\"key\":\"workspace/a\",\"value_b64\":\"eQ==\"}]}\n"
    );
    let _ = std::fs::remove_dir_all(&sb);
}

// RD-10 [the-engine-r-mov01, the-engine-r19] move-list answers the raw driver listing for the move engine
#[test]
fn move_list_answers_the_raw_driver_listing_for_the_move_engine() {
    let sb = scratch("move-list");
    data_file(&sb, "docs", "root: docs\nsuffix: .md\nkey: <repo>/<slug>\n");
    let raw = b"{\"namespace\":\"docs\",\"keys\":[\"badkey\",\"workspace/a\",\"workspace/b\"]}\n";
    fake_posix(&sb, &[("store.list.out", raw)]);
    let (rc, out, err) = resolver(&sb, &["store.list", "docs"], b"");
    assert_eq!(rc, 0);
    assert_eq!(err, b"");
    assert_eq!(
        s(&out),
        "{\"namespace\":\"docs\",\"keys\":[\"workspace/a\",\"workspace/b\"]}\n"
    );
    let (rc, out, err) = resolver(&sb, &["move-list", "docs"], b"");
    assert_eq!(rc, 0);
    assert_eq!(err, b"");
    assert_eq!(
        s(&out),
        "{\"namespace\":\"docs\",\"keys\":[\"badkey\",\"workspace/a\",\"workspace/b\"]}\n"
    );
    let _ = std::fs::remove_dir_all(&sb);
}

// RD-06 [the-engine-r27, modules-r10] exact search runs in the door over scan values with its notice label
#[test]
fn search_answers_exactly_over_scan_values_with_its_notice_label() {
    let sb = scratch("search");
    data_file(&sb, "docs", "root: docs\nsuffix: .md\nkey: <repo>/<slug>\n");
    let scan = format!(
        "{{\"namespace\":\"docs\",\"items\":[{{\"key\":\"badkey\",\"value_b64\":\"{}\"}},{{\"key\":\"workspace/x\",\"value_b64\":\"{}\"}},{{\"key\":\"workspace/y\",\"value_b64\":\"{}\"}}]}}\n",
        b64(b"needle hidden\n"),
        b64(b"a line\n  NEEDLE  line  \n"),
        b64(b"nothing here\n")
    );
    fake_posix(
        &sb,
        &[
            ("store.scan.out", scan.as_bytes()),
            (
                "store.scan.err",
                b"store.scan: notice: namespace 'docs' was read from its deprecated fallback root\n",
            ),
        ],
    );
    let (rc, out, err) = resolver(
        &sb,
        &["store.search", "docs", "exact", "20"],
        b"query=needle\n",
    );
    assert_eq!(rc, 0);
    assert_eq!(
        s(&err),
        "store.search: notice: namespace 'docs' was read from its deprecated fallback root\n"
    );
    assert_eq!(
        s(&out),
        "{\"namespace\":\"docs\",\"query\":\"needle\",\"mode\":\"exact\",\"total_matches\":1,\"results\":[{\"key\":\"workspace/x\",\"entity_type\":\"document\",\"entity_id\":\"workspace/x\",\"section\":\"body\",\"snippet\":\"NEEDLE  line\",\"score\":0}]}\n"
    );
    let _ = std::fs::remove_dir_all(&sb);
}

// RD-07 [the-engine-r27] the section clash stays double framed and writes no answer
#[test]
fn search_section_clash_keeps_its_double_frame() {
    let sb = scratch("search-clash");
    data_file(
        &sb,
        "clash",
        "key: <a>/<b>\nsuffix: .md\ndocument: <a>/<b> one doc -\ndocument: x/<b> two doc @h\n",
    );
    let scan = format!(
        "{{\"namespace\":\"clash\",\"items\":[{{\"key\":\"x/y\",\"value_b64\":\"{}\"}}]}}\n",
        b64(b"a line\n")
    );
    fake_posix(&sb, &[("store.scan.out", scan.as_bytes())]);
    let (rc, out, err) = resolver(
        &sb,
        &["store.search", "clash", "exact", "20"],
        b"query=line\n",
    );
    assert_eq!(rc, 1);
    assert!(out.is_empty());
    assert_eq!(
        s(&err),
        "store.search: error: store.search: error: key 'x/y' matches document rules with different sections (ERR_INVALID_ARGUMENT)\n"
    );
    let _ = std::fs::remove_dir_all(&sb);
}

// RD-08 [the-engine-r8, the-engine-r27] the search gate refuses a mode it does not register and an empty query
#[test]
fn search_refuses_its_mode_and_query_lines() {
    let sb = scratch("search-mode");
    data_file(&sb, "docs", "root: docs\nsuffix: .md\nkey: <repo>/<slug>\n");
    let card = b"{\"driver\":\"posix\",\"version\":\"6.0.0\",\"contract\":\"6\",\"store\":[\"list\",\"get\",\"put\",\"delete\",\"batch\",\"scan\"],\"search_modes\":[{\"name\":\"exact\",\"description\":\"d\"}],\"optional\":[\"store\"]}\n";
    fake_posix(&sb, &[("capability.out", card)]);
    let (rc, out, err) = resolver(&sb, &["store.search", "docs", "hybrid", "5"], b"query=x\n");
    assert_eq!(rc, 1);
    assert!(out.is_empty());
    assert_eq!(
        s(&err),
        "store.search: error: mode 'hybrid' is not registered; registered modes: exact (ERR_CAPABILITY_UNSUPPORTED)\n"
    );
    let (rc, out, err) = resolver(&sb, &["store.search", "docs", "exact", "20"], b"");
    assert_eq!(rc, 1);
    assert!(out.is_empty());
    assert_eq!(
        s(&err),
        "store.search: error: missing the query payload (ERR_INVALID_ARGUMENT)\n"
    );
    let (rc, out, err) = resolver(&sb, &["store.search", "docs", "exact", "abc"], b"query=x\n");
    assert_eq!(rc, 1);
    assert!(out.is_empty());
    assert_eq!(
        s(&err),
        "store.search: error: --limit takes a number, 0 for every result: 'abc' (ERR_INVALID_ARGUMENT)\n"
    );
    let _ = std::fs::remove_dir_all(&sb);
}

// RD-09 [the-engine-r24] health renders the verdict and detail from the driver's plain facts
#[test]
fn health_turns_plain_facts_into_the_exact_verdict() {
    let sb = scratch("health");
    data_file(&sb, "docs", "root: docs\nsuffix: .md\nkey: <repo>/<slug>\n");
    let facts = b"{\"driver\":\"posix\",\"namespace\":\"docs\",\"made\":true,\"readable\":true,\"writable\":true,\"present\":true,\"locked\":false}\n";
    fake_posix(&sb, &[("storage.health.out", facts)]);
    let (rc, out, err) = resolver(&sb, &["storage.health", "docs"], b"");
    assert_eq!(rc, 0);
    assert_eq!(err, b"");
    assert_eq!(
        s(&out),
        "{\"driver\":\"posix\",\"health\":\"ok\",\"detail\":\"the storage layer is writable and unlocked for the namespace\",\"store\":\"present\"}\n"
    );
    let locked = b"{\"driver\":\"posix\",\"namespace\":\"docs\",\"made\":true,\"readable\":true,\"writable\":true,\"present\":true,\"locked\":true}\n";
    std::fs::write(
        sb.join(".contexture/extensions/storage/drivers/fake/driver.d/storage.health.out"),
        locked,
    )
    .expect("test setup or child");
    let (rc, out, err) = resolver(&sb, &["storage.health", "docs"], b"");
    assert_eq!(rc, 0);
    assert_eq!(err, b"");
    assert_eq!(
        s(&out),
        "{\"driver\":\"posix\",\"health\":\"locked\",\"detail\":\"the storage layer's namespace 'docs' is locked by a writer\",\"store\":\"present\"}\n"
    );
    let (rc, out, err) = resolver(&sb, &["storage.health"], b"");
    assert_eq!(rc, 1);
    assert!(out.is_empty());
    assert_eq!(
        s(&err),
        "storage.health: error: storage.health takes the namespace (ERR_INVALID_ARGUMENT)\n"
    );
    let _ = std::fs::remove_dir_all(&sb);
}

// RD-11 [the-engine-r24, the-engine-r-mvf01] storage.healths passes every asked namespace's
// plain facts lines through unread, and stays a read under a live storage moving freeze
#[test]
fn healths_answers_every_asked_namespace_as_plain_facts_lines() {
    let sb = scratch("healths");
    data_file(&sb, "docs", "root: docs\nsuffix: .md\nkey: <repo>/<slug>\n");
    data_file(&sb, "notes", "root: notes\nkey: <id>\n");
    let first = b"{\"driver\":\"posix\",\"namespace\":\"docs\",\"made\":true,\"readable\":true,\"writable\":true,\"present\":true,\"locked\":false}\n";
    let second = b"{\"driver\":\"posix\",\"namespace\":\"notes\",\"made\":true,\"readable\":true,\"writable\":true,\"present\":false,\"locked\":true}\n";
    let mut answer = first.to_vec();
    answer.extend_from_slice(second);
    fake_posix(&sb, &[("storage.healths.out", &answer)]);
    let (rc, out, err) = resolver(&sb, &["storage.healths", "docs", "notes"], b"");
    assert_eq!(rc, 0);
    assert_eq!(err, b"");
    assert_eq!(out, answer);
    let lock = sb.join(".contexture/tmp/locks/storage-moving");
    std::fs::create_dir_all(&lock).expect("test setup or child");
    let (rc, out, err) = resolver(&sb, &["storage.healths", "docs", "notes"], b"");
    assert_eq!(rc, 0, "storage.healths is a read under the freeze");
    assert_eq!(err, b"");
    assert_eq!(out, answer);
    let _ = std::fs::remove_dir_all(&sb);
}

// RD-12 [the-engine-r24] the healths gate refuses its arguments and every namespace's
// declaration under its own label before any driver runs
#[test]
fn healths_gate_refuses_its_arguments_and_declarations_under_its_label() {
    let sb = scratch("healths-gate");
    data_file(&sb, "docs", "root: docs\nsuffix: .md\nkey: <repo>/<slug>\n");
    data_file(&sb, "probe", "key: <a>/<b>\nmode: fast\n");
    fake_posix(
        &sb,
        &[(
            "storage.healths.out",
            b"{\"driver\":\"posix\",\"namespace\":\"docs\",\"made\":true,\"readable\":true,\"writable\":true,\"present\":false,\"locked\":false}\n",
        )],
    );
    for (args, rc_want, line) in [
        (
            vec!["storage.healths"],
            1,
            "storage.healths: error: storage.healths takes the namespaces (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            vec!["storage.healths", "docs", "nosuch"],
            1,
            "storage.healths: error: namespace 'nosuch' is declared by no module data file (ERR_ENTITY_NOT_FOUND)\n",
        ),
        (
            vec!["storage.healths", "Bad!"],
            1,
            "storage.healths: error: malformed namespace 'Bad!' (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            vec!["storage.healths", "docs", "probe"],
            1,
            "storage.healths: error: unknown field 'mode' in the data file (ERR_INVALID_ARGUMENT)\n",
        ),
    ] {
        let (rc, out, err) = resolver(&sb, &args, b"");
        assert_eq!(rc, rc_want, "{}", args.join(" "));
        assert!(out.is_empty(), "{}", args.join(" "));
        assert_eq!(s(&err), line, "{}", args.join(" "));
    }
    let _ = std::fs::remove_dir_all(&sb);
}

// RD-13 the record path admits reserved keys while plain store paths keep the strict key rule
#[test]
fn the_record_path_admits_reserved_areas_while_plain_store_paths_stay_strict() {
    let sb = scratch("record-path");
    data_file(&sb, "probe", "key: <a>/<b>\n");
    fake_posix(&sb, &[("store.put.rc", b"0\n"), ("store.batch.rc", b"0\n")]);
    // a plain store put of a reserved key still refuses malformed
    let (rc, out, err) = resolver(&sb, &["store.put", "probe", "_decl/x"], b"v\n");
    assert_eq!(rc, 1);
    assert!(out.is_empty());
    assert_eq!(
        s(&err),
        "store.put: error: malformed key '_decl/x' (ERR_INVALID_ARGUMENT)\n"
    );
    // the record path's put admits it under either reserved area
    let (rc, _out, err) = resolver(&sb, &["record.put", "probe", "_decl/x"], b"v\n");
    assert_eq!(rc, 0);
    assert_eq!(err, b"");
    let (rc, _out, err) = resolver(&sb, &["record.put", "probe", "_trace/a/b"], b"v\n");
    assert_eq!(rc, 0);
    assert_eq!(err, b"");
    // the record path still refuses a reserved key breaking the cap or holding an empty segment
    let (rc, out, err) = resolver(&sb, &["record.put", "probe", "_decl//x"], b"v\n");
    assert_eq!(rc, 1);
    assert!(out.is_empty());
    assert_eq!(
        s(&err),
        "store.put: error: malformed key '_decl//x' (ERR_INVALID_ARGUMENT)\n"
    );
    let long = format!("_trace/{}", "a".repeat(600));
    let (rc, out, err) = resolver(&sb, &["record.put", "probe", &long], b"v\n");
    assert_eq!(rc, 1);
    assert!(out.is_empty());
    assert_eq!(
        s(&err),
        format!("store.put: error: malformed key '{long}' (ERR_INVALID_ARGUMENT)\n")
    );
    // the record path keeps the namespace pattern for a module key
    let (rc, out, err) = resolver(&sb, &["record.put", "probe", "a"], b"v\n");
    assert_eq!(rc, 1);
    assert!(out.is_empty());
    assert_eq!(
        s(&err),
        "store.put: error: key 'a' does not match the namespace pattern '<a>/<b>' (ERR_INVALID_ARGUMENT)\n"
    );
    // a plain store get of a reserved key refuses; the record path's get admits it
    let (rc, out, err) = resolver(&sb, &["store.get", "probe", "_decl/x"], b"");
    assert_eq!(rc, 1);
    assert!(out.is_empty());
    assert_eq!(
        s(&err),
        "store.get: error: malformed key '_decl/x' (ERR_INVALID_ARGUMENT)\n"
    );
    let (rc, out, err) = resolver(&sb, &["record.get", "probe", "_trace/a/b"], b"");
    assert_eq!(rc, 0);
    assert_eq!(err, b"");
    assert!(out.is_empty());
    let (rc, out, err) = resolver(&sb, &["record.get", "probe", "a"], b"");
    assert_eq!(rc, 1);
    assert!(out.is_empty());
    assert_eq!(
        s(&err),
        "store.get: error: key 'a' does not match the namespace pattern '<a>/<b>' (ERR_INVALID_ARGUMENT)\n"
    );
    // a batch carrying reserved keys: plain store.batch refuses, record.batch admits
    let wire = b"action=put\nkey=_trace/a/b\nvalue_b64=QQ==\nif-match=absent\naction=put\nkey=_decl/x\nvalue_b64=QQ==\nif-match=absent\n";
    let (rc, out, err) = resolver(&sb, &["store.batch", "probe"], wire);
    assert_eq!(rc, 1);
    assert!(out.is_empty());
    assert_eq!(
        s(&err),
        "store.batch: error: action 1 (put '_trace/a/b'): malformed key '_trace/a/b' (ERR_INVALID_ARGUMENT)\n"
    );
    let (rc, out, err) = resolver(&sb, &["record.batch", "probe"], wire);
    assert_eq!(rc, 0);
    assert_eq!(err, b"");
    assert!(out.is_empty());
    // record.batch still refuses a reserved key with an empty segment and a non-reserved pattern miss
    let bad = b"action=put\nkey=_decl//x\nvalue_b64=QQ==\n";
    let (rc, out, err) = resolver(&sb, &["record.batch", "probe"], bad);
    assert_eq!(rc, 1);
    assert!(out.is_empty());
    assert_eq!(
        s(&err),
        "store.batch: error: action 1 (put '_decl//x'): malformed key '_decl//x' (ERR_INVALID_ARGUMENT)\n"
    );
    let miss = b"action=put\nkey=a\nvalue_b64=QQ==\n";
    let (rc, out, err) = resolver(&sb, &["record.batch", "probe"], miss);
    assert_eq!(rc, 1);
    assert!(out.is_empty());
    assert_eq!(
        s(&err),
        "store.batch: error: action 1 (put 'a'): key 'a' does not match the namespace pattern '<a>/<b>' (ERR_INVALID_ARGUMENT)\n"
    );
    let _ = std::fs::remove_dir_all(&sb);
}

// RD-13b the record path's reserved keys keep the namespace suffix rule on every non-last segment
#[test]
fn reserved_keys_refuse_the_namespace_suffix_on_non_last_segments_on_the_record_path() {
    let sb = scratch("record-suffix");
    data_file(&sb, "probe", "root: probe\nsuffix: .md\nkey: <p...>\n");
    fake_posix(
        &sb,
        &[
            ("store.put.rc", b"0\n"),
            ("store.list.out", b"{\"namespace\":\"probe\",\"keys\":[]}\n"),
        ],
    );
    let conflict = "_decl/a/b.md/c";
    let (rc, out, err) = resolver(&sb, &["record.put", "probe", conflict], b"v\n");
    assert_eq!(rc, 1);
    assert!(out.is_empty());
    assert_eq!(
        s(&err),
        format!("store.put: error: malformed key '{conflict}' (ERR_INVALID_ARGUMENT)\n")
    );
    let (rc, out, err) = resolver(&sb, &["record.get", "probe", conflict], b"");
    assert_eq!(rc, 1);
    assert!(out.is_empty());
    assert_eq!(
        s(&err),
        format!("store.get: error: malformed key '{conflict}' (ERR_INVALID_ARGUMENT)\n")
    );
    let wire = b"action=put\nkey=_decl/a/b.md/c\nvalue_b64=QQ==\nif-match=absent\n";
    let (rc, out, err) = resolver(&sb, &["record.batch", "probe"], wire);
    assert_eq!(rc, 1);
    assert!(out.is_empty());
    assert_eq!(
        s(&err),
        format!("store.batch: error: action 1 (put '{conflict}'): malformed key '{conflict}' (ERR_INVALID_ARGUMENT)\n")
    );
    let (rc, out, err) = resolver(&sb, &["record.list", "probe", "_decl/a/b.md/"], b"");
    assert_eq!(rc, 1);
    assert!(out.is_empty());
    assert_eq!(
        s(&err),
        "store.list: error: malformed key prefix '_decl/a/b.md/' (ERR_INVALID_ARGUMENT)\n"
    );
    // a last segment carrying the suffix before the storage suffix still holds
    let (rc, _out, err) = resolver(&sb, &["record.put", "probe", "_decl/a/b.md"], b"v\n");
    assert_eq!(rc, 0);
    assert_eq!(err, b"");
    let _ = std::fs::remove_dir_all(&sb);
}

// RD-14 [table 3 5, 1.6] the record path lists reserved prefixes while the plain store path
// keeps the strict prefix refusal and the door filter admits reserved keys only on that path
#[test]
fn the_record_path_lists_reserved_prefixes_while_plain_store_paths_refuse_them() {
    let sb = scratch("record-list");
    data_file(&sb, "probe", "key: <a>/<b>\n");
    fake_posix(
        &sb,
        &[(
            "store.list.out",
            b"{\"namespace\":\"probe\",\"keys\":[\"_trace/u/finding/F/1\",\"a/b\",\"_trace/u//x\"]}\n",
        )],
    );
    let (rc, out, err) = resolver(&sb, &["store.list", "probe", "_trace/u/finding/F/"], b"");
    assert_eq!(rc, 1);
    assert!(out.is_empty());
    assert_eq!(
        s(&err),
        "store.list: error: malformed key prefix '_trace/u/finding/F/' (ERR_INVALID_ARGUMENT)\n"
    );
    let (rc, out, err) = resolver(&sb, &["store.list", "probe", "_decl/"], b"");
    assert_eq!(rc, 1);
    assert!(out.is_empty());
    assert_eq!(
        s(&err),
        "store.list: error: malformed key prefix '_decl/' (ERR_INVALID_ARGUMENT)\n"
    );
    for prefix in ["_trace/u/finding/F/", "_decl/"] {
        let (rc, out, err) = resolver(&sb, &["record.list", "probe", prefix], b"");
        assert_eq!(rc, 0, "{prefix}");
        assert_eq!(err, b"", "{prefix}");
        assert_eq!(
            s(&out),
            "{\"namespace\":\"probe\",\"keys\":[\"_trace/u/finding/F/1\",\"a/b\"]}\n",
            "{prefix}"
        );
    }
    let (rc, out, err) = resolver(&sb, &["record.list", "probe", "_trace/u//x/"], b"");
    assert_eq!(rc, 1);
    assert!(out.is_empty());
    assert_eq!(
        s(&err),
        "store.list: error: malformed key prefix '_trace/u//x/' (ERR_INVALID_ARGUMENT)\n"
    );
    let _ = std::fs::remove_dir_all(&sb);
}
