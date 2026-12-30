//! The posix batch as a function over its call values: argument and parse refusals, the payload
//! read before the lock and a closed reader ignored, settle before the answer, commit failure
//! rollback, a failed rollback keeping lock and stage with the call named in the header, the
//! call's test stop and handed hold, and own-stage skip beside a foreign dead stage's recovery.

#![cfg(test)]

use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ctx_storage::posix::{call, Answer, Call, Nonce, Sink, Waits, Workspace};
use ctx_storage::stop::Stop;
use ctx_storage::sys::{os_bytes, q};

static NEXT: AtomicUsize = AtomicUsize::new(0);

const NOTES: &str = "root: .contexture/notes\nkey: <id>\n";

fn scratch(label: &str) -> PathBuf {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("batch-values-{label}-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let c = root.join(".contexture");
    fs::create_dir_all(c.join("modules/notes")).expect("the module folder");
    fs::create_dir_all(c.join("notes")).expect("the notes root");
    fs::create_dir_all(c.join("tmp")).expect("the scratch folder");
    fs::write(c.join("config"), "record.format: 1\n").expect("the drawer config");
    fs::write(
        c.join("modules/notes/module"),
        "# summary: notes\n# data-format: 1\n",
    )
    .expect("the module manifest");
    fs::write(c.join("modules/notes/data"), NOTES).expect("the data file");
    root
}

fn workspace_value(root: &Path) -> Workspace {
    let root_b = os_bytes(root.as_os_str());
    let drawer = q(&[&root_b, b"/.contexture"]);
    let fallback_tmp = q(&[&root_b, b"/.contexture/tmp/contexture-batch"]);
    Workspace {
        root: root_b,
        drawer,
        fallback_tmp,
        waits: Waits::product(),
    }
}

fn fixed_time(_format: &str) -> Vec<u8> {
    b"20260101-000000".to_vec()
}

fn direct_full(
    workspace: Workspace,
    args: &[&str],
    input: &mut dyn Read,
    stop: Stop,
    waits: Waits,
    pid: &[u8],
    out: Sink,
) -> Answer {
    let mut ws = workspace;
    ws.waits = waits;
    let args: Vec<Vec<u8>> = args.iter().map(|a| a.as_bytes().to_vec()).collect();
    call(Call {
        workspace: Ok(ws),
        name: b"posix".to_vec(),
        place: Vec::new(),
        args: &args,
        input,
        help: false,
        move_token: Vec::new(),
        scratch_root: Vec::new(),
        stop,
        pid: pid.to_vec(),
        start_token: None,
        nonce: Nonce::fixed(1),
        local_time: fixed_time,
        arm: None,
        out,
        err: Sink::capture(),
    })
}

fn direct(workspace: Workspace, args: &[&str], input: &[u8]) -> Answer {
    let mut cursor = Cursor::new(input.to_vec());
    direct_full(
        workspace,
        args,
        &mut cursor,
        Stop::none(),
        Waits::product(),
        b"4242",
        Sink::capture(),
    )
}

fn answer_fail(rc: i32, line: &str) -> Answer {
    Answer {
        rc,
        stdout: Vec::new(),
        stderr: line.as_bytes().to_vec(),
    }
}

fn stage_names(root: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(root.join(".contexture/tmp"))
        .expect("the scratch folder")
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with("store-batch."))
        .collect();
    names.sort();
    names
}

fn lock_path(root: &Path) -> PathBuf {
    root.join(".contexture/tmp/locks/store-notes.lock")
}

fn put(root: &Path, key: &str, body: &str) {
    let p = root.join(".contexture/notes").join(key);
    if let Some(parent) = p.parent() {
        fs::create_dir_all(parent).expect("the key's folder");
    }
    fs::write(&p, body).expect("the key's file");
}

struct ClosedRead;

impl Read for ClosedRead {
    fn read(&mut self, _buf: &mut [u8]) -> std::io::Result<usize> {
        Err(std::io::Error::new(
            std::io::ErrorKind::BrokenPipe,
            "closed input",
        ))
    }
}

