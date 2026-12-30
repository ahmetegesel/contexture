//! Direct seam tests for the signal drain over the file driver's write steps: a writer parked
//! between two steps of a change stays blocked while the exit seam runs, the disk state the
//! seam sees is the settled state, and a returning seam gives every lock and list back.

#![cfg(test)]

use std::fs;
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use ctx_storage::posix::{self, Answer, Call, Nonce, Sink, Waits, Workspace};
use ctx_storage::registry::{self, Occupancy};
use ctx_storage::stop::{Stop, StopPoint};
use ctx_storage::sys::{os_bytes, q};

static NEXT: AtomicUsize = AtomicUsize::new(0);
static SERIAL: Mutex<()> = Mutex::new(());

const EMPTY: Occupancy = Occupancy {
    driver_locks: 0,
    batches: 0,
    turns: 0,
    holds: 0,
};
const NOTES: &str = "root: .contexture/notes\nkey: <id>\n";

fn serial() -> std::sync::MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(|e| e.into_inner())
}

fn scratch(label: &str) -> PathBuf {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "signal-cell-drain-{label}-{}-{n}",
        std::process::id()
    ));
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

fn short_waits() -> Waits {
    let mut waits = Waits::product();
    waits.lock = Duration::from_millis(500);
    waits.poll = Duration::from_millis(5);
    waits.grace = 2;
    waits.release_step = Duration::from_millis(1);
    waits.test_stop_hold = Duration::from_millis(80);
    waits
}

fn fixed_time(_format: &str) -> Vec<u8> {
    b"20260101-000000".to_vec()
}

fn direct(root: &Path, args: &[&str], input: &[u8], stop: Stop) -> Answer {
    let mut cursor = Cursor::new(input.to_vec());
    direct_with_input(root, args, &mut cursor, stop)
}

