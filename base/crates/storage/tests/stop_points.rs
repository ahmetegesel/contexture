//! The stop value at every point of a change: the points hit in order with the disk state they
//! see, a callback pause resumed and holding the lock, a panic abort rolling back with no lock,
//! stage, or temp left and a panic after Committed leaving the change whole, Stop::None taking no
//! branch, the shell selector parsed by Stop::from_edge, and the shell edge holding a batch at
//! the matching action.

#![cfg(test)]

use std::fs;
use std::io::{Cursor, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use ctx_storage::posix::{call, Answer, Call, Nonce, Sink, Waits, Workspace};
use ctx_storage::registry::{self, Occupancy};
use ctx_storage::stop::{Stop, StopPoint};
use ctx_storage::sys::{os_bytes, q};

static NEXT: AtomicUsize = AtomicUsize::new(0);
static SERIAL: Mutex<()> = Mutex::new(());

const NOTES: &str = "root: .contexture/notes\nkey: <id>\n";
const NOTES_FALLBACK: &str =
    "root: .contexture/notes\nfallback_root: .contexture/legacy\nkey: <id>\n";
const EMPTY: Occupancy = Occupancy {
    driver_locks: 0,
    batches: 0,
    turns: 0,
    holds: 0,
};
const BATCH_WIRE: &[u8] =
    b"action=put\nkey=a1\nvalue_b64=YQ==\naction=put\nkey=a2\nvalue_b64=Yg==\naction=put\nkey=a3\nvalue_b64=Yw==\n";
const ROLLBACK_WIRE: &[u8] =
    b"action=put\nkey=k0\nvalue_b64=bmV3Cg==\naction=put\nkey=a2\nvalue_b64=YTE=\naction=put\nkey=a3\nvalue_b64=YTI=\n";

fn serial() -> std::sync::MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(|e| e.into_inner())
}

fn scratch(label: &str) -> PathBuf {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("stop-points-{label}-{}-{n}", std::process::id()));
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

fn with_fallback(root: &Path) {
    fs::write(root.join(".contexture/modules/notes/data"), NOTES_FALLBACK).expect("the data file");
    fs::create_dir_all(root.join(".contexture/legacy/top")).expect("the fallback folder");
    fs::write(root.join(".contexture/legacy/top/x"), b"legacy\n").expect("the fallback key");
}

fn short_waits() -> Waits {
    let mut waits = Waits::product();
    waits.lock = Duration::from_millis(500);
    waits.poll = Duration::from_millis(5);
    waits.grace = 2;
    waits.release_tries = 10;
    waits.release_step = Duration::from_millis(1);
    waits.test_stop_hold = Duration::from_millis(80);
    waits
}

fn fixed_time(_format: &str) -> Vec<u8> {
    b"20260101-000000".to_vec()
}

fn direct(root: &Path, args: &[&str], input: &[u8], stop: Stop, waits: Waits) -> Answer {
    let root_b = os_bytes(root.as_os_str());
    let ws = Workspace {
        root: root_b.clone(),
        drawer: q(&[&root_b, b"/.contexture"]),
        fallback_tmp: q(&[&root_b, b"/.contexture/tmp/contexture-stop"]),
        waits,
    };
    let argv: Vec<Vec<u8>> = args.iter().map(|a| a.as_bytes().to_vec()).collect();
    let mut cursor = Cursor::new(input.to_vec());
    call(Call {
        workspace: Ok(ws),
        name: b"posix".to_vec(),
        place: Vec::new(),
        args: &argv,
        input: &mut cursor,
        help: false,
        move_token: Vec::new(),
        scratch_root: Vec::new(),
        stop,
        pid: b"4242".to_vec(),
        start_token: None,
        nonce: Nonce::fixed(1),
        local_time: fixed_time,
        arm: None,
        out: Sink::capture(),
        err: Sink::capture(),
    })
}

fn put(root: &Path, key: &str, value: &[u8], stop: Stop, waits: Waits) -> Answer {
    direct(root, &["store.put", "notes", key], value, stop, waits)
}

fn delete(root: &Path, key: &str, stop: Stop, waits: Waits) -> Answer {
    direct(root, &["store.delete", "notes", key], b"", stop, waits)
}

fn lock_path(root: &Path) -> PathBuf {
    root.join(".contexture/tmp/locks/store-notes.lock")
}

fn stages(root: &Path) -> Vec<String> {
    let mut out: Vec<String> = fs::read_dir(root.join(".contexture/tmp"))
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| n.starts_with("store-batch."))
                .collect()
        })
        .unwrap_or_default();
    out.sort();
    out
}