#[test]
fn batch_argument_usage_and_parse_refusals_answer_exact_lines() {
    let root = scratch("refusals");
    let ws = workspace_value(&root);
    let cases: &[(&[&str], &str, &str)] = &[
        (
            &["store.batch"],
            "",
            "store.batch: error: store.batch takes one argument, the namespace (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.batch", "notes", "extra"],
            "",
            "store.batch: error: store.batch takes one argument, the namespace (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.batch", "notes"],
            "",
            "store.batch: error: action 1 (? '?'): the batch carries no actions (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.batch", "notes"],
            "\n\n",
            "store.batch: error: action 1 (? '?'): the batch carries no actions (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.batch", "notes"],
            "action=drop\nkey=a\n",
            "store.batch: error: action 1 (drop '?'): unknown action 'drop' (put or delete) (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.batch", "notes"],
            "key=a\n",
            "store.batch: error: action 1 (? '?'): a payload line outside an action (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.batch", "notes"],
            "action=put\n",
            "store.batch: error: action 1 (put '?'): the action carries no key (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.batch", "notes"],
            "action=delete\n",
            "store.batch: error: action 1 (delete '?'): the action carries no key (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.batch", "notes"],
            "action=put\nkey=a\n",
            "store.batch: error: action 1 (put 'a'): a put carries no value (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.batch", "notes"],
            "action=put\nkey=a\nvalue_b64=***\n",
            "store.batch: error: action 1 (put 'a'): malformed base64 value (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.batch", "notes"],
            "action=put\nkey=a\nvalue_b64=YQ\n",
            "store.batch: error: action 1 (put 'a'): malformed base64 value (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.batch", "notes"],
            "action=delete\nkey=a\nvalue_b64=YQ==\n",
            "store.batch: error: action 1 (delete 'a'): a delete carries no value (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.batch", "notes"],
            "action=put\nkey=a\nkey=b\nvalue_b64=YQ==\n",
            "store.batch: error: action 1 (put 'a'): duplicate payload line 'key=' (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.batch", "notes"],
            "action=put\nkey=a\nif-match=\nvalue_b64=YQ==\n",
            "store.batch: error: action 1 (put 'a'): an empty if-match (name a fingerprint or absent) (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.batch", "notes"],
            "action=put\nkey=a\nif-match=absent\nif-match=absent\nvalue_b64=YQ==\n",
            "store.batch: error: action 1 (put 'a'): duplicate payload line 'if-match=' (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.batch", "notes"],
            "action=put\nkey=a\nvalue_b64=YQ==\nvalue_b64=YQ==\n",
            "store.batch: error: action 1 (put 'a'): duplicate payload line 'value_b64=' (ERR_INVALID_ARGUMENT)\n",
        ),
        (
            &["store.batch", "notes"],
            "action=put\nkey=a\nbogus=1\n",
            "store.batch: error: action 1 (put 'a'): unknown payload line 'bogus=1' (ERR_INVALID_ARGUMENT)\n",
        ),
    ];
    for (args, input, line) in cases {
        let answer = direct(ws.clone(), args, input.as_bytes());
        assert_eq!(answer, answer_fail(1, line), "{args:?} {input:?}");
        assert!(
            stage_names(&root).is_empty(),
            "no stage left for {args:?} {input:?}"
        );
        assert!(
            !lock_path(&root).exists(),
            "no lock left for {args:?} {input:?}"
        );
    }
    assert!(
        fs::read_dir(root.join(".contexture/notes"))
            .expect("the notes root")
            .next()
            .is_none(),
        "no refusal writes a key"
    );
}

struct LockProbeRead {
    lock: PathBuf,
    payload: Vec<u8>,
    pos: usize,
    seen: Option<bool>,
}

impl Read for LockProbeRead {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if self.seen.is_none() {
            self.seen = Some(self.lock.exists());
        }
        let rest = &self.payload[self.pos..];
        if rest.is_empty() {
            return Ok(0);
        }
        let n = rest.len().min(buf.len());
        buf[..n].copy_from_slice(&rest[..n]);
        self.pos += n;
        Ok(n)
    }
}

