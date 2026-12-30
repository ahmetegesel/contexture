//! Proofs of one open process across a change of the record format and the configured driver:
//! each call re-reads the format and the configured driver fresh, refuses or follows at its next
//! call, checks the freeze marker before the override and gate on reads and writes, keeps the
//! override comparison fresh, and keeps own commands answering under an unreadable configuration.

#![cfg(test)]

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use ctx_storage::front::{call as front_call, Admission, EnvPaths, FrontCall, FrontWorkspace};
use ctx_storage::posix::{Answer, Nonce, Sink, Waits};

static NEXT: AtomicUsize = AtomicUsize::new(0);

const POSIX_CARD: &[u8] = b"{\"driver\":\"posix\",\"version\":\"6.0.0\",\"contract\":\"6\",\"store\":[\"list\",\"get\",\"put\",\"delete\",\"batch\",\"scan\"],\"search_modes\":[{\"name\":\"exact\",\"description\":\"a case-insensitive substring of one line, the first matching line as the snippet, alike on every driver\"}],\"optional\":[\"store\",\"store.promote\",\"store.cond\"]}\n";
const MODES_LINE: &[u8] = b"exact\ta case-insensitive substring of one line, the first matching line as the snippet, alike on every driver\n";
const FREEZE_WRITE: &str =
    "store.put: error: storage is being moved to another driver; retry after the move ends (ERR_STORAGE_LOCKED)\n";
const FREEZE_BATCH: &str =
    "store.batch: error: storage is being moved to another driver; retry after the move ends (ERR_STORAGE_LOCKED)\n";

fn scratch(label: &str) -> PathBuf {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("front-open-{label}-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    for dir in [
        ".contexture/modules/note",
        ".contexture/tmp",
        ".contexture/storage/drivers/posix",
    ] {
        fs::create_dir_all(root.join(dir)).expect("test setup");
    }
    fs::write(root.join(".contexture/config"), "record.format: 2\n").expect("test setup");
    fs::write(root.join(".contexture/modules/note/data"), "key: <id>\n").expect("test setup");
    fs::write(root.join("me"), b"").expect("test setup");
    let driver = root.join(format!(
        ".contexture/storage/drivers/posix/driver{}",
        ctx_storage::sys::EXE_SUFFIX
    ));
    fs::write(&driver, b"").expect("test setup");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&driver, fs::Permissions::from_mode(0o755)).expect("test setup");
    }
    root
}

fn bytes(p: &Path) -> Vec<u8> {
    p.to_string_lossy().as_bytes().to_vec()
}

fn slash_bytes(p: &Path) -> Vec<u8> {
    p.to_string_lossy().replace('\\', "/").into_bytes()
}

fn append(a: &[u8], b: &[u8]) -> Vec<u8> {
    let mut v = a.to_vec();
    v.extend_from_slice(b);
    v
}

