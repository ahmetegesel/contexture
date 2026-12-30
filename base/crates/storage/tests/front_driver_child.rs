//! Direct and shell proofs for the extension driver child: payload on a stdin pipe with a null
//! stdin when absent and a closed input refused before any child, capture-host child streams in
//! the answer, the ENOEXEC shell fallback, cached verdict freshness against the named me, the
//! configuration, and the call pid, and the combined shell signal cleanup of an in-process posix
//! write.

#![cfg(test)]
#![cfg(unix)]

use std::ffi::OsString;
use std::fs;
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant, SystemTime};

use ctx_storage::front::{call as front_call, Admission, EnvPaths, FrontCall, FrontWorkspace};
use ctx_storage::posix::{Answer, Nonce, Sink, Waits};

const CARD: &str = r#"{"driver":"case","version":"6.0.0","contract":"6","store":["list","get","put","delete","batch","scan"],"search_modes":[{"name":"exact","description":"a planted driver"}],"optional":["store"]}"#;

static NEXT: AtomicUsize = AtomicUsize::new(0);

fn prepare_root(root: &Path) {
    for dir in [
        ".contexture/modules/docs",
        ".contexture/tmp",
        ".contexture/storage/drivers/posix",
    ] {
        fs::create_dir_all(root.join(dir)).expect("test setup");
    }
    fs::write(root.join(".contexture/config"), "record.format: 2\n").expect("test setup");
    fs::write(
        root.join(".contexture/modules/docs/data"),
        "root: docs\nkey: <a>/<b>\n",
    )
    .expect("test setup");
    let driver = root.join(".contexture/storage/drivers/posix/driver");
    fs::write(&driver, b"").expect("test setup");
    fs::set_permissions(&driver, fs::Permissions::from_mode(0o755)).expect("test setup");
}

fn scratch(label: &str) -> PathBuf {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("front-child-{label}-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    prepare_root(&root);
    root
}

fn driver_path(root: &Path, name: &str) -> PathBuf {
    root.join(".contexture/extensions/storage/drivers")
        .join(name)
        .join("driver")
}

fn write_driver(root: &Path, name: &str, body: &str) -> PathBuf {
    let path = driver_path(root, name);
    fs::create_dir_all(path.parent().expect("driver folder")).expect("test setup");
    fs::write(&path, body).expect("test setup");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).expect("test setup");
    path
}

fn config(root: &Path, text: &str) {
    fs::write(root.join(".contexture/config"), text).expect("test setup");
}

fn bytes(p: &Path) -> Vec<u8> {
    p.to_string_lossy().as_bytes().to_vec()
}

fn append(a: &[u8], b: &[u8]) -> Vec<u8> {
    let mut v = a.to_vec();
    v.extend_from_slice(b);
    v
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

fn fixed_time(_format: &str) -> Vec<u8> {
    b"20260101-000000".to_vec()
}

struct Call<'a> {
    root: &'a Path,
    args: &'a [&'a str],
    input: &'a mut dyn Read,
    me: &'a [u8],
    pid: &'a [u8],
    out: Sink,
    err: Sink,
}

fn run(call: Call<'_>) -> Answer {
    let a: Vec<Vec<u8>> = call.args.iter().map(|s| s.as_bytes().to_vec()).collect();
    let pwd = bytes(call.root);
    let fc = FrontCall {
        workspace: Ok(workspace(call.root)),
        pwd: pwd.clone(),
        me: call.me.to_vec(),
        admission: Admission::Module,
        args: &a,
        input: call.input,
        help: false,
        move_token: Vec::new(),
        env_driver: Vec::new(),
        scratch_root: append(&pwd, b"/.contexture/tmp"),
        stop: ctx_storage::stop::Stop::none(),
        pid: call.pid.to_vec(),
        start_token: None,
        nonce: Nonce::fixed(11),
        local_time: fixed_time,
        env_paths: EnvPaths::default(),
        arm: None,
        driver: None,
        out: call.out,
        err: call.err,
    };
    front_call(fc)
}

fn call(root: &Path, args: &[&str], input: &[u8]) -> Answer {
    let me = root.join("me");
    if !me.is_file() {
        fs::write(&me, b"").expect("test setup");
    }
    let mut slice = input;
    run(Call {
        root,
        args,
        input: &mut slice,
        me: &bytes(&me),
        pid: b"4242",
        out: Sink::capture(),
        err: Sink::capture(),
    })
}

fn s(b: &[u8]) -> String {
    String::from_utf8_lossy(b).into_owned()
}

struct ClosedRead;

impl Read for ClosedRead {
    fn read(&mut self, _buf: &mut [u8]) -> std::io::Result<usize> {
        Err(std::io::Error::other("closed standard input"))
    }
}