#[test]
fn batch_reads_its_payload_before_the_lock_and_ignores_a_closed_reader() {
    let root = scratch("payload-order");
    let ws = workspace_value(&root);
    let mut probe = LockProbeRead {
        lock: lock_path(&root),
        payload: b"action=put\nkey=probe\nvalue_b64=cHJvYmU=\n".to_vec(),
        pos: 0,
        seen: None,
    };
    let answer = direct_full(
        ws.clone(),
        &["store.batch", "notes"],
        &mut probe,
        Stop::none(),
        Waits::product(),
        b"4242",
        Sink::capture(),
    );
    assert_eq!(
        answer,
        Answer {
            rc: 0,
            stdout: b"{\"namespace\":\"notes\",\"actions\":1}\n".to_vec(),
            stderr: Vec::new(),
        }
    );
    assert_eq!(
        probe.seen,
        Some(false),
        "the payload is read before the namespace lock is held"
    );
    assert_eq!(
        fs::read(root.join(".contexture/notes/probe")).expect("probe"),
        b"probe"
    );
    assert!(stage_names(&root).is_empty());
    assert!(!lock_path(&root).exists());

    let closed = direct_full(
        ws,
        &["store.batch", "notes"],
        &mut ClosedRead,
        Stop::none(),
        Waits::product(),
        b"4242",
        Sink::capture(),
    );
    assert_eq!(
        closed,
        answer_fail(
            1,
            "store.batch: error: action 1 (? '?'): the batch carries no actions (ERR_INVALID_ARGUMENT)\n"
        )
    );
}

struct SettleProbe {
    tmp: PathBuf,
    lock: PathBuf,
    seen: Arc<Mutex<Option<(bool, bool)>>>,
}

impl Write for SettleProbe {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let stage = fs::read_dir(&self.tmp)
            .map(|rd| {
                rd.filter_map(|e| e.ok())
                    .any(|e| e.file_name().to_string_lossy().starts_with("store-batch."))
            })
            .unwrap_or(false);
        *self.seen.lock().unwrap_or_else(|e| e.into_inner()) = Some((stage, self.lock.exists()));
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[test]
fn batch_settles_the_stage_and_lock_before_it_writes_its_answer() {
    let root = scratch("settle-before-answer");
    let ws = workspace_value(&root);
    let seen = Arc::new(Mutex::new(None));
    let writer = SettleProbe {
        tmp: root.join(".contexture/tmp"),
        lock: lock_path(&root),
        seen: Arc::clone(&seen),
    };
    let boxed: Box<dyn Write + Send> = Box::new(writer);
    let mut cursor = Cursor::new(b"action=put\nkey=one\nvalue_b64=b25lCg==\n".to_vec());
    let answer = direct_full(
        ws,
        &["store.batch", "notes"],
        &mut cursor,
        Stop::none(),
        Waits::product(),
        b"4242",
        Sink::live(Ok(boxed)),
    );
    assert_eq!(
        (
            answer.rc,
            answer.stdout.as_slice(),
            answer.stderr.as_slice()
        ),
        (
            0,
            b"{\"namespace\":\"notes\",\"actions\":1}\n".as_slice(),
            b"".as_slice()
        )
    );
    let seen = *seen.lock().unwrap_or_else(|e| e.into_inner());
    assert_eq!(
        seen,
        Some((false, false)),
        "the stage and the lock are gone before the answer is written"
    );
    assert_eq!(
        fs::read(root.join(".contexture/notes/one")).expect("one"),
        b"one\n"
    );
}

#[cfg(unix)]
fn mode_denies_writes(dir: &Path) -> bool {
    let probe = dir.join(".mode-probe");
    match fs::write(&probe, b"") {
        Ok(()) => {
            let _ = fs::remove_file(&probe);
            false
        }
        Err(_) => true,
    }
}

#[cfg(unix)]
#[test]
fn batch_commit_failure_rolls_back_and_removes_stage_and_lock() {
    use std::os::unix::fs::PermissionsExt;
    let root = scratch("commit-rollback");
    put(&root, "c/a", "c/a\n");
    put(&root, "d/x", "x\n");
    let d = root.join(".contexture/notes/d");
    fs::set_permissions(&d, fs::Permissions::from_mode(0o555)).expect("read-only d");
    if !mode_denies_writes(&d) {
        fs::set_permissions(&d, fs::Permissions::from_mode(0o755)).expect("restore d");
        return;
    }
    let mut cursor = Cursor::new(
        b"action=delete\nkey=c/a\naction=put\nkey=d/y\nvalue_b64=cmVmdXNlZAo=\n".to_vec(),
    );
    let answer = direct_full(
        workspace_value(&root),
        &["store.batch", "notes"],
        &mut cursor,
        Stop::none(),
        Waits::product(),
        b"4242",
        Sink::capture(),
    );
    fs::set_permissions(&d, fs::Permissions::from_mode(0o755)).expect("restore d");
    assert_eq!(
        answer,
        answer_fail(
            2,
            "store.batch: error: action 2 (put 'd/y'): the storage write of key 'd/y' failed (ERR_STORAGE_WRITE)\n"
        )
    );
    assert_eq!(
        fs::read(root.join(".contexture/notes/c/a")).expect("c/a"),
        b"c/a\n"
    );
    assert!(!root.join(".contexture/notes/d/y").exists());
    assert_eq!(
        fs::read(root.join(".contexture/notes/d/x")).expect("d/x"),
        b"x\n"
    );
    assert!(stage_names(&root).is_empty(), "the stage is removed");
    assert!(!lock_path(&root).exists(), "the lock is released");
    let mut names: Vec<String> = fs::read_dir(root.join(".contexture/notes"))
        .expect("the notes root")
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names, vec!["c", "d"], "no temp or partial key is left");
}

