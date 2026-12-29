//! The threads matrix at the storage level: several changes at once in one process across one
//! opened storage (disjoint puts, conditional puts and deletes, and batches), a stop value pausing
//! and resuming at Locked, Staged, BatchAction(1), BeforeCommit and Committed with a second thread
//! waiting, a panic abort rolling back and a panic after Committed leaving the change whole, a
//! short lock wait refusing promptly with the exact locked line, two workspaces where one paused
//! change leaves the other free, two workspaces under the shared temporary fallback contending on
//! one lock identity, and the front door and the file driver function sharing one registry and
//! one disk lock. After every case the process lists read empty and the disk holds no lock folder,
//! stage folder, put temp, or configuration stage.

#![cfg(test)]

use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use ctx_storage::front::{Admission, EnvPaths, FrontEdge, Opened, OpenedCall};
use ctx_storage::posix::{self, Answer, Call, Nonce, Sink, Waits, Workspace};
use ctx_storage::registry::{self, Floor, Occupancy};
use ctx_storage::stop::{Stop, StopPoint};
use ctx_storage::sys::{os_bytes, q};

static SERIAL: Mutex<()> = Mutex::new(());

const EMPTY: Occupancy = Occupancy {
    driver_locks: 0,
    batches: 0,
    turns: 0,
    holds: 0,
};

const ALPHA: &[u8] = b"alpha\n";
const BETA: &[u8] = b"beta\n";
const GAMMA: &[u8] = b"gamma\n";

fn serial() -> std::sync::MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(|e| e.into_inner())
}

fn fixed_time(_format: &str) -> Vec<u8> {
    b"20260101-000000".to_vec()
}

fn scratch(label: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("threads-matrix-{label}"));
    let _ = fs::remove_dir_all(&root);
    let c = root.join(".contexture");
    fs::create_dir_all(c.join("modules/notes")).expect("the module folder");
    fs::create_dir_all(c.join("notes")).expect("the notes root");
    fs::create_dir_all(c.join("tmp")).expect("the scratch folder");
    fs::create_dir_all(c.join("storage/drivers/posix")).expect("the driver folder");
    fs::write(c.join("config"), "record.format: 2\n").expect("the drawer config");
    fs::write(
        c.join("modules/notes/module"),
        "# summary: notes\n# data-format: 1\n",
    )
    .expect("the module manifest");
    fs::write(
        c.join("modules/notes/data"),
        "root: .contexture/notes\nkey: <id>\n",
    )
    .expect("the data file");
    place_core_driver(&c);
    root
}

fn place_core_driver(drawer: &Path) {
    let driver = drawer.join("storage/drivers/posix/driver");
    fs::write(&driver, b"").expect("the core driver file");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&driver, fs::Permissions::from_mode(0o755)).expect("the driver mode");
    }
}

fn file_tmp_workspace(root: &Path) {
    let _ = fs::remove_dir_all(root);
    let c = root.join(".contexture");
    fs::create_dir_all(c.join("modules/notes")).expect("the module folder");
    fs::create_dir_all(c.join("notes")).expect("the notes root");
    fs::create_dir_all(c.join("storage/drivers/posix")).expect("the driver folder");
    fs::write(c.join("config"), "record.format: 2\n").expect("the drawer config");
    fs::write(
        c.join("modules/notes/module"),
        "# summary: notes\n# data-format: 1\n",
    )
    .expect("the module manifest");
    fs::write(
        c.join("modules/notes/data"),
        "root: .contexture/notes\nkey: <id>\n",
    )
    .expect("the data file");
    place_core_driver(&c);
    fs::write(c.join("tmp"), b"not a folder\n").expect("the tmp regular file");
}

fn short_waits(lock_ms: u64) -> Waits {
    let mut waits = Waits::product();
    waits.lock = Duration::from_millis(lock_ms);
    waits.poll = Duration::from_millis(5);
    waits.grace = 2;
    waits.release_tries = 10;
    waits.release_step = Duration::from_millis(1);
    waits.test_stop_hold = Duration::from_millis(80);
    waits.sharing_budget = Duration::from_secs(2);
    waits.sharing_cap = Duration::from_millis(250);
    waits
}

fn opened_for(root: &Path, fallback: &Path, waits: Waits) -> Opened {
    let r = os_bytes(root.as_os_str());
    let drawer = q(&[&r, b"/.contexture"]);
    let fb = os_bytes(fallback.as_os_str());
    Opened::new(r, drawer, fb, waits, Vec::new())
}

fn pid_bytes() -> Vec<u8> {
    std::process::id().to_string().into_bytes()
}

fn edge_for(root: &Path, stop: Stop) -> FrontEdge {
    let r = os_bytes(root.as_os_str());
    let tmp = q(&[&r, b"/.contexture/tmp"]);
    FrontEdge {
        pwd: r,
        me: b"/no/ctx".to_vec(),
        help: false,
        env_driver: Vec::new(),
        scratch_root: tmp,
        stop,
        move_token: Vec::new(),
        pid: pid_bytes(),
        start_token: None,
        local_time: fixed_time,
        env_paths: EnvPaths::default(),
        nonce_seed: 4242,
    }
}

fn opened_call(
    opened: &Opened,
    edge: &FrontEdge,
    args: &[&str],
    input: &[u8],
    nonce: u64,
) -> Answer {
    let argv: Vec<Vec<u8>> = args.iter().map(|a| a.as_bytes().to_vec()).collect();
    let mut slice: &[u8] = input;
    opened.call(
        edge,
        OpenedCall {
            admission: Admission::Module,
            args: &argv,
            input: &mut slice,
            move_token: Vec::new(),
            help: None,
            env_driver: None,
            nonce: Nonce::fixed(nonce),
            arm: None,
            driver: None,
            out: Sink::capture(),
            err: Sink::capture(),
        },
    )
}

