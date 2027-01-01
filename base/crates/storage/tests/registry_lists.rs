//! The process registry's two in-memory lists and their wiring: first come first served driver
//! leases, remaining waits, identity keys, the own-pid unknown lock and stage rules, the batch
//! claim before the stage folder, the freeze recheck after a memory wait, the failed-rollback
//! notice and retry, the disk forms held unchanged, and the lease released only after the disk
//! lock is given back.

#![cfg(test)]

use std::fs;
use std::io::{self, Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use ctx_storage::front::{self, Admission, EnvPaths, FrontCall, FrontWorkspace};
use ctx_storage::lockdir::{self, LockSteps};
use ctx_storage::posix::{call, Answer, Call, Nonce, Sink, Waits, Workspace};
use ctx_storage::registry::{self, Floor, Occupancy};
use ctx_storage::stop::{Stop, StopPoint};
use ctx_storage::sys::{alive, os_bytes, path_of, q};
use ctx_storage::text::line_escape;

static NEXT: AtomicUsize = AtomicUsize::new(0);
static SERIAL: Mutex<()> = Mutex::new(());

const NOTES: &str = "root: .contexture/notes\nkey: <id>\n";
const EMPTY: Occupancy = Occupancy {
    driver_locks: 0,
    batches: 0,
    turns: 0,
    holds: 0,
};

fn serial() -> std::sync::MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(|e| e.into_inner())
}

fn fixed_time(_format: &str) -> Vec<u8> {
    b"20260101-000000".to_vec()
}

fn scratch(label: &str) -> PathBuf {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("registry-lists-{label}-{}-{n}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    for dir in [
        ".contexture/modules/notes",
        ".contexture/notes",
        ".contexture/tmp/locks",
        ".contexture/storage/drivers/posix",
    ] {
        fs::create_dir_all(root.join(dir)).expect("test setup");
    }
    fs::write(root.join(".contexture/config"), "record.format: 2\n").expect("test setup");
    fs::write(
        root.join(".contexture/modules/notes/module"),
        "# summary: notes\n# data-format: 1\n",
    )
    .expect("test setup");
    fs::write(root.join(".contexture/modules/notes/data"), NOTES).expect("test setup");
    let driver = root
        .join(".contexture/storage/drivers/posix")
        .join(format!("driver{}", std::env::consts::EXE_SUFFIX));
    fs::write(&driver, b"").expect("test setup");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&driver, fs::Permissions::from_mode(0o755)).expect("test setup");
    }
    root
}

fn workspace_value(root: &Path) -> Workspace {
    let r = os_bytes(root.as_os_str());
    Workspace {
        root: r.clone(),
        drawer: q(&[&r, b"/.contexture"]),
        fallback_tmp: q(&[&r, b"/.contexture/tmp/contexture-registry"]),
        waits: Waits::product(),
    }
}

fn own_pid() -> Vec<u8> {
    std::process::id().to_string().into_bytes()
}

fn dead_pid() -> Vec<u8> {
    let mut n = 900_000u32;
    while alive(n.to_string().as_bytes()) {
        n += 1;
    }
    n.to_string().into_bytes()
}

fn lock_path(root: &Path) -> PathBuf {
    root.join(".contexture/tmp/locks/store-notes.lock")
}

fn lock_path_b(root: &Path) -> Vec<u8> {
    os_bytes(lock_path(root).as_os_str())
}

fn stage_path(root: &Path, name: &str) -> PathBuf {
    root.join(".contexture/tmp").join(name)
}

fn stage_dirs(root: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(root.join(".contexture/tmp"))
        .expect("the scratch folder")
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with("store-batch."))
        .collect();
    names.sort();
    names
}

fn plant(root: &Path, rel: &str, bytes: &[u8]) {
    let at = root.join(rel);
    if let Some(parent) = at.parent() {
        fs::create_dir_all(parent).expect("the plant parent");
    }
    fs::write(at, bytes).expect("the plant");
}

fn write_stage(
    root: &Path,
    name: &str,
    pid: &[u8],
    recs: &[u8],
    backups: &[(&str, &[u8])],
) -> PathBuf {
    let s = stage_path(root, name);
    let _ = fs::remove_dir_all(&s);
    fs::create_dir_all(&s).expect("the stage folder");
    let mut log = b"posix-batch 1 ".to_vec();
    log.extend_from_slice(pid);
    log.extend_from_slice(b" notes ");
    log.extend_from_slice(&line_escape(&os_bytes(root.as_os_str())));
    log.push(b'\n');
    log.extend_from_slice(recs);
    fs::write(s.join("log"), log).expect("the stage log");
    for (n, bytes) in backups {
        fs::write(s.join(n), bytes).expect("a stage backup");
    }
    s
}

fn short_waits(lock: Duration) -> Waits {
    let mut w = Waits::product();
    w.lock = lock;
    w.poll = Duration::from_millis(25);
    w.release_step = Duration::from_millis(2);
    w
}