#[test]
fn child_payload_rides_a_stdin_pipe_and_closed_input_refuses_before_the_child() {
    let root = scratch("payload");
    let seen_put = root.join("seen.put");
    let seen_get = root.join("seen.get");
    write_driver(
        &root,
        "echo",
        &format!(
            "#!/bin/sh\ncase \"$1\" in\n  capability) printf '%s\\n' '{CARD}' ;;\n  store.put) cat > '{}' ; printf 'ok\\n' ;;\n  store.get) cat > '{}' ;;\nesac\n",
            seen_put.display(),
            seen_get.display()
        ),
    );
    config(&root, "record.format: 2\nstorage.driver: echo\n");
    let put = call(&root, &["store.put", "docs", "a/b"], b"payload-on-pipe\n");
    assert_eq!(put.rc, 0, "{}", s(&put.stderr));
    assert_eq!(put.stdout, b"ok\n");
    assert_eq!(
        fs::read(&seen_put).expect("the child read its stdin"),
        b"payload-on-pipe\n"
    );
    let _ = fs::remove_file(&seen_get);
    let get = call(&root, &["store.get", "docs", "a/b"], b"unused-host-bytes");
    assert_eq!(get.rc, 0, "{}", s(&get.stderr));
    assert_eq!(
        fs::read(&seen_get).expect("the child got a null stdin"),
        b""
    );
    let _ = fs::remove_file(&seen_put);
    let mut closed = ClosedRead;
    let put_closed = run(Call {
        root: &root,
        args: &["store.put", "docs", "a/b"],
        input: &mut closed,
        me: &bytes(&root.join("me")),
        pid: b"4242",
        out: Sink::capture(),
        err: Sink::capture(),
    });
    assert_eq!(put_closed.rc, 2);
    assert_eq!(
        s(&put_closed.stderr),
        "store.put: error: cannot stage the payload (ERR_STORAGE_WRITE)\n"
    );
    assert!(!seen_put.exists(), "the child never ran for a closed input");
    let mut closed_batch = ClosedRead;
    let batch_closed = run(Call {
        root: &root,
        args: &["store.batch", "docs"],
        input: &mut closed_batch,
        me: &bytes(&root.join("me")),
        pid: b"4242",
        out: Sink::capture(),
        err: Sink::capture(),
    });
    assert_eq!(batch_closed.rc, 2);
    assert_eq!(
        s(&batch_closed.stderr),
        "store.batch: error: cannot stage the payload (ERR_STORAGE_WRITE)\n"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn capture_host_pipes_child_streams_into_the_answer() {
    let root = scratch("streams");
    write_driver(
        &root,
        "streams",
        &format!(
            "#!/bin/sh\ncase \"$1\" in\n  capability) printf '%s\\n' '{CARD}' ;;\n  store.get) printf 'out-line\\n'; printf 'err-line\\n' >&2; exit 3 ;;\nesac\n"
        ),
    );
    config(&root, "record.format: 2\nstorage.driver: streams\n");
    let a = call(&root, &["store.get", "docs", "a/b"], b"");
    assert_eq!(a.rc, 3);
    assert_eq!(a.stdout, b"out-line\n");
    assert_eq!(a.stderr, b"err-line\n");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn extension_child_defaults_to_the_handed_pwd_not_the_workspace_root() {
    let root = scratch("pwd");
    let sub = root.join("sub");
    fs::create_dir_all(&sub).expect("test setup");
    let seen = root.join("seen.cwd");
    write_driver(
        &root,
        "where",
        &format!(
            "#!/bin/sh\ncase \"$1\" in\n  capability) printf '%s\\n' '{CARD}' ;;\n  store.get) pwd > '{}'; printf 'ok\\n' ;;\nesac\n",
            seen.display()
        ),
    );
    config(&root, "record.format: 2\nstorage.driver: where\n");
    let a: Vec<Vec<u8>> = [b"store.get".as_slice(), b"docs", b"a/b"]
        .iter()
        .map(|x| x.to_vec())
        .collect();
    let p = bytes(&sub);
    let workspace = workspace(&root);
    let mut input: &[u8] = b"";
    let me = root.join("me");
    fs::write(&me, b"").expect("test setup");
    let fc = FrontCall {
        workspace: Ok(workspace),
        pwd: p.clone(),
        me: bytes(&me),
        admission: Admission::Module,
        args: &a,
        input: &mut input,
        help: false,
        move_token: Vec::new(),
        env_driver: Vec::new(),
        scratch_root: append(&bytes(&root), b"/.contexture/tmp"),
        stop: ctx_storage::stop::Stop::none(),
        pid: b"4242".to_vec(),
        start_token: None,
        nonce: Nonce::fixed(11),
        local_time: fixed_time,
        env_paths: EnvPaths::default(),
        arm: None,
        driver: None,
        out: Sink::capture(),
        err: Sink::capture(),
    };
    let answer = front_call(fc);
    assert_eq!(answer.rc, 0, "{}", s(&answer.stderr));
    let seen_text = fs::read_to_string(&seen).expect("the child wrote its cwd");
    let seen_path = fs::canonicalize(seen_text.trim()).expect("the child cwd path");
    let expected = fs::canonicalize(&sub).expect("the handed pwd");
    assert_eq!(
        seen_path, expected,
        "the extension child works in the handed pwd, not the workspace root"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn failing_live_out_sink_never_inherits_the_host_descriptor() {
    let root = scratch("live-err");
    write_driver(
        &root,
        "streams",
        &format!(
            "#!/bin/sh\ncase \"$1\" in\n  capability) printf '%s\\n' '{CARD}' ;;\n  store.get) printf 'out-line\\n' ;;\nesac\n"
        ),
    );
    config(&root, "record.format: 2\nstorage.driver: streams\n");
    let mut input: &[u8] = b"";
    let me = root.join("me");
    fs::write(&me, b"").expect("test setup");
    let closed = Sink::live(Err(std::io::Error::new(
        std::io::ErrorKind::BrokenPipe,
        "closed",
    )));
    let answer = run(Call {
        root: &root,
        args: &["store.get", "docs", "a/b"],
        input: &mut input,
        me: &bytes(&me),
        pid: b"4242",
        out: closed,
        err: Sink::capture(),
    });
    assert_eq!(answer.rc, 2);
    assert!(answer.stdout.is_empty());
    assert_eq!(
        s(&answer.stderr),
        "store.get: error: the answer cannot be written (ERR_STORAGE_WRITE)\n"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn enoexec_fallback_runs_a_script_without_shebang() {
    let root = scratch("enoexec");
    write_driver(
        &root,
        "noshebang",
        &format!(
            "case \"$1\" in\n  capability) printf '%s\\n' '{CARD}' ;;\n  *) printf 'fallback\\n' ;;\nesac\n"
        ),
    );
    config(&root, "record.format: 2\nstorage.driver: noshebang\n");
    let a = call(&root, &["store.get", "docs", "a/b"], b"");
    assert_eq!(a.rc, 0, "{}", s(&a.stderr));
    assert_eq!(a.stdout, b"fallback\n");
    assert_eq!(a.stderr, b"");
    let _ = fs::remove_dir_all(&root);
}

const PAST_SECS: u64 = 1_600_000_000;

fn past() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(PAST_SECS)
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

fn verdict_key(path: &[u8]) -> Vec<u8> {
    let mut key = b"v2-".to_vec();
    key.extend_from_slice(&ctx_storage::sha256::hex(path));
    key
}

fn flattened_verdict_key(path: &[u8]) -> Vec<u8> {
    path.iter()
        .map(|&c| {
            if c == b'/' || c == b':' || c == b'\\' {
                b'_'
            } else {
                c
            }
        })
        .collect()
}

fn verdicts_dir(root: &Path) -> PathBuf {
    root.join(".contexture/tmp/driver-verdicts")
}

fn verdict_file(root: &Path, driver: &Path) -> PathBuf {
    let key = verdict_key(&bytes(driver));
    let name = String::from_utf8(key).expect("utf8 verdict key");
    verdicts_dir(root).join(name)
}

fn require_verdict_file(root: &Path, driver: &Path, tag: &str) -> PathBuf {
    let mut key = verdict_key(&bytes(driver));
    key.extend_from_slice(b".require.");
    key.extend_from_slice(&ctx_storage::sha256::hex(tag.as_bytes()));
    let name = String::from_utf8(key).expect("utf8 require verdict key");
    verdicts_dir(root).join(name)
}

fn drive_root_at(label: &str, base_name: &str, total: usize) -> (PathBuf, String) {
    let base = scratch(label);
    let mut name = base_name.to_string();
    loop {
        let suffix = format!("/.contexture/extensions/storage/drivers/{name}/driver");
        let want_root = total.saturating_sub(suffix.len());
        let Some(rel) = want_root.checked_sub(bytes(&base).len()) else {
            panic!("the scratch base is longer than the {total}-byte driver path target");
        };
        if rel >= 2 {
            let mut root = base.clone();
            let mut left = rel;
            while left > 81 {
                root = root.join("p".repeat(80));
                left -= 81;
            }
            root = root.join("p".repeat(left - 1));
            prepare_root(&root);
            assert_eq!(bytes(&driver_path(&root, &name)).len(), total);
            return (root, name);
        }
        assert!(
            name.len() > 1,
            "no driver name length reaches the {total}-byte target from this base"
        );
        name.pop();
    }
}

fn verdict_driver(root: &Path) -> (PathBuf, PathBuf) {
    let cap_log = root.join("cap.log");
    let driver = write_driver(
        root,
        "echo",
        &format!(
            "#!/bin/sh\nif [ \"$1\" = capability ]; then\n  printf 'cap\\n' >> '{}'\n  printf '%s\\n' '{CARD}'\n  exit 0\nfi\nprintf 'one\\n'\n",
            cap_log.display()
        ),
    );
    config(root, "record.format: 2\nstorage.driver: echo\n");
    set_mtime(&driver, past());
    set_mtime(&root.join(".contexture/config"), past());
    let me = root.join("me");
    fs::write(&me, b"").expect("test setup");
    set_mtime(&me, past());
    (driver, cap_log)
}

fn capability_calls(log: &Path) -> usize {
    fs::read_to_string(log)
        .map(|t| t.lines().count())
        .unwrap_or(0)
}

fn verdict_call(root: &Path, me: &Path, pid: &[u8]) -> Answer {
    let mut empty: &[u8] = b"";
    run(Call {
        root,
        args: &["store.get", "docs", "a/b"],
        input: &mut empty,
        me: &bytes(me),
        pid,
        out: Sink::capture(),
        err: Sink::capture(),
    })
}

#[test]
fn verdict_freshness_follows_the_named_me() {
    let root = scratch("verdict-me");
    let (driver, log) = verdict_driver(&root);
    let me = root.join("me");
    let first = verdict_call(&root, &me, b"424242");
    assert_eq!(first.rc, 0, "{}", s(&first.stderr));
    assert_eq!(first.stdout, b"one\n");
    assert_eq!(capability_calls(&log), 1);
    assert!(verdict_file(&root, &driver).is_file());
    let fresh = verdict_call(&root, &me, b"424242");
    assert_eq!(fresh.rc, 0, "{}", s(&fresh.stderr));
    assert_eq!(capability_calls(&log), 1, "the fresh verdict stands");
    set_mtime(&me, future());
    let stale = verdict_call(&root, &me, b"424242");
    assert_eq!(stale.rc, 0, "{}", s(&stale.stderr));
    assert_eq!(
        capability_calls(&log),
        2,
        "the named me expired the verdict"
    );
    set_mtime(&me, past());
    let fresh_again = verdict_call(&root, &me, b"424242");
    assert_eq!(fresh_again.rc, 0, "{}", s(&fresh_again.stderr));
    assert_eq!(capability_calls(&log), 2, "the new verdict stands again");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn verdict_freshness_follows_the_configuration() {
    let root = scratch("verdict-conf");
    let (_driver, log) = verdict_driver(&root);
    let me = root.join("me");
    let conf = root.join(".contexture/config");
    let first = verdict_call(&root, &me, b"424242");
    assert_eq!(first.rc, 0, "{}", s(&first.stderr));
    assert_eq!(capability_calls(&log), 1);
    set_mtime(&conf, future());
    let stale = verdict_call(&root, &me, b"424242");
    assert_eq!(stale.rc, 0, "{}", s(&stale.stderr));
    assert_eq!(
        capability_calls(&log),
        2,
        "the configuration change expired the verdict"
    );
    set_mtime(&conf, past());
    let fresh = verdict_call(&root, &me, b"424242");
    assert_eq!(fresh.rc, 0, "{}", s(&fresh.stderr));
    assert_eq!(capability_calls(&log), 2, "the re-taken verdict stands");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn cache_temp_uses_the_call_pid() {
    let root = scratch("verdict-pid");
    let (driver, log) = verdict_driver(&root);
    let me = root.join("me");
    let verdict = verdict_file(&root, &driver);
    let call_pid = b"424242";
    assert_ne!(call_pid, std::process::id().to_string().as_bytes());
    let blocked = root.join(".contexture/tmp/driver-verdicts").join(format!(
        "{}.{}",
        verdict.file_name().expect("verdict name").to_string_lossy(),
        s(call_pid)
    ));
    fs::create_dir_all(&blocked).expect("test setup");
    let first = verdict_call(&root, &me, call_pid);
    assert_eq!(first.rc, 0, "{}", s(&first.stderr));
    assert_eq!(capability_calls(&log), 1);
    assert!(
        !verdict.is_file(),
        "the cache temp named by the call pid collided and wrote no verdict"
    );
    let second = verdict_call(&root, &me, call_pid);
    assert_eq!(second.rc, 0, "{}", s(&second.stderr));
    assert_eq!(
        capability_calls(&log),
        2,
        "no verdict landed under the call pid's blocked cache temp"
    );
    fs::remove_dir(&blocked).expect("remove blocker");
    let third = verdict_call(&root, &me, call_pid);
    assert_eq!(third.rc, 0, "{}", s(&third.stderr));
    assert_eq!(capability_calls(&log), 3);
    assert!(
        verdict.is_file(),
        "the unblocked cache temp landed the verdict"
    );
    let fourth = verdict_call(&root, &me, call_pid);
    assert_eq!(fourth.rc, 0, "{}", s(&fourth.stderr));
    assert_eq!(capability_calls(&log), 3, "the landed verdict stands");
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn a_four_hundred_byte_driver_path_reads_the_verdict_fresh_on_the_second_require() {
    let (root, name) = drive_root_at("long-require", "echo", 400);
    let cap_log = root.join("cap.log");
    let driver = write_driver(
        &root,
        &name,
        &format!(
            "#!/bin/sh\nif [ \"$1\" = capability ]; then\n  printf 'cap\\n' >> '{}'\n  printf '%s\\n' '{CARD}'\n  exit 0\nfi\nexit 0\n",
            cap_log.display()
        ),
    );
    assert_eq!(bytes(&driver).len(), 400);
    config(
        &root,
        &format!("record.format: 2\nstorage.driver: {name}\n"),
    );
    let me = root.join("me");
    fs::write(&me, b"").expect("test setup");
    set_mtime(&driver, past());
    set_mtime(&root.join(".contexture/config"), past());
    set_mtime(&me, past());
    let args = ["require", "store"];
    let first = call(&root, &args, b"");
    assert_eq!(first.rc, 0, "{}", s(&first.stderr));
    assert_eq!(first.stderr, b"");
    assert_eq!(capability_calls(&cap_log), 1);
    let second = call(&root, &args, b"");
    assert_eq!(second.rc, 0, "{}", s(&second.stderr));
    assert_eq!(second.stderr, b"");
    assert_eq!(
        capability_calls(&cap_log),
        1,
        "the second require reads the fresh verdict"
    );
    let file = require_verdict_file(&root, &driver, "store");
    assert!(file.is_file(), "the require verdict landed");
    let len = file
        .file_name()
        .expect("verdict name")
        .to_string_lossy()
        .len();
    assert!(len <= 140, "the require verdict name is {len} bytes");
}

#[test]
fn a_four_hundred_byte_driver_path_reads_the_dispatch_verdict_fresh_on_the_second_call() {
    let (root, name) = drive_root_at("long-dispatch", "echo", 400);
    let cap_log = root.join("cap.log");
    let driver = write_driver(
        &root,
        &name,
        &format!(
            "#!/bin/sh\nif [ \"$1\" = capability ]; then\n  printf 'cap\\n' >> '{}'\n  printf '%s\\n' '{CARD}'\n  exit 0\nfi\nprintf 'one\\n'\n",
            cap_log.display()
        ),
    );
    assert_eq!(bytes(&driver).len(), 400);
    config(
        &root,
        &format!("record.format: 2\nstorage.driver: {name}\n"),
    );
    let me = root.join("me");
    fs::write(&me, b"").expect("test setup");
    set_mtime(&driver, past());
    set_mtime(&root.join(".contexture/config"), past());
    set_mtime(&me, past());
    let first = call(&root, &["store.get", "docs", "a/b"], b"");
    assert_eq!(first.rc, 0, "{}", s(&first.stderr));
    assert_eq!(first.stdout, b"one\n");
    assert_eq!(capability_calls(&cap_log), 1);
    let second = call(&root, &["store.get", "docs", "a/b"], b"");
    assert_eq!(second.rc, 0, "{}", s(&second.stderr));
    assert_eq!(second.stdout, b"one\n");
    assert_eq!(
        capability_calls(&cap_log),
        1,
        "the second call reads the fresh dispatch verdict"
    );
    let file = verdict_file(&root, &driver);
    assert!(file.is_file(), "the dispatch verdict landed");
    let len = file
        .file_name()
        .expect("verdict name")
        .to_string_lossy()
        .len();
    assert_eq!(len, 67, "the dispatch verdict name is bounded");
}

#[test]
fn old_named_verdict_files_are_left_stale_and_never_read_again() {
    let root = scratch("old-name");
    let (driver, log) = verdict_driver(&root);
    let dir = verdicts_dir(&root);
    fs::create_dir_all(&dir).expect("test setup");
    let mut old_name = flattened_verdict_key(&bytes(&driver));
    old_name.extend_from_slice(b".require.store");
    let old = dir.join(String::from_utf8(old_name).expect("utf8 old verdict name"));
    let old_body = [b"declares ".as_slice(), &bytes(&driver), b": store\n"].concat();
    fs::write(&old, &old_body).expect("test setup");
    set_mtime(&old, future());
    let old_mtime = fs::metadata(&old)
        .expect("old verdict meta")
        .modified()
        .expect("old verdict mtime");
    let r = call(&root, &["require", "store"], b"");
    assert_eq!(r.rc, 0, "{}", s(&r.stderr));
    assert_eq!(r.stderr, b"");
    assert_eq!(
        capability_calls(&log),
        1,
        "the old flattened verdict was ignored"
    );
    assert!(require_verdict_file(&root, &driver, "store").is_file());
    assert_eq!(fs::read(&old).expect("the old verdict stays"), old_body);
    assert_eq!(
        fs::metadata(&old)
            .expect("old verdict meta again")
            .modified()
            .expect("old verdict mtime again"),
        old_mtime,
        "the old flattened verdict keeps its mtime"
    );
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn two_different_drivers_never_share_one_verdict() {
    let path_a: Vec<u8> = [b"/ws/a/".as_slice(), &[b'a'; 400]].concat();
    let key_a = verdict_key(&path_a);
    let key_b = verdict_key(b"/ws/b/driver");
    assert_eq!(key_a.len(), 67);
    assert_eq!(key_b.len(), 67);
    assert_ne!(key_a, key_b);

    let root = scratch("mismatch");
    let (driver, log) = verdict_driver(&root);
    let first = call(&root, &["require", "store"], b"");
    assert_eq!(first.rc, 0, "{}", s(&first.stderr));
    assert_eq!(first.stderr, b"");
    assert_eq!(capability_calls(&log), 1);
    let file = require_verdict_file(&root, &driver, "store");
    assert!(file.is_file());
    let other = b"declares /other/driver: store\n";
    fs::write(&file, other).expect("test setup");
    set_mtime(&file, future());
    let second = call(&root, &["require", "store"], b"");
    assert_eq!(second.rc, 0, "{}", s(&second.stderr));
    assert_eq!(second.stderr, b"");
    assert_eq!(
        capability_calls(&log),
        2,
        "a verdict holding another driver's line re-verifies the card"
    );
    let expected = [b"declares ".as_slice(), &bytes(&driver), b": store\n"].concat();
    assert_eq!(
        fs::read(&file).expect("the rewritten verdict"),
        expected,
        "the verdict is overwritten with the matching line"
    );
    let _ = fs::remove_dir_all(&root);
}

fn os_args(raw: &str) -> Vec<OsString> {
    if raw.is_empty() {
        Vec::new()
    } else {
        raw.split('\n').map(OsString::from).collect()
    }
}

#[test]
fn gate_child() {
    let Ok(raw) = std::env::var("CTX_GATE_ARGS") else {
        return;
    };
    let args = os_args(&raw);
    let rc = ctx_storage::resolver::main(&OsString::from("driver-resolver"), &args);
    std::process::exit(rc);
}

extern "C" {
    fn kill(pid: i32, sig: i32) -> i32;
}

fn signal(pid: i32, sig: i32) {
    // SAFETY: the pid is a child this test started
    unsafe {
        kill(pid, sig);
    }
}

// libtest runs the helper on a worker thread while its main thread stays unblocked, so the child
// blocks the standard signals before exec; the shell arm hook then handles them on its own thread.
fn block_signals_child() -> std::io::Result<()> {
    extern "C" {
        fn sigemptyset(set: *mut [u64; 16]) -> i32;
        fn sigaddset(set: *mut [u64; 16], sig: i32) -> i32;
        fn pthread_sigmask(how: i32, set: *const [u64; 16], old: *mut [u64; 16]) -> i32;
    }
    #[cfg(target_os = "linux")]
    const SIG_BLOCK: i32 = 0;
    #[cfg(not(target_os = "linux"))]
    const SIG_BLOCK: i32 = 1;
    let mut s = [0u64; 16];
    // SAFETY: s is a zeroed buffer larger than any platform's sigset_t
    unsafe { sigemptyset(&mut s) };
    for sig in [1, 2, 15] {
        // SAFETY: s was emptied just above and holds the standard signal names
        unsafe { sigaddset(&mut s, sig) };
    }
    // SAFETY: s is filled just above and the child blocks it with a null old set
    unsafe { pthread_sigmask(SIG_BLOCK, &s, std::ptr::null_mut()) };
    Ok(())
}

fn stage_entries(root: &Path, prefix: &str) -> Vec<PathBuf> {
    let tmp = root.join(".contexture/tmp");
    fs::read_dir(&tmp)
        .map(|entries| {
            entries
                .filter_map(|e| e.ok().map(|e| e.path()))
                .filter(|p| {
                    p.file_name()
                        .map(|n| n.to_string_lossy().starts_with(prefix))
                        .unwrap_or(false)
                })
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn signal_during_in_process_posix_write_cleans_lock_temp_and_stage() {
    let root = scratch("posix-signal");
    let workspace = root.join("docs/workspace");
    let old = workspace.join("old");
    fs::create_dir_all(&workspace).expect("docs folder");
    fs::write(&old, b"old\n").expect("test setup");
    let payload = "a".repeat(12 * 1024 * 1024);
    use std::os::unix::process::CommandExt;
    let exe = std::env::current_exe().expect("the test executable");
    let tmp = root.join(".contexture/tmp");
    let mut cmd = Command::new(exe);
    cmd.args(["--exact", "gate_child", "--quiet", "--nocapture"])
        .current_dir(&root)
        .env("CTX_GATE_ARGS", "store.put\ndocs\nworkspace/new")
        .env("CTX_CEILING_DIRECTORIES", &root)
        .env("TMPDIR", &tmp)
        .env("CTX_SCRATCH_ROOT", &tmp)
        .env_remove("CTX_DIR")
        .env_remove("CTX_STORE_WORKSPACE")
        .env_remove("CTX_STORAGE_DRIVER")
        .env_remove("CTX_HELP")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // SAFETY: pre_exec runs the closure in the forked child; block_signals_child only sets the
    // child's signal mask over a set made inside the closure
    unsafe {
        cmd.pre_exec(block_signals_child);
    }
    let mut child = cmd.spawn().expect("the resolver child starts");
    let mut stdin = child.stdin.take().expect("the child stdin pipe");
    let feeder = std::thread::spawn(move || {
        let _ = stdin.write_all(payload.as_bytes());
    });
    let deadline = Instant::now() + Duration::from_secs(60);
    let mut staged = false;
    while Instant::now() < deadline {
        let temp = fs::read_dir(&workspace)
            .map(|entries| {
                entries.filter_map(|e| e.ok()).any(|e| {
                    let name = e.file_name().to_string_lossy().into_owned();
                    name.starts_with(".new")
                })
            })
            .unwrap_or(false);
        if temp {
            staged = true;
            break;
        }
        std::thread::yield_now();
    }
    if !staged {
        let _ = child.kill();
        let _ = child.wait();
        let _ = feeder.join();
        panic!("the posix put never staged its temp under the lock");
    }
    assert!(
        root.join(".contexture/tmp/locks/store-docs.lock").exists(),
        "the posix put held the namespace lock"
    );
    signal(child.id() as i32, 15);
    let deadline = Instant::now() + Duration::from_secs(30);
    let status = loop {
        if let Some(status) = child.try_wait().expect("the child status") {
            break status;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            let _ = feeder.join();
            panic!("the signalled posix write did not end");
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    feeder.join().expect("the stdin feeder ends");
    assert_eq!(
        status.code(),
        Some(143),
        "the shell handler exits by the signal"
    );
    assert!(
        !root.join(".contexture/tmp/locks/store-docs.lock").exists(),
        "the guard released the namespace lock"
    );
    assert!(
        stage_entries(&root, "store-gate.").is_empty(),
        "the staged payload is removed"
    );
    assert_eq!(fs::read(&old).expect("the old key"), b"old\n");
    let names: Vec<String> = fs::read_dir(&workspace)
        .map(|entries| {
            let mut names: Vec<String> = entries
                .filter_map(|e| e.ok())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect();
            names.sort();
            names
        })
        .unwrap_or_default();
    assert_eq!(
        names,
        vec!["old".to_string()],
        "the temp and landed key are gone"
    );
    let _ = fs::remove_dir_all(&root);
}

const FRONT: &str = include_str!("../src/front.rs");
const RESOLVER_MOD: &str = include_str!("../src/resolver/mod.rs");
const CARD_SRC: &str = include_str!("../src/resolver/card.rs");
const POSIX_SIGNAL: &str = include_str!("../src/posix/signal.rs");
const POSIX_CALL: &str = include_str!("../src/posix/call.rs");
const SYS: &str = include_str!("../src/sys.rs");

fn production(src: &str) -> &str {
    src.split("#[cfg(test)]").next().unwrap_or(src)
}

fn between<'a>(src: &'a str, from: &str, to: &str) -> &'a str {
    let Some(i) = src.find(from) else {
        return "";
    };
    let rest = &src[i..];
    match rest.find(to) {
        Some(j) if j > 0 => &rest[..j],
        _ => rest,
    }
}

#[test]
fn source_checks_for_child_wiring_env_paths_and_children_set() {
    let front = production(FRONT);
    let resolver = production(RESOLVER_MOD);
    let card = production(CARD_SRC);
    let sys = production(SYS);
    for forbidden in [
        "env_bytes",
        "std::env",
        "process::exit",
        "stdin_from",
        "set_current_dir",
    ] {
        assert!(!front.contains(forbidden), "front.rs names {forbidden}");
    }
    assert!(front.contains("children: BTreeSet<i32>"));
    assert!(front.contains("remember_child"));
    assert!(front.contains("forget_child"));
    assert!(!front.contains("SHELL_CELLS"));
    assert!(!front.contains("ShellRegistration"));
    assert!(!front.contains("signal_exit"));
    assert!(!front.contains("with_signal_registry"));
    assert!(!front.contains("drop(cells)"));
    assert!(!front.contains("on_signals("));
    assert!(front.contains("crate::registry::register_front_cell"));
    assert!(front.contains("crate::registry::arm_shell_handler()"));
    let at_impl = resolver.find("impl<'a> Front<'a>").expect("impl block");
    let at_run = resolver.find("pub(crate) fn run").expect("run");
    let at_main = resolver.find("pub fn main").expect("main");
    for (name, part) in [
        ("impl Front", &resolver[at_impl..at_run]),
        ("run", &resolver[at_run..at_main]),
    ] {
        for forbidden in [
            "env_bytes",
            "std::env",
            "process::exit",
            "stdin_from",
            "dup2",
        ] {
            assert!(
                !part.contains(forbidden),
                "resolver {name} names {forbidden}"
            );
        }
    }
    let main = &resolver[at_main..];
    for forbidden in ["process::exit", "stdin_from", "dup2"] {
        assert!(!main.contains(forbidden), "resolver main names {forbidden}");
    }
    assert!(resolver.contains("wait_with_output"));
    assert!(resolver.contains("Stdio::inherit()"));
    assert!(resolver.contains("Stdio::piped()"));
    assert!(resolver.contains("Stdio::null()"));
    assert!(resolver.contains("which_with"));
    assert!(resolver.contains("program_with"));
    assert!(resolver.contains("child_path_with"));
    assert!(!resolver.contains("crate::sys::which("));
    assert!(!resolver.contains("crate::sys::program("));
    assert!(!resolver.contains("crate::sys::child_path("));
    let impl_block = between(resolver, "impl<'a> Front<'a>", "pub(crate) fn run");
    assert!(!impl_block.is_empty());
    for forbidden in ["env_bytes", "std::env", "process::exit", "stdin_from"] {
        assert!(
            !impl_block.contains(forbidden),
            "resolver impl Front names {forbidden}"
        );
    }
    for edge in ["PATH", "PATHEXT", "SystemRoot"] {
        assert!(main.contains(edge), "the shell edge reads {edge}");
    }
    let which_with = between(
        sys,
        "#[cfg(windows)]\npub fn which_with(",
        "/// The program lookup",
    );
    assert!(!which_with.is_empty());
    assert!(!which_with.contains("env_bytes"));
    let program_with = between(sys, "pub fn program_with(", "/// The interpreter run");
    assert!(!program_with.is_empty());
    assert!(!program_with.contains("env_bytes"));
    let child_with = between(
        sys,
        "pub fn child_path_with(",
        "/// The first line of a file",
    );
    assert!(!child_with.contains("env_bytes"));
    let run_with = between(sys, "fn run_with(", "/// The file read by sh");
    assert!(!run_with.contains("env_bytes"));
    let run_through = between(sys, "fn run_through_sh(", "/// The line a part");
    assert!(!run_through.contains("env_bytes"));
    assert!(card.contains("&self.pid"));
    assert!(!card.contains("std::process::id"));
    let signal = production(POSIX_SIGNAL);
    assert!(!signal.contains("static REGISTRY"));
    assert!(!signal.contains("static ARMED"));
    assert!(!signal.contains("with_registry"));
    assert!(!signal.contains("on_signals("));
    assert!(signal.contains("crate::registry::arm_shell_handler()"));
    let registry = production(include_str!("../src/registry.rs"));
    assert!(registry.contains("pub fn drain_and_exit("));
    assert!(registry.contains("pub fn drain_and_exit_with("));
    assert!(registry.contains("pub(crate) fn arm_shell_handler()"));
    let call_src = production(POSIX_CALL);
    assert!(call_src.contains("pub(crate) fn is_live_writer(&self) -> bool"));
}
