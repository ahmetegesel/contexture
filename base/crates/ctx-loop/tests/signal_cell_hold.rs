//! The app's signal cleanup keeps each settled call's cell lock held across the exit seam: a
//! writer thread parked between a put's temp and its rename stays blocked while the seam runs,
//! the old value stands and the disk is clean, and the seam's return gives the lists and locks
//! back so the occupancy reads empty and the scratch can be removed.

#![cfg(test)]

use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use ctx_loop::clean;
use ctx_storage::posix::{self, Call, Nonce, Sink, Waits, Workspace};
use ctx_storage::registry::{self, Occupancy};
use ctx_storage::stop::{Stop, StopPoint};
use ctx_storage::sys::{os_bytes, q};

const EMPTY: Occupancy = Occupancy {
    driver_locks: 0,
    batches: 0,
    turns: 0,
    holds: 0,
};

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

fn paused_staged_stop(gate: Arc<(Mutex<Gate>, Condvar)>) -> Stop {
    Stop::callback(move |point| {
        if point != StopPoint::Staged {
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

fn fixed_time(_format: &str) -> Vec<u8> {
    b"20260101-000000".to_vec()
}

fn scratch() -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("signal-cell-hold-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let c = root.join(".contexture");
    fs::create_dir_all(c.join("modules/notes")).expect("the module folder");
    fs::create_dir_all(c.join("notes")).expect("the notes root");
    fs::create_dir_all(c.join("tmp")).expect("the scratch folder");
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
    fs::write(c.join("notes/k"), b"old\n").expect("the seed value");
    root
}

fn short_waits() -> Waits {
    let mut waits = Waits::product();
    waits.lock = Duration::from_millis(500);
    waits.poll = Duration::from_millis(5);
    waits.grace = 2;
    waits.release_step = Duration::from_millis(1);
    waits.test_stop_hold = Duration::from_millis(80);
    waits.sharing_budget = Duration::from_secs(2);
    waits.sharing_cap = Duration::from_millis(250);
    waits
}

fn dot_temps(dir: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<String> = entries
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with('.'))
        .collect();
    out.sort();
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

fn lock_folders(locks: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(locks) else {
        return Vec::new();
    };
    let mut out: Vec<String> = entries
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    out.sort();
    out
}

struct SeamNote {
    code: i32,
    locked: bool,
    finished: bool,
    old_standing: bool,
    clean: bool,
}

#[test]
fn the_app_seam_keeps_the_settled_cell_lock_and_the_writer_stays_blocked() {
    let root = scratch();
    let notes_file = root.join(".contexture/notes/k");
    let tmp = root.join(".contexture/tmp");
    let fallback = tmp.join("contexture-fallback");
    let lock = tmp.join("locks/store-notes.lock");

    let root_b = os_bytes(root.as_os_str());
    let ws = Workspace {
        root: root_b.clone(),
        drawer: q(&[&root_b, b"/.contexture"]),
        fallback_tmp: os_bytes(fallback.as_os_str()),
        waits: short_waits(),
    };
    let args: Vec<Vec<u8>> = vec![b"store.put".to_vec(), b"notes".to_vec(), b"k".to_vec()];
    let g = gate();
    let writer_stop = paused_staged_stop(Arc::clone(&g));
    let (answer_tx, answer_rx) = mpsc::channel();
    let writer = std::thread::spawn(move || {
        fn noop() {}
        let arm_fn: fn() = noop;
        let arm: &(dyn Fn() + Sync) = &arm_fn;
        let mut input = Cursor::new(b"new\n".to_vec());
        let answer = posix::call(Call {
            workspace: Ok(ws),
            name: b"posix".to_vec(),
            place: Vec::new(),
            args: &args,
            input: &mut input,
            help: false,
            move_token: Vec::new(),
            scratch_root: Vec::new(),
            stop: writer_stop,
            pid: b"4242".to_vec(),
            start_token: None,
            nonce: Nonce::fixed(17),
            local_time: fixed_time,
            arm: Some(arm),
            out: Sink::capture(),
            err: Sink::capture(),
        });
        let _ = answer_tx.send(answer);
    });

    wait_entered(&g);
    assert_eq!(
        fs::read(&notes_file).expect("the seed value is readable"),
        b"old\n"
    );
    assert!(
        lock.is_dir(),
        "the writer holds the namespace lock at Staged"
    );

    let mut note: Option<SeamNote> = None;
    let mut seam_answer = None;
    clean::clean_then_exit_with(143, |code| {
        let locked = registry::is_locked();
        release_gate(&g);
        let deadline = Instant::now() + Duration::from_millis(150);
        let mut finished = false;
        loop {
            match answer_rx.try_recv() {
                Ok(a) => {
                    finished = true;
                    seam_answer = Some(a);
                    break;
                }
                Err(mpsc::TryRecvError::Empty) => {
                    if Instant::now() >= deadline {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(2));
                }
                Err(mpsc::TryRecvError::Disconnected) => break,
            }
        }
        let old_standing = fs::read(&notes_file).ok().as_deref() == Some(&b"old\n"[..]);
        let clean = !lock.is_dir()
            && dot_temps(&root.join(".contexture/notes")).is_empty()
            && stage_names(&tmp).is_empty()
            && lock_folders(&tmp.join("locks")).is_empty()
            && lock_folders(&fallback.join("locks")).is_empty();
        note = Some(SeamNote {
            code,
            locked,
            finished,
            old_standing,
            clean,
        });
    });

    let note = note.expect("the seam ran");
    assert_eq!(note.code, 143, "the seam receives the exit code");
    assert!(
        note.locked,
        "the registry guard stays held through the seam"
    );
    assert!(
        !note.finished,
        "the writer stays blocked at its next cell-locked step while the seam runs"
    );
    assert!(
        note.old_standing,
        "the old value stands when the seam is reached"
    );
    assert!(
        note.clean,
        "the disk holds no lock folder, temp, or stage when the seam is reached"
    );

    let answer = seam_answer
        .take()
        .or_else(|| answer_rx.recv_timeout(Duration::from_secs(5)).ok())
        .expect("the writer answers after the seam returns");
    writer.join().expect("the writer thread ends");
    assert_eq!(
        answer.rc, 2,
        "the resumed writer refuses on its removed temp"
    );
    assert_eq!(
        registry::occupancy(),
        EMPTY,
        "the process lists read empty after the seam returns"
    );
    assert!(!lock.is_dir(), "the lock folder is gone after the seam");
    assert!(
        dot_temps(&root.join(".contexture/notes")).is_empty(),
        "no put temp is left after the seam"
    );
    assert!(
        stage_names(&tmp).is_empty(),
        "no stage folder is left after the seam"
    );
    assert!(
        lock_folders(&tmp.join("locks")).is_empty(),
        "no lock folder is left in the drawer tmp"
    );
    assert!(
        lock_folders(&fallback.join("locks")).is_empty(),
        "no lock folder is left in the fallback tmp"
    );
    let _ = fs::remove_dir_all(&root);
    assert!(!root.exists(), "the scratch is removed");
}
