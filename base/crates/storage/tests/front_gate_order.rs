//! Direct front-door gate-order proofs with a driver handed in: each gate rule refuses in its
//! place before any driver call, the format is re-read every call, the counter logs once at the
//! entry, record admission admits reserved keys, and a live sink's write failure is not ignored.

#![cfg(test)]

use std::cell::RefCell;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use ctx_storage::drawer::LookupError;
use ctx_storage::front::{
    call as front_call, Admission, DriverCall, DriverValue, EnvPaths, FrontCall, FrontWorkspace,
};
use ctx_storage::posix::{Answer, Nonce, Sink, Waits};

static NEXT: AtomicUsize = AtomicUsize::new(0);
static SERIAL: Mutex<()> = Mutex::new(());

fn serial() -> std::sync::MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(|e| e.into_inner())
}

fn fixed_time(_format: &str) -> Vec<u8> {
    b"20260101-000000".to_vec()
}

fn scratch(label: &str) -> PathBuf {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("front-gate-{label}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for dir in [
        ".contexture/modules/note",
        ".contexture/modules/pair",
        ".contexture/modules/probe",
        ".contexture/tmp",
        ".contexture/storage/drivers/posix",
    ] {
        std::fs::create_dir_all(root.join(dir)).expect("test setup");
    }
    std::fs::write(root.join(".contexture/config"), "record.format: 2\n").expect("test setup");
    std::fs::write(root.join(".contexture/modules/note/data"), "key: <id>\n").expect("test setup");
    std::fs::write(root.join(".contexture/modules/pair/data"), "key: <a>/<b>\n")
        .expect("test setup");
    std::fs::write(
        root.join(".contexture/modules/probe/data"),
        "key: <a>/<b>\n",
    )
    .expect("test setup");
    let driver = root.join(format!(
        ".contexture/storage/drivers/posix/driver{}",
        ctx_storage::sys::EXE_SUFFIX
    ));
    std::fs::write(&driver, b"").expect("test setup");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&driver, std::fs::Permissions::from_mode(0o755))
            .expect("test setup");
    }
    root
}

fn bytes(p: &Path) -> Vec<u8> {
    p.to_string_lossy().as_bytes().to_vec()
}

fn append(a: &[u8], b: &[u8]) -> Vec<u8> {
    let mut v = a.to_vec();
    v.extend_from_slice(b);
    v
}

fn ws(root: &Path) -> FrontWorkspace {
    let r = bytes(root);
    FrontWorkspace {
        drawer: append(&r, b"/.contexture"),
        root: r,
        fallback_tmp: append(&bytes(root), b"/.contexture/tmp"),
        waits: Waits::product(),
        place: Vec::new(),
    }
}

struct RecordedCall {
    args: Vec<Vec<u8>>,
    input: Vec<u8>,
}

struct ProbeDriver {
    rc: i32,
    out: Vec<u8>,
    err: Vec<u8>,
    calls: RefCell<Vec<RecordedCall>>,
}

impl ProbeDriver {
    fn new(rc: i32) -> ProbeDriver {
        ProbeDriver {
            rc,
            out: Vec::new(),
            err: Vec::new(),
            calls: RefCell::new(Vec::new()),
        }
    }

    fn with_out(rc: i32, out: &[u8]) -> ProbeDriver {
        ProbeDriver {
            rc,
            out: out.to_vec(),
            err: Vec::new(),
            calls: RefCell::new(Vec::new()),
        }
    }

    fn calls(&self) -> Vec<Vec<Vec<u8>>> {
        self.calls.borrow().iter().map(|c| c.args.clone()).collect()
    }

    fn last_input(&self) -> Vec<u8> {
        self.calls
            .borrow()
            .last()
            .map(|c| c.input.clone())
            .unwrap_or_default()
    }
}

impl DriverValue for ProbeDriver {
    fn call(&self, call: DriverCall<'_>) -> Answer {
        self.calls.borrow_mut().push(RecordedCall {
            args: call.args.to_vec(),
            input: call.input.to_vec(),
        });
        Answer {
            rc: self.rc,
            stdout: self.out.clone(),
            stderr: self.err.clone(),
        }
    }
}

struct FailRead;

impl Read for FailRead {
    fn read(&mut self, _buf: &mut [u8]) -> std::io::Result<usize> {
        Err(std::io::Error::other(
            "stdin must not be read before the gate",
        ))
    }
}

struct RepeatRead {
    remaining: usize,
}

