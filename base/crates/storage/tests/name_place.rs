//! The product file driver's internal name and place values: `ctx_storage::posix::main` takes
//! the name `posix` and no place and reads no environment value, while the direct `main_named`
//! helper is called with the values, the capability card and health, leftovers and sweep names,
//! the place-prefixed declared root and fallback root, `storage.place`, the sweep's guard over
//! another namespace's root, and `move_own`'s target name; with the values unset the core entry
//! prints and stores today's exact posix bytes and paths, and after it.

#![cfg(test)]

use std::ffi::OsString;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT: AtomicUsize = AtomicUsize::new(0);

const START: &[u8] = b"\x1eNAME_PLACE_START\x1e\n";
const END: &[u8] = b"\x1eNAME_PLACE_END\x1e\n";
const POSIX_CARD: &str = r#"{"driver":"posix","version":"5.0.0","contract":"5","store":["list","get","put","delete","batch","scan"],"search_modes":[{"name":"exact","description":"a case-insensitive substring of one line, the first matching line as the snippet, alike on every driver"}],"optional":["store","store.promote","store.cond"]}"#;
const ZERO_KINDS: &str = r#""kinds":{"stray_files":{"count":0,"bytes":0},"nonkey_folders":{"count":0,"bytes":0},"empty_folders":{"count":0,"bytes":0},"links":{"count":0,"bytes":0},"special_files":{"count":0,"bytes":0},"unreadable_folders":{"count":0,"bytes":0},"remnants":{"count":0,"bytes":0},"shadowed_keys":{"count":0,"bytes":0},"outside_keys":{"count":0,"bytes":0},"refused_keys":{"count":0,"bytes":0},"newline_names":{"count":0,"bytes":0}}"#;