#[cfg(unix)]
#[test]
fn batch_failed_rollback_keeps_lock_and_stage_and_its_header_names_the_call() {
    use ctx_storage::stop::StopPoint;
    use std::os::unix::fs::PermissionsExt;
    let root = scratch("failed-rollback");
    put(&root, "c/a", "c/a\n");
    put(&root, "d/x", "x\n");
    let c = root.join(".contexture/notes/c");
    let d = root.join(".contexture/notes/d");
    fs::set_permissions(&d, fs::Permissions::from_mode(0o555)).expect("read-only d");
    if !mode_denies_writes(&d) {
        fs::set_permissions(&d, fs::Permissions::from_mode(0o755)).expect("restore d");
        return;
    }
    let at_action_one = c.clone();
    let stop = Stop::callback(move |point| {
        if point == StopPoint::BatchAction(1) {
            fs::set_permissions(&at_action_one, fs::Permissions::from_mode(0o555))
                .expect("read-only c at action 1");
        }
    });
    let mut cursor = Cursor::new(b"action=delete\nkey=c/a\naction=delete\nkey=d/x\n".to_vec());
    let answer = direct_full(
        workspace_value(&root),
        &["store.batch", "notes"],
        &mut cursor,
        stop,
        Waits::product(),
        b"999999999",
        Sink::capture(),
    );
    assert_eq!(
        answer,
        answer_fail(
            2,
            "store.batch: error: action 2 (delete 'd/x'): the storage remove of key 'd/x' failed (ERR_STORAGE_WRITE)\nstore.batch: error: the batch in namespace 'notes' could not be rolled back; its lock and stage stay held and the next change there tries again (ERR_STORAGE_WRITE)\n"
        )
    );
    let mut nonce = Nonce::fixed(1);
    let tail = String::from_utf8(nonce.tail()).expect("the nonce tail");
    let stage_name = format!("store-batch.{tail}");
    assert_eq!(
        stage_names(&root),
        vec![stage_name.clone()],
        "the stage stays on a failed rollback"
    );
    let stage = root.join(".contexture/tmp").join(&stage_name);
    let log = fs::read_to_string(stage.join("log")).expect("the log stays");
    let ws_text = String::from_utf8(os_bytes(root.as_os_str())).expect("the workspace text");
    assert_eq!(
        log,
        format!(
            "posix-batch 1 999999999 notes {ws_text}\nx bak.1 .contexture/notes/c/a\nx bak.2 .contexture/notes/d/x\n"
        ),
        "the header names the pid, namespace, and workspace and the log keeps both records"
    );
    assert_eq!(
        fs::read(stage.join("bak.1")).expect("the first backup stays"),
        b"c/a\n"
    );
    assert_eq!(
        fs::read(stage.join("bak.2")).expect("the second backup stays"),
        b"x\n"
    );
    let lock = lock_path(&root);
    assert!(lock.is_dir(), "the lock stays on a failed rollback");
    assert_eq!(
        fs::read_to_string(lock.join("pid")).expect("the lock pid"),
        "999999999\n"
    );
    assert!(
        !root.join(".contexture/notes/c/a").exists(),
        "the delete took c/a and the rollback could not restore it"
    );
    assert_eq!(
        fs::read(root.join(".contexture/notes/d/x")).expect("d/x"),
        b"x\n"
    );

    fs::set_permissions(&c, fs::Permissions::from_mode(0o755)).expect("restore c");
    fs::set_permissions(&d, fs::Permissions::from_mode(0o755)).expect("restore d");
    let mut next = Cursor::new(b"next\n".to_vec());
    let recovered = direct_full(
        workspace_value(&root),
        &["store.put", "notes", "z/q"],
        &mut next,
        Stop::none(),
        Waits::product(),
        b"4243",
        Sink::capture(),
    );
    assert_eq!(
        recovered,
        Answer {
            rc: 0,
            stdout: b"{\"namespace\":\"notes\",\"key\":\"z/q\"}\n".to_vec(),
            stderr: Vec::new(),
        }
    );
    assert_eq!(
        fs::read(root.join(".contexture/notes/c/a")).expect("c/a restored"),
        b"c/a\n"
    );
    assert_eq!(
        fs::read(root.join(".contexture/notes/d/x")).expect("d/x stays"),
        b"x\n"
    );
    assert_eq!(
        fs::read(root.join(".contexture/notes/z/q")).expect("z/q"),
        b"next\n"
    );
    assert!(
        stage_names(&root).is_empty(),
        "the retained stage is settled and removed"
    );
    assert!(
        !lock_path(&root).exists(),
        "the retained lock is gone once settled"
    );
}