fn text(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

fn fixed_time(_format: &str) -> Vec<u8> {
    b"20260101-000000".to_vec()
}

fn workspace(root: &Path) -> FrontWorkspace {
    let r = bytes(root);
    FrontWorkspace {
        drawer: append(&r, b"/.contexture"),
        root: r,
        fallback_tmp: append(&bytes(root), b"/.contexture/tmp"),
        waits: Waits::product(),
        place: Vec::new(),
    }
}

fn config(root: &Path, text: &str) {
    fs::write(root.join(".contexture/config"), text).expect("test setup");
}

fn me(root: &Path) -> Vec<u8> {
    bytes(&root.join("me"))
}

fn invoke(
    root: &Path,
    args: &[&str],
    input: &mut dyn Read,
    move_token: &[u8],
    env_driver: &[u8],
    me: &[u8],
) -> Answer {
    let a: Vec<Vec<u8>> = args.iter().map(|s| s.as_bytes().to_vec()).collect();
    let p = bytes(root);
    let fc = FrontCall {
        workspace: Ok(workspace(root)),
        pwd: p.clone(),
        me: me.to_vec(),
        admission: Admission::Module,
        args: &a,
        input,
        help: false,
        move_token: move_token.to_vec(),
        env_driver: env_driver.to_vec(),
        scratch_root: append(&p, b"/.contexture/tmp"),
        stop: ctx_storage::stop::Stop::none(),
        pid: b"4242".to_vec(),
        start_token: None,
        nonce: Nonce::fixed(13),
        local_time: fixed_time,
        env_paths: EnvPaths::default(),
        arm: None,
        driver: None,
        out: Sink::capture(),
        err: Sink::capture(),
    };
    front_call(fc)
}

fn call_with(
    root: &Path,
    args: &[&str],
    input: &[u8],
    move_token: &[u8],
    env_driver: &[u8],
) -> Answer {
    let mut slice: &[u8] = input;
    invoke(root, args, &mut slice, move_token, env_driver, &me(root))
}

fn call(root: &Path, args: &[&str], input: &[u8]) -> Answer {
    call_with(root, args, input, b"", b"")
}

struct FailRead;

impl Read for FailRead {
    fn read(&mut self, _buf: &mut [u8]) -> std::io::Result<usize> {
        Err(std::io::Error::other(
            "standard input must not be read before the gate",
        ))
    }
}

#[test]
fn open_process_format_reread_follows_and_refuses_at_the_next_call() {
    let root = scratch("format");
    let config_path = root.join(".contexture/config");
    let product_config = format!("{}/.contexture/config", root.display());
    let put = call(&root, &["store.put", "note", "a"], b"one\n");
    assert_eq!(put.rc, 0, "{}", text(&put.stderr));
    assert_eq!(
        fs::read(root.join("note/a")).expect("stored value"),
        b"one\n"
    );
    let get = call(&root, &["store.get", "note", "a"], b"");
    assert_eq!((get.rc, get.stdout.as_slice()), (0, &b"one\n"[..]));

    config(&root, "record.format: 3\nrecord.written-by: 9.9.9\n");
    let newer = "driver-resolver: error: this drawer's record.format is 3, written by ctx 9.9.9, newer than this ctx reads (2); update ctx to a version that reads it (ERR_INVALID_TRANSITION)\n".to_string();
    let read_newer = call(&root, &["store.get", "note", "a"], b"");
    assert_eq!(
        (read_newer.rc, text(&read_newer.stderr)),
        (1, newer.clone())
    );
    let write_newer = call(&root, &["store.put", "note", "a"], b"refused\n");
    assert_eq!((write_newer.rc, text(&write_newer.stderr)), (1, newer));
    assert_eq!(
        fs::read(root.join("note/a")).expect("stored value"),
        b"one\n"
    );

    config(&root, "record.format: 2\n");
    let restored = call(&root, &["store.put", "note", "a"], b"two\n");
    assert_eq!(restored.rc, 0, "{}", text(&restored.stderr));
    let restored_read = call(&root, &["store.get", "note", "a"], b"");
    assert_eq!(
        (restored_read.rc, restored_read.stdout.as_slice()),
        (0, &b"two\n"[..])
    );

    config(&root, "record.format: x\n");
    let malformed = format!(
        "driver-resolver: error: the workspace configuration at {} holds a malformed record.format 'x'; set it to 1 or run ctx init in a fresh workspace (ERR_INVALID_ARGUMENT)\n",
        product_config
    );
    let read_bad = call(&root, &["store.get", "note", "a"], b"");
    assert_eq!(
        (read_bad.rc, text(&read_bad.stderr)),
        (1, malformed.clone())
    );
    let write_bad = call(&root, &["store.put", "note", "a"], b"refused\n");
    assert_eq!((write_bad.rc, text(&write_bad.stderr)), (1, malformed));
    assert_eq!(
        fs::read(root.join("note/a")).expect("stored value"),
        b"two\n"
    );

    fs::write(&config_path, b"# \xff a note\n").expect("test setup");
    let unreadable = format!(
        "driver-resolver: error: cannot read the workspace configuration at {}; fix its permissions or contents (ERR_STORAGE_READ)\n",
        product_config
    );
    let read_unreadable = call(&root, &["store.get", "note", "a"], b"");
    assert_eq!(
        (read_unreadable.rc, text(&read_unreadable.stderr)),
        (2, unreadable.clone())
    );
    let write_unreadable = call(&root, &["store.put", "note", "a"], b"refused\n");
    assert_eq!(
        (write_unreadable.rc, text(&write_unreadable.stderr)),
        (2, unreadable)
    );
    assert_eq!(
        fs::read(root.join("note/a")).expect("stored value"),
        b"two\n"
    );

    config(&root, "record.format: 1\n");
    let one = call(&root, &["store.put", "note", "a"], b"three\n");
    assert_eq!(one.rc, 0, "{}", text(&one.stderr));
    let one_get = call(&root, &["store.get", "note", "a"], b"");
    assert_eq!(
        (one_get.rc, one_get.stdout.as_slice()),
        (0, &b"three\n"[..])
    );
    config(&root, "record.format: 2\n");
    let followed = call(&root, &["store.put", "note", "a"], b"four\n");
    assert_eq!(followed.rc, 0, "{}", text(&followed.stderr));
    assert_eq!(
        fs::read(root.join("note/a")).expect("stored value"),
        b"four\n"
    );

    fs::write(root.join(".contexture/ctx"), b"").expect("test setup");
    let zero_put = call(&root, &["store.put", "note", "a"], b"zero\n");
    assert_eq!(zero_put.rc, 0, "{}", text(&zero_put.stderr));
    let zero_get = call(&root, &["store.get", "note", "a"], b"");
    assert_eq!(
        (zero_get.rc, zero_get.stdout.as_slice()),
        (0, &b"zero\n"[..])
    );
    fs::remove_file(root.join(".contexture/ctx")).expect("test setup");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn open_process_override_compares_the_configured_driver_fresh() {
    let root = scratch("override");
    config(&root, "record.format: 2\nstorage.driver: posix\n");
    let first = call(
        &root,
        &["--driver=posix", "store.put", "note", "a"],
        b"first\n",
    );
    assert_eq!(first.rc, 0, "{}", text(&first.stderr));
    assert_eq!(
        fs::read(root.join("note/a")).expect("stored value"),
        b"first\n"
    );

    config(&root, "record.format: 2\nstorage.driver: ghost\n");
    let mut closed = FailRead;
    let refused = invoke(
        &root,
        &["--driver=posix", "store.put", "note", "a"],
        &mut closed,
        b"",
        b"",
        &me(&root),
    );
    assert_eq!(refused.rc, 1);
    assert_eq!(
        text(&refused.stderr),
        "store.put: error: the driver override 'posix' reads only; writes go through the configured driver 'ghost' (ERR_INVALID_ARGUMENT)\n"
    );
    assert_eq!(
        fs::read(root.join("note/a")).expect("stored value"),
        b"first\n"
    );

    config(&root, "record.format: 2\nstorage.driver: posix\n");
    let again = call(
        &root,
        &["--driver=posix", "store.put", "note", "a"],
        b"after\n",
    );
    assert_eq!(again.rc, 0, "{}", text(&again.stderr));
    assert_eq!(
        fs::read(root.join("note/a")).expect("stored value"),
        b"after\n"
    );
    let _ = fs::remove_dir_all(&root);
}

fn marker(root: &Path, pid: &str, target: &str, source: &str) {
    let m = root.join(".contexture/tmp/locks/storage-moving");
    let _ = fs::remove_dir_all(&m);
    fs::create_dir_all(&m).expect("test setup");
    fs::write(m.join("pid"), format!("{pid}\n")).expect("test setup");
    fs::write(m.join("target"), format!("{target}\n")).expect("test setup");
    fs::write(m.join("source"), format!("{source}\n")).expect("test setup");
}

fn clear_marker(root: &Path) {
    let _ = fs::remove_dir_all(root.join(".contexture/tmp/locks/storage-moving"));
}

fn staged(root: &Path) -> Vec<String> {
    fs::read_dir(root.join(".contexture/tmp"))
        .map(|entries| {
            entries
                .filter_map(|e| e.ok())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| n.starts_with("store-gate."))
                .collect()
        })
        .unwrap_or_default()
}

struct MarkerOnRead<'a> {
    root: &'a Path,
    pid: &'a str,
    sent: bool,
}