#[expect(
    clippy::too_many_arguments,
    reason = "direct call helper carries the call values"
)]
fn direct_read(
    ws: Workspace,
    args: &[&str],
    input: &mut dyn Read,
    stop: Stop,
    waits: Waits,
    pid: &[u8],
    nonce: Nonce,
    arm: Option<&(dyn Fn() + Sync)>,
) -> Answer {
    let mut ws = ws;
    ws.waits = waits;
    let argv: Vec<Vec<u8>> = args.iter().map(|a| a.as_bytes().to_vec()).collect();
    call(Call {
        workspace: Ok(ws),
        name: b"posix".to_vec(),
        place: Vec::new(),
        args: &argv,
        input,
        help: false,
        move_token: Vec::new(),
        scratch_root: Vec::new(),
        stop,
        pid: pid.to_vec(),
        start_token: None,
        nonce,
        local_time: fixed_time,
        arm,
        out: Sink::capture(),
        err: Sink::capture(),
    })
}

fn direct(ws: Workspace, args: &[&str], input: &[u8], waits: Waits, pid: &[u8]) -> Answer {
    let mut cursor = Cursor::new(input.to_vec());
    direct_read(
        ws,
        args,
        &mut cursor,
        Stop::none(),
        waits,
        pid,
        Nonce::fixed(1),
        None,
    )
}

fn noop() {}

fn front_call(root: &Path, args: &[&str], input: &[u8], waits: Waits, pid: &[u8]) -> Answer {
    let r = os_bytes(root.as_os_str());
    let ws = FrontWorkspace {
        root: r.clone(),
        drawer: q(&[&r, b"/.contexture"]),
        fallback_tmp: q(&[&r, b"/.contexture/tmp"]),
        waits,
        place: Vec::new(),
    };
    let argv: Vec<Vec<u8>> = args.iter().map(|a| a.as_bytes().to_vec()).collect();
    let mut cursor = Cursor::new(input.to_vec());
    front::call(FrontCall {
        workspace: Ok(ws),
        pwd: r.clone(),
        me: Vec::new(),
        admission: Admission::Module,
        args: &argv,
        input: &mut cursor,
        help: false,
        move_token: Vec::new(),
        env_driver: Vec::new(),
        scratch_root: q(&[&r, b"/.contexture/tmp"]),
        stop: Stop::none(),
        pid: pid.to_vec(),
        start_token: None,
        nonce: Nonce::fixed(1),
        local_time: fixed_time,
        env_paths: EnvPaths::default(),
        arm: None,
        driver: None,
        out: Sink::capture(),
        err: Sink::capture(),
    })
}

