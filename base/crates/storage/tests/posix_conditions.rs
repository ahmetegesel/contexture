//! The posix driver's condition paths held directly at the storage layer: a conditional put
//! refuses a present key under `absent` and a changed fingerprint under `if-match`, a
//! conditioned batch checks every condition before anything lands, the batch wire's condition
//! lines refuse those naming no fingerprint, a second one, or one outside an action, and an
//! unreadable stored key refuses the condition instead of reading absent. Each case starts the
//! built `driver` entry as a child over its own minimal drawer, so a planted line in the posix
//! write or batch code reads this test red.

#![cfg(test)]

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

static NEXT: AtomicUsize = AtomicUsize::new(0);

const NOTES: &str = "root: .contexture/notes\nkey: <id>\nfield: what: required block\nfield: status: optional line one-of OPEN|DONE default OPEN\n";

fn ctx_binary() -> PathBuf {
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
    let exe = std::env::current_exe().expect("the test executable's path");
    let profile = exe
        .parent()
        .and_then(Path::parent)
        .expect("the test executable's profile folder");
    let name = if cfg!(windows) { "ctx.exe" } else { "ctx" };
    let repo = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../..")
        .canonicalize()
        .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.."));
    let mut tried = Vec::new();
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
        tried.push(candidate);
    }
    panic!(
        "no ctx binary for the posix driver: set CTX_TEST_BINARY or build it (tried {})",
        tried
            .iter()
            .map(|p| p.display().to_string())
            .collect::<Vec<_>>()
            .join(", ")
    );
}

/// One hard link (or copy) named `driver`, the entry name the posix driver is dispatched under.
fn driver_entry() -> &'static PathBuf {
    static ENTRY: OnceLock<PathBuf> = OnceLock::new();
    ENTRY.get_or_init(|| {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("posix-conditions-bin-{}", std::process::id()));
        fs::create_dir_all(&dir).expect("the driver entry folder");
        let dest = dir.join(format!("driver{}", std::env::consts::EXE_SUFFIX));
        if !dest.is_file() {
            let src = ctx_binary();
            if fs::hard_link(&src, &dest).is_err() {
                fs::copy(&src, &dest).expect("the driver entry copy");
            }
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&dest, fs::Permissions::from_mode(0o755))
                    .expect("the driver entry mode");
            }
        }
        dest
    })
}

/// A fresh minimal drawer declaring the `notes` data file over a `notes` root.
fn workspace(label: &str) -> PathBuf {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let ws = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "posix-conditions-{label}-{}-{n}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&ws);
    fs::create_dir_all(ws.join(".contexture/modules/notes")).expect("the module folder");
    fs::create_dir_all(ws.join(".contexture/notes")).expect("the notes root");
    fs::write(ws.join(".contexture/config"), "record.format: 1\n").expect("the drawer config");
    fs::write(
        ws.join(".contexture/modules/notes/module"),
        b"# summary: notes\n# data-format: 1\n",
    )
    .expect("the module manifest");
    fs::write(ws.join(".contexture/modules/notes/data"), NOTES).expect("the data file");
    ws
}

fn driver(ws: &Path, args: &[&str], input: &str) -> (i32, String, String) {
    let mut child = Command::new(driver_entry())
        .args(args)
        .current_dir(ws)
        .env_remove("CTX_DIR")
        .env_remove("CTX_MODULE")
        .env(
            "CTX_CEILING_DIRECTORIES",
            ws.parent().unwrap_or(ws).as_os_str(),
        )
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the driver child");
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(input.as_bytes());
    }
    let out = child.wait_with_output().expect("the driver answer");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn sha(bytes: &[u8]) -> String {
    String::from_utf8(ctx_storage::sha256::hex(bytes)).expect("hex utf8")
}

fn put(ws: &Path, key: &str, value: &str) {
    let (rc, _, err) = driver(ws, &["store.put", "notes", key], value);
    assert_eq!(rc, 0, "put {key}: {err}");
}

fn get(ws: &Path, key: &str) -> (i32, String, String) {
    driver(ws, &["store.get", "notes", key], "")
}