impl Read for RepeatRead {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.remaining == 0 {
            return Ok(0);
        }
        let n = self.remaining.min(buf.len()).min(1 << 16);
        buf[..n].fill(b'a');
        self.remaining -= n;
        Ok(n)
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "direct front call helper carries the call values"
)]
fn invoke_sinks(
    workspace: Result<FrontWorkspace, LookupError>,
    pwd: &Path,
    args: &[&str],
    input: &mut dyn Read,
    admission: Admission,
    help: bool,
    driver: Option<&dyn DriverValue>,
    out: Sink,
    err: Sink,
) -> Answer {
    let a: Vec<Vec<u8>> = args.iter().map(|s| s.as_bytes().to_vec()).collect();
    let p = bytes(pwd);
    let me = append(&p, b"/driver-resolver");
    let scratch_root = append(&p, b"/.contexture/tmp");
    let fc = FrontCall {
        workspace,
        pwd: p.clone(),
        me,
        admission,
        args: &a,
        input,
        help,
        move_token: Vec::new(),
        env_driver: Vec::new(),
        scratch_root,
        stop: ctx_storage::stop::Stop::none(),
        pid: b"4242".to_vec(),
        start_token: None,
        nonce: Nonce::fixed(7),
        local_time: fixed_time,
        env_paths: EnvPaths::default(),
        arm: None,
        driver,
        out,
        err,
    };
    front_call(fc)
}

fn invoke(
    root: &Path,
    args: &[&str],
    input: &[u8],
    admission: Admission,
    help: bool,
    driver: Option<&dyn DriverValue>,
) -> Answer {
    let mut slice: &[u8] = input;
    invoke_sinks(
        Ok(ws(root)),
        root,
        args,
        &mut slice,
        admission,
        help,
        driver,
        Sink::capture(),
        Sink::capture(),
    )
}

fn error_line(root: &Path, args: &[&str], input: &[u8], driver: &ProbeDriver) -> String {
    let before = driver.calls.borrow().len();
    let a = invoke(root, args, input, Admission::Module, false, Some(driver));
    assert_eq!(
        driver.calls.borrow().len(),
        before,
        "{args:?} reached the driver"
    );
    assert!(
        a.stdout.is_empty(),
        "{args:?}: stdout {:?}",
        String::from_utf8_lossy(&a.stdout)
    );
    String::from_utf8_lossy(&a.stderr).into_owned()
}

fn refusal(root: &Path, args: &[&str], input: &[u8], driver: &ProbeDriver) -> (i32, String) {
    let before = driver.calls.borrow().len();
    let a = invoke(root, args, input, Admission::Module, false, Some(driver));
    assert_eq!(
        driver.calls.borrow().len(),
        before,
        "{args:?} reached the driver"
    );
    assert!(
        a.stdout.is_empty(),
        "{args:?}: stdout {:?}",
        String::from_utf8_lossy(&a.stdout)
    );
    (a.rc, String::from_utf8_lossy(&a.stderr).into_owned())
}

fn write_config(root: &Path, text: &str) {
    std::fs::write(root.join(".contexture/config"), text).expect("test setup");
}

fn marker(root: &Path, pid: &str, target: &str, source: &str) {
    let m = root.join(".contexture/tmp/locks/storage-moving");
    std::fs::create_dir_all(&m).expect("test setup");
    std::fs::write(m.join("pid"), format!("{pid}\n")).expect("test setup");
    std::fs::write(m.join("target"), format!("{target}\n")).expect("test setup");
    std::fs::write(m.join("source"), format!("{source}\n")).expect("test setup");
}