impl Read for MarkerOnRead<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.sent {
            return Ok(0);
        }
        marker(self.root, self.pid, "other", "posix");
        self.sent = true;
        let data = b"late\n";
        buf[..data.len()].copy_from_slice(data);
        Ok(data.len())
    }
}

#[test]
fn open_process_freeze_marker_checks_reads_writes_token_target_and_dead_holder() {
    let root = scratch("freeze");
    let live = std::process::id().to_string();
    let dead = "4294967295";
    let put = call(&root, &["store.put", "note", "a"], b"one\n");
    assert_eq!(put.rc, 0, "{}", text(&put.stderr));

    marker(&root, &live, "other", "posix");
    let read = call(&root, &["store.get", "note", "a"], b"");
    assert_eq!(
        (read.rc, read.stdout.as_slice()),
        (0, &b"one\n"[..]),
        "a read under a live holder reaches the driver: {}",
        text(&read.stderr)
    );
    let mut closed = FailRead;
    let frozen = invoke(
        &root,
        &["store.put", "note", "b"],
        &mut closed,
        b"",
        b"",
        &me(&root),
    );
    assert_eq!(frozen.rc, 2);
    assert_eq!(text(&frozen.stderr), FREEZE_WRITE);
    assert!(
        !root.join("note/b").exists(),
        "the frozen write landed nothing"
    );
    assert!(
        staged(&root).is_empty(),
        "the freeze check precedes staging"
    );

    marker(&root, dead, "other", "posix");
    let dead_put = call(&root, &["store.put", "note", "a"], b"dead-passes\n");
    assert_eq!(dead_put.rc, 0, "{}", text(&dead_put.stderr));
    assert_eq!(
        fs::read(root.join("note/a")).expect("stored value"),
        b"dead-passes\n"
    );

    marker(&root, &live, "posix", "other");
    let own = call_with(
        &root,
        &["store.put", "note", "t"],
        b"token\n",
        live.as_bytes(),
        b"",
    );
    assert_eq!(own.rc, 0, "{}", text(&own.stderr));
    assert_eq!(
        fs::read(root.join("note/t")).expect("stored value"),
        b"token\n"
    );
    let wrong_token = call_with(&root, &["store.put", "note", "w"], b"wrong\n", b"1", b"");
    assert_eq!(wrong_token.rc, 2);
    assert_eq!(text(&wrong_token.stderr), FREEZE_WRITE);
    assert!(!root.join("note/w").exists());
    let wrong_target = call_with(
        &root,
        &["--driver=other", "store.put", "note", "x"],
        b"wrong\n",
        live.as_bytes(),
        b"",
    );
    assert_eq!(wrong_target.rc, 2);
    assert_eq!(text(&wrong_target.stderr), FREEZE_WRITE);
    assert!(!root.join("note/x").exists());

    marker(&root, &live, "other", "posix");
    let deleted = call_with(
        &root,
        &["store.batch", "note"],
        b"action=delete\nkey=t\n",
        live.as_bytes(),
        b"",
    );
    assert_eq!(deleted.rc, 0, "{}", text(&deleted.stderr));
    assert!(
        !root.join("note/t").exists(),
        "the holder's delete only batch toward the source landed"
    );
    marker(&root, &live, "other", "posix");
    let put_batch = call_with(
        &root,
        &["store.batch", "note"],
        b"action=put\nkey=z\nvalue_b64=YQ==\n",
        live.as_bytes(),
        b"",
    );
    assert_eq!(put_batch.rc, 2);
    assert_eq!(text(&put_batch.stderr), FREEZE_BATCH);
    assert!(!root.join("note/z").exists());
    assert!(staged(&root).is_empty(), "no staged payload is left");

    clear_marker(&root);
    let mut late = MarkerOnRead {
        root: &root,
        pid: &live,
        sent: false,
    };
    let late_write = invoke(
        &root,
        &["store.put", "note", "late"],
        &mut late,
        b"",
        b"",
        &me(&root),
    );
    assert_eq!(late_write.rc, 2);
    assert_eq!(text(&late_write.stderr), FREEZE_WRITE);
    assert!(!root.join("note/late").exists());
    assert!(
        staged(&root).is_empty(),
        "the late writer's stage is removed"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn move_take_drain_honors_the_handed_workspace_wait() {
    let root = scratch("waits");
    fs::create_dir_all(root.join("note")).expect("test setup");
    let lock = root.join(".contexture/tmp/locks/store-note.lock");
    fs::create_dir_all(&lock).expect("test setup");
    let live = std::process::id().to_string();
    fs::write(lock.join("pid"), format!("{live}\n")).expect("test setup");
    let p = slash_bytes(&root);
    let mut ws = FrontWorkspace {
        root: p.clone(),
        drawer: append(&p, b"/.contexture"),
        fallback_tmp: append(&p, b"/.contexture/tmp"),
        waits: Waits::product(),
        place: Vec::new(),
    };
    ws.waits.lock = Duration::from_millis(150);
    let args = vec![
        b"move-freeze".to_vec(),
        live.into_bytes(),
        b"posix".to_vec(),
    ];
    let mut input: &[u8] = b"";
    let fc = FrontCall {
        workspace: Ok(ws),
        pwd: p.clone(),
        me: append(&p, b"/me"),
        admission: Admission::Module,
        args: &args,
        input: &mut input,
        help: false,
        move_token: Vec::new(),
        env_driver: Vec::new(),
        scratch_root: append(&p, b"/.contexture/tmp"),
        stop: ctx_storage::stop::Stop::none(),
        pid: b"4242".to_vec(),
        start_token: None,
        nonce: Nonce::fixed(13),
        local_time: fixed_time,
        env_paths: EnvPaths::default(),
        arm: None,
        driver: None,
        out: Sink::capture(),
        err: Sink::capture(),
    };
    let started = Instant::now();
    let answer = front_call(fc);
    let elapsed = started.elapsed();
    assert_eq!(answer.rc, 2);
    assert!(answer.stdout.is_empty());
    assert_eq!(
        text(&answer.stderr),
        "driver-resolver: ERROR: the storage layer's namespace 'note' is still locked by a writer (60 s timeout) (ERR_STORAGE_LOCKED)\n"
    );
    assert!(
        elapsed < Duration::from_secs(5),
        "the freeze drain honored the handed short wait: {elapsed:?}"
    );
    assert!(
        !root.join(".contexture/tmp/locks/storage-moving").exists(),
        "the refused take removed its marker"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn own_commands_answer_under_unreadable_config_and_raw_move_list_skips_format_gate() {
    let root = scratch("own");
    let config_path = root.join(".contexture/config");
    let product_config = format!("{}/.contexture/config", root.display());
    let product_driver_path = format!(
        "{}/.contexture/storage/drivers/posix/driver{}",
        root.display(),
        ctx_storage::sys::EXE_SUFFIX
    );
    let put = call(&root, &["store.put", "note", "a"], b"one\n");
    assert_eq!(put.rc, 0, "{}", text(&put.stderr));
    let list_answer = "{\"namespace\":\"note\",\"keys\":[\"a\"]}\n".to_string();

    config(&root, "record.format: 3\nrecord.written-by: 9.9.9\n");
    let newer = call(&root, &["store.get", "note", "a"], b"");
    assert_eq!(newer.rc, 1);
    assert!(text(&newer.stderr).contains("newer than this ctx reads (2)"));
    let raw = call(&root, &["move-list", "note"], b"");
    assert_eq!(
        (raw.rc, text(&raw.stdout), text(&raw.stderr)),
        (0, list_answer.clone(), String::new())
    );

    config(&root, "record.format: x\n");
    let malformed = call(&root, &["store.get", "note", "a"], b"");
    assert_eq!(malformed.rc, 1);
    let raw_malformed = call(&root, &["move-list", "note"], b"");
    assert_eq!(
        (raw_malformed.rc, text(&raw_malformed.stdout)),
        (0, list_answer.clone())
    );

    fs::write(&config_path, b"# \xff a note\n").expect("test setup");
    let unreadable = format!(
        "driver-resolver: error: cannot read the workspace configuration at {}; fix its permissions or contents (ERR_STORAGE_READ)\n",
        product_config
    );
    let read = call(&root, &["store.get", "note", "a"], b"");
    assert_eq!((read.rc, text(&read.stderr)), (2, unreadable.clone()));
    let write = call(&root, &["store.put", "note", "a"], b"refused\n");
    assert_eq!((write.rc, text(&write.stderr)), (2, unreadable));
    assert_eq!(
        fs::read(root.join("note/a")).expect("stored value"),
        b"one\n"
    );

    let path_line = append(product_driver_path.as_bytes(), b"\n");
    let resolved = call(&root, &["resolve"], b"");
    assert_eq!(
        (
            resolved.rc,
            resolved.stdout.clone(),
            resolved.stderr.clone()
        ),
        (0, path_line.clone(), Vec::new())
    );
    let capability = call(&root, &["capability"], b"");
    assert_eq!(
        (
            capability.rc,
            capability.stdout.clone(),
            capability.stderr.clone()
        ),
        (0, POSIX_CARD.to_vec(), Vec::new())
    );
    let modes = call(&root, &["modes"], b"");
    assert_eq!(
        (modes.rc, modes.stdout.clone(), modes.stderr.clone()),
        (0, MODES_LINE.to_vec(), Vec::new())
    );
    let check = call(&root, &["check"], b"");
    let check_line = append(b"OK: storage driver 'posix' verified at ", &path_line);
    assert_eq!(
        (check.rc, check.stdout.clone(), check.stderr.clone()),
        (0, check_line, Vec::new())
    );
    let has = call(&root, &["has", "store"], b"");
    assert_eq!(
        (has.rc, has.stdout.clone(), has.stderr.clone()),
        (0, Vec::new(), Vec::new())
    );
    let require = call(&root, &["require", "store"], b"");
    assert_eq!(
        (require.rc, require.stdout.clone(), require.stderr.clone()),
        (0, Vec::new(), Vec::new())
    );
    let state = call(&root, &["move-state"], b"");
    assert_eq!(
        (state.rc, text(&state.stdout), text(&state.stderr)),
        (0, "free\n".to_string(), String::new())
    );
    let raw_unreadable = call(&root, &["move-list", "note"], b"");
    assert_eq!(
        (
            raw_unreadable.rc,
            text(&raw_unreadable.stdout),
            text(&raw_unreadable.stderr)
        ),
        (0, list_answer, String::new())
    );
    let _ = fs::remove_dir_all(&root);
}

#[cfg(unix)]
mod driver_switch {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::time::{Duration, SystemTime};

    const OTHER_CARD: &str = r#"{"driver":"other","version":"6.0.0","contract":"6","store":["list","get","put","delete","batch","scan"],"search_modes":[{"name":"exact","description":"a staged child"}],"optional":["store"]}"#;

    fn past() -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_600_000_000)
    }

    fn future() -> SystemTime {
        SystemTime::now() + Duration::from_secs(86_400 * 365)
    }

    fn set_mtime(path: &Path, t: SystemTime) {
        let f = fs::OpenOptions::new()
            .write(true)
            .open(path)
            .expect("open for mtime");
        f.set_modified(t).expect("set mtime");
    }

    fn stage_other(root: &Path) -> (PathBuf, PathBuf) {
        let log = root.join("cap.log");
        let dir = root.join(".contexture/extensions/storage/drivers/other");
        fs::create_dir_all(&dir).expect("test setup");
        let driver = dir.join("driver");
        let body = format!(
            "#!/bin/sh\nif [ \"$1\" = capability ]; then\n  printf 'cap\\n' >> '{}'\n  printf '%s\\n' '{OTHER_CARD}'\n  exit 0\nfi\ncase \"$1\" in\n  store.get) printf 'from-other\\n' ;;\n  *) printf 'other:%s\\n' \"$1\" ;;\nesac\n",
            log.display()
        );
        fs::write(&driver, body).expect("test setup");
        fs::set_permissions(&driver, fs::Permissions::from_mode(0o755)).expect("test setup");
        (driver, log)
    }

    fn capability_calls(log: &Path) -> usize {
        fs::read_to_string(log)
            .map(|t| t.lines().count())
            .unwrap_or(0)
    }

    #[test]
    fn open_process_driver_config_switch_follows_children_and_refuses_ghost_or_malformed() {
        let root = scratch("driver");
        let config_path = root.join(".contexture/config");
        let me_path = root.join("me");
        let (driver_path, log) = stage_other(&root);
        let put = call(&root, &["store.put", "note", "a"], b"one\n");
        assert_eq!(put.rc, 0, "{}", text(&put.stderr));
        let get = call(&root, &["store.get", "note", "a"], b"");
        assert_eq!((get.rc, get.stdout.as_slice()), (0, &b"one\n"[..]));

        config(&root, "record.format: 2\nstorage.driver: other\n");
        set_mtime(&config_path, past());
        set_mtime(&me_path, past());
        set_mtime(&driver_path, past());
        let other = call(&root, &["store.get", "note", "a"], b"");
        assert_eq!(other.rc, 0, "{}", text(&other.stderr));
        assert_eq!(other.stdout, b"from-other\n");
        assert_eq!(capability_calls(&log), 1);
        let fresh = call(&root, &["store.get", "note", "a"], b"");
        assert_eq!(fresh.stdout, b"from-other\n");
        assert_eq!(capability_calls(&log), 1, "the fresh verdict stands");

        set_mtime(&me_path, future());
        let me_stale = call(&root, &["store.get", "note", "a"], b"");
        assert_eq!(me_stale.stdout, b"from-other\n");
        assert_eq!(
            capability_calls(&log),
            2,
            "the named me expired the verdict"
        );
        set_mtime(&me_path, past());
        let me_fresh = call(&root, &["store.get", "note", "a"], b"");
        assert_eq!(me_fresh.stdout, b"from-other\n");
        assert_eq!(capability_calls(&log), 2, "the re-taken verdict stands");

        set_mtime(&config_path, future());
        let conf_stale = call(&root, &["store.get", "note", "a"], b"");
        assert_eq!(conf_stale.stdout, b"from-other\n");
        assert_eq!(
            capability_calls(&log),
            3,
            "the configuration change expired the verdict"
        );
        set_mtime(&config_path, past());
        let conf_fresh = call(&root, &["store.get", "note", "a"], b"");
        assert_eq!(conf_fresh.stdout, b"from-other\n");
        assert_eq!(
            capability_calls(&log),
            3,
            "the re-taken verdict stands again"
        );

        set_mtime(&driver_path, future());
        let driver_stale = call(&root, &["store.get", "note", "a"], b"");
        assert_eq!(driver_stale.stdout, b"from-other\n");
        assert_eq!(
            capability_calls(&log),
            4,
            "the driver change expired the verdict"
        );
        set_mtime(&driver_path, past());
        let driver_fresh = call(&root, &["store.get", "note", "a"], b"");
        assert_eq!(driver_fresh.stdout, b"from-other\n");
        assert_eq!(
            capability_calls(&log),
            4,
            "the re-taken verdict stands once more"
        );

        config(&root, "record.format: 2\n");
        set_mtime(&config_path, past());
        let back = call(&root, &["store.get", "note", "a"], b"");
        assert_eq!((back.rc, back.stdout.as_slice()), (0, &b"one\n"[..]));
        let env_other = call_with(&root, &["store.get", "note", "a"], b"", b"", b"other");
        assert_eq!(env_other.stdout, b"from-other\n");
        let after_env = call(&root, &["store.get", "note", "a"], b"");
        assert_eq!(after_env.stdout, b"one\n");
        let flag_other = call(&root, &["--driver=other", "store.get", "note", "a"], b"");
        assert_eq!(flag_other.rc, 0, "{}", text(&flag_other.stderr));
        assert_eq!(flag_other.stdout, b"from-other\n");
        let after_flag = call(&root, &["store.get", "note", "a"], b"");
        assert_eq!(after_flag.stdout, b"one\n");

        config(&root, "record.format: 2\nstorage.driver: ghost\n");
        set_mtime(&config_path, past());
        let ghost = call(&root, &["store.get", "note", "a"], b"");
        assert_eq!(ghost.rc, 2);
        assert_eq!(
            text(&ghost.stderr),
            "driver-resolver: ERROR: storage driver 'ghost' is neither the core posix driver nor an installed driver package (ERR_DRIVER_NOT_FOUND)\n"
        );

        config(&root, "record.format: 2\nstorage.driver: ../nosuch\n");
        set_mtime(&config_path, past());
        let malformed = call(&root, &["store.get", "note", "a"], b"");
        assert_eq!(malformed.rc, 1);
        assert_eq!(
            text(&malformed.stderr),
            "driver-resolver: ERROR: malformed storage driver name '../nosuch' (letters, digits, dot, underscore, hyphen; not opening with a dot) (ERR_INVALID_ARGUMENT)\n"
        );

        config(&root, "record.format: 2\n");
        set_mtime(&config_path, past());
        let absent = call(&root, &["store.get", "note", "a"], b"");
        assert_eq!((absent.rc, absent.stdout.as_slice()), (0, &b"one\n"[..]));
        let _ = fs::remove_dir_all(&root);
    }
}