// SC-18 [the-engine-r-cond1]
#[test]
fn a_conditional_create_under_absent_refuses_a_present_key_and_creates_an_absent_one() {
    let ws = workspace("absent");
    put(&ws, "a1", "one\n");
    let twin = driver(
        &ws,
        &["store.cond", "notes", "put", "a1", "absent"],
        "two\n",
    );
    assert_eq!(
        (twin.0, twin.1.as_str(), twin.2.as_str()),
        (
            1,
            "",
            "store.cond: error: key 'a1' already exists in namespace 'notes' (ERR_ENTITY_EXISTS)\n"
        )
    );
    assert_eq!(get(&ws, "a1").1, "one\n");
    let fresh = driver(
        &ws,
        &["store.cond", "notes", "put", "a2", "absent"],
        "two\n",
    );
    assert_eq!(
        (fresh.0, fresh.1.as_str(), fresh.2.as_str()),
        (0, "{\"namespace\":\"notes\",\"key\":\"a2\"}\n", "")
    );
    assert_eq!(get(&ws, "a2").1, "two\n");
}

// SC-17 [the-engine-r-cond1]
#[test]
fn a_conditional_write_refuses_a_changed_fingerprint_and_lands_the_matching_one() {
    let ws = workspace("conflict");
    put(&ws, "c1", "one\n");
    let stale = driver(
        &ws,
        &["store.cond", "notes", "put", "c1", &sha(b"old\n")],
        "two\n",
    );
    assert_eq!(
        (stale.0, stale.1.as_str(), stale.2.as_str()),
        (
            1,
            "",
            "store.cond: error: key 'c1' changed since the read (ERR_CONFLICT)\n"
        )
    );
    assert_eq!(get(&ws, "c1").1, "one\n");
    let good = driver(
        &ws,
        &["store.cond", "notes", "put", "c1", &sha(b"one\n")],
        "two\n",
    );
    assert_eq!(good.0, 0, "matching condition lands: {}", good.2);
    assert_eq!(get(&ws, "c1").1, "two\n");
    let gone = driver(
        &ws,
        &["store.cond", "notes", "delete", "c1", &sha(b"one\n")],
        "",
    );
    assert_eq!(
        (gone.0, gone.2.as_str()),
        (
            1,
            "store.cond: error: key 'c1' changed since the read (ERR_CONFLICT)\n"
        )
    );
    let deleted = driver(
        &ws,
        &["store.cond", "notes", "delete", "c1", &sha(b"two\n")],
        "",
    );
    assert_eq!(deleted.0, 0, "matching delete lands: {}", deleted.2);
    assert_eq!(get(&ws, "c1").0, 1);
}

// SC-19 [the-engine-r-cond1]
#[test]
fn a_conditioned_batch_refuses_whole_on_a_changed_key_and_lands_when_every_condition_holds() {
    let ws = workspace("batch-conflict");
    put(&ws, "b1", "one\n");
    put(&ws, "b2", "two\n");
    let wire = |expected: &str, five: &str| {
        let four = String::from_utf8(ctx_core::store_text::b64(b"four\n")).expect("b64 utf8");
        format!(
            "action=put\nkey=b1\nif-match={expected}\nvalue_b64={four}\naction=delete\nkey=b2\nif-match={five}\n"
        )
    };
    let stale = driver(
        &ws,
        &["store.batch", "notes"],
        &wire(&sha(b"old\n"), &sha(b"two\n")),
    );
    assert_eq!(
        (stale.0, stale.1.as_str(), stale.2.as_str()),
        (
            1,
            "",
            "store.batch: error: action 1 (put 'b1'): key 'b1' changed since the read (ERR_CONFLICT)\n"
        )
    );
    assert_eq!(get(&ws, "b1").1, "one\n");
    assert_eq!(get(&ws, "b2").1, "two\n");
    let good = driver(
        &ws,
        &["store.batch", "notes"],
        &wire(&sha(b"one\n"), &sha(b"two\n")),
    );
    assert_eq!(good.0, 0, "the satisfied batch lands: {}", good.2);
    assert_eq!(get(&ws, "b1").1, "four\n");
    assert_eq!(get(&ws, "b2").0, 1);
}