fn scratch(label: &str) -> PathBuf {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("name-place-{label}-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join(".contexture/modules")).expect("test setup");
    fs::create_dir_all(root.join(".contexture/tmp")).expect("test setup");
    fs::write(root.join(".contexture/config"), "record.format: 1\n").expect("test setup");
    root
}

fn data_file(sb: &Path, ns: &str, text: &str) {
    let dir = sb.join(".contexture/modules").join(ns);
    fs::create_dir_all(&dir).expect("test setup");
    fs::write(
        dir.join("module"),
        format!("# summary: {ns}\n# data-format: 1\n"),
    )
    .expect("test setup");
    fs::write(dir.join("data"), text).expect("test setup");
}

fn os_args(raw: &str) -> Vec<OsString> {
    if raw.is_empty() {
        Vec::new()
    } else {
        raw.split('\n').map(OsString::from).collect()
    }
}

#[test]
fn name_place_child_helper() {
    let Some(raw) = std::env::var_os("CTX_NAME_PLACE_ARGS") else {
        return;
    };
    let args = os_args(&raw.to_string_lossy());
    let mut out = std::io::stdout();
    let _ = out.write_all(START);
    let _ = out.flush();
    let rc = if std::env::var_os("CTX_NAME_PLACE_NAMED").is_some() {
        let name = std::env::var_os("CTX_NAME_PLACE_NAME")
            .map(|v| v.to_string_lossy().into_owned().into_bytes())
            .unwrap_or_default();
        let place = std::env::var_os("CTX_NAME_PLACE_PLACE")
            .map(|v| v.to_string_lossy().into_owned().into_bytes())
            .unwrap_or_default();
        ctx_storage::posix::main_named(&args, &name, &place)
    } else {
        ctx_storage::posix::main(&args)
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

fn s(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

fn spawn(
    sb: &Path,
    args: &[&str],
    input: &[u8],
    name: Option<&str>,
    place: Option<&str>,
    named: bool,
    extra: &[(&str, &str)],
) -> (i32, Vec<u8>, Vec<u8>) {
    let mut cmd = Command::new(std::env::current_exe().expect("test setup"));
    cmd.args([
        "--exact",
        "name_place_child_helper",
        "--quiet",
        "--nocapture",
    ])
    .current_dir(sb)
    .env("CTX_NAME_PLACE_ARGS", args.join("\n"))
    .env("TZ", "UTC")
    .env("CTX_CEILING_DIRECTORIES", env!("CARGO_TARGET_TMPDIR"))
    .env("TMPDIR", sb.join(".contexture/tmp"))
    .env("CTX_SCRATCH_ROOT", sb.join(".contexture/tmp"))
    .env_remove("CTX_DIR")
    .env_remove("CTX_MODULE")
    .env_remove("CTX_STORE_WORKSPACE")
    .env_remove("CTX_STORAGE_DRIVER")
    .env_remove("CTX_HELP")
    .env_remove("CTX_DRIVER_NAME")
    .env_remove("CTX_DRIVER_PLACE")
    .env_remove("CTX_NAME_PLACE_NAMED")
    .env_remove("CTX_NAME_PLACE_NAME")
    .env_remove("CTX_NAME_PLACE_PLACE")
    .stdin(Stdio::piped())
    .stdout(Stdio::piped())
    .stderr(Stdio::piped());
    if named {
        cmd.env("CTX_NAME_PLACE_NAMED", "1")
            .env("CTX_NAME_PLACE_NAME", name.unwrap_or_default())
            .env("CTX_NAME_PLACE_PLACE", place.unwrap_or_default());
    } else {
        if let Some(n) = name {
            cmd.env("CTX_DRIVER_NAME", n);
        }
        if let Some(p) = place {
            cmd.env("CTX_DRIVER_PLACE", p);
        }
    }
    for (k, v) in extra {
        cmd.env(k, v);
    }
    let mut child = cmd.spawn().expect("the driver child");
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(input);
    }
    let out = child.wait_with_output().expect("the driver answer");
    (
        out.status.code().unwrap_or(-1),
        between(&out.stdout),
        out.stderr,
    )
}

fn env_unset(sb: &Path, args: &[&str], input: &[u8]) -> (i32, Vec<u8>, Vec<u8>) {
    spawn(sb, args, input, None, None, false, &[])
}

fn env_set(
    sb: &Path,
    args: &[&str],
    input: &[u8],
    name: &str,
    place: &str,
) -> (i32, Vec<u8>, Vec<u8>) {
    spawn(sb, args, input, Some(name), Some(place), false, &[])
}

fn named(
    sb: &Path,
    args: &[&str],
    input: &[u8],
    name: &str,
    place: &str,
) -> (i32, Vec<u8>, Vec<u8>) {
    spawn(sb, args, input, Some(name), Some(place), true, &[])
}

fn assert_ok(r: &(i32, Vec<u8>, Vec<u8>), out: &[u8]) {
    assert_eq!(r.0, 0, "stderr: {}", s(&r.2));
    assert_eq!(r.1, out, "stdout: {}", s(&r.1));
    assert_eq!(r.2, b"", "stderr: {}", s(&r.2));
}

// the core entry with the handoff values unset keeps today's exact posix card, health, place,
// leftovers, sweep and root paths; `main_named` handed posix and no place prints the same bytes
#[test]
fn unset_entry_keeps_todays_posix_bytes_and_paths() {
    let sb = scratch("default");
    data_file(&sb, "notes", "root: .contexture/notes\nkey: <id>\n");

    let card = env_unset(&sb, &["capability"], b"");
    assert_eq!(s(&card.1), format!("{POSIX_CARD}\n"));
    assert_eq!((card.0, card.2.as_slice()), (0, &b""[..]));
    let named_card = named(&sb, &["capability"], b"", "posix", "");
    assert_eq!(
        named_card, card,
        "main_named posix and empty place match main"
    );

    let health_before = env_unset(&sb, &["storage.health", "notes"], b"");
    assert_ok(
        &health_before,
        b"{\"driver\":\"posix\",\"namespace\":\"notes\",\"made\":false,\"readable\":true,\"writable\":true,\"present\":false,\"locked\":false}\n",
    );
    assert_eq!(
        named(&sb, &["storage.health", "notes"], b"", "posix", ""),
        health_before
    );

    let place = env_unset(&sb, &["storage.place", "notes"], b"");
    assert_ok(
        &place,
        b"{\"namespace\":\"notes\",\"root\":\".contexture/notes\"}\n",
    );
    assert_eq!(
        named(&sb, &["storage.place", "notes"], b"", "posix", ""),
        place
    );

    let put = env_unset(&sb, &["store.put", "notes", "k1"], b"one\n");
    assert_ok(&put, b"{\"namespace\":\"notes\",\"key\":\"k1\"}\n");
    assert_eq!(
        fs::read(sb.join(".contexture/notes/k1")).expect("the declared root path"),
        b"one\n"
    );
    assert!(!sb.join("posix").exists(), "no place folder is made");

    let get = env_unset(&sb, &["store.get", "notes", "k1"], b"");
    assert_ok(&get, b"one\n");
    let list = env_unset(&sb, &["store.list", "notes"], b"");
    assert_ok(&list, b"{\"namespace\":\"notes\",\"keys\":[\"k1\"]}\n");
    let scan = env_unset(&sb, &["store.scan", "notes"], b"");
    assert_ok(
        &scan,
        b"{\"namespace\":\"notes\",\"items\":[{\"key\":\"k1\",\"value_b64\":\"b25lCg==\"}]}\n",
    );

    let health_after = env_unset(&sb, &["storage.health", "notes"], b"");
    assert_ok(
        &health_after,
        b"{\"driver\":\"posix\",\"namespace\":\"notes\",\"made\":true,\"readable\":true,\"writable\":true,\"present\":true,\"locked\":false}\n",
    );
    assert_eq!(
        named(&sb, &["storage.health", "notes"], b"", "posix", ""),
        health_after
    );

    let leftovers = env_unset(&sb, &["storage.leftovers", "notes"], b"");
    let expected_leftovers = format!(
        "{{\"driver\":\"posix\",\"namespace\":\"notes\",\"root\":{{\"state\":\"walked\",\"entries\":1,\"keys\":1,\"documents\":1,{ZERO_KINDS}}},\"fallback\":{{\"state\":\"none\"}}}}\n"
    );
    assert_eq!(
        s(&leftovers.1),
        expected_leftovers,
        "stderr: {}",
        s(&leftovers.2)
    );
    assert_eq!((leftovers.0, leftovers.2.as_slice()), (0, &b""[..]));
    assert_eq!(
        named(&sb, &["storage.leftovers", "notes"], b"", "posix", ""),
        leftovers
    );

    let sweep = env_unset(&sb, &["storage.sweep", "notes", "--dry-run"], b"");
    let expected_sweep = format!(
        "{{\"driver\":\"posix\",\"namespace\":\"notes\",\"mode\":\"move\",\"dry_run\":true,\"stamp\":null,\"root\":{{\"state\":\"walked\",{ZERO_KINDS},\"emptied\":0,\"left\":0}},\"fallback\":{{\"state\":\"none\"}}}}\n"
    );
    assert_eq!(s(&sweep.1), expected_sweep, "stderr: {}", s(&sweep.2));
    assert_eq!((sweep.0, sweep.2.as_slice()), (0, &b""[..]));
    assert_eq!(
        named(
            &sb,
            &["storage.sweep", "notes", "--dry-run"],
            b"",
            "posix",
            ""
        ),
        sweep
    );
    let _ = fs::remove_dir_all(&sb);
}

// the core entry reads no environment value for its name or place: CTX_DRIVER_NAME and
// CTX_DRIVER_PLACE set to alt/custom, other/elsewhere or alt/../out leave every answer and
// stored file equal to unset, with no placed folder inside or outside the workspace
#[test]
fn environment_name_and_place_are_ignored_by_the_entry() {
    fn nested_ws(label: &str) -> PathBuf {
        let holder = scratch(label);
        let sb = holder.join("ws");
        fs::create_dir_all(sb.join(".contexture/modules")).expect("test setup");
        fs::create_dir_all(sb.join(".contexture/tmp")).expect("test setup");
        fs::write(sb.join(".contexture/config"), "record.format: 1\n").expect("test setup");
        sb
    }
    fn files(dir: &Path) -> Vec<(String, Vec<u8>)> {
        fn walk(base: &Path, p: &Path, out: &mut Vec<(String, Vec<u8>)>) {
            let Ok(rd) = fs::read_dir(p) else { return };
            for e in rd {
                let e = e.expect("test setup");
                let q = e.path();
                let rel = q
                    .strip_prefix(base)
                    .expect("test setup")
                    .to_string_lossy()
                    .replace('\\', "/");
                if q.is_dir() {
                    walk(base, &q, out);
                } else {
                    out.push((rel, fs::read(&q).expect("test setup")));
                }
            }
        }
        let mut out = Vec::new();
        walk(dir, dir, &mut out);
        out.sort();
        out
    }
    fn scenario(sb: &Path, env: Option<(&str, &str)>) -> Vec<(i32, Vec<u8>, Vec<u8>)> {
        let call = |args: &[&str], input: &[u8]| match env {
            Some((name, place)) => env_set(sb, args, input, name, place),
            None => env_unset(sb, args, input),
        };
        vec![
            call(&["capability"], b""),
            call(&["storage.health", "notes"], b""),
            call(&["storage.place", "notes"], b""),
            call(&["store.put", "notes", "k1"], b"new\n"),
            call(&["store.get", "notes", "k1"], b""),
            call(&["store.get", "notes", "k2"], b""),
            call(&["store.list", "notes"], b""),
            call(&["store.scan", "notes"], b""),
            call(&["storage.leftovers", "notes"], b""),
            call(&["storage.sweep", "notes", "--dry-run"], b""),
        ]
    }
    let setup = |label: &str| {
        let sb = nested_ws(label);
        data_file(
            &sb,
            "notes",
            "root: .contexture/notes\nfallback_root: .contexture/legacy\nkey: <id>\n",
        );
        fs::create_dir_all(sb.join(".contexture/legacy")).expect("test setup");
        fs::write(sb.join(".contexture/legacy/k2"), b"old\n").expect("test setup");
        sb
    };
    let baseline = setup("env-unset");
    let expected = scenario(&baseline, None);
    let expected_files = files(&baseline);
    assert_eq!(expected[0].0, 0);
    assert_eq!(s(&expected[0].1), format!("{POSIX_CARD}\n"));
    for (label, name, place) in [
        ("env-alt", "alt", "custom/alt"),
        ("env-elsewhere", "other", "elsewhere"),
        ("env-out", "alt", "../out"),
    ] {
        let sb = setup(label);
        let got = scenario(&sb, Some((name, place)));
        assert_eq!(got, expected, "{label}");
        assert_eq!(files(&sb), expected_files, "{label}");
        assert!(
            !sb.join("custom").exists() && !sb.join("elsewhere").exists(),
            "{label}: no place folder is made inside the workspace"
        );
        if place == "../out" {
            let outside = sb.parent().expect("the workspace holder").join("out");
            assert!(
                !outside.exists(),
                "{label}: no folder is made outside the workspace"
            );
        }
        assert_eq!(
            fs::read(sb.join(".contexture/notes/k1")).expect("the declared root path"),
            b"new\n"
        );
        let _ = fs::remove_dir_all(sb.parent().expect("the workspace holder"));
    }
    let _ = fs::remove_dir_all(baseline.parent().expect("the workspace holder"));
}

// main_named handed alt and a place names the driver in the card, health, leftovers and sweep,
// prefixes the declared root and fallback root with the place, answers storage.place prefixed,
// and leaves the unplaced paths untouched
#[test]
fn named_name_and_place_hand_the_values_to_the_driver() {
    let sb = scratch("named");
    data_file(
        &sb,
        "notes",
        "root: .contexture/notes\nfallback_root: .contexture/legacy\nkey: <id>\n",
    );
    fs::create_dir_all(sb.join("custom/alt/.contexture/legacy")).expect("test setup");
    fs::write(sb.join("custom/alt/.contexture/legacy/k2"), b"old\n").expect("test setup");
    let name = "alt";
    let place = "custom/alt";

    let card = named(&sb, &["capability"], b"", name, place);
    let expected_card = "{\"driver\":\"alt\",\"version\":\"5.0.0\",\"contract\":\"5\",\"store\":[\"list\",\"get\",\"put\",\"delete\",\"batch\",\"scan\"],\"search_modes\":[{\"name\":\"exact\",\"description\":\"a case-insensitive substring of one line, the first matching line as the snippet, alike on every driver\"}],\"optional\":[\"store\",\"store.promote\",\"store.cond\"]}\n";
    assert_eq!(s(&card.1), expected_card);
    assert_eq!((card.0, card.2.as_slice()), (0, &b""[..]));

    let place_ans = named(&sb, &["storage.place", "notes"], b"", name, place);
    assert_ok(
        &place_ans,
        b"{\"namespace\":\"notes\",\"root\":\"custom/alt/.contexture/notes\"}\n",
    );

    let put = named(&sb, &["store.put", "notes", "k1"], b"new\n", name, place);
    assert_ok(&put, b"{\"namespace\":\"notes\",\"key\":\"k1\"}\n");
    assert_eq!(
        fs::read(sb.join("custom/alt/.contexture/notes/k1")).expect("the place-prefixed root path"),
        b"new\n"
    );
    assert!(
        !sb.join(".contexture/notes/k1").exists(),
        "the unplaced declared root is not written"
    );

    let get_root = named(&sb, &["store.get", "notes", "k1"], b"", name, place);
    assert_ok(&get_root, b"new\n");
    let get_fallback = named(&sb, &["store.get", "notes", "k2"], b"", name, place);
    assert_eq!(get_fallback.0, 0, "{}", s(&get_fallback.2));
    assert_eq!(get_fallback.1, b"old\n");
    assert_eq!(
        s(&get_fallback.2),
        "store.get: notice: namespace 'notes' was read from its deprecated fallback root\n"
    );

    let health = named(&sb, &["storage.health", "notes"], b"", name, place);
    assert_ok(
        &health,
        b"{\"driver\":\"alt\",\"namespace\":\"notes\",\"made\":true,\"readable\":true,\"writable\":true,\"present\":true,\"locked\":false}\n",
    );

    let leftovers = named(&sb, &["storage.leftovers", "notes"], b"", name, place);
    let expected_leftovers = format!(
        "{{\"driver\":\"alt\",\"namespace\":\"notes\",\"root\":{{\"state\":\"walked\",\"entries\":1,\"keys\":1,\"documents\":1,{ZERO_KINDS}}},\"fallback\":{{\"state\":\"walked\",\"entries\":1,\"keys\":1,\"documents\":1,{ZERO_KINDS}}}}}\n"
    );
    assert_eq!(
        s(&leftovers.1),
        expected_leftovers,
        "stderr: {}",
        s(&leftovers.2)
    );
    assert_eq!((leftovers.0, leftovers.2.as_slice()), (0, &b""[..]));

    let sweep = named(
        &sb,
        &["storage.sweep", "notes", "--dry-run"],
        b"",
        name,
        place,
    );
    let expected_sweep = format!(
        "{{\"driver\":\"alt\",\"namespace\":\"notes\",\"mode\":\"move\",\"dry_run\":true,\"stamp\":null,\"root\":{{\"state\":\"walked\",{ZERO_KINDS},\"emptied\":0,\"left\":0}},\"fallback\":{{\"state\":\"walked\",{ZERO_KINDS},\"emptied\":0,\"left\":0}}}}\n"
    );
    assert_eq!(s(&sweep.1), expected_sweep, "stderr: {}", s(&sweep.2));
    assert_eq!((sweep.0, sweep.2.as_slice()), (0, &b""[..]));
    let _ = fs::remove_dir_all(&sb);
}

// the sweep's guard over another namespace's root prefixes that namespace's declared roots
// with the place when the place is nonempty, so a root inside the placed root still refuses
#[test]
fn sweep_guards_another_namespace_root_under_the_place() {
    let sb = scratch("guard");
    data_file(&sb, "notes", "root: .contexture/notes\nkey: <id>\n");
    data_file(&sb, "inner", "root: .contexture/notes/sub\nkey: <id>\n");
    let line = "storage.sweep: error: a root of namespace 'notes' holds the storage of namespace 'inner', so it cannot be swept (ERR_INVALID_ARGUMENT)\n";
    let placed = named(
        &sb,
        &["storage.sweep", "notes", "--dry-run"],
        b"",
        "alt",
        "custom/alt",
    );
    assert_eq!(placed.0, 1, "stderr: {}", s(&placed.2));
    assert!(placed.1.is_empty(), "stdout: {}", s(&placed.1));
    assert_eq!(s(&placed.2), line);
    let unplaced = env_unset(&sb, &["storage.sweep", "notes", "--dry-run"], b"");
    assert_eq!(unplaced.0, 1, "stderr: {}", s(&unplaced.2));
    assert!(unplaced.1.is_empty(), "stdout: {}", s(&unplaced.1));
    assert_eq!(s(&unplaced.2), line);
    let _ = fs::remove_dir_all(&sb);
}

// move_own compares the freeze marker's target with the name handed in: with name alt a posix
// target misses and a reserved key refuses, an alt target matches and the move's own call skips
// the reserved test
#[test]
fn move_own_matches_the_name_handed_in() {
    let sb = scratch("move");
    data_file(&sb, "notes", "root: .contexture/notes\nkey: <id>\n");
    let mark = sb.join(".contexture/tmp/locks/storage-moving");
    fs::create_dir_all(&mark).expect("test setup");
    let token = std::process::id().to_string();
    fs::write(mark.join("pid"), format!("{token}\n")).expect("test setup");
    fs::write(mark.join("source"), "posix\n").expect("test setup");
    let call = |target: &str| {
        fs::write(mark.join("target"), format!("{target}\n")).expect("test setup");
        spawn(
            &sb,
            &["store.put", "notes", "con"],
            b"v\n",
            Some("alt"),
            Some("custom/alt"),
            true,
            &[("CTX_STORAGE_MOVE", token.as_str())],
        )
    };
    let missed = call("posix");
    assert_eq!(missed.0, 1, "stderr: {}", s(&missed.2));
    assert!(missed.1.is_empty(), "stdout: {}", s(&missed.1));
    assert_eq!(
        s(&missed.2),
        "store.put: error: key 'con' holds segment 'con', which Windows cannot store as a file name (a reserved device name or a trailing dot) (ERR_INVALID_ARGUMENT)\n"
    );
    #[cfg(unix)]
    {
        let own = call("alt");
        assert_eq!(own.0, 0, "stderr: {}", s(&own.2));
        assert_eq!(own.1, b"{\"namespace\":\"notes\",\"key\":\"con\"}\n");
        assert_eq!(own.2, b"");
        assert_eq!(
            fs::read(sb.join("custom/alt/.contexture/notes/con")).expect("the move's own write"),
            b"v\n"
        );
    }
    let _ = fs::remove_dir_all(&sb);
}