#[cfg(unix)]
#[test]
fn batch_failed_put_over_an_existing_file_rolls_back_clean_when_the_backup_is_the_same_file() {
    use std::os::unix::fs::PermissionsExt;
    let root = scratch("same-file-rollback");
    put(&root, "c/a", "old\n");
    let c = root.join(".contexture/notes/c");
    fs::set_permissions(&c, fs::Permissions::from_mode(0o555)).expect("read-only c");
    if !mode_denies_writes(&c) {
        fs::set_permissions(&c, fs::Permissions::from_mode(0o755)).expect("restore c");
        return;
    }
    let mut cursor = Cursor::new(b"action=put\nkey=c/a\nvalue_b64=bmV3Cg==\n".to_vec());
    let answer = direct_full(
        workspace_value(&root),
        &["store.batch", "notes"],
        &mut cursor,
        Stop::none(),
        Waits::product(),
        b"4242",
        Sink::capture(),
    );
    fs::set_permissions(&c, fs::Permissions::from_mode(0o755)).expect("restore c");
    assert_eq!(
        answer,
        answer_fail(
            2,
            "store.batch: error: action 1 (put 'c/a'): the storage write of key 'c/a' failed (ERR_STORAGE_WRITE)\n"
        ),
        "the unchanged target whose backup is the same file rolls back without a failed-rollback notice"
    );
    assert_eq!(
        fs::read(root.join(".contexture/notes/c/a")).expect("c/a"),
        b"old\n",
        "the old value stays whole"
    );
    assert!(stage_names(&root).is_empty(), "the stage is removed");
    assert!(!lock_path(&root).exists(), "the lock is released");
    let mut next = Cursor::new(b"next\n".to_vec());
    let landed = direct_full(
        workspace_value(&root),
        &["store.put", "notes", "c/b"],
        &mut next,
        Stop::none(),
        Waits::product(),
        b"4243",
        Sink::capture(),
    );
    assert_eq!(
        landed,
        Answer {
            rc: 0,
            stdout: b"{\"namespace\":\"notes\",\"key\":\"c/b\"}\n".to_vec(),
            stderr: Vec::new(),
        },
        "the next write lands on the released lock"
    );
    assert_eq!(
        fs::read(root.join(".contexture/notes/c/a")).expect("c/a"),
        b"old\n"
    );
    assert_eq!(
        fs::read(root.join(".contexture/notes/c/b")).expect("c/b"),
        b"next\n"
    );
}

fn stop_batch(root: &Path, stop: Stop, hold: Duration) -> (Answer, Duration) {
    let mut waits = Waits::product();
    waits.test_stop_hold = hold;
    let input = b"action=put\nkey=a1\nvalue_b64=YQ==\naction=put\nkey=a2\nvalue_b64=Yg==\naction=put\nkey=a3\nvalue_b64=Yw==\n";
    let mut cursor = Cursor::new(input.to_vec());
    let start = Instant::now();
    let answer = direct_full(
        workspace_value(root),
        &["store.batch", "notes"],
        &mut cursor,
        stop,
        waits,
        b"4242",
        Sink::capture(),
    );
    (answer, start.elapsed())
}