// SC-19 [the-engine-r-cond1]
#[test]
fn a_conditioned_batch_refuses_whole_when_an_absent_condition_meets_a_stored_key() {
    let ws = workspace("batch-absent");
    put(&ws, "a1", "one\n");
    let two = String::from_utf8(ctx_core::store_text::b64(b"two\n")).expect("b64 utf8");
    let wire = format!("action=put\nkey=a1\nif-match=absent\nvalue_b64={two}\n");
    let twin = driver(&ws, &["store.batch", "notes"], &wire);
    assert_eq!(
        (twin.0, twin.1.as_str(), twin.2.as_str()),
        (
            1,
            "",
            "store.batch: error: action 1 (put 'a1'): key 'a1' already exists in namespace 'notes' (ERR_ENTITY_EXISTS)\n"
        )
    );
    assert_eq!(get(&ws, "a1").1, "one\n");
}

// SC-23 [the-engine-r-cond1, the-engine-r21]
#[test]
fn a_batch_condition_line_naming_no_fingerprint_a_second_one_or_one_outside_an_action_refuses() {
    let ws = workspace("batch-wire");
    let fp = sha(b"a\n");
    let empty = driver(
        &ws,
        &["store.batch", "notes"],
        "action=put\nkey=k\nif-match=\nvalue_b64=YQo=\n",
    );
    assert_eq!(
        (empty.0, empty.1.as_str(), empty.2.as_str()),
        (
            1,
            "",
            "store.batch: error: action 1 (put 'k'): an empty if-match (name a fingerprint or absent) (ERR_INVALID_ARGUMENT)\n"
        )
    );
    let duplicate = driver(
        &ws,
        &["store.batch", "notes"],
        &format!("action=put\nkey=k\nif-match={fp}\nif-match={fp}\nvalue_b64=YQo=\n"),
    );
    assert_eq!(
        (duplicate.0, duplicate.1.as_str(), duplicate.2.as_str()),
        (
            1,
            "",
            "store.batch: error: action 1 (put 'k'): duplicate payload line 'if-match=' (ERR_INVALID_ARGUMENT)\n"
        )
    );
    let outside = driver(
        &ws,
        &["store.batch", "notes"],
        &format!("if-match={fp}\naction=put\nkey=k\nvalue_b64=YQo=\n"),
    );
    assert_eq!(
        (outside.0, outside.1.as_str(), outside.2.as_str()),
        (
            1,
            "",
            "store.batch: error: action 1 (? '?'): a payload line outside an action (ERR_INVALID_ARGUMENT)\n"
        )
    );
    assert_eq!(get(&ws, "k").0, 1);
}