fn wait_until(mut cond: impl FnMut() -> bool, bound: Duration) -> bool {
    let start = Instant::now();
    while start.elapsed() < bound {
        if cond() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    cond()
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

fn hold_take_guard(lock: &Path) -> fs::File {
    let take = PathBuf::from(format!("{}.take", lock.display()));
    let start = Instant::now();
    loop {
        let f = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&take)
            .expect("the guard file");
        if f.try_lock().is_ok() {
            return f;
        }
        assert!(
            start.elapsed() < Duration::from_secs(2),
            "the guard file is taken within a bound"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn fcfs_order_promotes_the_head_and_a_timeout_leaves_no_waiter() {
    let _serial = serial();
    let root = scratch("fcfs");
    let lock = q(&[
        &os_bytes(root.as_os_str()),
        b"/.contexture/tmp/locks/store-a.lock",
    ]);
    let order = Arc::new(Mutex::new(Vec::<&'static str>::new()));
    let first =
        registry::acquire(Floor::Driver, &lock, Duration::from_secs(2)).expect("the first lease");
    order.lock().unwrap_or_else(|e| e.into_inner()).push("1");
    assert!(matches!(
        registry::try_acquire(Floor::Driver, &lock),
        Err(registry::Refused::Busy)
    ));

    let path2 = lock.clone();
    let order2 = Arc::clone(&order);
    let t2 = std::thread::spawn(move || {
        let lease =
            registry::acquire(Floor::Driver, &path2, Duration::from_secs(2)).expect("second");
        order2.lock().unwrap_or_else(|e| e.into_inner()).push("2");
        drop(lease);
    });
    assert!(wait_until(
        || registry::waiters(Floor::Driver, &lock) == 1,
        Duration::from_secs(2)
    ));
    let path3 = lock.clone();
    let order3 = Arc::clone(&order);
    let t3 = std::thread::spawn(move || {
        let lease =
            registry::acquire(Floor::Driver, &path3, Duration::from_secs(2)).expect("third");
        order3.lock().unwrap_or_else(|e| e.into_inner()).push("3");
        drop(lease);
    });
    assert!(wait_until(
        || registry::waiters(Floor::Driver, &lock) == 2,
        Duration::from_secs(2)
    ));
    assert!(matches!(
        registry::try_acquire(Floor::Driver, &lock),
        Err(registry::Refused::Busy)
    ));
    drop(first);
    t2.join().expect("second thread");
    t3.join().expect("third thread");
    assert_eq!(
        *order.lock().unwrap_or_else(|e| e.into_inner()),
        vec!["1", "2", "3"]
    );
    assert_eq!(registry::occupancy(), EMPTY);

    let lock2 = q(&[
        &os_bytes(root.as_os_str()),
        b"/.contexture/tmp/locks/store-b.lock",
    ]);
    let held = registry::try_acquire(Floor::Driver, &lock2).expect("free slot");
    let path4 = lock2.clone();
    let timed_out = std::thread::spawn(move || {
        registry::acquire(Floor::Driver, &path4, Duration::from_millis(80))
    })
    .join()
    .expect("waiter thread");
    assert!(matches!(timed_out, Err(registry::Refused::Timeout)));
    assert_eq!(registry::waiters(Floor::Driver, &lock2), 0);
    assert_eq!(registry::occupancy().driver_locks, 1);
    drop(held);
    assert_eq!(registry::occupancy(), EMPTY);
}

#[test]
fn a_memory_wait_wakes_promptly_and_counts_in_the_one_wait() {
    let _serial = serial();
    let root = scratch("prompt");
    let lock = q(&[
        &os_bytes(root.as_os_str()),
        b"/.contexture/tmp/locks/store-c.lock",
    ]);
    let wait = Duration::from_secs(2);
    let holder = registry::acquire(Floor::Driver, &lock, Duration::from_secs(2)).expect("holder");
    let path = lock.clone();
    let waiter = std::thread::spawn(move || {
        let started = Instant::now();
        let lease = registry::acquire(Floor::Driver, &path, wait).expect("waiter");
        (lease, started.elapsed())
    });
    assert!(wait_until(
        || registry::waiters(Floor::Driver, &lock) == 1,
        Duration::from_secs(2)
    ));
    std::thread::sleep(Duration::from_millis(120));
    drop(holder);
    let (lease, elapsed) = waiter.join().expect("waiter thread");
    assert!(
        elapsed < Duration::from_millis(700),
        "the waiter woke promptly after the release: {elapsed:?}"
    );
    let remaining = lease.remaining();
    assert!(
        remaining < wait - Duration::from_millis(60),
        "the memory wait was counted in the one wait: remaining {remaining:?} of {wait:?}"
    );
    assert!(
        remaining > Duration::from_millis(500),
        "the remaining wait kept the rest of the budget: {remaining:?}"
    );
    drop(lease);
    assert_eq!(registry::occupancy(), EMPTY);
}

#[test]
fn own_pid_unknown_lock_is_freed_and_a_known_own_lock_is_not_stolen() {
    let _serial = serial();
    let root = scratch("own-lock");
    let own = own_pid();
    let lock = lock_path(&root);
    fs::create_dir_all(&lock).expect("stale lock folder");
    fs::write(lock.join("pid"), q(&[&own, b"\n"])).expect("stale lock pid");
    let answer = direct(
        workspace_value(&root),
        &["store.put", "notes", "k"],
        b"value\n",
        short_waits(Duration::from_millis(150)),
        &own,
    );
    assert_eq!(
        answer,
        Answer {
            rc: 0,
            stdout: b"{\"namespace\":\"notes\",\"key\":\"k\"}\n".to_vec(),
            stderr: Vec::new(),
        }
    );
    assert_eq!(
        fs::read(root.join(".contexture/notes/k")).expect("k"),
        b"value\n"
    );
    assert!(!lock.exists(), "the own-pid unknown lock was freed");
    assert_eq!(registry::occupancy(), EMPTY);

    fs::create_dir_all(&lock).expect("known lock folder");
    fs::write(lock.join("pid"), q(&[&own, b"\n"])).expect("known lock pid");
    let held = registry::acquire(Floor::Driver, &lock_path_b(&root), Duration::from_secs(2))
        .expect("the other change's lease");
    let known = direct(
        workspace_value(&root),
        &["store.put", "notes", "k2"],
        b"other\n",
        short_waits(Duration::from_millis(150)),
        &own,
    );
    assert_eq!(
        known,
        Answer {
            rc: 2,
            stdout: Vec::new(),
            stderr: b"store.put: error: the storage layer's namespace 'notes' is locked (60 s timeout) (ERR_STORAGE_LOCKED)\n".to_vec(),
        }
    );
    assert!(lock.is_dir(), "the known own lock is not stolen");
    assert_eq!(
        fs::read(lock.join("pid")).expect("the known pid"),
        q(&[&own, b"\n"])
    );
    assert!(!root.join(".contexture/notes/k2").exists());
    drop(held);
    let _ = fs::remove_dir_all(&lock);
    assert_eq!(registry::occupancy(), EMPTY);
}

#[test]
fn own_pid_stage_is_dead_only_when_the_batch_list_does_not_name_it() {
    let _serial = serial();
    let root = scratch("own-stage");
    let own = own_pid();
    fs::write(root.join(".contexture/notes/a"), b"new\n").expect("a");
    let live = write_stage(
        &root,
        "store-batch.Live01",
        &own,
        b"p bak.1 .contexture/notes/a\n",
        &[("bak.1", b"old\n")],
    );
    let key = registry::identity(&os_bytes(live.as_os_str()));
    let owner = registry::change_id();
    assert!(registry::claim_batch(&key, owner));
    assert!(registry::batch_in_flight(&key));
    let listed = direct(
        workspace_value(&root),
        &["store.put", "notes", "z"],
        b"z\n",
        short_waits(Duration::from_millis(500)),
        &own,
    );
    assert_eq!(listed.rc, 2);
    let expect_live = format!(
        "store.put: error: the namespace 'notes' holds a batch whose writer pid {} is live but holds no lock, so it is left as it is; retry once that process ends (ERR_STORAGE_LOCKED)\n",
        String::from_utf8_lossy(&own)
    );
    assert_eq!(listed.stderr, expect_live.as_bytes());
    assert!(live.is_dir(), "the listed live stage stays");
    assert_eq!(
        registry::occupancy(),
        Occupancy {
            batches: 1,
            ..EMPTY
        },
        "the refused call left the live batch claim standing"
    );
    assert_eq!(
        fs::read(root.join(".contexture/notes/a")).expect("a"),
        b"new\n"
    );
    registry::release_batch(&key);
    assert_eq!(registry::occupancy(), EMPTY);

    let unknown = write_stage(
        &root,
        "store-batch.Gone02",
        &own,
        b"p bak.1 .contexture/notes/a\n",
        &[("bak.1", b"old\n")],
    );
    let recovered = direct(
        workspace_value(&root),
        &["store.put", "notes", "z"],
        b"z\n",
        short_waits(Duration::from_millis(500)),
        &own,
    );
    assert_eq!(
        recovered,
        Answer {
            rc: 0,
            stdout: b"{\"namespace\":\"notes\",\"key\":\"z\"}\n".to_vec(),
            stderr: Vec::new(),
        }
    );
    assert!(
        !unknown.exists(),
        "the unknown own-pid stage was rolled back"
    );
    assert_eq!(
        fs::read(root.join(".contexture/notes/a")).expect("a"),
        b"old\n"
    );
    assert_eq!(
        fs::read(root.join(".contexture/notes/z")).expect("z"),
        b"z\n"
    );
    assert_eq!(registry::occupancy(), EMPTY);
}

#[test]
fn read_recovery_uses_the_batch_list_for_live_and_unknown_own_stages() {
    let _serial = serial();
    let root = scratch("read-recovery");
    let own = own_pid();
    fs::write(root.join(".contexture/notes/a"), b"new\n").expect("a");
    let unknown = write_stage(
        &root,
        "store-batch.Read01",
        &own,
        b"p bak.1 .contexture/notes/a\n",
        &[("bak.1", b"old\n")],
    );
    let got = direct(
        workspace_value(&root),
        &["store.get", "notes", "a"],
        b"",
        short_waits(Duration::from_millis(500)),
        &own,
    );
    assert_eq!(got.rc, 0);
    assert_eq!(got.stdout, b"old\n");
    assert_eq!(got.stderr, Vec::new());
    assert!(
        !unknown.exists(),
        "read recovery rolled back the unknown stage"
    );
    assert_eq!(
        fs::read(root.join(".contexture/notes/a")).expect("a"),
        b"old\n"
    );
    assert_eq!(registry::occupancy(), EMPTY);

    fs::write(root.join(".contexture/notes/a"), b"new\n").expect("a");
    let live = write_stage(
        &root,
        "store-batch.Read02",
        &own,
        b"p bak.1 .contexture/notes/a\n",
        &[("bak.1", b"old\n")],
    );
    let key = registry::identity(&os_bytes(live.as_os_str()));
    assert!(registry::claim_batch(&key, registry::change_id()));
    let served = direct(
        workspace_value(&root),
        &["store.get", "notes", "a"],
        b"",
        short_waits(Duration::from_millis(500)),
        &own,
    );
    assert_eq!(served.rc, 0);
    assert_eq!(served.stdout, b"new\n");
    assert_eq!(served.stderr, Vec::new());
    assert!(live.is_dir(), "read recovery leaves the listed live stage");
    assert_eq!(
        fs::read(root.join(".contexture/notes/a")).expect("a"),
        b"new\n"
    );
    registry::release_batch(&key);
    let _ = fs::remove_dir_all(&live);
    assert_eq!(registry::occupancy(), EMPTY);
}

#[test]
fn batch_claim_is_made_before_mkdir_and_released_on_a_failed_candidate() {
    let _serial = serial();
    let root = scratch("batch-claim");
    let mut first = Nonce::fixed(1);
    let tail1 = String::from_utf8(first.tail()).expect("first tail");
    let dummy = stage_path(&root, &format!("store-batch.{tail1}"));
    fs::create_dir_all(&dummy).expect("the pre-existing candidate folder");
    let answer = direct_read(
        workspace_value(&root),
        &["store.batch", "notes"],
        &mut Cursor::new(b"action=put\nkey=a\nvalue_b64=YQ==\n".to_vec()),
        Stop::none(),
        short_waits(Duration::from_millis(500)),
        b"4242",
        Nonce::fixed(1),
        None,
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
        registry::occupancy(),
        EMPTY,
        "the failed candidate's claim was released and the completed change's claim too"
    );
    assert_eq!(
        stage_dirs(&root),
        vec![format!("store-batch.{tail1}")],
        "only the pre-existing candidate folder stays after the landed stage is removed"
    );
    assert_eq!(
        fs::read(root.join(".contexture/notes/a")).expect("a"),
        b"a",
        "the batch took the next nonce candidate and landed"
    );

    let blocking_root = scratch("batch-blocking");
    let (started_tx, started_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    struct GateRead {
        started: mpsc::Sender<()>,
        release: mpsc::Receiver<()>,
        first: bool,
    }
    impl Read for GateRead {
        fn read(&mut self, _buf: &mut [u8]) -> io::Result<usize> {
            if self.first {
                self.first = false;
                let _ = self.started.send(());
                let _ = self.release.recv();
            }
            Ok(0)
        }
    }
    let ws = workspace_value(&blocking_root);
    let branch = std::thread::spawn(move || {
        let mut reader = GateRead {
            started: started_tx,
            release: release_rx,
            first: true,
        };
        direct_read(
            ws,
            &["store.batch", "notes"],
            &mut reader,
            Stop::none(),
            short_waits(Duration::from_millis(500)),
            b"4242",
            Nonce::fixed(1),
            None,
        )
    });
    started_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("the blocked parse");
    assert!(wait_until(
        || !stage_dirs(&blocking_root).is_empty(),
        Duration::from_secs(2)
    ));
    let during = registry::occupancy();
    assert_eq!(
        during.batches, 1,
        "the stage's claim stands before the lock"
    );
    release_tx.send(()).expect("release the reader");
    let refused = branch.join().expect("blocking batch thread");
    assert_eq!(refused.rc, 1);
    assert_eq!(registry::occupancy(), EMPTY);
    assert!(
        stage_dirs(&blocking_root).is_empty(),
        "the empty stage was removed"
    );
}

#[test]
fn driver_holds_register_only_when_armed_and_remove_on_release() {
    let _serial = serial();
    let root = scratch("holds-none");
    let (started_tx, started_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    struct GateRead {
        started: mpsc::Sender<()>,
        release: mpsc::Receiver<()>,
        first: bool,
    }
    impl Read for GateRead {
        fn read(&mut self, _buf: &mut [u8]) -> io::Result<usize> {
            if self.first {
                self.first = false;
                let _ = self.started.send(());
                let _ = self.release.recv();
            }
            Ok(0)
        }
    }
    let ws = workspace_value(&root);
    let branch = std::thread::spawn(move || {
        let mut reader = GateRead {
            started: started_tx,
            release: release_rx,
            first: true,
        };
        direct_read(
            ws,
            &["store.batch", "notes"],
            &mut reader,
            Stop::none(),
            short_waits(Duration::from_millis(500)),
            b"4242",
            Nonce::fixed(1),
            None,
        )
    });
    started_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("the blocked parse");
    let direct_occ = registry::occupancy();
    assert_eq!(
        direct_occ.holds, 0,
        "arm None and no app handler registers no hold"
    );
    assert_eq!(direct_occ.batches, 1);
    release_tx.send(()).expect("release reader");
    let _ = branch.join().expect("batch thread");
    assert_eq!(registry::occupancy(), EMPTY);

    let armed_root = scratch("holds-armed");
    let (started_tx, started_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let ws = workspace_value(&armed_root);
    let branch = std::thread::spawn(move || {
        let mut reader = GateRead {
            started: started_tx,
            release: release_rx,
            first: true,
        };
        let arm_fn: fn() = noop;
        let arm: &(dyn Fn() + Sync) = &arm_fn;
        direct_read(
            ws,
            &["store.batch", "notes"],
            &mut reader,
            Stop::none(),
            short_waits(Duration::from_millis(500)),
            b"4242",
            Nonce::fixed(1),
            Some(arm),
        )
    });
    started_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("the blocked parse");
    let armed_occ = registry::occupancy();
    assert_eq!(
        armed_occ.holds, 1,
        "an armed shell registers its guard cell hold"
    );
    release_tx.send(()).expect("release reader");
    let _ = branch.join().expect("armed batch thread");
    assert_eq!(registry::occupancy(), EMPTY);
}

#[test]
fn freeze_is_checked_again_after_the_memory_wait_before_the_disk_lock() {
    let _serial = serial();
    let root = scratch("freeze-recheck");
    fs::write(root.join(".contexture/notes/k"), b"before\n").expect("k");
    let lock = lock_path_b(&root);
    let holder = registry::acquire(Floor::Driver, &lock, Duration::from_secs(2)).expect("holder");
    let waits = short_waits(Duration::from_secs(3));
    let r = root.clone();
    let call_thread = std::thread::spawn(move || {
        front_call(&r, &["store.put", "notes", "k"], b"after\n", waits, b"4242")
    });
    assert!(wait_until(
        || registry::waiters(Floor::Driver, &lock) == 1,
        Duration::from_secs(2)
    ));
    let marker = root.join(".contexture/tmp/locks/storage-moving");
    fs::create_dir_all(&marker).expect("the freeze marker folder");
    fs::write(marker.join("target"), b"posix\n").expect("target");
    fs::write(marker.join("source"), b"other\n").expect("source");
    fs::write(marker.join("pid"), q(&[&own_pid(), b"\n"])).expect("pid");
    drop(holder);
    let answer = call_thread.join().expect("front call thread");
    assert_eq!(
        answer,
        Answer {
            rc: 2,
            stdout: Vec::new(),
            stderr: b"store.put: error: storage is being moved to another driver; retry after the move ends (ERR_STORAGE_LOCKED)\n".to_vec(),
        }
    );
    assert!(
        !lock_path(&root).exists(),
        "no disk lock was taken after the recheck refusal"
    );
    assert_eq!(
        fs::read(root.join(".contexture/notes/k")).expect("k"),
        b"before\n"
    );
    let _ = fs::remove_dir_all(&marker);
    assert_eq!(registry::occupancy(), EMPTY);
}

#[cfg(unix)]
#[test]
fn failed_rollback_keeps_lock_names_itself_and_the_next_change_retries() {
    use std::os::unix::fs::PermissionsExt;
    let _serial = serial();
    let root = scratch("failed-rollback");
    plant(&root, ".contexture/notes/c/a", b"c/a\n");
    plant(&root, ".contexture/notes/d/x", b"x\n");
    let c = root.join(".contexture/notes/c");
    let d = root.join(".contexture/notes/d");
    fs::set_permissions(&d, fs::Permissions::from_mode(0o555)).expect("read-only d");
    if fs::write(d.join(".probe"), b"x").is_ok() {
        fs::set_permissions(&d, fs::Permissions::from_mode(0o755)).expect("restore d");
        let _ = fs::remove_file(d.join(".probe"));
        return;
    }
    let own = own_pid();
    let notice = b"store.batch: error: the batch in namespace 'notes' could not be rolled back; its lock and stage stay held and the next change there tries again (ERR_STORAGE_WRITE)\n";
    let failed = direct(
        workspace_value(&root),
        &["store.batch", "notes"],
        b"action=delete\nkey=c/a\naction=put\nkey=c/a/b\nvalue_b64=YQ==\naction=delete\nkey=d/x\n",
        short_waits(Duration::from_millis(500)),
        &own,
    );
    let mut expected = b"store.batch: error: action 3 (delete 'd/x'): the storage remove of key 'd/x' failed (ERR_STORAGE_WRITE)\n".to_vec();
    expected.extend_from_slice(notice);
    assert_eq!(failed.rc, 2);
    assert_eq!(failed.stderr, expected);
    assert!(
        !root.join(".contexture/notes/c/a").exists(),
        "the failed restore leaves c/a uncreated"
    );
    assert_eq!(
        fs::read(root.join(".contexture/notes/d/x")).expect("d/x"),
        b"x\n"
    );
    let stages = stage_dirs(&root);
    assert_eq!(
        stages.len(),
        1,
        "the stage stays on a failed rollback: {stages:?}"
    );
    let stage = stage_path(&root, &stages[0]);
    let mut header = b"posix-batch 1 ".to_vec();
    header.extend_from_slice(&own);
    header.extend_from_slice(b" notes ");
    header.extend_from_slice(&line_escape(&os_bytes(root.as_os_str())));
    header.push(b'\n');
    let log = fs::read(stage.join("log")).expect("the log stays");
    assert_eq!(
        &log[..header.len()],
        &header[..],
        "the batch header form is unchanged"
    );
    let lock = lock_path(&root);
    assert!(lock.is_dir(), "the lock stays on a failed rollback");
    assert_eq!(
        fs::read(lock.join("pid")).expect("the lock pid"),
        q(&[&own, b"\n"])
    );
    assert_eq!(
        registry::occupancy(),
        EMPTY,
        "the change's lease and batch claim are released at its end"
    );

    fs::set_permissions(&c, fs::Permissions::from_mode(0o555)).expect("read-only c");
    let retried = direct(
        workspace_value(&root),
        &["store.put", "notes", "z"],
        b"z\n",
        short_waits(Duration::from_millis(300)),
        &own,
    );
    let mut expected_retry = b"store.put: error: the batch a dead writer left in namespace 'notes' cannot be rolled back (ERR_STORAGE_WRITE)\n".to_vec();
    expected_retry.extend_from_slice(notice);
    assert_eq!(retried.rc, 2);
    assert_eq!(retried.stderr, expected_retry);
    assert!(
        !root.join(".contexture/notes/c/a").exists(),
        "the retry leaves c/a uncreated in read-only c"
    );
    assert_eq!(
        fs::read(root.join(".contexture/notes/d/x")).expect("d/x"),
        b"x\n"
    );
    assert!(
        stage.is_dir(),
        "the retry kept the stage while the rollback still fails"
    );
    assert!(
        lock.is_dir(),
        "the retry kept the lock while the rollback still fails"
    );
    assert!(!root.join(".contexture/notes/z").exists());
    assert_eq!(registry::occupancy(), EMPTY);

    fs::set_permissions(&c, fs::Permissions::from_mode(0o755)).expect("restore c");
    fs::set_permissions(&d, fs::Permissions::from_mode(0o755)).expect("restore d");
    let landed = direct(
        workspace_value(&root),
        &["store.put", "notes", "z"],
        b"z\n",
        short_waits(Duration::from_millis(300)),
        &own,
    );
    assert_eq!(
        landed,
        Answer {
            rc: 0,
            stdout: b"{\"namespace\":\"notes\",\"key\":\"z\"}\n".to_vec(),
            stderr: Vec::new(),
        }
    );
    assert_eq!(
        fs::read(root.join(".contexture/notes/c/a")).expect("c/a"),
        b"c/a\n"
    );
    assert_eq!(
        fs::read(root.join(".contexture/notes/d/x")).expect("d/x"),
        b"x\n"
    );
    assert_eq!(
        fs::read(root.join(".contexture/notes/z")).expect("z"),
        b"z\n"
    );
    assert!(!stage.exists(), "the retried rollback removed the stage");
    assert!(!lock.exists(), "the retried rollback released the lock");
    assert_eq!(registry::occupancy(), EMPTY);
}

#[test]
fn disk_forms_hold_and_an_old_stage_rolls_back() {
    let _serial = serial();
    let root = scratch("disk-forms");
    let lock = q(&[
        &os_bytes(root.as_os_str()),
        b"/.contexture/tmp/locks/store-owned.lock",
    ]);
    lockdir::take_steps_owned(
        &lock,
        b"4242",
        Some(123_456),
        Duration::from_millis(500),
        LockSteps::product(),
        Some(b"4242"),
    )
    .expect("the owned lock");
    assert_eq!(
        fs::read(path_of(&q(&[&lock, b"/pid"]))).expect("pid"),
        b"4242\n",
        "the lock pid form is unchanged"
    );
    assert_eq!(
        fs::read(path_of(&q(&[&lock, b"/start"]))).expect("start"),
        b"123456\n",
        "the lock start form is unchanged"
    );
    lockdir::release(&lock, b"4242");
    assert!(!path_of(&lock).is_dir());

    plant(&root, ".contexture/notes/c/a", b"new\n");
    let old = write_stage(
        &root,
        "store-batch.Old001",
        &dead_pid(),
        b"p bak.1 .contexture/notes/c/a\n",
        &[("bak.1", b"old\n")],
    );
    let recovered = direct(
        workspace_value(&root),
        &["store.put", "notes", "z"],
        b"z\n",
        short_waits(Duration::from_millis(500)),
        b"4242",
    );
    assert_eq!(
        recovered,
        Answer {
            rc: 0,
            stdout: b"{\"namespace\":\"notes\",\"key\":\"z\"}\n".to_vec(),
            stderr: Vec::new(),
        }
    );
    assert_eq!(
        fs::read(root.join(".contexture/notes/c/a")).expect("c/a"),
        b"old\n",
        "the old stage header form still rolls back"
    );
    assert!(!old.exists(), "the settled old stage is removed");
    assert_eq!(registry::occupancy(), EMPTY);
}

#[test]
fn the_lease_is_released_only_after_the_disk_lock_is_given_back() {
    let _serial = serial();
    let root = scratch("lease-order");
    let lock = lock_path(&root);
    let lock_bytes = lock_path_b(&root);
    let ws = workspace_value(&root);
    let waits = short_waits(Duration::from_secs(10));
    let g = gate();
    let stop = paused_stop(StopPoint::Committed, Arc::clone(&g));
    let handle = std::thread::spawn(move || {
        direct_read(
            ws,
            &["store.batch", "notes"],
            &mut Cursor::new(b"action=put\nkey=a\nvalue_b64=YQ==\n".to_vec()),
            stop,
            waits,
            &own_pid(),
            Nonce::fixed(1),
            None,
        )
    });
    wait_entered(&g);
    assert!(
        lock.is_dir(),
        "the lock folder stands while the worker is paused at Committed"
    );
    let guard_file = hold_take_guard(&lock);
    release_gate(&g);
    match registry::acquire(Floor::Driver, &lock_bytes, Duration::from_millis(500)) {
        Err(registry::Refused::Timeout) => {}
        _ => panic!("the lease was free while the disk lock waited for the guard"),
    }
    assert!(
        lock.is_dir(),
        "the disk lock folder stands while the guard is held"
    );
    drop(guard_file);
    let answer = handle.join().expect("batch thread");
    assert_eq!(
        answer,
        Answer {
            rc: 0,
            stdout: b"{\"namespace\":\"notes\",\"actions\":1}\n".to_vec(),
            stderr: Vec::new(),
        }
    );
    assert!(
        !lock.is_dir(),
        "the lock folder is given back once the guard is free"
    );
    assert_eq!(fs::read(root.join(".contexture/notes/a")).expect("a"), b"a");
    assert_eq!(registry::occupancy(), EMPTY);
    let free = registry::try_acquire(Floor::Driver, &lock_bytes).expect("the lease is free");
    drop(free);
    let take = PathBuf::from(format!("{}.take", lock.display()));
    assert!(take.is_file(), "the guard file stays on disk");
}

#[test]
fn a_release_waits_the_call_lock_wait_and_a_second_program_takes_once_free() {
    let _serial = serial();
    let root = scratch("release-wait");
    let lock = lock_path(&root);
    let lock_bytes = lock_path_b(&root);
    let ws = workspace_value(&root);
    let mut waits = short_waits(Duration::from_secs(10));
    waits.release_step = Duration::from_millis(1);
    waits.test_stop_hold = Duration::from_millis(80);
    let g = gate();
    let stop = paused_stop(StopPoint::Committed, Arc::clone(&g));
    let handle = std::thread::spawn(move || {
        direct_read(
            ws,
            &["store.put", "notes", "a"],
            &mut Cursor::new(b"a\n".to_vec()),
            stop,
            waits,
            &own_pid(),
            Nonce::fixed(1),
            None,
        )
    });
    wait_entered(&g);
    assert!(
        lock.is_dir(),
        "the lock folder stands while the worker is paused at Committed"
    );
    let guard_file = hold_take_guard(&lock);
    release_gate(&g);
    std::thread::sleep(Duration::from_secs(2));
    assert!(
        lock.is_dir(),
        "the release still waits for the guard after 2 s, past the old fixed tries"
    );
    drop(guard_file);
    let answer = handle.join().expect("put thread");
    assert_eq!(
        answer,
        Answer {
            rc: 0,
            stdout: b"{\"namespace\":\"notes\",\"key\":\"a\"}\n".to_vec(),
            stderr: Vec::new(),
        }
    );
    assert!(
        !lock.is_dir(),
        "the first program's release removed the lock once the guard was free"
    );
    assert!(
        stage_dirs(&root).is_empty(),
        "no stage folder is left behind"
    );
    assert_eq!(
        fs::read(root.join(".contexture/notes/a")).expect("a"),
        b"a\n"
    );
    assert_eq!(
        registry::occupancy(),
        EMPTY,
        "the lease is released after the disk lock is given back"
    );
    let take = PathBuf::from(format!("{}.take", lock.display()));
    assert!(take.is_file(), "the guard file stays on disk");

    // no further call of the first program stands before the second program's take
    let second = lockdir::take_steps(
        &lock_bytes,
        b"7777",
        Some(900001),
        Duration::from_secs(1),
        LockSteps::product(),
    );
    assert_eq!(
        second,
        Ok(()),
        "the second program takes the freed lock within its wait"
    );
    assert_eq!(lockdir::holder(&lock_bytes), b"7777");
    assert_eq!(
        fs::read(lock.join("pid")).expect("the lock pid"),
        b"7777\n",
        "the second program's lock pid form is unchanged"
    );
    assert_eq!(
        fs::read(lock.join("start")).expect("the lock start"),
        b"900001\n",
        "the second program's lock start form is unchanged"
    );
    lockdir::release_steps(
        &lock_bytes,
        b"7777",
        Duration::from_secs(1),
        LockSteps::product(),
    );
    assert!(
        !lock.is_dir(),
        "the second program's release removes the lock"
    );
    assert!(
        take.is_file(),
        "the guard file stays after the second release"
    );
}

#[test]
fn a_release_of_a_gone_lock_returns_at_once() {
    let _serial = serial();
    let root = scratch("release-gone");
    let lock = lock_path_b(&root);
    let start = Instant::now();
    lockdir::release_steps(
        &lock,
        b"4242",
        Duration::from_secs(10),
        LockSteps::product(),
    );
    assert!(
        start.elapsed() < Duration::from_millis(200),
        "a lock folder already gone returns at once: {:?}",
        start.elapsed()
    );
}

#[test]
fn a_release_that_runs_out_leaves_the_lock_for_the_next_own_change() {
    let _serial = serial();
    let root = scratch("release-run-out");
    let lock = lock_path(&root);
    let ws = workspace_value(&root);
    let waits = short_waits(Duration::from_millis(300));
    let g = gate();
    let stop = paused_stop(StopPoint::Committed, Arc::clone(&g));
    let handle = std::thread::spawn(move || {
        direct_read(
            ws,
            &["store.put", "notes", "a"],
            &mut Cursor::new(b"a\n".to_vec()),
            stop,
            waits,
            &own_pid(),
            Nonce::fixed(1),
            None,
        )
    });
    wait_entered(&g);
    assert!(lock.is_dir(), "the lock folder stands at Committed");
    let guard_file = hold_take_guard(&lock);
    release_gate(&g);
    let answer = handle.join().expect("put thread");
    assert_eq!(
        answer,
        Answer {
            rc: 0,
            stdout: b"{\"namespace\":\"notes\",\"key\":\"a\"}\n".to_vec(),
            stderr: Vec::new(),
        }
    );
    assert!(
        lock.is_dir(),
        "the release ran out while the guard stayed held and left the lock"
    );
    assert_eq!(
        fs::read(lock.join("pid")).expect("the lock pid"),
        q(&[&own_pid(), b"\n"])
    );
    assert_eq!(
        registry::occupancy(),
        EMPTY,
        "the lease was released even though the lock stayed"
    );
    drop(guard_file);
    let next = direct(
        workspace_value(&root),
        &["store.put", "notes", "b"],
        b"b\n",
        short_waits(Duration::from_millis(500)),
        &own_pid(),
    );
    assert_eq!(
        next,
        Answer {
            rc: 0,
            stdout: b"{\"namespace\":\"notes\",\"key\":\"b\"}\n".to_vec(),
            stderr: Vec::new(),
        }
    );
    assert!(
        !lock.is_dir(),
        "the next own change freed the left lock and gave its own back"
    );
    assert_eq!(
        fs::read(root.join(".contexture/notes/a")).expect("a"),
        b"a\n"
    );
    assert_eq!(
        fs::read(root.join(".contexture/notes/b")).expect("b"),
        b"b\n"
    );
    assert_eq!(registry::occupancy(), EMPTY);
}

#[cfg(unix)]
#[test]
fn identity_resolves_a_symlinked_parent_to_one_key() {
    let _serial = serial();
    let root = scratch("identity");
    let real = root.join(".contexture/tmp/locks");
    let alias = root.join("locks-alias");
    std::os::unix::fs::symlink(&real, &alias).expect("the alias symlink");
    let a = os_bytes(real.join("store-across.lock").as_os_str());
    let b = os_bytes(alias.join("store-across.lock").as_os_str());
    assert_eq!(registry::identity(&a), registry::identity(&b));
    let other = os_bytes(root.join("other-dir/store-across.lock").as_os_str());
    assert_ne!(registry::identity(&a), registry::identity(&other));
    let shared_one = os_bytes(root.join("shared-fallback/locks/store-ns.lock").as_os_str());
    let shared_two = os_bytes(root.join("shared-fallback/locks/store-ns.lock").as_os_str());
    assert_eq!(
        registry::identity(&shared_one),
        registry::identity(&shared_two)
    );
}