#[test]
fn format_reread_follows_newer_malformed_unreadable_and_admits_format_one() {
    let _g = serial();
    let root = scratch("format");
    let driver = ProbeDriver::new(0);
    let ok = invoke(
        &root,
        &["store.get", "note", "a"],
        b"",
        Admission::Module,
        false,
        Some(&driver),
    );
    assert_eq!(ok.rc, 0, "{}", String::from_utf8_lossy(&ok.stderr));
    let ok_write = invoke(
        &root,
        &["store.put", "note", "a"],
        b"v\n",
        Admission::Module,
        false,
        Some(&driver),
    );
    assert_eq!(
        ok_write.rc,
        0,
        "{}",
        String::from_utf8_lossy(&ok_write.stderr)
    );
    assert_eq!(driver.calls().len(), 2);
    let config = root.join(".contexture/config");
    let product_config = format!("{}/.contexture/config", root.display());
    write_config(&root, "record.format: 3\nrecord.written-by: 9.9.9\n");
    let newer = "driver-resolver: error: this drawer's record.format is 3, written by ctx 9.9.9, newer than this ctx reads (2); update ctx to a version that reads it (ERR_INVALID_TRANSITION)\n".to_string();
    assert_eq!(
        refusal(&root, &["store.get", "note", "a"], b"", &driver),
        (1, newer.clone())
    );
    assert_eq!(
        refusal(&root, &["store.put", "note", "a"], b"v\n", &driver),
        (1, newer)
    );
    write_config(&root, "record.format: 2\n");
    let again = invoke(
        &root,
        &["store.get", "note", "a"],
        b"",
        Admission::Module,
        false,
        Some(&driver),
    );
    assert_eq!(again.rc, 0);
    assert_eq!(driver.calls().len(), 3, "restored format follows a read");
    let again_write = invoke(
        &root,
        &["store.put", "note", "a"],
        b"v\n",
        Admission::Module,
        false,
        Some(&driver),
    );
    assert_eq!(
        again_write.rc,
        0,
        "{}",
        String::from_utf8_lossy(&again_write.stderr)
    );
    assert_eq!(driver.calls().len(), 4, "restored format follows a write");
    write_config(&root, "record.format: x\n");
    let malformed = format!(
        "driver-resolver: error: the workspace configuration at {} holds a malformed record.format 'x'; set it to 1 or run ctx init in a fresh workspace (ERR_INVALID_ARGUMENT)\n",
        product_config
    );
    assert_eq!(
        refusal(&root, &["store.get", "note", "a"], b"", &driver),
        (1, malformed.clone())
    );
    assert_eq!(
        refusal(&root, &["store.put", "note", "a"], b"v\n", &driver),
        (1, malformed)
    );
    write_config(&root, "record.format: 1\n");
    let one = invoke(
        &root,
        &["store.get", "note", "a"],
        b"",
        Admission::Module,
        false,
        Some(&driver),
    );
    assert_eq!(one.rc, 0, "format 1 stays admitted");
    let one_write = invoke(
        &root,
        &["store.put", "note", "a"],
        b"v\n",
        Admission::Module,
        false,
        Some(&driver),
    );
    assert_eq!(
        one_write.rc,
        0,
        "{}",
        String::from_utf8_lossy(&one_write.stderr)
    );
    assert_eq!(
        driver.calls().len(),
        6,
        "format 1 stays admitted for a write"
    );
    write_config(&root, "record.format: 2\n");
    let two_write = invoke(
        &root,
        &["store.put", "note", "a"],
        b"v\n",
        Admission::Module,
        false,
        Some(&driver),
    );
    assert_eq!(
        two_write.rc,
        0,
        "{}",
        String::from_utf8_lossy(&two_write.stderr)
    );
    assert_eq!(
        driver.calls().len(),
        7,
        "the change from format 1 to 2 follows"
    );
    let unreadable = format!(
        "driver-resolver: error: cannot read the workspace configuration at {}; fix its permissions or contents (ERR_STORAGE_READ)\n",
        product_config
    );
    std::fs::write(&config, b"# \xff a note\n").expect("test setup");
    assert_eq!(
        refusal(&root, &["store.get", "note", "a"], b"", &driver),
        (2, unreadable.clone())
    );
    assert_eq!(
        refusal(&root, &["store.put", "note", "a"], b"v\n", &driver),
        (2, unreadable.clone())
    );
    write_config(&root, "record.format: 2\n");
    let after_unreadable = invoke(
        &root,
        &["store.put", "note", "a"],
        b"v\n",
        Admission::Module,
        false,
        Some(&driver),
    );
    assert_eq!(
        after_unreadable.rc,
        0,
        "{}",
        String::from_utf8_lossy(&after_unreadable.stderr)
    );
    assert_eq!(
        driver.calls().len(),
        8,
        "a readable format follows a write after unreadable"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let before = driver.calls.borrow().len();
        std::fs::set_permissions(&config, std::fs::Permissions::from_mode(0o000))
            .expect("test setup");
        let readable = std::fs::read(&config).is_ok();
        let get = invoke(
            &root,
            &["store.get", "note", "a"],
            b"",
            Admission::Module,
            false,
            Some(&driver),
        );
        let put = invoke(
            &root,
            &["store.put", "note", "a"],
            b"v\n",
            Admission::Module,
            false,
            Some(&driver),
        );
        std::fs::set_permissions(&config, std::fs::Permissions::from_mode(0o644))
            .expect("test setup");
        if !readable {
            assert_eq!(get.rc, 2);
            assert_eq!(String::from_utf8_lossy(&get.stderr), unreadable);
            assert_eq!(put.rc, 2);
            assert_eq!(String::from_utf8_lossy(&put.stderr), unreadable);
            assert_eq!(
                driver.calls().len(),
                before,
                "an unreadable format reached the driver"
            );
            let after = invoke(
                &root,
                &["store.put", "note", "a"],
                b"v\n",
                Admission::Module,
                false,
                Some(&driver),
            );
            assert_eq!(after.rc, 0);
            assert_eq!(
                driver.calls().len(),
                before + 1,
                "a readable format follows a write under permissions"
            );
        }
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn counter_logs_once_with_batch_actions_and_lookup_errors() {
    let _g = serial();
    let root = scratch("counter");
    let log = root.join("storage.log");
    let trace = root.join("trace.jsonl");
    for key in [
        "CTX_TEST_STORAGE_LOG",
        "CTX_TEST_STORAGE_TRACE",
        "CTX_TEST_CHILD_LOG",
    ] {
        std::env::remove_var(key);
    }
    std::env::set_var("CTX_TEST_STORAGE_LOG", &log);
    std::env::set_var("CTX_TEST_STORAGE_TRACE", &trace);
    let nodrawer = LookupError::NoDrawer {
        cwd: b"/nowhere".to_vec(),
        ceilings: Vec::new(),
    };
    let mut empty: &[u8] = b"";
    let a = invoke_sinks(
        Err(nodrawer.clone()),
        &root,
        &["store.get", "unit", "u/state"],
        &mut empty,
        Admission::Module,
        false,
        None,
        Sink::capture(),
        Sink::capture(),
    );
    assert_eq!(a.rc, 1);
    let wire3 = b"action=put\nkey=a\nvalue_b64=QQ==\nnoise\naction=delete\nkey=b\naction=put\nkey=c\nvalue_b64=QQ==\n";
    let mut w3: &[u8] = wire3;
    let b = invoke_sinks(
        Err(nodrawer.clone()),
        &root,
        &["store.batch", "unit"],
        &mut w3,
        Admission::Module,
        false,
        None,
        Sink::capture(),
        Sink::capture(),
    );
    assert_eq!(b.rc, 1);
    let mut noargs: &[u8] = b"";
    let c = invoke_sinks(
        Err(nodrawer.clone()),
        &root,
        &["--driver=fixture"],
        &mut noargs,
        Admission::Module,
        false,
        None,
        Sink::capture(),
        Sink::capture(),
    );
    assert_eq!(c.rc, 1);
    let driver = ProbeDriver::new(0);
    let d = invoke(
        &root,
        &["store.get", "note", "a"],
        b"",
        Admission::Module,
        false,
        Some(&driver),
    );
    assert_eq!(d.rc, 0, "{}", String::from_utf8_lossy(&d.stderr));
    let wire2 = b"action=put\nkey=a\nvalue_b64=QQ==\naction=delete\nkey=b\n";
    let e = invoke(
        &root,
        &["store.batch", "note"],
        wire2,
        Admission::Module,
        false,
        Some(&driver),
    );
    assert_eq!(e.rc, 0, "{}", String::from_utf8_lossy(&e.stderr));
    let stood = String::from_utf8(std::fs::read(&log).expect("log")).expect("utf8");
    assert_eq!(
        stood,
        "store.get\nstore.batch 3\n--driver=fixture\nstore.get\nstore.batch 2\n"
    );
    let traced = String::from_utf8(std::fs::read(&trace).expect("trace")).expect("utf8");
    assert_eq!(
        traced,
        concat!(
            "{\"op\":\"store.get\",\"args\":[\"unit\",\"u/state\"]}\n",
            "{\"op\":\"store.batch\",\"args\":[\"unit\"],\"writes\":3}\n",
            "{\"op\":\"--driver=fixture\",\"args\":[]}\n",
            "{\"op\":\"store.get\",\"args\":[\"note\",\"a\"]}\n",
            "{\"op\":\"store.batch\",\"args\":[\"note\"],\"writes\":2}\n"
        )
    );
    for key in [
        "CTX_TEST_STORAGE_LOG",
        "CTX_TEST_STORAGE_TRACE",
        "CTX_TEST_CHILD_LOG",
    ] {
        std::env::remove_var(key);
    }
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn lookup_error_precedes_option_shape() {
    let _g = serial();
    let root = scratch("lookup");
    let nodrawer = LookupError::NoDrawer {
        cwd: b"/nowhere".to_vec(),
        ceilings: Vec::new(),
    };
    let mut empty: &[u8] = b"";
    let a = invoke_sinks(
        Err(nodrawer),
        &root,
        &["-d"],
        &mut empty,
        Admission::Module,
        false,
        None,
        Sink::capture(),
        Sink::capture(),
    );
    assert_eq!(a.rc, 1);
    assert!(a.stdout.is_empty());
    assert_eq!(
        String::from_utf8_lossy(&a.stderr),
        "driver-resolver: error: no drawer found from /nowhere to the filesystem root (CTX_CEILING_DIRECTORIES is unset); run ctx init to set up a workspace (ERR_ENTITY_NOT_FOUND)\n"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn help_mode_refuses_before_freeze_and_override() {
    let _g = serial();
    let root = scratch("help");
    marker(&root, &std::process::id().to_string(), "other", "posix");
    let driver = ProbeDriver::new(0);
    let a = invoke(
        &root,
        &["store.put", "note", "a"],
        b"v\n",
        Admission::Module,
        true,
        Some(&driver),
    );
    assert_eq!(a.rc, 1);
    assert!(driver.calls().is_empty());
    assert_eq!(
        String::from_utf8_lossy(&a.stderr),
        "driver-resolver: ERROR: store.put refused in help mode: help writes nothing (ERR_INVALID_ARGUMENT)\n"
    );
    let b = invoke(
        &root,
        &["store.put", "note", "a"],
        b"v\n",
        Admission::Module,
        false,
        Some(&driver),
    );
    assert_eq!(b.rc, 2);
    assert_eq!(
        String::from_utf8_lossy(&b.stderr),
        "store.put: error: storage is being moved to another driver; retry after the move ends (ERR_STORAGE_LOCKED)\n"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn freeze_check_precedes_override_and_gate_on_reads_and_writes() {
    let _g = serial();
    let root = scratch("freeze");
    marker(&root, &std::process::id().to_string(), "other", "posix");
    let driver = ProbeDriver::new(0);
    let mut input = FailRead;
    let a = invoke_sinks(
        Ok(ws(&root)),
        &root,
        &["store.put", "note", "a"],
        &mut input,
        Admission::Module,
        false,
        Some(&driver),
        Sink::capture(),
        Sink::capture(),
    );
    assert_eq!(a.rc, 2, "{}", String::from_utf8_lossy(&a.stderr));
    assert!(driver.calls().is_empty());
    assert_eq!(
        String::from_utf8_lossy(&a.stderr),
        "store.put: error: storage is being moved to another driver; retry after the move ends (ERR_STORAGE_LOCKED)\n"
    );
    let read = invoke(
        &root,
        &["store.list", "note"],
        b"",
        Admission::Module,
        false,
        Some(&driver),
    );
    assert_eq!(read.rc, 0, "{}", String::from_utf8_lossy(&read.stderr));
    assert_eq!(
        driver.calls(),
        vec![vec![b"store.list".to_vec(), b"note".to_vec()]]
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn override_refuses_writes_before_the_key_gate() {
    let _g = serial();
    let root = scratch("override");
    write_config(&root, "record.format: 2\nstorage.driver: posix\n");
    let driver = ProbeDriver::new(0);
    let a = invoke(
        &root,
        &["--driver=rec", "store.put", "note", "bad key"],
        b"v\n",
        Admission::Module,
        false,
        Some(&driver),
    );
    assert_eq!(a.rc, 1);
    assert!(driver.calls().is_empty());
    assert_eq!(
        String::from_utf8_lossy(&a.stderr),
        "store.put: error: the driver override 'rec' reads only; writes go through the configured driver 'posix' (ERR_INVALID_ARGUMENT)\n"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn key_rule_runs_before_declaration_gate() {
    let _g = serial();
    let root = scratch("key-first");
    std::fs::write(
        root.join(".contexture/modules/note/data"),
        "key: <id>\nbogus: x\n",
    )
    .expect("test setup");
    let driver = ProbeDriver::new(0);
    let a = error_line(&root, &["store.put", "note", "bad key"], b"v\n", &driver);
    assert_eq!(
        a,
        "store.put: error: malformed key 'bad key' (ERR_INVALID_ARGUMENT)\n"
    );
    let b = error_line(&root, &["store.get", "note", "bad key"], b"", &driver);
    assert_eq!(
        b,
        "store.get: error: malformed key 'bad key' (ERR_INVALID_ARGUMENT)\n"
    );
    let c = error_line(
        &root,
        &["store.batch", "note"],
        b"action=put\nkey=bad key\nvalue_b64=QQ==\n",
        &driver,
    );
    assert_eq!(
        c,
        "store.batch: error: action 1 (put 'bad key'): malformed key 'bad key' (ERR_INVALID_ARGUMENT)\n"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn pattern_runs_after_declaration_gate() {
    let _g = serial();
    let root = scratch("pattern-after");
    std::fs::write(
        root.join(".contexture/modules/note/data"),
        "key: <id>\nbogus: x\n",
    )
    .expect("test setup");
    let driver = ProbeDriver::new(0);
    let a = error_line(&root, &["store.put", "note", "a"], b"v\n", &driver);
    assert_eq!(
        a,
        "store.put: error: unknown field 'bogus' in the data file (ERR_INVALID_ARGUMENT)\n"
    );
    let b = error_line(&root, &["store.put", "pair", "a"], b"v\n", &driver);
    assert_eq!(
        b,
        "store.put: error: key 'a' does not match the namespace pattern '<a>/<b>' (ERR_INVALID_ARGUMENT)\n"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn value_cap_runs_before_declaration_and_pattern() {
    let _g = serial();
    let root = scratch("value-cap");
    std::fs::write(
        root.join(".contexture/modules/note/data"),
        "key: <id>\nbogus: x\n",
    )
    .expect("test setup");
    let big = vec![b'A'; 16 * 1024 * 1024 + 1];
    let driver = ProbeDriver::new(0);
    let a = error_line(&root, &["store.put", "note", "a"], &big, &driver);
    assert_eq!(
        a,
        "store.put: error: the value of key 'a' is 16777217 bytes, past the 16 MiB cap (16777216 bytes) (ERR_INVALID_ARGUMENT)\n"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn batch_check_runs_before_declaration_value_and_driver_shape() {
    let _g = serial();
    let root = scratch("batch-first");
    std::fs::write(
        root.join(".contexture/modules/note/data"),
        "key: <id>\nbogus: x\n",
    )
    .expect("test setup");
    let driver = ProbeDriver::new(0);
    let a = error_line(
        &root,
        &["store.batch", "note"],
        b"action=put\nkey=bad key\nvalue_b64=QQ==\n",
        &driver,
    );
    assert_eq!(
        a,
        "store.batch: error: action 1 (put 'bad key'): malformed key 'bad key' (ERR_INVALID_ARGUMENT)\n"
    );
    let b = error_line(
        &root,
        &["store.batch", "note"],
        b"action=put\nkey=bad key\nvalue_b64=QQ==\nif-match=\n",
        &driver,
    );
    assert_eq!(
        b,
        "store.batch: error: action 1 (put 'bad key'): an empty if-match (name a fingerprint or absent) (ERR_INVALID_ARGUMENT)\n"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn huge_plain_put_streams_to_the_cap_refusal_counting_every_byte() {
    let _g = serial();
    let root = scratch("huge-put");
    let driver = ProbeDriver::new(0);
    let mut input = RepeatRead {
        remaining: 32 * 1024 * 1024,
    };
    let refused = invoke_sinks(
        Ok(ws(&root)),
        &root,
        &["store.put", "note", "a"],
        &mut input,
        Admission::Module,
        false,
        Some(&driver),
        Sink::capture(),
        Sink::capture(),
    );
    assert_eq!(refused.rc, 1);
    assert!(refused.stdout.is_empty());
    assert!(driver.calls().is_empty());
    assert_eq!(
        String::from_utf8_lossy(&refused.stderr),
        "store.put: error: the value of key 'a' is 33554432 bytes, past the 16 MiB cap (16777216 bytes) (ERR_INVALID_ARGUMENT)\n"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn record_admission_value_admits_reserved_keys_and_stays_strict_for_module() {
    let _g = serial();
    let root = scratch("admission");
    let driver = ProbeDriver::new(0);
    let plain = invoke(
        &root,
        &["store.put", "probe", "_decl/x"],
        b"v\n",
        Admission::Module,
        false,
        Some(&driver),
    );
    assert_eq!(plain.rc, 1);
    assert!(driver.calls().is_empty());
    assert_eq!(
        String::from_utf8_lossy(&plain.stderr),
        "store.put: error: malformed key '_decl/x' (ERR_INVALID_ARGUMENT)\n"
    );
    let direct = invoke(
        &root,
        &["store.put", "probe", "_decl/x"],
        b"v\n",
        Admission::RecordPath,
        false,
        Some(&driver),
    );
    assert_eq!(direct.rc, 0, "{}", String::from_utf8_lossy(&direct.stderr));
    assert_eq!(
        driver.calls(),
        vec![vec![
            b"store.put".to_vec(),
            b"probe".to_vec(),
            b"_decl/x".to_vec()
        ]]
    );
    assert_eq!(driver.last_input(), b"v\n");
    let routed = invoke(
        &root,
        &["record.put", "probe", "_decl/x"],
        b"v\n",
        Admission::Module,
        false,
        Some(&driver),
    );
    assert_eq!(routed.rc, 0, "{}", String::from_utf8_lossy(&routed.stderr));
    let empty_seg = error_line(&root, &["record.put", "probe", "_decl//x"], b"v\n", &driver);
    assert_eq!(
        empty_seg,
        "store.put: error: malformed key '_decl//x' (ERR_INVALID_ARGUMENT)\n"
    );
    let trace = invoke(
        &root,
        &["record.get", "probe", "_trace/a/b"],
        b"",
        Admission::Module,
        false,
        Some(&driver),
    );
    assert_eq!(trace.rc, 0, "{}", String::from_utf8_lossy(&trace.stderr));
    let plain_trace = error_line(&root, &["store.get", "probe", "_trace/a/b"], b"", &driver);
    assert_eq!(
        plain_trace,
        "store.get: error: malformed key '_trace/a/b' (ERR_INVALID_ARGUMENT)\n"
    );
    let wire = b"action=put\nkey=_trace/a/b\nvalue_b64=QQ==\nif-match=absent\naction=put\nkey=_decl/x\nvalue_b64=QQ==\nif-match=absent\n";
    let batch = invoke(
        &root,
        &["record.batch", "probe"],
        wire,
        Admission::Module,
        false,
        Some(&driver),
    );
    assert_eq!(batch.rc, 0, "{}", String::from_utf8_lossy(&batch.stderr));
    let plain_batch = error_line(&root, &["store.batch", "probe"], wire, &driver);
    assert_eq!(
        plain_batch,
        "store.batch: error: action 1 (put '_trace/a/b'): malformed key '_trace/a/b' (ERR_INVALID_ARGUMENT)\n"
    );
    let list_driver = ProbeDriver::with_out(
        0,
        b"{\"namespace\":\"probe\",\"keys\":[\"_trace/u/finding/F/1\",\"a/b\"]}\n",
    );
    let prefix = invoke(
        &root,
        &["record.list", "probe", "_trace/u/finding/F/"],
        b"",
        Admission::Module,
        false,
        Some(&list_driver),
    );
    assert_eq!(prefix.rc, 0, "{}", String::from_utf8_lossy(&prefix.stderr));
    assert_eq!(
        String::from_utf8_lossy(&prefix.stdout),
        "{\"namespace\":\"probe\",\"keys\":[\"_trace/u/finding/F/1\",\"a/b\"]}\n"
    );
    let plain_prefix = error_line(
        &root,
        &["store.list", "probe", "_trace/u/finding/F/"],
        b"",
        &driver,
    );
    assert_eq!(
        plain_prefix,
        "store.list: error: malformed key prefix '_trace/u/finding/F/' (ERR_INVALID_ARGUMENT)\n"
    );
    let _ = std::fs::remove_dir_all(&root);
}

const FRONT: &str = include_str!("../src/front.rs");
const RESOLVER_MOD: &str = include_str!("../src/resolver/mod.rs");
const RESOLVER_GATE: &str = include_str!("../src/resolver/gate.rs");
const RESOLVER_DOOR: &str = include_str!("../src/resolver/door.rs");
const RESOLVER_FREEZE: &str = include_str!("../src/resolver/freeze.rs");
const RESOLVER_CARD: &str = include_str!("../src/resolver/card.rs");
const RESOLVER_RECORD: &str = include_str!("../src/resolver/record.rs");

fn production(src: &str) -> &str {
    src.split("#[cfg(test)]").next().unwrap_or(src)
}

#[test]
fn source_has_no_env_exit_static_or_fd_tricks_on_the_direct_path() {
    let _g = serial();
    let front = production(FRONT);
    for forbidden in [
        "env_bytes",
        "std::env",
        "process::exit",
        "stdin_from",
        "set_current_dir",
    ] {
        assert!(
            !front.contains(forbidden),
            "front.rs names {forbidden} on the direct path"
        );
    }
    assert_eq!(
        front.matches("static ").count(),
        0,
        "front.rs holds no signal registry statics; holds live in the process registry"
    );
    assert!(front.contains("let registration = if arm.is_some() || crate::registry::app_handled()"));
    assert!(front.contains("Some(crate::registry::register_front_cell(Arc::clone(&held)))"));
    assert!(front.contains("crate::registry::arm_shell_handler()"));
    assert!(!front.contains("on_signals("));
    let at_impl = RESOLVER_MOD.find("impl<'a> Front<'a>").expect("impl block");
    let at_run = RESOLVER_MOD.find("pub(crate) fn run").expect("run");
    let at_main = RESOLVER_MOD.find("pub fn main").expect("main");
    let direct = &RESOLVER_MOD[at_impl..at_run];
    let commands = &RESOLVER_MOD[at_run..at_main];
    for (name, part) in [("impl Front", direct), ("run", commands)] {
        for forbidden in ["env_bytes", "std::env", "process::exit", "stdin_from"] {
            assert!(
                !part.contains(forbidden),
                "resolver {name} names {forbidden}"
            );
        }
    }
    let shell = &RESOLVER_MOD[at_main..];
    assert!(shell.contains("env_bytes"));
    assert!(!shell.contains("process::exit"));
    for (name, src) in [
        ("gate", RESOLVER_GATE),
        ("door", RESOLVER_DOOR),
        ("freeze", RESOLVER_FREEZE),
        ("card", RESOLVER_CARD),
        ("record", RESOLVER_RECORD),
    ] {
        let prod = production(src);
        for forbidden in [
            "env_bytes",
            "std::env",
            "process::exit",
            "stdin_from",
            "set_current_dir",
        ] {
            assert!(
                !prod.contains(forbidden),
                "resolver {name}.rs names {forbidden}"
            );
        }
        assert!(
            !prod.lines().any(|l| l.trim_start().starts_with("static ")
                || l.trim_start().starts_with("pub static ")),
            "resolver {name}.rs declares a static item"
        );
    }
    assert!(!production(RESOLVER_MOD).contains("stdin_from"));
    assert!(!production(RESOLVER_CARD).contains("std::process::id"));
}

#[test]
fn an_app_declared_handler_registers_front_and_driver_holds_without_an_arm_hook() {
    let _g = serial();
    use ctx_storage::posix::{self, Call as PosixCall};
    use ctx_storage::registry::{self, occupancy};
    use std::sync::mpsc;

    registry::declare_app_handler();
    let root = scratch("app-holds");
    struct HoldProbe;
    impl DriverValue for HoldProbe {
        fn call(&self, _call: DriverCall<'_>) -> Answer {
            assert!(
                occupancy().holds >= 1,
                "front held state is registered when the app handler is declared"
            );
            Answer {
                rc: 0,
                stdout: Vec::new(),
                stderr: Vec::new(),
            }
        }
    }
    let probe = HoldProbe;
    let answer = invoke(
        &root,
        &["store.get", "note", "a"],
        b"",
        Admission::Module,
        false,
        Some(&probe),
    );
    assert_eq!(answer.rc, 0, "{}", String::from_utf8_lossy(&answer.stderr));
    assert_eq!(occupancy().holds, 0, "front hold released after the call");

    struct GateRead {
        started: mpsc::Sender<()>,
        release: mpsc::Receiver<()>,
        first: bool,
    }
    impl Read for GateRead {
        fn read(&mut self, _buf: &mut [u8]) -> std::io::Result<usize> {
            if self.first {
                self.first = false;
                let _ = self.started.send(());
                let _ = self.release.recv();
            }
            Ok(0)
        }
    }
    let (started_tx, started_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let r = bytes(&root);
    let ws = posix::Workspace {
        root: r.clone(),
        drawer: append(&r, b"/.contexture"),
        fallback_tmp: append(&r, b"/.contexture/tmp"),
        waits: Waits::product(),
    };
    let args = vec![b"store.batch".to_vec(), b"note".to_vec()];
    let handle = std::thread::spawn(move || {
        let mut reader = GateRead {
            started: started_tx,
            release: release_rx,
            first: true,
        };
        let call = PosixCall {
            workspace: Ok(ws),
            name: b"posix".to_vec(),
            place: Vec::new(),
            args: &args,
            input: &mut reader,
            help: false,
            move_token: Vec::new(),
            scratch_root: Vec::new(),
            stop: ctx_storage::stop::Stop::none(),
            pid: b"4242".to_vec(),
            start_token: None,
            nonce: Nonce::fixed(1),
            local_time: fixed_time,
            arm: None,
            out: Sink::capture(),
            err: Sink::capture(),
        };
        posix::call(call)
    });
    started_rx
        .recv_timeout(std::time::Duration::from_secs(2))
        .expect("the blocked parse");
    let during = occupancy();
    assert_eq!(
        during.holds, 1,
        "driver guard cell registered when the app handler is declared"
    );
    assert!(during.batches >= 1);
    release_tx.send(()).expect("release the reader");
    let _ = handle.join().expect("the batch thread");
    assert_eq!(occupancy().holds, 0, "driver hold released after the call");
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn live_sink_error_is_not_ignored() {
    let _g = serial();
    let root = scratch("live-sink");
    std::fs::create_dir_all(root.join("note")).expect("test setup");
    std::fs::write(root.join("note/a"), b"v\n").expect("test setup");
    let mut empty: &[u8] = b"";
    let closed = || {
        Sink::live(Err(std::io::Error::new(
            std::io::ErrorKind::BrokenPipe,
            "closed",
        )))
    };
    let get = invoke_sinks(
        Ok(ws(&root)),
        &root,
        &["store.get", "note", "a"],
        &mut empty,
        Admission::Module,
        false,
        None,
        closed(),
        Sink::capture(),
    );
    assert_eq!(get.rc, 2);
    assert!(get.stdout.is_empty());
    assert_eq!(
        String::from_utf8_lossy(&get.stderr),
        "store.get: error: cannot read key 'a' in namespace 'note' (ERR_STORAGE_READ)\n"
    );
    let mut empty2: &[u8] = b"";
    let list = invoke_sinks(
        Ok(ws(&root)),
        &root,
        &["store.list", "note"],
        &mut empty2,
        Admission::Module,
        false,
        None,
        closed(),
        Sink::capture(),
    );
    assert_eq!(list.rc, 2);
    assert!(list.stdout.is_empty());
    assert_eq!(
        String::from_utf8_lossy(&list.stderr),
        "store.list: error: the answer cannot be written (ERR_STORAGE_WRITE)\n"
    );
    let _ = std::fs::remove_dir_all(&root);
}