fn file_driver_call(
    root: &Path,
    fallback: &Path,
    waits: Waits,
    args: &[&str],
    input: &[u8],
    stop: Stop,
    nonce: u64,
) -> Answer {
    let r = os_bytes(root.as_os_str());
    let ws = Workspace {
        root: r.clone(),
        drawer: q(&[&r, b"/.contexture"]),
        fallback_tmp: os_bytes(fallback.as_os_str()),
        waits,
    };
    let argv: Vec<Vec<u8>> = args.iter().map(|a| a.as_bytes().to_vec()).collect();
    let mut cursor = Cursor::new(input.to_vec());
    posix::call(Call {
        workspace: Ok(ws),
        name: b"posix".to_vec(),
        place: Vec::new(),
        args: &argv,
        input: &mut cursor,
        help: false,
        move_token: Vec::new(),
        scratch_root: Vec::new(),
        stop,
        pid: pid_bytes(),
        start_token: None,
        nonce: Nonce::fixed(nonce),
        local_time: fixed_time,
        arm: None,
        out: Sink::capture(),
        err: Sink::capture(),
    })
}

fn check(answer: &Answer, what: &str) -> Result<(), String> {
    if answer.rc == 0 && answer.stderr.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "{what}: rc {} stderr {}",
            answer.rc,
            String::from_utf8_lossy(&answer.stderr)
        ))
    }
}

fn wait_until(mut cond: impl FnMut() -> bool, bound: Duration) -> bool {
    let started = Instant::now();
    while started.elapsed() < bound {
        if cond() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    cond()
}

fn tree(dir: &Path) -> Vec<(String, Vec<u8>)> {
    fn walk(base: &Path, at: &Path, out: &mut Vec<(String, Vec<u8>)>) {
        let Ok(entries) = fs::read_dir(at) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                walk(base, &path, out);
            } else if let Ok(bytes) = fs::read(&path) {
                let rel = path
                    .strip_prefix(base)
                    .unwrap_or(&path)
                    .to_string_lossy()
                    .replace('\\', "/");
                out.push((rel, bytes));
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

fn dot_temps(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    for (rel, _) in tree(dir) {
        if rel.rsplit('/').next().is_some_and(|n| n.starts_with('.')) {
            out.push(rel);
        }
    }
    out
}

fn stage_names(dir: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<String> = entries
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with("store-batch."))
        .collect();
    out.sort();
    out
}

fn assert_locks_clean(locks: &Path) {
    let Ok(entries) = fs::read_dir(locks) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if entry.path().is_dir() {
            panic!("a lock folder is left under {}: {name}", locks.display());
        }
        assert!(
            name.ends_with(".take"),
            "unexpected file under {}: {name}",
            locks.display()
        );
    }
}

fn assert_no_config_stage(drawer: &Path) {
    let Ok(entries) = fs::read_dir(drawer) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        assert!(
            !name.starts_with("config.tmp."),
            "a configuration stage is left: {name}"
        );
    }
}

