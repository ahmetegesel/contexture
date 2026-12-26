//! Contract 6 conformance at the resolver and driver: the card's contract number, version,
//! six store names in fixed order, search modes exact first with optional faster modes after,
//! optional tokens, the handshake refusal tails naming 6, the driver's plain health facts and
//! storage.healths over several namespaces, the reserved `_decl` and `_trace` areas hidden from
//! list, scan, health presence, leftovers, and sweep, and the storage move refusing a workspace
//! at record format 2 or above until its rework.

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
const POSIX_CARD: &str = r#"{"driver":"posix","version":"6.0.0","contract":"6","store":["list","get","put","delete","batch","scan"],"search_modes":[{"name":"exact","description":"a case-insensitive substring of one line, the first matching line as the snippet, alike on every driver"}],"optional":["store","store.promote","store.cond"]}"#;

fn scratch(label: &str) -> PathBuf {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("contract6-{label}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join(".contexture/modules")).expect("test setup or child");
    std::fs::create_dir_all(root.join(".contexture/tmp")).expect("test setup or child");
    std::fs::create_dir_all(root.join(".contexture/extensions/storage/drivers"))
        .expect("test setup or child");
    std::fs::write(root.join(".contexture/config"), "record.format: 1\n")
        .expect("test setup or child");
    root
}

/// One declared namespace with its data file under `.contexture/modules/<ns>/data`.
fn data_file(sb: &Path, ns: &str, body: &str) {
    let dir = sb.join(".contexture/modules").join(ns);
    std::fs::create_dir_all(&dir).expect("test setup or child");
    std::fs::write(dir.join("data"), body).expect("test setup or child");
}

/// One stored file under the workspace by a relative path, its folders made first.
fn stored(sb: &Path, rel: &str, bytes: &[u8]) {
    let p = sb.join(rel);
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent).expect("test setup or child");
    }
    std::fs::write(&p, bytes).expect("test setup or child");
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
    } else if mode == "mover" {
        let mut it = args.into_iter();
        let argv0 = it.next().unwrap_or_default();
        let rest: Vec<OsString> = it.collect();
        ctx_storage::mover::main(&argv0, &rest)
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

/// The probe driver's store-move entry under a scratch folder: a store-move copy of this test
/// executable beside empty executable core helpers, so the entry's own home check passes and
/// the format refusal runs before any helper is started or any scratch folder is made.
fn move_child(sb: &Path, command: &str) -> (i32, Vec<u8>, Vec<u8>) {
    let dir = sb.join("core");
    std::fs::create_dir_all(&dir).expect("test setup or child");
    for name in ["driver-resolver", "store-data", "store-clear"] {
        let p = dir.join(format!("{name}{}", ctx_storage::sys::EXE_SUFFIX));
        std::fs::write(&p, b"").expect("test setup or child");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perm = std::fs::metadata(&p)
                .expect("test setup or child")
                .permissions();
            perm.set_mode(0o755);
            std::fs::set_permissions(&p, perm).expect("test setup or child");
        }
    }
    let exe = dir.join(format!("store-move{}", ctx_storage::sys::EXE_SUFFIX));
    let _ = std::fs::remove_file(&exe);
    let me = std::env::current_exe().expect("test setup or child");
    if std::fs::hard_link(&me, &exe).is_err() {
        std::fs::copy(&me, &exe).expect("test setup or child");
    }
    let argv0 = s(&ctx_storage::sys::os_bytes(exe.as_os_str()));
    let mut cmd = Command::new(&exe);
    cmd.args(["--exact", "child_helper", "--quiet", "--nocapture"])
        .current_dir(sb)
        .env("PWD", sb)
        .env("CTX_CHILD_MODE", "mover")
        .env(
            "CTX_CHILD_ARGS",
            [argv0.as_str(), command, "posix", "fixture"].join("\n"),
        )
        .env("CTX_CEILING_DIRECTORIES", env!("CARGO_TARGET_TMPDIR"))
        .env("TMPDIR", sb.join(".contexture/tmp"))
        .env_remove("CTX_DIR")
        .env_remove("CTX_STORE_WORKSPACE")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut c = cmd.spawn().expect("test setup or child");
    if let Some(mut s) = c.stdin.take() {
        let _ = s.write_all(b"");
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
        .join(format!("contract6-driver-{}", std::process::id()));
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

// C6-01 [the-engine-r15, the-engine-r19] the posix card declares contract 6, version 6.0.0, six names, exact first
#[test]
fn posix_capability_declares_contract_6_version_6_0_0() {
    let sb = scratch("card");
    let (rc, out, err) = child(&sb, "posix", &["capability"], b"");
    assert_eq!(rc, 0);
    assert_eq!(err, b"");
    assert_eq!(s(&out), format!("{POSIX_CARD}\n"));
    let _ = std::fs::remove_dir_all(&sb);
}

// C6-02 [the-engine-r15, the-engine-r19] the resolver serves the contract 6 card and allows faster modes after exact
#[test]
fn resolver_serves_contract_6_card_and_accepts_faster_modes_after_exact() {
    let sb = scratch("capability");
    planted_driver(&sb, POSIX_CARD);
    let (rc, out, err) = child(&sb, "resolver", &["capability", "w"], b"");
    assert_eq!(rc, 0);
    assert_eq!(err, b"");
    assert_eq!(s(&out), format!("{POSIX_CARD}\n"));
    let card = format!(
        r#"{{"driver":"w","version":"6.0.0","contract":"6","store":{SIX},"search_modes":[{{"name":"exact","description":"d"}},{{"name":"hybrid","description":"faster"}}],"optional":["store","store.promote","store.cond"]}}"#
    );
    planted_driver(&sb, &card);
    let (rc, out, err) = child(&sb, "resolver", &["capability", "w"], b"");
    assert_eq!(rc, 0);
    assert_eq!(err, b"");
    assert_eq!(s(&out), format!("{card}\n"));
    let _ = std::fs::remove_dir_all(&sb);
}

// C6-03 [the-engine-r15] the handshake refusal tails name contract 6 and its rules, and a contract 5 card is refused
#[test]
fn handshake_refusal_tails_name_contract_6() {
    for (card, tail) in [
        (
            format!(r#"{{"driver":"w","version":"5.0.0","contract":"5","store":{SIX},"search_modes":{EXACT}}}"#),
            "declares contract '5', not 6",
        ),
        (
            format!(r#"{{"driver":"w","version":"4.0.0","contract":"4","store":{SIX},"search_modes":{EXACT}}}"#),
            "declares contract '4', not 6",
        ),
        (
            format!(
                r#"{{"driver":"w","version":"6.0.0","contract":"6","store":{SIX},"functions":["session.list"],"search_modes":{EXACT}}}"#
            ),
            "declares a record function family, which contract 6 does not carry",
        ),
        (
            r#"{"driver":"w","version":"6.0.0","contract":"6","store":[],"search_modes":[{"name":"exact","description":"d"}]}"#.to_string(),
            "declares no store family; contract 6 serves the store family alone",
        ),
        (
            r#"{"driver":"w","version":"6.0.0","contract":"6","store":["list","get","put","delete","batch","scan"],"search_modes":[{"name":"hybrid","description":"x"}]}"#.to_string(),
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

// C6-04 [the-engine-r24] the posix driver reports only the plain facts of its store, never a verdict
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

// C6-05 [the-engine-r24] storage.healths answers several namespaces as one plain facts line
// each in the asked order, and the resolver gate refuses its arguments and declarations
#[test]
fn healths_answers_several_namespaces_plain_facts_in_asked_order() {
    let sb = scratch("healths");
    for ns in ["alpha", "notes", "beta"] {
        data_file(&sb, ns, "key: <id>\n");
        std::fs::create_dir_all(sb.join(ns)).expect("test setup or child");
    }
    let line = |ns: &str| {
        format!(
            "{{\"driver\":\"posix\",\"namespace\":\"{ns}\",\"made\":true,\"readable\":true,\"writable\":true,\"present\":false,\"locked\":false}}\n"
        )
    };
    let (rc, out, err) = child(
        &sb,
        "posix",
        &["storage.healths", "beta", "alpha", "notes"],
        b"",
    );
    assert_eq!(rc, 0);
    assert_eq!(err, b"");
    assert_eq!(
        s(&out),
        format!("{}{}{}", line("beta"), line("alpha"), line("notes"))
    );
    for (args, rc_want, stderr) in [
        (
            vec!["storage.healths"],
            1,
            "storage.healths: error: storage.healths takes the namespaces (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            vec!["storage.healths", "notes", "nosuch"],
            1,
            "storage.healths: error: namespace 'nosuch' is declared by no module data file (ERR_ENTITY_NOT_FOUND)\n",
        ),
    ] {
        let (rc, out, err) = child(&sb, "resolver", &args, b"");
        assert_eq!(rc, rc_want, "{}", args.join(" "));
        assert!(out.is_empty(), "{}", args.join(" "));
        assert_eq!(s(&err), stderr, "{}", args.join(" "));
    }
    let _ = std::fs::remove_dir_all(&sb);
}

// C6-06 [the-engine-r24, table 3 1.6] the reserved _decl and _trace areas are hidden from
// list and scan, and a namespace holding only reserved keys reads made true, present false
#[test]
fn reserved_areas_are_hidden_from_list_scan_and_health_presence() {
    let sb = scratch("reserved-hidden");
    data_file(&sb, "notes", "key: <id>\n");
    stored(&sb, "notes/keep", b"v\n");
    stored(&sb, "notes/_decl/notes", b"d\n");
    stored(&sb, "notes/_trace/notes/1", b"t\n");
    data_file(&sb, "only", "key: <id>\n");
    stored(&sb, "only/_decl/only", b"d\n");
    stored(&sb, "only/_trace/only/1", b"t\n");

    let (rc, out, err) = child(&sb, "posix", &["store.list", "notes"], b"");
    assert_eq!((rc, err), (0, Vec::new()));
    assert_eq!(s(&out), "{\"namespace\":\"notes\",\"keys\":[\"keep\"]}\n");
    let (rc, out, err) = child(&sb, "posix", &["store.scan", "notes"], b"");
    assert_eq!((rc, err), (0, Vec::new()));
    assert_eq!(
        s(&out),
        "{\"namespace\":\"notes\",\"items\":[{\"key\":\"keep\",\"value_b64\":\"dgo=\"}]}\n"
    );
    let (rc, out, err) = child(&sb, "posix", &["storage.health", "notes"], b"");
    assert_eq!((rc, err), (0, Vec::new()));
    assert_eq!(
        s(&out),
        "{\"driver\":\"posix\",\"namespace\":\"notes\",\"made\":true,\"readable\":true,\"writable\":true,\"present\":true,\"locked\":false}\n"
    );
    let (rc, out, err) = child(&sb, "posix", &["store.list", "only"], b"");
    assert_eq!((rc, err), (0, Vec::new()));
    assert_eq!(s(&out), "{\"namespace\":\"only\",\"keys\":[]}\n");
    let (rc, out, err) = child(&sb, "posix", &["store.scan", "only"], b"");
    assert_eq!((rc, err), (0, Vec::new()));
    assert_eq!(s(&out), "{\"namespace\":\"only\",\"items\":[]}\n");
    let (rc, out, err) = child(&sb, "posix", &["storage.health", "only"], b"");
    assert_eq!((rc, err), (0, Vec::new()));
    assert_eq!(
        s(&out),
        "{\"driver\":\"posix\",\"namespace\":\"only\",\"made\":true,\"readable\":true,\"writable\":true,\"present\":false,\"locked\":false}\n"
    );
    let _ = std::fs::remove_dir_all(&sb);
}

// C6-07 [table 3 5, 1.6] leftovers and the sweep dry run classify the reserved areas as
// storage's own: never leftovers, never moved, never counted
#[test]
fn leftovers_and_sweep_dry_run_skip_the_reserved_areas() {
    let sb = scratch("reserved-sweep");
    data_file(&sb, "mess", "key: <id>\n");
    stored(&sb, "mess/_decl/mess", b"d\n");
    stored(&sb, "mess/_trace/mess/1", b"t\n");
    stored(&sb, "mess/a/b", b"x\n");

    let (rc, out, err) = child(&sb, "posix", &["storage.leftovers", "mess"], b"");
    assert_eq!((rc, err), (0, Vec::new()));
    let text = s(&out);
    assert!(
        text.contains("\"state\":\"walked\",\"entries\":2,\"keys\":0,\"documents\":0"),
        "{text}"
    );
    assert!(
        text.contains("\"nonkey_folders\":{\"count\":1,\"bytes\":2}"),
        "{text}"
    );
    assert!(
        text.contains("\"stray_files\":{\"count\":0,\"bytes\":0}"),
        "{text}"
    );
    assert!(
        text.contains("\"refused_keys\":{\"count\":0,\"bytes\":0}"),
        "{text}"
    );
    assert!(
        text.contains("\"outside_keys\":{\"count\":0,\"bytes\":0}"),
        "{text}"
    );
    assert!(
        text.contains("\"links\":{\"count\":0,\"bytes\":0}"),
        "{text}"
    );
    assert!(
        text.contains("\"newline_names\":{\"count\":0,\"bytes\":0}"),
        "{text}"
    );

    let (rc, out, err) = child(&sb, "posix", &["storage.sweep", "mess", "--dry-run"], b"");
    assert_eq!((rc, err), (0, Vec::new()));
    let text = s(&out);
    assert!(text.contains("\"dry_run\":true,\"stamp\":null"), "{text}");
    assert!(
        text.contains("\"nonkey_folders\":{\"count\":1,\"bytes\":2}"),
        "{text}"
    );
    assert!(
        text.contains("\"stray_files\":{\"count\":0,\"bytes\":0}"),
        "{text}"
    );
    assert!(
        text.contains("\"refused_keys\":{\"count\":0,\"bytes\":0}"),
        "{text}"
    );
    assert!(text.contains("\"emptied\":0,\"left\":0"), "{text}");
    assert!(
        !sb.join(".contexture/backups").exists(),
        "the dry run moves nothing"
    );
    let _ = std::fs::remove_dir_all(&sb);
}

// C6-08 [table 3 5] the storage move refuses a workspace at record format 2 or above until its
// rework, rc 1 ERR_INVALID_TRANSITION naming the format and the rework
#[test]
fn move_refuses_a_workspace_at_record_format_2_or_above() {
    let sb = scratch("move-format");
    let drawer = sb.join(".contexture");
    let dn = ctx_storage::sys::os_bytes(drawer.as_os_str());
    let render = |result: &Result<(), (i32, &'static str, Vec<u8>)>| -> String {
        let (rc, code, msg) = result.as_ref().expect_err("the format refusal");
        s(&ctx_storage::fail::Refusal::new(*rc, *code, msg).render(b"store-move preflight"))
    };
    std::fs::write(drawer.join("config"), "record.format: 2\n").expect("test setup or child");
    let refused = ctx_storage::mover::format_refusal(&dn);
    assert_eq!(
        refused,
        Err((
            1,
            "ERR_INVALID_TRANSITION",
            b"the storage move does not move a workspace at record format 2 until its rework"
                .to_vec()
        ))
    );
    assert_eq!(
        render(&refused),
        "store-move preflight: error: the storage move does not move a workspace at record format 2 until its rework (ERR_INVALID_TRANSITION)\n"
    );
    std::fs::write(drawer.join("config"), "record.format: 3\n").expect("test setup or child");
    let refused = ctx_storage::mover::format_refusal(&dn);
    assert_eq!(
        refused,
        Err((
            1,
            "ERR_INVALID_TRANSITION",
            b"the storage move does not move a workspace at record format 3 until its rework"
                .to_vec()
        ))
    );
    assert_eq!(
        render(&refused),
        "store-move preflight: error: the storage move does not move a workspace at record format 3 until its rework (ERR_INVALID_TRANSITION)\n"
    );
    std::fs::write(drawer.join("config"), "record.format: 1\n").expect("test setup or child");
    assert_eq!(ctx_storage::mover::format_refusal(&dn), Ok(()));
    let _ = std::fs::remove_dir_all(&sb);
}

// C6-08 [table 3 5] the storage move's own entry applies the format refusal to every command:
// preflight and copy at record format 2 exit rc 1 with the exact line and make no scratch folder
#[test]
fn move_entry_refuses_record_format_2_before_scratch() {
    let sb = scratch("move-format-entry");
    std::fs::write(sb.join(".contexture/config"), "record.format: 2\n")
        .expect("test setup or child");
    for (cmd, label) in [
        ("preflight", "store-move preflight"),
        ("copy", "store-move copy"),
    ] {
        let (rc, out, err) = move_child(&sb, cmd);
        assert_eq!(rc, 1, "{label}");
        assert_eq!(out, b"", "{label}");
        assert_eq!(
            s(&err),
            format!("{label}: error: the storage move does not move a workspace at record format 2 until its rework (ERR_INVALID_TRANSITION)\n")
        );
        assert!(
            !sb.join(".contexture/tmp/store-move").exists(),
            "{label} made no scratch folder"
        );
    }
    let _ = std::fs::remove_dir_all(&sb);
}

// C6-11 [table 3 5, 1.6] the posix driver serves a reserved prefix listing asked through the
// record path while a normal list keeps hiding the reserved areas whole
#[test]
fn posix_list_serves_a_reserved_prefix_and_hides_reserved_areas_from_normal_listing() {
    let sb = scratch("reserved-prefix-list");
    data_file(&sb, "notes", "key: <id>\n");
    stored(&sb, "notes/keep", b"v\n");
    stored(&sb, "notes/_decl/notes", b"d\n");
    stored(&sb, "notes/_trace/notes/1", b"t\n");
    stored(&sb, "notes/_trace/notes/2", b"u\n");
    stored(&sb, "notes/_trace/other/1", b"o\n");

    let (rc, out, err) = child(&sb, "posix", &["store.list", "notes"], b"");
    assert_eq!((rc, err), (0, Vec::new()));
    assert_eq!(s(&out), "{\"namespace\":\"notes\",\"keys\":[\"keep\"]}\n");
    let (rc, out, err) = child(&sb, "posix", &["store.list", "notes", "_trace/notes/"], b"");
    assert_eq!((rc, err), (0, Vec::new()));
    assert_eq!(
        s(&out),
        "{\"namespace\":\"notes\",\"keys\":[\"_trace/notes/1\",\"_trace/notes/2\"]}\n"
    );
    let (rc, out, err) = child(&sb, "posix", &["store.list", "notes", "_decl/"], b"");
    assert_eq!((rc, err), (0, Vec::new()));
    assert_eq!(
        s(&out),
        "{\"namespace\":\"notes\",\"keys\":[\"_decl/notes\"]}\n"
    );
    let (rc, out, err) = child(
        &sb,
        "posix",
        &["store.list", "notes", "_trace/missing/"],
        b"",
    );
    assert_eq!((rc, err), (0, Vec::new()));
    assert_eq!(s(&out), "{\"namespace\":\"notes\",\"keys\":[]}\n");
    let _ = std::fs::remove_dir_all(&sb);
}