fn direct_with_input(root: &Path, args: &[&str], input: &mut dyn Read, stop: Stop) -> Answer {
    fn noop() {}
    let arm_fn: fn() = noop;
    let arm: &(dyn Fn() + Sync) = &arm_fn;
    let root_b = os_bytes(root.as_os_str());
    let ws = Workspace {
        root: root_b.clone(),
        drawer: q(&[&root_b, b"/.contexture"]),
        fallback_tmp: q(&[&root_b, b"/.contexture/tmp/contexture-drain"]),
        waits: short_waits(),
    };
    let argv: Vec<Vec<u8>> = args.iter().map(|a| a.as_bytes().to_vec()).collect();
    posix::call(Call {
        workspace: Ok(ws),
        name: b"posix".to_vec(),
        place: Vec::new(),
        args: &argv,
        input,
        help: false,
        move_token: Vec::new(),
        scratch_root: Vec::new(),
        stop,
        pid: b"4242".to_vec(),
        start_token: None,
        nonce: Nonce::fixed(1),
        local_time: fixed_time,
        arm: Some(arm),
        out: Sink::capture(),
        err: Sink::capture(),
    })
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

fn clean_disk(root: &Path) -> bool {
    let tmp = root.join(".contexture/tmp");
    !lock_path(root).exists()
        && stages(root).is_empty()
        && dot_temps(&root.join(".contexture/notes")).is_empty()
        && lock_folders(&tmp.join("locks")).is_empty()
        && lock_folders(&tmp.join("contexture-drain/locks")).is_empty()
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

#[derive(Clone, Copy, Debug)]
enum Seam {
    App,
    Shell,
}

impl Seam {
    fn label(self) -> &'static str {
        match self {
            Seam::App => "app",
            Seam::Shell => "shell",
        }
    }

    fn run(self, exit: impl FnOnce(i32)) {
        match self {
            Seam::App => registry::drain_and_exit_with(143, exit),
            Seam::Shell => registry::shell_on_signal_with(143, exit),
        }
    }
}

struct SeamNote {
    code: i32,
    locked: bool,
    finished: bool,
    answer: Option<Answer>,
    disk: bool,
}

fn run_case(
    seam: Seam,
    label: &str,
    seed: impl FnOnce(&Path),
    args: &[&str],
    input: &[u8],
    target: StopPoint,
    disk_check: impl Fn(&Path) -> bool,
) -> (Answer, SeamNote) {
    let _serial = serial();
    let root = scratch(&format!("{label}-{}", seam.label()));
    seed(&root);
    let g = gate();
    let stop = paused_stop(target, Arc::clone(&g));
    let (answer_tx, answer_rx) = mpsc::channel();
    let root_thread = root.clone();
    let args_owned: Vec<String> = args.iter().map(|s| (*s).to_string()).collect();
    let input_owned = input.to_vec();
    let writer = std::thread::spawn(move || {
        let args_ref: Vec<&str> = args_owned.iter().map(|s| s.as_str()).collect();
        let answer = direct(&root_thread, &args_ref, &input_owned, stop);
        let _ = answer_tx.send(answer);
    });
    wait_entered(&g);
    let mut note: Option<SeamNote> = None;
    seam.run(|code| {
        let locked = registry::is_locked();
        release_gate(&g);
        let deadline = Instant::now() + Duration::from_millis(150);
        let mut finished = false;
        let mut answer = None;
        loop {
            match answer_rx.try_recv() {
                Ok(a) => {
                    finished = true;
                    answer = Some(a);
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
        let disk = disk_check(&root);
        note = Some(SeamNote {
            code,
            locked,
            finished,
            answer,
            disk,
        });
    });
    let mut note = note.expect("the seam ran");
    let seam_label = seam.label();
    assert_eq!(
        note.code, 143,
        "{seam_label}: the seam receives the exit code"
    );
    assert!(
        note.locked,
        "{seam_label}: the registry guard stays held through the seam"
    );
    assert!(
        !note.finished,
        "{seam_label}: the writer did not finish within 150 ms during the seam: {:?}",
        note.answer
    );
    assert!(
        note.disk,
        "{seam_label}: the disk state at the seam is the settled state"
    );
    let answer = note
        .answer
        .take()
        .or_else(|| answer_rx.recv_timeout(Duration::from_secs(5)).ok())
        .expect("the writer answers after the seam returns");
    writer.join().expect("the writer thread ends");
    assert_eq!(
        registry::occupancy(),
        EMPTY,
        "{seam_label}: the process lists read empty after the seam returns"
    );
    assert!(
        clean_disk(&root),
        "{seam_label}: no lock, stage, or temp is left after the seam"
    );
    let _ = fs::remove_dir_all(&root);
    assert!(!root.exists(), "{seam_label}: the scratch is removed");
    (answer, note)
}

fn seed_put(root: &Path, key: &str, value: &[u8]) {
    fs::create_dir_all(root.join(".contexture/notes")).expect("the notes folder of the seed");
    fs::write(root.join(".contexture/notes").join(key), value).expect("the seed value");
}

fn read_key(root: &Path, key: &str) -> Option<Vec<u8>> {
    fs::read(root.join(".contexture/notes").join(key)).ok()
}

const BATCH_DELETE_WIRE: &[u8] = b"action=delete\nkey=k1\naction=delete\nkey=k2\n";

fn batch_delete_case(seam: Seam) {
    let (answer, _note) = run_case(
        seam,
        "batch-delete",
        |root| {
            seed_put(root, "k1", b"old1\n");
            seed_put(root, "k2", b"old2\n");
        },
        &["store.batch", "notes"],
        BATCH_DELETE_WIRE,
        StopPoint::BatchAction(1),
        |root| {
            read_key(root, "k1").as_deref() == Some(&b"old1\n"[..])
                && read_key(root, "k2").as_deref() == Some(&b"old2\n"[..])
                && stages(root).is_empty()
                && !lock_path(root).exists()
                && dot_temps(&root.join(".contexture/notes")).is_empty()
        },
    );
    assert_eq!(
        answer.rc,
        2,
        "the resumed batch writer refuses on its removed stage: {:?}",
        String::from_utf8_lossy(&answer.stderr)
    );
    assert_eq!(
        answer.stderr,
        b"store.batch: error: cannot write the batch's undo log (ERR_STORAGE_WRITE)\n"
    );
}

#[test]
fn batch_between_two_delete_acts_app() {
    batch_delete_case(Seam::App);
}

#[test]
fn batch_between_two_delete_acts_shell() {
    batch_delete_case(Seam::Shell);
}

fn put_case(seam: Seam) {
    let (answer, _note) = run_case(
        seam,
        "put-staged",
        |root| seed_put(root, "k", b"old\n"),
        &["store.put", "notes", "k"],
        b"new\n",
        StopPoint::Staged,
        |root| {
            read_key(root, "k").as_deref() == Some(&b"old\n"[..])
                && dot_temps(&root.join(".contexture/notes")).is_empty()
                && stages(root).is_empty()
                && !lock_path(root).exists()
        },
    );
    assert_eq!(
        answer.rc,
        2,
        "the resumed put refuses on its removed temp: {:?}",
        String::from_utf8_lossy(&answer.stderr)
    );
    assert_eq!(
        answer.stderr,
        b"store.put: error: the storage write of key 'k' failed (ERR_STORAGE_WRITE)\n"
    );
}

#[test]
fn single_put_between_temp_and_rename_app() {
    put_case(Seam::App);
}

#[test]
fn single_put_between_temp_and_rename_shell() {
    put_case(Seam::Shell);
}

fn delete_case(seam: Seam) {
    let (answer, _note) = run_case(
        seam,
        "delete-locked",
        |root| seed_put(root, "k", b"old\n"),
        &["store.delete", "notes", "k"],
        b"",
        StopPoint::Locked,
        |root| {
            read_key(root, "k").as_deref() == Some(&b"old\n"[..])
                && dot_temps(&root.join(".contexture/notes")).is_empty()
                && stages(root).is_empty()
                && !lock_path(root).exists()
        },
    );
    assert_eq!(
        answer.rc,
        0,
        "the resumed delete lands after the seam: {:?}",
        String::from_utf8_lossy(&answer.stderr)
    );
    assert_eq!(answer.stdout, b"{\"namespace\":\"notes\",\"key\":\"k\"}\n");
}

#[test]
fn delete_at_locked_app() {
    delete_case(Seam::App);
}

#[test]
fn delete_at_locked_shell() {
    delete_case(Seam::Shell);
}

fn cond_put_case(seam: Seam) {
    let expect = String::from_utf8(ctx_storage::sha256::hex(b"old\n")).expect("hex");
    let args = ["store.cond", "notes", "put", "k", expect.as_str()];
    let (answer, _note) = run_case(
        seam,
        "cond-put",
        |root| seed_put(root, "k", b"old\n"),
        &args,
        b"new\n",
        StopPoint::Locked,
        |root| {
            read_key(root, "k").as_deref() == Some(&b"old\n"[..])
                && dot_temps(&root.join(".contexture/notes")).is_empty()
                && stages(root).is_empty()
                && !lock_path(root).exists()
        },
    );
    assert_eq!(
        answer.rc,
        2,
        "the resumed cond put refuses on the settled cell: {:?}",
        String::from_utf8_lossy(&answer.stderr)
    );
}

#[test]
fn conditional_put_at_locked_app() {
    cond_put_case(Seam::App);
}

#[test]
fn conditional_put_at_locked_shell() {
    cond_put_case(Seam::Shell);
}

fn cond_delete_case(seam: Seam) {
    let expect = String::from_utf8(ctx_storage::sha256::hex(b"old\n")).expect("hex");
    let args = ["store.cond", "notes", "delete", "k", expect.as_str()];
    let (answer, _note) = run_case(
        seam,
        "cond-delete",
        |root| seed_put(root, "k", b"old\n"),
        &args,
        b"",
        StopPoint::Locked,
        |root| {
            read_key(root, "k").as_deref() == Some(&b"old\n"[..])
                && dot_temps(&root.join(".contexture/notes")).is_empty()
                && stages(root).is_empty()
                && !lock_path(root).exists()
        },
    );
    assert_eq!(
        answer.rc,
        0,
        "the resumed cond delete lands after the seam: {:?}",
        String::from_utf8_lossy(&answer.stderr)
    );
    assert_eq!(answer.stdout, b"{\"namespace\":\"notes\",\"key\":\"k\"}\n");
}

#[test]
fn conditional_delete_at_locked_app() {
    cond_delete_case(Seam::App);
}

#[test]
fn conditional_delete_at_locked_shell() {
    cond_delete_case(Seam::Shell);
}

struct GatedReader {
    gate: Arc<(Mutex<Gate>, Condvar)>,
    chunk: Option<Vec<u8>>,
}

impl Read for GatedReader {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        if let Some(chunk) = self.chunk.take() {
            let n = chunk.len().min(buf.len());
            buf[..n].copy_from_slice(&chunk[..n]);
            return Ok(n);
        }
        let (lock, cv) = &*self.gate;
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
        Ok(0)
    }
}

fn gated_put_case(seam: Seam) {
    let _serial = serial();
    let seam_label = seam.label();
    let root = scratch(&format!("put-input-read-{seam_label}"));
    seed_put(&root, "k", b"old\n");
    let g = gate();
    let reader = GatedReader {
        gate: Arc::clone(&g),
        chunk: Some(b"new\n".to_vec()),
    };
    let (answer_tx, answer_rx) = mpsc::channel();
    let answer_rx = Arc::new(Mutex::new(answer_rx));
    let root_thread = root.clone();
    let writer = std::thread::spawn(move || {
        let mut reader = reader;
        let answer = direct_with_input(
            &root_thread,
            &["store.put", "notes", "k"],
            &mut reader,
            Stop::None,
        );
        let _ = answer_tx.send(answer);
    });
    wait_entered(&g);
    let (note_tx, note_rx) = mpsc::channel();
    let root_drain = root.clone();
    let g_drain = Arc::clone(&g);
    let answer_rx_drain = Arc::clone(&answer_rx);
    let drain = std::thread::spawn(move || {
        seam.run(|code| {
            let locked = registry::is_locked();
            release_gate(&g_drain);
            let deadline = Instant::now() + Duration::from_millis(150);
            let mut finished = false;
            let mut answer = None;
            loop {
                let polled = {
                    let rx = answer_rx_drain.lock().unwrap_or_else(|e| e.into_inner());
                    rx.try_recv()
                };
                match polled {
                    Ok(a) => {
                        finished = true;
                        answer = Some(a);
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
            let disk = read_key(&root_drain, "k").as_deref() == Some(&b"old\n"[..])
                && dot_temps(&root_drain.join(".contexture/notes")).is_empty()
                && stages(&root_drain).is_empty()
                && !lock_path(&root_drain).exists();
            let _ = note_tx.send(SeamNote {
                code,
                locked,
                finished,
                answer,
                disk,
            });
        });
    });
    drain.join().expect("the drain thread ends");
    let mut note = note_rx.recv().expect("the seam ran");
    assert_eq!(
        note.code, 143,
        "{seam_label}: the seam receives the exit code"
    );
    assert!(
        note.locked,
        "{seam_label}: the registry guard stays held through the seam"
    );
    assert!(
        !note.finished,
        "{seam_label}: the writer parked in the input read did not finish within 150 ms during the seam: {:?}",
        note.answer
    );
    assert!(
        note.disk,
        "{seam_label}: the disk state at the seam is the settled state"
    );
    let answer = note.answer.take().or_else(|| {
        let rx = answer_rx.lock().unwrap_or_else(|e| e.into_inner());
        rx.recv_timeout(Duration::from_secs(5)).ok()
    });
    let answer = answer.expect("the writer answers after the seam returns");
    writer.join().expect("the writer thread ends");
    assert_eq!(
        answer.rc,
        2,
        "{seam_label}: the resumed put refuses on its removed temp: {:?}",
        String::from_utf8_lossy(&answer.stderr)
    );
    assert_eq!(
        answer.stderr,
        b"store.put: error: the storage write of key 'k' failed (ERR_STORAGE_WRITE)\n"
    );
    assert_eq!(
        registry::occupancy(),
        EMPTY,
        "{seam_label}: the process lists read empty after the seam returns"
    );
    assert!(
        clean_disk(&root),
        "{seam_label}: no lock, stage, or temp is left after the seam"
    );
    let _ = fs::remove_dir_all(&root);
    assert!(!root.exists(), "{seam_label}: the scratch is removed");
}

#[test]
fn put_parked_in_the_input_read_app() {
    gated_put_case(Seam::App);
}

#[test]
fn put_parked_in_the_input_read_shell() {
    gated_put_case(Seam::Shell);
}