#[test]
fn batch_test_stop_holds_the_matching_action_for_the_handed_wait_and_ignores_others() {
    let hold = Duration::from_millis(400);
    let matching = scratch("stop-match");
    let notes = matching.join(".contexture/notes");
    let seen = Arc::new(Mutex::new((None, None)));
    let done = Arc::new(AtomicBool::new(false));
    let watcher = {
        let notes = notes.clone();
        let seen = Arc::clone(&seen);
        let done = Arc::clone(&done);
        std::thread::spawn(move || {
            let mut a2 = None;
            let mut a3 = None;
            loop {
                if a2.is_none() && notes.join("a2").exists() {
                    a2 = Some(Instant::now());
                }
                if a3.is_none() && notes.join("a3").exists() {
                    a3 = Some(Instant::now());
                }
                if a2.is_some() && a3.is_some() {
                    break;
                }
                if done.load(Ordering::Relaxed) {
                    if a2.is_none() && notes.join("a2").exists() {
                        a2 = Some(Instant::now());
                    }
                    if a3.is_none() && notes.join("a3").exists() {
                        a3 = Some(Instant::now());
                    }
                    break;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            *seen.lock().unwrap_or_else(|e| e.into_inner()) = (a2, a3);
        })
    };
    let (answer, elapsed) = stop_batch(&matching, Stop::hold_action(2), hold);
    done.store(true, Ordering::Relaxed);
    watcher.join().expect("the watcher thread");
    assert_eq!(
        answer,
        Answer {
            rc: 0,
            stdout: b"{\"namespace\":\"notes\",\"actions\":3}\n".to_vec(),
            stderr: Vec::new(),
        }
    );
    assert!(
        elapsed >= Duration::from_millis(350),
        "action 2 held for the handed wait: {elapsed:?}"
    );
    assert!(
        elapsed < Duration::from_secs(5),
        "the short handed hold ends quickly: {elapsed:?}"
    );
    let (a2, a3) = *seen.lock().unwrap_or_else(|e| e.into_inner());
    let (Some(a2), Some(a3)) = (a2, a3) else {
        panic!("the watcher saw both actions land: {a2:?} {a3:?}");
    };
    let gap = a3.duration_since(a2);
    assert!(
        gap >= Duration::from_millis(300),
        "the hold sits after action 2 and before action 3: {gap:?}"
    );
    for (key, value) in [("a1", "a"), ("a2", "b"), ("a3", "c")] {
        assert_eq!(
            fs::read(notes.join(key)).expect("the key"),
            value.as_bytes()
        );
    }
    assert!(stage_names(&matching).is_empty());
    assert!(!lock_path(&matching).exists());

    let other = scratch("stop-other");
    let (answer, elapsed) = stop_batch(&other, Stop::hold_action(99), hold);
    assert_eq!(answer.rc, 0);
    assert!(
        elapsed < Duration::from_millis(350),
        "a different action never holds: {elapsed:?}"
    );
    let none = scratch("stop-none");
    let (answer, elapsed) = stop_batch(&none, Stop::none(), hold);
    assert_eq!(answer.rc, 0);
    assert!(
        elapsed < Duration::from_millis(350),
        "no stop never holds: {elapsed:?}"
    );
}

#[test]
fn batch_skips_its_own_stage_and_recovers_a_foreign_dead_stage() {
    let root = scratch("own-stage");
    put(&root, "k1", "changed\n");
    let foreign = root.join(".contexture/tmp/store-batch.Dead01");
    fs::create_dir_all(&foreign).expect("the foreign stage");
    let ws_text = String::from_utf8(os_bytes(root.as_os_str())).expect("the workspace text");
    fs::write(
        foreign.join("log"),
        format!("posix-batch 1 999999999 notes {ws_text}\np bak.1 .contexture/notes/k1\n"),
    )
    .expect("the foreign log");
    fs::write(foreign.join("bak.1"), b"old\n").expect("the foreign backup");
    let mut cursor = Cursor::new(b"action=put\nkey=k3\nvalue_b64=b3JpZ2lu\n".to_vec());
    let answer = direct_full(
        workspace_value(&root),
        &["store.batch", "notes"],
        &mut cursor,
        Stop::none(),
        Waits::product(),
        b"4242",
        Sink::capture(),
    );
    assert_eq!(
        answer,
        Answer {
            rc: 0,
            stdout: b"{\"namespace\":\"notes\",\"actions\":1}\n".to_vec(),
            stderr: Vec::new(),
        }
    );
    assert_eq!(
        fs::read(root.join(".contexture/notes/k1")).expect("k1"),
        b"old\n",
        "the foreign dead stage was rolled back"
    );
    assert_eq!(
        fs::read(root.join(".contexture/notes/k3")).expect("k3"),
        b"origin",
        "the call's own stage landed"
    );
    assert!(!foreign.exists(), "the foreign stage is removed");
    assert!(stage_names(&root).is_empty(), "the call leaves no stage");
    assert!(!lock_path(&root).exists(), "no lock is left");
}