fn stage_done(root: &Path) -> bool {
    stages(root)
        .iter()
        .any(|s| root.join(".contexture/tmp").join(s).join("done").exists())
}

fn stage_log(root: &Path) -> bool {
    stages(root)
        .iter()
        .any(|s| root.join(".contexture/tmp").join(s).join("log").exists())
}

fn temp_names(dir: &Path, out: &mut Vec<String>) {
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    for entry in rd.flatten() {
        let p = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if p.is_dir() {
            temp_names(&p, out);
        } else if name.starts_with('.') {
            out.push(name);
        }
    }
}

fn temps(root: &Path) -> Vec<String> {
    let mut out = Vec::new();
    temp_names(&root.join(".contexture/notes"), &mut out);
    out.sort();
    out
}

fn clean_after(root: &Path) {
    assert!(
        !lock_path(root).exists(),
        "the namespace lock folder is gone"
    );
    assert!(
        stages(root).is_empty(),
        "no batch stage is left: {:?}",
        stages(root)
    );
    assert!(
        temps(root).is_empty(),
        "no put temp is left: {:?}",
        temps(root)
    );
    assert_eq!(
        registry::occupancy(),
        EMPTY,
        "the process lists read empty after the change"
    );
}

#[test]
fn stop_none_takes_no_branch_and_no_byte() {
    let _serial = serial();
    for point in [
        StopPoint::Locked,
        StopPoint::Staged,
        StopPoint::BatchAction(1),
        StopPoint::BeforeCommit,
        StopPoint::Committed,
    ] {
        let start = Instant::now();
        Stop::none().hit(point, Duration::from_millis(300));
        assert!(
            start.elapsed() < Duration::from_millis(50),
            "Stop::None never holds at {point:?}: {:?}",
            start.elapsed()
        );
    }
    assert!(matches!(Stop::none(), Stop::None));
    assert!(matches!(Stop::default(), Stop::None));
    assert_eq!(format!("{:?}", Stop::none()), "Stop::None");
    assert_eq!(
        format!("{:?}", Stop::hold_action(2)),
        "Stop::HoldAction { action: 2 }"
    );
    assert_eq!(format!("{:?}", Stop::callback(|_| {})), "Stop::Callback");

    let root = scratch("none");
    let answer = put(&root, "k", b"old\n", Stop::none(), short_waits());
    assert_eq!(
        answer,
        Answer {
            rc: 0,
            stdout: b"{\"namespace\":\"notes\",\"key\":\"k\"}\n".to_vec(),
            stderr: Vec::new(),
        }
    );
    assert_eq!(
        fs::read(root.join(".contexture/notes/k")).expect("the key"),
        b"old\n"
    );
    clean_after(&root);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn stop_value_and_point_are_send_sync_copy_and_default() {
    fn assert_send_sync<T: Send + Sync>() {}
    assert_send_sync::<Stop>();
    assert_send_sync::<StopPoint>();
    let point = StopPoint::BatchAction(3);
    let copy = point;
    assert_eq!(point, copy);
    assert_ne!(StopPoint::Locked, StopPoint::Staged);
    let default = Stop::default();
    assert!(matches!(default, Stop::None));
}

type PutPoint = (StopPoint, Option<Vec<u8>>, bool, bool);

fn seen_push(
    seen: &Arc<Mutex<Vec<PutPoint>>>,
    point: StopPoint,
    value: Option<Vec<u8>>,
    lock: bool,
    temp: bool,
) {
    seen.lock()
        .unwrap_or_else(|e| e.into_inner())
        .push((point, value, lock, temp));
}

#[test]
fn callback_points_put_cond_and_delete_follow_the_effect() {
    let _serial = serial();
    let root = scratch("points-put");
    fs::create_dir_all(root.join(".contexture/notes")).expect("notes root");
    fs::write(root.join(".contexture/notes/k"), b"old\n").expect("old value");
    let seen = Arc::new(Mutex::new(Vec::new()));
    let stop = {
        let seen = Arc::clone(&seen);
        let root = root.clone();
        Stop::callback(move |point| {
            let value = fs::read(root.join(".contexture/notes/k")).ok();
            let lock = lock_path(&root).is_dir();
            let temp = !temps(&root).is_empty();
            seen_push(&seen, point, value, lock, temp);
        })
    };
    let answer = put(&root, "k", b"new\n", stop, short_waits());
    assert_eq!(
        answer.rc,
        0,
        "{:?}",
        String::from_utf8_lossy(&answer.stderr)
    );
    assert_eq!(
        fs::read(root.join(".contexture/notes/k")).expect("the key"),
        b"new\n"
    );
    let got = seen.lock().unwrap_or_else(|e| e.into_inner()).clone();
    assert_eq!(
        got.iter().map(|r| r.0).collect::<Vec<_>>(),
        vec![StopPoint::Locked, StopPoint::Staged, StopPoint::Committed]
    );
    assert_eq!(got[0].1.as_deref(), Some(&b"old\n"[..]));
    assert_eq!(got[1].1.as_deref(), Some(&b"old\n"[..]));
    assert_eq!(got[2].1.as_deref(), Some(&b"new\n"[..]));
    assert!(
        got.iter().all(|r| r.2),
        "the lock folder is held at every point"
    );
    assert!(!got[0].3, "no temp stands at Locked");
    assert!(got[1].3, "the temp stands at Staged before the replace");
    assert!(!got[2].3, "the temp is renamed away at Committed");
    clean_after(&root);
    let _ = fs::remove_dir_all(&root);

    let root = scratch("points-cond-put");
    fs::write(root.join(".contexture/notes/k"), b"old\n").expect("old value");
    let expect = ctx_storage::sha256::hex(b"old\n");
    let seen = Arc::new(Mutex::new(Vec::new()));
    let stop = {
        let seen = Arc::clone(&seen);
        let root = root.clone();
        Stop::callback(move |point| {
            let value = fs::read(root.join(".contexture/notes/k")).ok();
            let lock = lock_path(&root).is_dir();
            seen_push(&seen, point, value, lock, false);
        })
    };
    let answer = direct(
        &root,
        &[
            "store.cond",
            "notes",
            "put",
            "k",
            std::str::from_utf8(&expect).expect("hex"),
        ],
        b"new\n",
        stop,
        short_waits(),
    );
    assert_eq!(
        answer.rc,
        0,
        "{:?}",
        String::from_utf8_lossy(&answer.stderr)
    );
    let got = seen.lock().unwrap_or_else(|e| e.into_inner()).clone();
    assert_eq!(
        got.iter().map(|r| r.0).collect::<Vec<_>>(),
        vec![StopPoint::Locked, StopPoint::Staged, StopPoint::Committed]
    );
    assert_eq!(got[0].1.as_deref(), Some(&b"old\n"[..]));
    assert_eq!(got[1].1.as_deref(), Some(&b"old\n"[..]));
    assert_eq!(got[2].1.as_deref(), Some(&b"new\n"[..]));
    assert!(got.iter().all(|r| r.2));
    clean_after(&root);
    let _ = fs::remove_dir_all(&root);

    let root = scratch("points-cond-delete");
    fs::write(root.join(".contexture/notes/k"), b"old\n").expect("old value");
    let expect = ctx_storage::sha256::hex(b"old\n");
    let seen = Arc::new(Mutex::new(Vec::new()));
    let stop = {
        let seen = Arc::clone(&seen);
        let root = root.clone();
        Stop::callback(move |point| {
            let value = fs::read(root.join(".contexture/notes/k")).ok();
            seen_push(&seen, point, value, lock_path(&root).is_dir(), false);
        })
    };
    let answer = direct(
        &root,
        &[
            "store.cond",
            "notes",
            "delete",
            "k",
            std::str::from_utf8(&expect).expect("hex"),
        ],
        b"",
        stop,
        short_waits(),
    );
    assert_eq!(
        answer.rc,
        0,
        "{:?}",
        String::from_utf8_lossy(&answer.stderr)
    );
    let got = seen.lock().unwrap_or_else(|e| e.into_inner()).clone();
    assert_eq!(
        got.iter().map(|r| r.0).collect::<Vec<_>>(),
        vec![StopPoint::Locked, StopPoint::Committed]
    );
    assert_eq!(got[0].1.as_deref(), Some(&b"old\n"[..]));
    assert_eq!(got[1].1, None);
    clean_after(&root);
    let _ = fs::remove_dir_all(&root);

    let root = scratch("points-delete");
    fs::create_dir_all(root.join(".contexture/notes/a")).expect("folder");
    fs::write(root.join(".contexture/notes/a/k"), b"old\n").expect("old value");
    let seen = Arc::new(Mutex::new(Vec::new()));
    let stop = {
        let seen = Arc::clone(&seen);
        let root = root.clone();
        Stop::callback(move |point| {
            let value = fs::read(root.join(".contexture/notes/a/k")).ok();
            seen_push(&seen, point, value, lock_path(&root).is_dir(), false);
        })
    };
    let answer = delete(&root, "a/k", stop, short_waits());
    assert_eq!(
        answer.rc,
        0,
        "{:?}",
        String::from_utf8_lossy(&answer.stderr)
    );
    let got = seen.lock().unwrap_or_else(|e| e.into_inner()).clone();
    assert_eq!(
        got.iter().map(|r| r.0).collect::<Vec<_>>(),
        vec![StopPoint::Locked, StopPoint::Committed]
    );
    assert_eq!(got[0].1.as_deref(), Some(&b"old\n"[..]));
    assert_eq!(got[1].1, None);
    assert!(
        !root.join(".contexture/notes/a").exists(),
        "the empty folder is pruned"
    );
    clean_after(&root);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn callback_points_promote_and_batch_follow_the_steps() {
    let _serial = serial();
    let root = scratch("points-promote");
    with_fallback(&root);
    let seen = Arc::new(Mutex::new(Vec::new()));
    let stop = {
        let seen = Arc::clone(&seen);
        let root = root.clone();
        Stop::callback(move |point| {
            let root_has = root.join(".contexture/notes/top/x").exists();
            let fallback_has = root.join(".contexture/legacy/top/x").exists();
            let lock = lock_path(&root).is_dir();
            seen.lock().unwrap_or_else(|e| e.into_inner()).push((
                point,
                root_has,
                fallback_has,
                lock,
            ));
        })
    };
    let answer = direct(
        &root,
        &["store.promote", "notes", "top/"],
        b"",
        stop,
        short_waits(),
    );
    assert_eq!(
        answer.rc,
        0,
        "{:?}",
        String::from_utf8_lossy(&answer.stderr)
    );
    let got = seen.lock().unwrap_or_else(|e| e.into_inner()).clone();
    assert_eq!(
        got.iter().map(|r| r.0).collect::<Vec<_>>(),
        vec![StopPoint::Locked, StopPoint::Committed]
    );
    assert_eq!(got[0], (StopPoint::Locked, false, true, true));
    assert_eq!(got[1], (StopPoint::Committed, true, false, true));
    assert_eq!(
        fs::read(root.join(".contexture/notes/top/x")).expect("the moved key"),
        b"legacy\n"
    );
    clean_after(&root);
    let _ = fs::remove_dir_all(&root);

    let root = scratch("points-promote-none");
    with_fallback(&root);
    fs::remove_dir_all(root.join(".contexture/legacy/top")).expect("no fallback folder");
    let seen = Arc::new(Mutex::new(Vec::new()));
    let stop = {
        let seen = Arc::clone(&seen);
        Stop::callback(move |point| {
            seen.lock().unwrap_or_else(|e| e.into_inner()).push(point);
        })
    };
    let answer = direct(
        &root,
        &["store.promote", "notes", "top/"],
        b"",
        stop,
        short_waits(),
    );
    assert_eq!(answer.rc, 0);
    assert!(
        seen.lock().unwrap_or_else(|e| e.into_inner()).is_empty(),
        "a promote with no fallback folder takes no lock and hits no point"
    );
    clean_after(&root);
    let _ = fs::remove_dir_all(&root);

    let root = scratch("points-batch");
    let seen = Arc::new(Mutex::new(Vec::new()));
    let stop = {
        let seen = Arc::clone(&seen);
        let root = root.clone();
        Stop::callback(move |point| {
            let notes = root.join(".contexture/notes");
            let exists = |k: &str| notes.join(k).exists();
            let lock = lock_path(&root).is_dir();
            let done = stage_done(&root);
            let log = stage_log(&root);
            seen.lock().unwrap_or_else(|e| e.into_inner()).push((
                point,
                exists("a1"),
                exists("a2"),
                exists("a3"),
                lock,
                log,
                done,
            ));
        })
    };
    let answer = direct(
        &root,
        &["store.batch", "notes"],
        BATCH_WIRE,
        stop,
        short_waits(),
    );
    assert_eq!(
        answer.rc,
        0,
        "{:?}",
        String::from_utf8_lossy(&answer.stderr)
    );
    let got = seen.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let points: Vec<StopPoint> = got.iter().map(|r| r.0).collect();
    assert_eq!(
        points,
        vec![
            StopPoint::Locked,
            StopPoint::Staged,
            StopPoint::BatchAction(1),
            StopPoint::BatchAction(2),
            StopPoint::BatchAction(3),
            StopPoint::BeforeCommit,
            StopPoint::Committed,
        ]
    );
    let states: Vec<(bool, bool, bool)> = got.iter().map(|r| (r.1, r.2, r.3)).collect();
    assert_eq!(
        states,
        vec![
            (false, false, false),
            (false, false, false),
            (true, false, false),
            (true, true, false),
            (true, true, true),
            (true, true, true),
            (true, true, true),
        ]
    );
    assert!(got.iter().all(|r| r.4), "the lock is held at every point");
    assert!(
        got[..6].iter().all(|r| r.5),
        "the log exists through BeforeCommit"
    );
    let before = got
        .iter()
        .find(|r| r.0 == StopPoint::BeforeCommit)
        .expect("the before commit point");
    let committed = got
        .iter()
        .find(|r| r.0 == StopPoint::Committed)
        .expect("the committed point");
    assert!(
        before.5 && !before.6,
        "the live log is not yet done at BeforeCommit"
    );
    assert!(
        !committed.5 && committed.6,
        "the log is renamed done before Committed"
    );
    for (key, value) in [("a1", "a"), ("a2", "b"), ("a3", "c")] {
        assert_eq!(
            fs::read(root.join(".contexture/notes").join(key)).expect("the key"),
            value.as_bytes()
        );
    }
    clean_after(&root);
    let _ = fs::remove_dir_all(&root);
}

struct Gate {
    entered: bool,
    release: bool,
}

fn gate() -> Arc<(Mutex<Gate>, Condvar)> {
    Arc::new((
        Mutex::new(Gate {
            entered: false,
            release: false,
        }),
        Condvar::new(),
    ))
}

fn paused_stop(target: StopPoint, gate: Arc<(Mutex<Gate>, Condvar)>) -> Stop {
    Stop::callback(move |point| {
        if point != target {
            return;
        }
        let (lock, cv) = &*gate;
        let mut g = lock.lock().unwrap_or_else(|e| e.into_inner());
        g.entered = true;
        cv.notify_all();
        let deadline = Instant::now() + Duration::from_secs(10);
        while !g.release {
            let Some(left) = deadline.checked_duration_since(Instant::now()) else {
                break;
            };
            let (next, _) = cv.wait_timeout(g, left).unwrap_or_else(|e| e.into_inner());
            g = next;
        }
    })
}

fn wait_entered(gate: &Arc<(Mutex<Gate>, Condvar)>) {
    let (lock, cv) = &**gate;
    let mut g = lock.lock().unwrap_or_else(|e| e.into_inner());
    let deadline = Instant::now() + Duration::from_secs(10);
    while !g.entered {
        let left = deadline
            .checked_duration_since(Instant::now())
            .expect("the callback entered its point");
        let (next, _) = cv.wait_timeout(g, left).unwrap_or_else(|e| e.into_inner());
        g = next;
    }
}

fn release_gate(gate: &Arc<(Mutex<Gate>, Condvar)>) {
    let (lock, cv) = &**gate;
    let mut g = lock.lock().unwrap_or_else(|e| e.into_inner());
    g.release = true;
    cv.notify_all();
}

type PidCapture = Option<(Option<Vec<u8>>, bool)>;

fn stop_capturing_pid(
    target: StopPoint,
    gate: Arc<(Mutex<Gate>, Condvar)>,
    lock: PathBuf,
    seen: Arc<Mutex<PidCapture>>,
) -> Stop {
    Stop::callback(move |point| {
        if point != target {
            return;
        }
        let pid = fs::read(lock.join("pid")).ok();
        let held = lock.is_dir();
        *seen.lock().unwrap_or_else(|e| e.into_inner()) = Some((pid, held));
        let (lock_gate, cv) = &*gate;
        let mut g = lock_gate.lock().unwrap_or_else(|e| e.into_inner());
        g.entered = true;
        cv.notify_all();
        let deadline = Instant::now() + Duration::from_secs(10);
        while !g.release {
            let Some(left) = deadline.checked_duration_since(Instant::now()) else {
                break;
            };
            let (next, _) = cv.wait_timeout(g, left).unwrap_or_else(|e| e.into_inner());
            g = next;
        }
    })
}

#[test]
fn lock_pid_file_carries_the_handed_pid_value_while_the_lock_stands() {
    let _serial = serial();
    let root = scratch("lock-pid");
    let lock = lock_path(&root);
    let g = gate();
    let seen = Arc::new(Mutex::new(None));
    let stop = stop_capturing_pid(
        StopPoint::Locked,
        Arc::clone(&g),
        lock.clone(),
        Arc::clone(&seen),
    );
    let root_thread = root.clone();
    let handle = std::thread::spawn(move || {
        direct(
            &root_thread,
            &["store.put", "notes", "k"],
            b"new\n",
            stop,
            short_waits(),
        )
    });
    wait_entered(&g);
    assert!(lock.is_dir(), "the lock folder stands while paused");
    let pid = fs::read(lock.join("pid")).expect("the lock pid file");
    assert_eq!(
        pid, b"4242\n",
        "the lock pid file carries the handed pid bytes"
    );
    assert_ne!(
        String::from_utf8_lossy(&pid).trim(),
        std::process::id().to_string(),
        "the real process id is not the pid written"
    );
    let captured = seen
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .expect("the callback saw the point");
    assert_eq!(captured.0.as_deref(), Some(&b"4242\n"[..]));
    assert!(captured.1, "the callback saw the lock folder standing");
    release_gate(&g);
    let answer = handle.join().expect("the paused change thread");
    assert_eq!(
        answer.rc,
        0,
        "{:?}",
        String::from_utf8_lossy(&answer.stderr)
    );
    assert!(
        !lock.exists(),
        "the lock folder is gone after the change returns"
    );
    assert_eq!(
        fs::read(root.join(".contexture/notes/k")).expect("the key"),
        b"new\n"
    );
    clean_after(&root);
    let _ = fs::remove_dir_all(&root);
}

enum PausedOp {
    Put,
    Delete,
    Promote,
    Batch,
}

fn run_paused(op: PausedOp, target: StopPoint) {
    let root = scratch("pause");
    let args: Vec<&str> = match op {
        PausedOp::Put => {
            fs::write(root.join(".contexture/notes/k"), b"old\n").expect("old value");
            vec!["store.put", "notes", "k"]
        }
        PausedOp::Delete => {
            fs::write(root.join(".contexture/notes/k"), b"old\n").expect("old value");
            vec!["store.delete", "notes", "k"]
        }
        PausedOp::Promote => {
            with_fallback(&root);
            vec!["store.promote", "notes", "top/"]
        }
        PausedOp::Batch => vec!["store.batch", "notes"],
    };
    let input: &[u8] = match op {
        PausedOp::Put => b"new\n",
        PausedOp::Delete | PausedOp::Promote => b"",
        PausedOp::Batch => BATCH_WIRE,
    };
    let g = gate();
    let stop = paused_stop(target, Arc::clone(&g));
    let root_thread = root.clone();
    let handle =
        std::thread::spawn(move || direct(&root_thread, &args, input, stop, short_waits()));
    wait_entered(&g);
    assert!(
        lock_path(&root).is_dir(),
        "the lock folder stands while paused at {target:?}"
    );
    let occ = registry::occupancy();
    assert_eq!(occ.driver_locks, 1, "one driver lease held at {target:?}");
    assert_eq!(occ.holds, 0);
    assert_eq!(occ.batches, usize::from(matches!(op, PausedOp::Batch)));
    release_gate(&g);
    let answer = handle.join().expect("the paused change thread");
    assert_eq!(
        answer.rc,
        0,
        "{:?} at {target:?}: {:?}",
        matches!(op, PausedOp::Put),
        String::from_utf8_lossy(&answer.stderr)
    );
    match op {
        PausedOp::Put => assert_eq!(
            fs::read(root.join(".contexture/notes/k")).expect("the key"),
            b"new\n"
        ),
        PausedOp::Delete => assert!(!root.join(".contexture/notes/k").exists()),
        PausedOp::Promote => assert_eq!(
            fs::read(root.join(".contexture/notes/top/x")).expect("the moved key"),
            b"legacy\n"
        ),
        PausedOp::Batch => {
            for (key, value) in [("a1", "a"), ("a2", "b"), ("a3", "c")] {
                assert_eq!(
                    fs::read(root.join(".contexture/notes").join(key)).expect("the key"),
                    value.as_bytes()
                );
            }
        }
    }
    clean_after(&root);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn callback_pause_resumes_at_every_point_and_holds_the_lock() {
    let _serial = serial();
    for target in [StopPoint::Locked, StopPoint::Staged, StopPoint::Committed] {
        run_paused(PausedOp::Put, target);
    }
    for target in [StopPoint::Locked, StopPoint::Committed] {
        run_paused(PausedOp::Delete, target);
    }
    for target in [StopPoint::Locked, StopPoint::Committed] {
        run_paused(PausedOp::Promote, target);
    }
    for target in [
        StopPoint::Locked,
        StopPoint::Staged,
        StopPoint::BatchAction(1),
        StopPoint::BatchAction(2),
        StopPoint::BatchAction(3),
        StopPoint::BeforeCommit,
        StopPoint::Committed,
    ] {
        run_paused(PausedOp::Batch, target);
    }
}

fn abort_stop(target: StopPoint) -> Stop {
    Stop::callback(move |point| {
        if point == target {
            panic!("stop abort at {target:?}");
        }
    })
}

#[test]
fn panic_abort_rolls_back_and_the_next_change_lands() {
    let _serial = serial();
    for target in [StopPoint::Locked, StopPoint::Staged] {
        let root = scratch("abort-put");
        fs::write(root.join(".contexture/notes/k"), b"old\n").expect("old value");
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            put(&root, "k", b"new\n", abort_stop(target), short_waits())
        }));
        assert!(result.is_err(), "the callback panics at {target:?}");
        assert_eq!(
            fs::read(root.join(".contexture/notes/k")).expect("the key"),
            b"old\n",
            "the put rolled back at {target:?}"
        );
        clean_after(&root);
        let next = put(&root, "k", b"next\n", Stop::none(), short_waits());
        assert_eq!(next.rc, 0);
        assert_eq!(
            fs::read(root.join(".contexture/notes/k")).expect("the key"),
            b"next\n"
        );
        clean_after(&root);
        let _ = fs::remove_dir_all(&root);
    }
    for target in [
        StopPoint::Locked,
        StopPoint::Staged,
        StopPoint::BatchAction(2),
        StopPoint::BeforeCommit,
    ] {
        let root = scratch("abort-batch");
        fs::write(root.join(".contexture/notes/k0"), b"old\n").expect("old value");
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            direct(
                &root,
                &["store.batch", "notes"],
                ROLLBACK_WIRE,
                abort_stop(target),
                short_waits(),
            )
        }));
        assert!(result.is_err(), "the callback panics at {target:?}");
        assert_eq!(
            fs::read(root.join(".contexture/notes/k0")).expect("the old key"),
            b"old\n",
            "the batch rolled back its put at {target:?}"
        );
        assert!(
            !root.join(".contexture/notes/a2").exists(),
            "the batch left no new key at {target:?}"
        );
        assert!(
            !root.join(".contexture/notes/a3").exists(),
            "the batch left no new key at {target:?}"
        );
        clean_after(&root);
        let next = put(&root, "k0", b"next\n", Stop::none(), short_waits());
        assert_eq!(
            next.rc, 0,
            "the next change lands after the abort at {target:?}"
        );
        assert_eq!(
            fs::read(root.join(".contexture/notes/k0")).expect("the key"),
            b"next\n"
        );
        clean_after(&root);
        let _ = fs::remove_dir_all(&root);
    }
}