// SC-24 [the-engine-r-cond1, the-engine-r21]
// SC-20 [the-engine-r-cond1] the conditional write holds the namespace lock from the fingerprint
// check through the payload read and the write: while cond still reads its payload from an open
// stdin, a plain store.put child of the same key stays blocked and the old value stays readable;
// once cond's stdin closes, cond lands and then the plain put lands, both rc 0. A lock dropped
// before write_put reads the payload lets the plain put finish while this test still holds
// cond's stdin open, so the blocked reading turns red.
#[test]
fn a_conditional_put_holds_the_namespace_lock_while_its_stdin_is_held_open() {
    let ws = workspace("cond-held");
    put(&ws, "race", "old\n");
    let mut cond = Command::new(driver_entry())
        .args(["store.cond", "notes", "put", "race", &sha(b"old\n")])
        .current_dir(&ws)
        .env_remove("CTX_DIR")
        .env_remove("CTX_MODULE")
        .env(
            "CTX_CEILING_DIRECTORIES",
            ws.parent().unwrap_or(&ws).as_os_str(),
        )
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the cond child");
    let mut cond_in = cond.stdin.take().expect("cond stdin pipe");
    cond_in.write_all(b"new\n").expect("cond payload");
    cond_in.flush().expect("cond payload flush");
    let lock = ws.join(".contexture/tmp/locks/store-notes.lock");
    let pid = cond.id().to_string();
    let deadline = Instant::now() + Duration::from_secs(10);
    let locked = loop {
        let held = fs::read_to_string(lock.join("pid"))
            .map(|p| p.trim() == pid)
            .unwrap_or(false);
        if held {
            break true;
        }
        if cond.try_wait().expect("cond status").is_some() || Instant::now() >= deadline {
            break false;
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    if !locked {
        drop(cond_in);
        let _ = cond.kill();
        let out = cond.wait_with_output().expect("cond child");
        panic!(
            "cond never held the namespace lock with stdin open: rc {:?} stdout {} stderr {}",
            out.status.code(),
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }
    let mut plain = Command::new(driver_entry())
        .args(["store.put", "notes", "race"])
        .current_dir(&ws)
        .env_remove("CTX_DIR")
        .env_remove("CTX_MODULE")
        .env(
            "CTX_CEILING_DIRECTORIES",
            ws.parent().unwrap_or(&ws).as_os_str(),
        )
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the plain put child");
    if let Some(mut stdin) = plain.stdin.take() {
        let _ = stdin.write_all(b"from-put\n");
    }
    std::thread::sleep(Duration::from_millis(600));
    if let Some(status) = plain.try_wait().expect("plain status") {
        drop(cond_in);
        let cond_out = cond
            .wait_with_output()
            .expect("cond answer after early plain");
        panic!(
            "the plain put finished rc {:?} while cond held its stdin open; cond rc {:?} stderr {}",
            status.code(),
            cond_out.status.code(),
            String::from_utf8_lossy(&cond_out.stderr)
        );
    }
    let readable = get(&ws, "race");
    assert_eq!(
        (readable.0, readable.1.as_str()),
        (0, "old\n"),
        "old value readable: {}",
        readable.2
    );
    drop(cond_in);
    let cond_out = cond.wait_with_output().expect("cond answer");
    assert_eq!(
        cond_out.status.code().unwrap_or(-1),
        0,
        "cond lands: {}",
        String::from_utf8_lossy(&cond_out.stderr)
    );
    assert_eq!(
        cond_out.stdout,
        b"{\"namespace\":\"notes\",\"key\":\"race\"}\n"
    );
    assert_eq!(cond_out.stderr, b"");
    let plain_out = plain.wait_with_output().expect("plain answer");
    assert_eq!(
        plain_out.status.code().unwrap_or(-1),
        0,
        "plain lands: {}",
        String::from_utf8_lossy(&plain_out.stderr)
    );
    assert_eq!(
        plain_out.stdout,
        b"{\"namespace\":\"notes\",\"key\":\"race\"}\n"
    );
    assert_eq!(plain_out.stderr, b"");
    let final_get = get(&ws, "race");
    assert_eq!(
        (final_get.0, final_get.1.as_str()),
        (0, "from-put\n"),
        "plain landed after cond: {}",
        final_get.2
    );
    let _ = fs::remove_dir_all(&ws);
}

#[cfg(unix)]
#[test]
fn an_unreadable_stored_key_refuses_the_condition_and_the_conditioned_batch_writing_nothing() {
    use std::os::unix::fs::PermissionsExt;
    let ws = workspace("cond-read");
    put(&ws, "race", "old\n");
    let stored = ws.join(".contexture/notes/race");
    fs::set_permissions(&stored, fs::Permissions::from_mode(0o000)).expect("the unreadable mode");
    let cond = driver(
        &ws,
        &["store.cond", "notes", "put", "race", "absent"],
        "new\n",
    );
    assert_eq!(
        (cond.0, cond.1.as_str(), cond.2.as_str()),
        (
            2,
            "",
            "store.cond: error: cannot read key 'race' in namespace 'notes' (ERR_STORAGE_READ)\n"
        )
    );
    let batch = driver(
        &ws,
        &["store.batch", "notes"],
        "action=put\nkey=race\nif-match=absent\nvalue_b64=bmV3Cg==\n",
    );
    assert_eq!(
        (batch.0, batch.1.as_str(), batch.2.as_str()),
        (
            2,
            "",
            "store.batch: error: action 1 (put 'race'): cannot read key 'race' in namespace 'notes' (ERR_STORAGE_READ)\n"
        )
    );
    fs::set_permissions(&stored, fs::Permissions::from_mode(0o600)).expect("the readable mode");
    let back = fs::read_to_string(&stored).expect("the stored value");
    assert_eq!(back, "old\n");
}