fn disk_clean(root: &Path, fallback: &Path) {
    assert_eq!(
        registry::occupancy(),
        EMPTY,
        "the process lists read empty after the case"
    );
    let tmp = root.join(".contexture/tmp");
    assert_locks_clean(&tmp.join("locks"));
    assert_locks_clean(&fallback.join("locks"));
    assert!(
        stage_names(&tmp).is_empty(),
        "no stage folder is left in the drawer tmp: {:?}",
        stage_names(&tmp)
    );
    assert!(
        stage_names(fallback).is_empty(),
        "no stage folder is left in the fallback tmp: {:?}",
        stage_names(fallback)
    );
    assert!(
        dot_temps(&root.join(".contexture/notes")).is_empty(),
        "no put temp is left: {:?}",
        dot_temps(&root.join(".contexture/notes"))
    );
    assert_no_config_stage(&root.join(".contexture"));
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

fn abort_stop(target: StopPoint) -> Stop {
    Stop::callback(move |point| {
        if point == target {
            panic!("stop abort at {target:?}");
        }
    })
}

fn batch_wire(puts: &[(&str, &str)]) -> Vec<u8> {
    let mut out = Vec::new();
    for (key, b64) in puts {
        out.extend_from_slice(format!("action=put\nkey={key}\nvalue_b64={b64}\n").as_bytes());
    }
    out
}

fn batch_three() -> Vec<u8> {
    batch_wire(&[("a1", "YWxwaGEK"), ("a2", "YmV0YQo="), ("a3", "Z2FtbWEK")])
}

#[test]
fn one_opened_storage_threads_on_disjoint_puts_conds_and_batches_lose_nothing() {
    let _serial = serial();
    let root = scratch("case1");
    let fallback = root.join(".contexture/tmp/contexture-fallback");
    let waits = short_waits(5000);
    let opened = Arc::new(opened_for(&root, &fallback, waits));
    let edge = edge_for(&root, Stop::none());
    for i in 0..6 {
        let key = format!("del{i}");
        let answer = opened_call(
            &opened,
            &edge,
            &["store.put", "notes", &key],
            b"gone\n",
            1000 + i,
        );
        check(&answer, "seed the deleted key").expect("the seed put lands");
    }
    let threads = 6usize;
    let mut handles = Vec::new();
    for i in 0..threads {
        let opened = Arc::clone(&opened);
        let edge = edge.clone();
        handles.push(std::thread::spawn(move || -> Result<(), String> {
            let mut nonce = 100 * (i as u64 + 1);
            let k0 = format!("k{i}_0");
            let v0 = format!("v{i}_0\n");
            let answer = opened_call(
                &opened,
                &edge,
                &["store.put", "notes", &k0],
                v0.as_bytes(),
                nonce,
            );
            nonce += 1;
            check(&answer, &format!("put {k0}"))?;

            let k1 = format!("k{i}_1");
            let v1 = format!("v{i}_1\n");
            let answer = opened_call(
                &opened,
                &edge,
                &["store.cond", "notes", "put", &k1, "absent"],
                v1.as_bytes(),
                nonce,
            );
            nonce += 1;
            check(&answer, &format!("cond put absent {k1}"))?;
            let fp = String::from_utf8(ctx_storage::sha256::hex(v1.as_bytes()))
                .map_err(|_| "hex".to_string())?;
            let v1b = format!("v{i}_2\n");
            let answer = opened_call(
                &opened,
                &edge,
                &["store.cond", "notes", "put", &k1, &fp],
                v1b.as_bytes(),
                nonce,
            );
            nonce += 1;
            check(&answer, &format!("cond put change {k1}"))?;

            let k2 = format!("k{i}_2");
            let vd = format!("d{i}\n");
            let answer = opened_call(
                &opened,
                &edge,
                &["store.put", "notes", &k2],
                vd.as_bytes(),
                nonce,
            );
            nonce += 1;
            check(&answer, &format!("put {k2}"))?;
            let fp = String::from_utf8(ctx_storage::sha256::hex(vd.as_bytes()))
                .map_err(|_| "hex".to_string())?;
            let answer = opened_call(
                &opened,
                &edge,
                &["store.cond", "notes", "delete", &k2, &fp],
                b"",
                nonce,
            );
            nonce += 1;
            check(&answer, &format!("cond delete {k2}"))?;

            let del = format!("del{i}");
            let b1 = format!("b{i}_1");
            let b2 = format!("b{i}_2");
            let wire = format!(
                "action=put\nkey={b1}\nvalue_b64=YWxwaGEK\naction=put\nkey={b2}\nvalue_b64=YmV0YQo=\naction=delete\nkey={del}\n"
            );
            let answer = opened_call(
                &opened,
                &edge,
                &["store.batch", "notes"],
                wire.as_bytes(),
                nonce,
            );
            check(&answer, &format!("batch {i}"))
        }));
    }
    for handle in handles {
        handle
            .join()
            .expect("the worker thread")
            .expect("no refusal");
    }
    let mut expected = Vec::new();
    for i in 0..threads {
        expected.push((format!("b{i}_1"), ALPHA.to_vec()));
        expected.push((format!("b{i}_2"), BETA.to_vec()));
        expected.push((format!("k{i}_0"), format!("v{i}_0\n").into_bytes()));
        expected.push((format!("k{i}_1"), format!("v{i}_2\n").into_bytes()));
    }
    expected.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(tree(&root.join(".contexture/notes")), expected);
    disk_clean(&root, &fallback);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn stop_callback_pause_holds_the_lock_and_resumes_with_a_second_thread_waiting() {
    let _serial = serial();
    for (label, target, batch) in [
        ("locked-put", StopPoint::Locked, false),
        ("staged-put", StopPoint::Staged, false),
        ("action-batch", StopPoint::BatchAction(1), true),
        ("before-batch", StopPoint::BeforeCommit, true),
        ("committed-put", StopPoint::Committed, false),
        ("committed-batch", StopPoint::Committed, true),
    ] {
        let root = scratch(&format!("pause-{label}"));
        let fallback = root.join(".contexture/tmp/contexture-fallback");
        let waits = short_waits(5000);
        let opened = Arc::new(opened_for(&root, &fallback, waits));
        let seed_edge = edge_for(&root, Stop::none());
        let input: Vec<u8> = if batch {
            batch_three()
        } else {
            let answer = opened_call(
                &opened,
                &seed_edge,
                &["store.put", "notes", "k"],
                b"old\n",
                1,
            );
            check(&answer, "seed k").expect("the seed put lands");
            b"new\n".to_vec()
        };
        let g = gate();
        let holder_edge = edge_for(&root, paused_stop(target, Arc::clone(&g)));
        let holder_opened = Arc::clone(&opened);
        let holder_input = input.clone();
        let holder = std::thread::spawn(move || {
            if batch {
                opened_call(
                    &holder_opened,
                    &holder_edge,
                    &["store.batch", "notes"],
                    &holder_input,
                    7,
                )
            } else {
                opened_call(
                    &holder_opened,
                    &holder_edge,
                    &["store.put", "notes", "k"],
                    &holder_input,
                    7,
                )
            }
        });
        wait_entered(&g);
        let lock = root.join(".contexture/tmp/locks/store-notes.lock");
        assert!(
            lock.is_dir(),
            "{label}: the lock folder stands while paused"
        );
        assert_eq!(
            fs::read(lock.join("pid")).expect("the lock pid"),
            q(&[&pid_bytes(), b"\n"]),
            "{label}: the holder pid is written"
        );
        let occ = registry::occupancy();
        assert_eq!(occ.driver_locks, 1, "{label}: one driver lease");
        assert_eq!(occ.holds, 0, "{label}: no cleanup hold is registered");
        if batch {
            assert_eq!(occ.batches, 1, "{label}: one batch in flight");
            let stages = stage_names(&root.join(".contexture/tmp"));
            assert_eq!(
                stages.len(),
                1,
                "{label}: one stage folder stands: {stages:?}"
            );
            let stage = os_bytes(root.join(".contexture/tmp").join(&stages[0]).as_os_str());
            let key = registry::identity(&stage);
            assert!(
                registry::batch_in_flight(&key),
                "{label}: the in-flight batch list names the paused stage"
            );
        } else {
            assert_eq!(occ.batches, 0, "{label}: no batch in flight");
        }

        let waiter_edge = edge_for(&root, Stop::none());
        let waiter_opened = Arc::clone(&opened);
        let (tx, rx) = mpsc::channel();
        let waiter = std::thread::spawn(move || {
            let answer = opened_call(
                &waiter_opened,
                &waiter_edge,
                &["store.put", "notes", "w"],
                b"two\n",
                9,
            );
            let _ = tx.send(answer);
        });
        let lock_bytes = os_bytes(lock.as_os_str());
        assert!(
            wait_until(
                || registry::waiters(Floor::Driver, &lock_bytes) == 1,
                Duration::from_secs(3)
            ),
            "{label}: the second change waits in memory on the driver floor"
        );
        assert!(
            rx.try_recv().is_err(),
            "{label}: the second change has not entered while the holder is paused"
        );
        assert_eq!(
            fs::read(lock.join("pid")).expect("the lock pid"),
            q(&[&pid_bytes(), b"\n"]),
            "{label}: the disk lock stays the holder's"
        );
        assert_eq!(
            registry::occupancy().driver_locks,
            1,
            "{label}: the waiter shares the held slot"
        );
        release_gate(&g);
        let holder_answer = holder.join().expect("the holder thread");
        check(&holder_answer, label).expect("the holder lands");
        let waiter_answer = rx
            .recv_timeout(Duration::from_secs(5))
            .expect("the waiter answer");
        waiter.join().expect("the waiter thread");
        check(&waiter_answer, label).expect("the waiter lands");
        if batch {
            for (key, value) in [("a1", ALPHA), ("a2", BETA), ("a3", GAMMA)] {
                assert_eq!(
                    fs::read(root.join(".contexture/notes").join(key)).expect("the batch key"),
                    value,
                    "{label}: the batch key {key}"
                );
            }
        } else {
            assert_eq!(
                fs::read(root.join(".contexture/notes/k")).expect("k"),
                b"new\n",
                "{label}: the holder put landed"
            );
        }
        assert_eq!(
            fs::read(root.join(".contexture/notes/w")).expect("w"),
            b"two\n",
            "{label}: the waiter put landed beside the holder"
        );
        disk_clean(&root, &fallback);
        let _ = fs::remove_dir_all(&root);
    }
}

#[test]
fn short_lock_wait_refuses_promptly_with_the_exact_line_and_leaves_no_waiter() {
    let _serial = serial();
    let root = scratch("timeout");
    let fallback = root.join(".contexture/tmp/contexture-fallback");
    let long = opened_for(&root, &fallback, short_waits(5000));
    let short = opened_for(&root, &fallback, short_waits(150));
    let seed_edge = edge_for(&root, Stop::none());
    let answer = opened_call(&long, &seed_edge, &["store.put", "notes", "k"], b"old\n", 1);
    check(&answer, "seed k").expect("the seed put lands");
    let g = gate();
    let holder_edge = edge_for(&root, paused_stop(StopPoint::Locked, Arc::clone(&g)));
    let holder_opened = long.clone();
    let holder = std::thread::spawn(move || {
        opened_call(
            &holder_opened,
            &holder_edge,
            &["store.put", "notes", "k"],
            b"new\n",
            7,
        )
    });
    wait_entered(&g);
    let lock = root.join(".contexture/tmp/locks/store-notes.lock");
    assert!(lock.is_dir());
    let waiter_edge = edge_for(&root, Stop::none());
    let (tx, rx) = mpsc::channel();
    let started = Instant::now();
    let waiter = std::thread::spawn(move || {
        let answer = opened_call(
            &short,
            &waiter_edge,
            &["store.put", "notes", "w"],
            b"two\n",
            9,
        );
        let _ = tx.send(answer);
    });
    let refused = match rx.recv_timeout(Duration::from_secs(3)) {
        Ok(answer) => answer,
        Err(error) => {
            release_gate(&g);
            let _ = holder.join();
            let _ = waiter.join();
            panic!("the short wait did not refuse promptly: {error}");
        }
    };
    let elapsed = started.elapsed();
    waiter.join().expect("the waiter thread");
    assert!(
        elapsed < Duration::from_millis(1500),
        "the short wait returned promptly: {elapsed:?}"
    );
    assert_eq!(refused.rc, 2);
    assert_eq!(
        refused.stderr,
        b"store.put: error: the storage layer's namespace 'notes' is locked (60 s timeout) (ERR_STORAGE_LOCKED)\n"
    );
    let lock_bytes = os_bytes(lock.as_os_str());
    assert_eq!(
        registry::waiters(Floor::Driver, &lock_bytes),
        0,
        "the refused waiter left the queue"
    );
    assert_eq!(
        registry::occupancy(),
        Occupancy {
            driver_locks: 1,
            ..EMPTY
        },
        "the holder's lease only stays"
    );
    assert_eq!(
        fs::read(lock.join("pid")).expect("the lock pid"),
        q(&[&pid_bytes(), b"\n"]),
        "the holder keeps the disk lock"
    );
    assert!(!root.join(".contexture/notes/w").exists());
    release_gate(&g);
    let holder_answer = holder.join().expect("the holder thread");
    check(&holder_answer, "holder").expect("the holder lands");
    assert_eq!(
        fs::read(root.join(".contexture/notes/k")).expect("k"),
        b"new\n"
    );
    disk_clean(&root, &fallback);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn panic_abort_rolls_back_and_committed_abort_keeps_the_change_whole() {
    let _serial = serial();
    for target in [StopPoint::Locked, StopPoint::Staged, StopPoint::Committed] {
        let label = match target {
            StopPoint::Locked => "locked",
            StopPoint::Staged => "staged",
            _ => "committed",
        };
        let root = scratch(&format!("abort-put-{label}"));
        let fallback = root.join(".contexture/tmp/contexture-fallback");
        let waits = short_waits(2000);
        let opened = opened_for(&root, &fallback, waits);
        let edge = edge_for(&root, Stop::none());
        let answer = opened_call(&opened, &edge, &["store.put", "notes", "k"], b"old\n", 1);
        check(&answer, "seed k").expect("the seed put lands");
        let before = tree(&root.join(".contexture/notes"));
        let abort_edge = edge_for(&root, abort_stop(target));
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            opened_call(
                &opened,
                &abort_edge,
                &["store.put", "notes", "k"],
                b"new\n",
                7,
            )
        }));
        assert!(result.is_err(), "the callback panics at {target:?}");
        if target == StopPoint::Committed {
            assert_eq!(
                fs::read(root.join(".contexture/notes/k")).expect("k"),
                b"new\n",
                "the committed put stays whole"
            );
        } else {
            assert_eq!(
                tree(&root.join(".contexture/notes")),
                before,
                "the pre-change bytes stand after the abort at {target:?}"
            );
        }
        disk_clean(&root, &fallback);
        let next = opened_call(&opened, &edge, &["store.put", "notes", "k"], b"next\n", 11);
        check(&next, "next put").expect("the next change lands");
        assert_eq!(
            fs::read(root.join(".contexture/notes/k")).expect("k"),
            b"next\n"
        );
        disk_clean(&root, &fallback);
        let _ = fs::remove_dir_all(&root);
    }

    for target in [
        StopPoint::Locked,
        StopPoint::Staged,
        StopPoint::BatchAction(2),
        StopPoint::BeforeCommit,
        StopPoint::Committed,
    ] {
        let label = match target {
            StopPoint::Locked => "locked".to_string(),
            StopPoint::Staged => "staged".to_string(),
            StopPoint::BatchAction(2) => "action2".to_string(),
            StopPoint::BeforeCommit => "before".to_string(),
            _ => "committed".to_string(),
        };
        let root = scratch(&format!("abort-batch-{label}"));
        let fallback = root.join(".contexture/tmp/contexture-fallback");
        let waits = short_waits(2000);
        let opened = opened_for(&root, &fallback, waits);
        let edge = edge_for(&root, Stop::none());
        let answer = opened_call(&opened, &edge, &["store.put", "notes", "k0"], b"old\n", 1);
        check(&answer, "seed k0").expect("the seed put lands");
        let before = tree(&root.join(".contexture/notes"));
        let abort_edge = edge_for(&root, abort_stop(target));
        let wire: Vec<u8> = if target == StopPoint::Committed {
            batch_three()
        } else {
            b"action=put\nkey=k0\nvalue_b64=b25lCg==\naction=put\nkey=a2\nvalue_b64=YWxwaGEK\naction=put\nkey=a3\nvalue_b64=YmV0YQo=\n".to_vec()
        };
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            opened_call(&opened, &abort_edge, &["store.batch", "notes"], &wire, 7)
        }));
        assert!(result.is_err(), "the callback panics at {target:?}");
        if target == StopPoint::Committed {
            for (key, value) in [("a1", ALPHA), ("a2", BETA), ("a3", GAMMA)] {
                assert_eq!(
                    fs::read(root.join(".contexture/notes").join(key)).expect("the batch key"),
                    value,
                    "the committed batch stays whole"
                );
            }
        } else {
            assert_eq!(
                tree(&root.join(".contexture/notes")),
                before,
                "the batch rolls back at {target:?}"
            );
        }
        disk_clean(&root, &fallback);
        let next = opened_call(&opened, &edge, &["store.put", "notes", "k0"], b"next\n", 11);
        check(&next, "next put").expect("the next change lands after the abort");
        assert_eq!(
            fs::read(root.join(".contexture/notes/k0")).expect("k0"),
            b"next\n"
        );
        disk_clean(&root, &fallback);
        let _ = fs::remove_dir_all(&root);
    }
}