fn abort_at(root: &Path, args: &[&str], input: &[u8], target: StopPoint) {
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        direct(root, args, input, abort_stop(target), short_waits())
    }));
    assert!(
        result.is_err(),
        "the callback panics after commit at {target:?}"
    );
}

#[test]
fn panic_after_committed_leaves_the_change_whole() {
    let _serial = serial();
    let root = scratch("commit-put");
    fs::write(root.join(".contexture/notes/k"), b"old\n").expect("old value");
    abort_at(
        &root,
        &["store.put", "notes", "k"],
        b"new\n",
        StopPoint::Committed,
    );
    assert_eq!(
        fs::read(root.join(".contexture/notes/k")).expect("the key"),
        b"new\n",
        "the committed put stays whole"
    );
    clean_after(&root);
    let _ = fs::remove_dir_all(&root);

    let root = scratch("commit-cond-put");
    abort_at(
        &root,
        &["store.cond", "notes", "put", "k", "absent"],
        b"new\n",
        StopPoint::Committed,
    );
    assert_eq!(
        fs::read(root.join(".contexture/notes/k")).expect("the key"),
        b"new\n",
        "the committed cond put stays whole"
    );
    clean_after(&root);
    let _ = fs::remove_dir_all(&root);

    let root = scratch("commit-cond-delete");
    fs::write(root.join(".contexture/notes/k"), b"old\n").expect("old value");
    let expect = ctx_storage::sha256::hex(b"old\n");
    abort_at(
        &root,
        &[
            "store.cond",
            "notes",
            "delete",
            "k",
            std::str::from_utf8(&expect).expect("hex"),
        ],
        b"",
        StopPoint::Committed,
    );
    assert!(
        !root.join(".contexture/notes/k").exists(),
        "the committed cond delete stays whole"
    );
    clean_after(&root);
    let _ = fs::remove_dir_all(&root);

    let root = scratch("commit-delete");
    fs::write(root.join(".contexture/notes/k"), b"old\n").expect("old value");
    abort_at(
        &root,
        &["store.delete", "notes", "k"],
        b"",
        StopPoint::Committed,
    );
    assert!(
        !root.join(".contexture/notes/k").exists(),
        "the committed delete stays whole"
    );
    clean_after(&root);
    let _ = fs::remove_dir_all(&root);

    let root = scratch("commit-promote");
    with_fallback(&root);
    abort_at(
        &root,
        &["store.promote", "notes", "top/"],
        b"",
        StopPoint::Committed,
    );
    assert_eq!(
        fs::read(root.join(".contexture/notes/top/x")).expect("the moved key"),
        b"legacy\n",
        "the committed promote stays whole"
    );
    assert!(
        !root.join(".contexture/legacy/top/x").exists(),
        "the fallback copy stays gone after the committed promote"
    );
    clean_after(&root);
    let _ = fs::remove_dir_all(&root);

    let root = scratch("commit-batch");
    abort_at(
        &root,
        &["store.batch", "notes"],
        BATCH_WIRE,
        StopPoint::Committed,
    );
    for (key, value) in [("a1", "a"), ("a2", "b"), ("a3", "c")] {
        assert_eq!(
            fs::read(root.join(".contexture/notes").join(key)).expect("the key"),
            value.as_bytes(),
            "the committed batch stays whole"
        );
    }
    clean_after(&root);
    let next = put(&root, "after", b"v\n", Stop::none(), short_waits());
    assert_eq!(next.rc, 0);
    clean_after(&root);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn from_edge_parses_the_shell_selector_and_holds_only_the_matching_action() {
    assert!(matches!(
        Stop::from_edge(b"action:2"),
        Stop::HoldAction { action: 2 }
    ));
    for raw in [
        &b""[..],
        b"action:",
        b"action:x",
        b"xaction:1",
        b" action:1",
        b"action:1 ",
        b"action:-1",
        b"action:1x",
    ] {
        assert!(
            matches!(Stop::from_edge(raw), Stop::None),
            "{:?} parses to none",
            String::from_utf8_lossy(raw)
        );
    }
    let start = Instant::now();
    Stop::from_edge(b"action:2").hit(StopPoint::BatchAction(2), Duration::from_millis(40));
    assert!(
        start.elapsed() >= Duration::from_millis(30),
        "the matching action holds for the handed duration: {:?}",
        start.elapsed()
    );
    let start = Instant::now();
    Stop::from_edge(b"action:2").hit(StopPoint::BatchAction(3), Duration::from_millis(200));
    Stop::from_edge(b"action:2").hit(StopPoint::Locked, Duration::from_millis(200));
    Stop::from_edge(b"action:2").hit(StopPoint::BeforeCommit, Duration::from_millis(200));
    assert!(
        start.elapsed() < Duration::from_millis(50),
        "another action or point never holds: {:?}",
        start.elapsed()
    );
}

#[test]
fn stop_points_child_helper() {
    let Some(raw) = std::env::var_os("CTX_STOP_POINTS_ARGS") else {
        return;
    };
    let text = raw.to_string_lossy().into_owned();
    let args: Vec<std::ffi::OsString> = if text.is_empty() {
        Vec::new()
    } else {
        text.split('\n').map(std::ffi::OsString::from).collect()
    };
    let rc = ctx_storage::posix::main_named(&args, b"posix", b"");
    std::process::exit(rc);
}

#[test]
fn shell_edge_batch_stop_holds_the_matching_action() {
    let _serial = serial();
    let root = scratch("shell-edge");
    let root_b = os_bytes(root.as_os_str());
    let ceiling = root.parent().expect("the scratch parent");
    let exe = std::env::current_exe().expect("the test executable");
    let mut child = Command::new(exe)
        .args([
            "--exact",
            "stop_points_child_helper",
            "--quiet",
            "--nocapture",
        ])
        .current_dir(&root)
        .env("CTX_STOP_POINTS_ARGS", "store.batch\nnotes")
        .env("PWD", &root)
        .env("TMPDIR", root.join(".contexture/tmp"))
        .env("USER", "stop-test")
        .env("CTX_CEILING_DIRECTORIES", ceiling)
        .env("CTX_BATCH_TEST_STOP", "action:1")
        .env_remove("CTX_DIR")
        .env_remove("CTX_ROOT")
        .env_remove("CTX_HELP")
        .env_remove("CTX_STORAGE_MOVE")
        .env_remove("CTX_SCRATCH_ROOT")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("the shell edge child starts");
    {
        let mut stdin = child.stdin.take().expect("the child stdin");
        let _ = stdin.write_all(BATCH_WIRE);
    }
    let a1 = root.join(".contexture/notes/a1");
    let a2 = root.join(".contexture/notes/a2");
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        if a1.exists() {
            break;
        }
        if let Some(status) = child.try_wait().expect("the child status") {
            let _ = fs::remove_dir_all(&root);
            panic!("the batch ended before its action stop: {status:?}");
        }
        assert!(
            Instant::now() < deadline,
            "the child never reached action 1: root {:?}",
            root_b
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    std::thread::sleep(Duration::from_millis(200));
    let held = child.try_wait().expect("the child status");
    if held.is_none() {
        assert!(
            !a2.exists(),
            "action 2 has not started while the batch holds at action 1"
        );
    }
    let _ = child.kill();
    let _ = child.wait();
    let _ = fs::remove_dir_all(&root);
    assert!(
        held.is_none(),
        "the shell edge holds the batch at action 1: {held:?}"
    );
}