#[test]
fn two_workspaces_run_free_while_the_other_workspace_is_paused() {
    let _serial = serial();
    let root_a = scratch("case3-a");
    let root_b = scratch("case3-b");
    let fallback_a = root_a.join(".contexture/tmp/contexture-fallback");
    let fallback_b = root_b.join(".contexture/tmp/contexture-fallback");
    let waits = short_waits(5000);
    let opened_a = Arc::new(opened_for(&root_a, &fallback_a, waits));
    let opened_b = Arc::new(opened_for(&root_b, &fallback_b, waits));
    let edge_a = edge_for(&root_a, Stop::none());
    let edge_b = edge_for(&root_b, Stop::none());
    let answer = opened_call(
        &opened_a,
        &edge_a,
        &["store.put", "notes", "k"],
        b"old\n",
        1,
    );
    check(&answer, "seed A k").expect("the seed put lands");

    let g = gate();
    let holder_edge = edge_for(&root_a, paused_stop(StopPoint::Locked, Arc::clone(&g)));
    let holder_opened = Arc::clone(&opened_a);
    let holder = std::thread::spawn(move || {
        opened_call(
            &holder_opened,
            &holder_edge,
            &["store.put", "notes", "k"],
            b"new\n",
            7,
        )
    });
    wait_entered(&g);
    let lock_a = root_a.join(".contexture/tmp/locks/store-notes.lock");
    assert!(lock_a.is_dir());

    let mut b_handles = Vec::new();
    for i in 0..2u64 {
        let opened = Arc::clone(&opened_b);
        let edge = edge_b.clone();
        b_handles.push(std::thread::spawn(move || -> Result<(), String> {
            let key = format!("b{i}");
            let value = format!("vb{i}\n");
            let answer = opened_call(
                &opened,
                &edge,
                &["store.put", "notes", &key],
                value.as_bytes(),
                20 + i,
            );
            check(&answer, &format!("B put {key}"))
        }));
    }
    {
        let opened = Arc::clone(&opened_b);
        let edge = edge_b.clone();
        b_handles.push(std::thread::spawn(move || -> Result<(), String> {
            let wire = "action=put\nkey=bb1\nvalue_b64=YWxwaGEK\naction=put\nkey=bb2\nvalue_b64=YmV0YQo=\n";
            let answer = opened_call(
                &opened,
                &edge,
                &["store.batch", "notes"],
                wire.as_bytes(),
                30,
            );
            check(&answer, "B batch")
        }));
    }
    let mut a_handles = Vec::new();
    for i in 0..2u64 {
        let opened = Arc::clone(&opened_a);
        let edge = edge_a.clone();
        a_handles.push(std::thread::spawn(move || -> Result<(), String> {
            let key = format!("a{i}");
            let value = format!("va{i}\n");
            let answer = opened_call(
                &opened,
                &edge,
                &["store.put", "notes", &key],
                value.as_bytes(),
                40 + i,
            );
            check(&answer, &format!("A put {key}"))
        }));
    }
    let lock_a_bytes = os_bytes(lock_a.as_os_str());
    assert!(
        wait_until(
            || registry::waiters(Floor::Driver, &lock_a_bytes) == 2,
            Duration::from_secs(3)
        ),
        "both A changes wait in memory on workspace A's lock"
    );
    for handle in b_handles {
        handle
            .join()
            .expect("B thread")
            .expect("B landed while A paused");
    }
    assert!(
        !root_b
            .join(".contexture/tmp/locks/store-notes.lock")
            .exists(),
        "workspace B's lock folder is gone"
    );
    assert!(lock_a.is_dir(), "workspace A's lock folder still stands");
    assert_eq!(
        registry::occupancy().driver_locks,
        1,
        "only workspace A's slot is occupied while B is done"
    );
    let mut expected_b = vec![
        ("b0".to_string(), b"vb0\n".to_vec()),
        ("b1".to_string(), b"vb1\n".to_vec()),
        ("bb1".to_string(), ALPHA.to_vec()),
        ("bb2".to_string(), BETA.to_vec()),
    ];
    expected_b.sort_by(|x, y| x.0.cmp(&y.0));
    assert_eq!(tree(&root_b.join(".contexture/notes")), expected_b);

    release_gate(&g);
    let holder_answer = holder.join().expect("holder thread");
    check(&holder_answer, "holder").expect("the holder lands");
    for handle in a_handles {
        handle.join().expect("A thread").expect("A landed");
    }
    let mut expected_a = vec![
        ("a0".to_string(), b"va0\n".to_vec()),
        ("a1".to_string(), b"va1\n".to_vec()),
        ("k".to_string(), b"new\n".to_vec()),
    ];
    expected_a.sort_by(|x, y| x.0.cmp(&y.0));
    assert_eq!(tree(&root_a.join(".contexture/notes")), expected_a);
    assert_eq!(tree(&root_b.join(".contexture/notes")), expected_b);
    disk_clean(&root_a, &fallback_a);
    disk_clean(&root_b, &fallback_b);
    let _ = fs::remove_dir_all(&root_a);
    let _ = fs::remove_dir_all(&root_b);
}

#[test]
fn shared_temporary_fallback_serializes_both_workspaces_and_refuses_at_the_short_wait() {
    let _serial = serial();
    let base = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("threads-matrix-case4");
    let _ = fs::remove_dir_all(&base);
    let root_a = base.join("a");
    let root_b = base.join("b");
    let shared = base.join("fallback");
    file_tmp_workspace(&root_a);
    file_tmp_workspace(&root_b);
    let waits = short_waits(5000);
    let opened_a = Arc::new(opened_for(&root_a, &shared, waits));
    let opened_b = Arc::new(opened_for(&root_b, &shared, waits));
    let edge_a = edge_for(&root_a, Stop::none());
    let edge_b = edge_for(&root_b, Stop::none());
    let answer = opened_call(
        &opened_a,
        &edge_a,
        &["store.put", "notes", "k"],
        b"old\n",
        1,
    );
    check(&answer, "seed A k").expect("the seed put lands");
    let shared_lock = shared.join("locks/store-notes.lock");

    let g = gate();
    let holder_edge = edge_for(&root_a, paused_stop(StopPoint::Locked, Arc::clone(&g)));
    let holder_opened = Arc::clone(&opened_a);
    let holder = std::thread::spawn(move || {
        opened_call(
            &holder_opened,
            &holder_edge,
            &["store.put", "notes", "k"],
            b"new_a\n",
            7,
        )
    });
    wait_entered(&g);
    assert!(
        shared_lock.is_dir(),
        "both workspaces share one fallback lock folder"
    );
    assert_eq!(
        fs::read(shared_lock.join("pid")).expect("the shared lock pid"),
        q(&[&pid_bytes(), b"\n"])
    );
    let waiter_edge = edge_for(&root_b, Stop::none());
    let waiter_opened = Arc::clone(&opened_b);
    let (tx, rx) = mpsc::channel();
    let waiter = std::thread::spawn(move || {
        let answer = opened_call(
            &waiter_opened,
            &waiter_edge,
            &["store.put", "notes", "k"],
            b"new_b\n",
            9,
        );
        let _ = tx.send(answer);
    });
    let lock_bytes = os_bytes(shared_lock.as_os_str());
    assert!(
        wait_until(
            || registry::waiters(Floor::Driver, &lock_bytes) == 1,
            Duration::from_secs(3)
        ),
        "the second workspace waits on the one shared fallback lock"
    );
    assert!(rx.try_recv().is_err());
    assert_eq!(registry::occupancy().driver_locks, 1);
    release_gate(&g);
    let holder_answer = holder.join().expect("holder thread");
    check(&holder_answer, "holder").expect("the holder lands");
    let waiter_answer = rx
        .recv_timeout(Duration::from_secs(5))
        .expect("waiter answer");
    waiter.join().expect("waiter thread");
    check(&waiter_answer, "waiter").expect("the waiter lands");
    assert_eq!(
        fs::read(root_a.join(".contexture/notes/k")).expect("A k"),
        b"new_a\n"
    );
    assert_eq!(
        fs::read(root_b.join(".contexture/notes/k")).expect("B k"),
        b"new_b\n"
    );

    let mut handles = Vec::new();
    for (label, opened, edge) in [
        ("a", Arc::clone(&opened_a), edge_a.clone()),
        ("b", Arc::clone(&opened_b), edge_b.clone()),
    ] {
        handles.push(std::thread::spawn(move || -> Result<(), String> {
            let key = format!("{label}0");
            let value = format!("v{label}0\n");
            let answer = opened_call(
                &opened,
                &edge,
                &["store.put", "notes", &key],
                value.as_bytes(),
                50,
            );
            check(&answer, &format!("{label} put"))?;
            let bkey = format!("{label}b");
            let wire = format!(
                "action=put\nkey={bkey}\nvalue_b64=YWxwaGEK\naction=put\nkey={label}c\nvalue_b64=YmV0YQo=\n"
            );
            let answer = opened_call(
                &opened,
                &edge,
                &["store.batch", "notes"],
                wire.as_bytes(),
                51,
            );
            check(&answer, &format!("{label} batch"))
        }));
    }
    for handle in handles {
        handle
            .join()
            .expect("workspace thread")
            .expect("no refusal");
    }
    for (label, root) in [("a", &root_a), ("b", &root_b)] {
        let mut expected = vec![
            (format!("{label}0"), format!("v{label}0\n").into_bytes()),
            (format!("{label}b"), ALPHA.to_vec()),
            (format!("{label}c"), BETA.to_vec()),
            ("k".to_string(), format!("new_{label}\n").into_bytes()),
        ];
        expected.sort_by(|x, y| x.0.cmp(&y.0));
        assert_eq!(tree(&root.join(".contexture/notes")), expected);
    }
    disk_clean(&root_a, &shared);
    disk_clean(&root_b, &shared);
    assert!(
        stage_names(&shared).is_empty(),
        "no shared fallback stage stays"
    );
    assert_locks_clean(&shared.join("locks"));
    assert_eq!(registry::occupancy(), EMPTY);
    let _ = fs::remove_dir_all(&base);

    let base = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("threads-matrix-case4-timeout");
    let _ = fs::remove_dir_all(&base);
    let root_a = base.join("a");
    let root_b = base.join("b");
    let shared = base.join("fallback");
    file_tmp_workspace(&root_a);
    file_tmp_workspace(&root_b);
    let long = opened_for(&root_a, &shared, short_waits(5000));
    let short = opened_for(&root_b, &shared, short_waits(150));
    let edge_a = edge_for(&root_a, Stop::none());
    let seed = opened_call(&long, &edge_a, &["store.put", "notes", "k"], b"old\n", 1);
    check(&seed, "seed").expect("the seed put lands");
    let g = gate();
    let holder_edge = edge_for(&root_a, paused_stop(StopPoint::Locked, Arc::clone(&g)));
    let holder_opened = long.clone();
    let holder = std::thread::spawn(move || {
        opened_call(
            &holder_opened,
            &holder_edge,
            &["store.put", "notes", "k"],
            b"new_a\n",
            7,
        )
    });
    wait_entered(&g);
    let shared_lock = shared.join("locks/store-notes.lock");
    assert!(shared_lock.is_dir());
    let edge_b = edge_for(&root_b, Stop::none());
    let (tx, rx) = mpsc::channel();
    let started = Instant::now();
    let waiter = std::thread::spawn(move || {
        let answer = opened_call(&short, &edge_b, &["store.put", "notes", "k"], b"new_b\n", 9);
        let _ = tx.send(answer);
    });
    let refused = match rx.recv_timeout(Duration::from_secs(3)) {
        Ok(answer) => answer,
        Err(error) => {
            release_gate(&g);
            let _ = holder.join();
            let _ = waiter.join();
            panic!("the shared fallback short wait did not refuse promptly: {error}");
        }
    };
    let elapsed = started.elapsed();
    waiter.join().expect("waiter thread");
    assert!(elapsed < Duration::from_millis(1500), "{elapsed:?}");
    assert_eq!(refused.rc, 2);
    assert_eq!(
        refused.stderr,
        b"store.put: error: the storage layer's namespace 'notes' is locked (60 s timeout) (ERR_STORAGE_LOCKED)\n"
    );
    let lock_bytes = os_bytes(shared_lock.as_os_str());
    assert_eq!(registry::waiters(Floor::Driver, &lock_bytes), 0);
    assert!(shared_lock.is_dir());
    assert_eq!(
        fs::read(shared_lock.join("pid")).expect("the shared lock pid"),
        q(&[&pid_bytes(), b"\n"])
    );
    release_gate(&g);
    let holder_answer = holder.join().expect("holder thread");
    check(&holder_answer, "holder").expect("the holder lands");
    assert_eq!(
        fs::read(root_a.join(".contexture/notes/k")).expect("A k"),
        b"new_a\n"
    );
    assert!(!root_b.join(".contexture/notes/k").exists());
    disk_clean(&root_a, &shared);
    disk_clean(&root_b, &shared);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn front_door_and_file_driver_calls_share_one_registry_and_one_disk_lock() {
    let _serial = serial();
    let root = scratch("mixed");
    let fallback = root.join(".contexture/tmp/contexture-fallback");
    let waits = short_waits(5000);
    let opened = Arc::new(opened_for(&root, &fallback, waits));
    let edge = edge_for(&root, Stop::none());
    let seed = opened_call(&opened, &edge, &["store.put", "notes", "k"], b"old\n", 1);
    check(&seed, "seed k").expect("the seed put lands");
    let g = gate();
    let holder_edge = edge_for(&root, paused_stop(StopPoint::Locked, Arc::clone(&g)));
    let holder_opened = Arc::clone(&opened);
    let holder = std::thread::spawn(move || {
        opened_call(
            &holder_opened,
            &holder_edge,
            &["store.put", "notes", "k"],
            b"new\n",
            7,
        )
    });
    wait_entered(&g);
    let lock = root.join(".contexture/tmp/locks/store-notes.lock");
    assert!(lock.is_dir());
    assert_eq!(registry::occupancy().driver_locks, 1);
    let (tx, rx) = mpsc::channel();
    let direct_root = root.clone();
    let direct_fallback = fallback.clone();
    let direct = std::thread::spawn(move || {
        let answer = file_driver_call(
            &direct_root,
            &direct_fallback,
            short_waits(5000),
            &["store.put", "notes", "w"],
            b"two\n",
            Stop::none(),
            9,
        );
        let _ = tx.send(answer);
    });
    let lock_bytes = os_bytes(lock.as_os_str());
    assert!(
        wait_until(
            || registry::waiters(Floor::Driver, &lock_bytes) == 1,
            Duration::from_secs(3)
        ),
        "the file driver call waits on the front door holder's lease"
    );
    assert!(rx.try_recv().is_err());
    assert_eq!(registry::occupancy().driver_locks, 1);
    release_gate(&g);
    let holder_answer = holder.join().expect("holder thread");
    check(&holder_answer, "holder").expect("the holder lands");
    let direct_answer = rx
        .recv_timeout(Duration::from_secs(5))
        .expect("direct answer");
    direct.join().expect("direct thread");
    check(&direct_answer, "direct").expect("the direct call lands");
    assert_eq!(
        fs::read(root.join(".contexture/notes/k")).expect("k"),
        b"new\n"
    );
    assert_eq!(
        fs::read(root.join(".contexture/notes/w")).expect("w"),
        b"two\n"
    );

    let mut handles = Vec::new();
    for i in 0..3u64 {
        let opened = Arc::clone(&opened);
        let edge = edge.clone();
        handles.push(std::thread::spawn(move || -> Result<(), String> {
            let key = format!("raw{i}");
            let value = format!("rawv{i}\n");
            let answer = opened_call(
                &opened,
                &edge,
                &["store.put", "notes", &key],
                value.as_bytes(),
                100 + i,
            );
            check(&answer, &format!("front door put {key}"))
        }));
    }
    for i in 0..3u64 {
        let root = root.clone();
        let fallback = fallback.clone();
        handles.push(std::thread::spawn(move || -> Result<(), String> {
            let key = format!("dir{i}");
            let value = format!("dirv{i}\n");
            let answer = file_driver_call(
                &root,
                &fallback,
                short_waits(5000),
                &["store.put", "notes", &key],
                value.as_bytes(),
                Stop::none(),
                200 + i,
            );
            check(&answer, &format!("file driver put {key}"))
        }));
    }
    {
        let root = root.clone();
        let fallback = fallback.clone();
        handles.push(std::thread::spawn(move || -> Result<(), String> {
            let wire = "action=put\nkey=dirb1\nvalue_b64=YWxwaGEK\naction=put\nkey=dirb2\nvalue_b64=YmV0YQo=\n";
            let answer = file_driver_call(
                &root,
                &fallback,
                short_waits(5000),
                &["store.batch", "notes"],
                wire.as_bytes(),
                Stop::none(),
                300,
            );
            check(&answer, "file driver batch")
        }));
    }
    for handle in handles {
        handle.join().expect("mixed thread").expect("no refusal");
    }
    let mut expected = vec![
        ("dir0".to_string(), b"dirv0\n".to_vec()),
        ("dir1".to_string(), b"dirv1\n".to_vec()),
        ("dir2".to_string(), b"dirv2\n".to_vec()),
        ("dirb1".to_string(), ALPHA.to_vec()),
        ("dirb2".to_string(), BETA.to_vec()),
        ("k".to_string(), b"new\n".to_vec()),
        ("raw0".to_string(), b"rawv0\n".to_vec()),
        ("raw1".to_string(), b"rawv1\n".to_vec()),
        ("raw2".to_string(), b"rawv2\n".to_vec()),
        ("w".to_string(), b"two\n".to_vec()),
    ];
    expected.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(tree(&root.join(".contexture/notes")), expected);
    disk_clean(&root, &fallback);
    let _ = fs::remove_dir_all(&root);
}
