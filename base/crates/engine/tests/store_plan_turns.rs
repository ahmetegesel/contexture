//! The library lock's turn in memory shown on both write plans without merging: the store verbs'
//! own migrated plan through the engine's store wire, and the shared record write plan through a
//! rhythm write, each waiting behind a second same-program change holding the namespace's library
//! lock; the wait stays in memory, the disk lock is taken only when granted, the answer and stored
//! bytes match the solo run, and the lists and disk are clean after.

#![cfg(test)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Mutex};
use std::time::{Duration, Instant};

use ctx_core::contract::Answer as CoreAnswer;
use ctx_core::job::{Caller, Job, RecordJob, StoreDelete, StorePut, StoreSet};
use ctx_core::store_text::Action;
use ctx_engine::inputs::{Config, ConfigText, Inputs};
use ctx_engine::store_verbs::wire::{self, Ran};
use ctx_loop::store::Store;
use ctx_loop::turn::LibLock;
use ctx_loop::{Loop, Outcome};
use ctx_storage::front::{EnvPaths, FrontEdge, Opened};
use ctx_storage::posix::Waits;
use ctx_storage::registry::{self, Floor};
use ctx_storage::sys::{mkdir_p, os_bytes, q, remove_tree};

static NEXT: AtomicUsize = AtomicUsize::new(0);
static SERIAL: Mutex<()> = Mutex::new(());

const NOW: &[u8] = b"2026-12-26T10:00:00.000000Z";
const DATE: &[u8] = b"2026-12-26";
const DECL: &[u8] = b"module: \"store\"\nparent: \"\"\nname: \"items\"\ndescription: \"items\"\nminting: \"given\"\nfields: \"what: required line\"\n_born: \"2026-12-25T09:40:03.120544Z\"\n_changed: \"2026-12-25T09:40:03.120544Z\"\n_change: \"not_said\"\n_version: \"1\"\n";
const OLD: &[u8] = b"what: \"old\"\n_change: \"not_said\"\n_version: \"1\"\n";
const RHYTHM_TEXT: &[u8] = b"@rhythm probe\n  use when: the probe trigger\n  activation: propose\n  1. OPEN: open it\n  2. CLOSE: close it\n  ground: the rules\n";

fn serial() -> std::sync::MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(|e| e.into_inner())
}

fn fixed_time(_format: &str) -> Vec<u8> {
    b"20260101-000000".to_vec()
}

fn scratch(label: &str) -> PathBuf {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "store-plan-turns-{label}-{}-{n}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    mkdir_p(root.to_str().expect("utf8 root").as_bytes());
    root
}

fn put_file(root: &Path, rel: &str, bytes: &[u8]) {
    let at = root.join(rel);
    if let Some(parent) = at.parent() {
        fs::create_dir_all(parent).expect("the folder");
    }
    fs::write(at, bytes).expect("the file");
}

fn inputs(root: &Path, rhythm: bool) -> Inputs {
    put_file(root, ".contexture/config", b"record.format: 2\n");
    put_file(
        root,
        ".contexture/modules/store/module",
        b"# summary: store\n# data-format: 1\n",
    );
    put_file(
        root,
        ".contexture/modules/store/data",
        b"root: .contexture/store\nkey: <container>/<id>\n",
    );
    if rhythm {
        put_file(
            root,
            ".contexture/modules/rhythm/module",
            b"# summary: rhythm\n# data-format: 1\n",
        );
        put_file(
            root,
            ".contexture/modules/rhythm/data",
            b"root: .contexture/rhythms\nsuffix: .md\nkey: <name...>\n",
        );
    }
    mkdir_p(&q(&[&os_bytes(root.as_os_str()), b"/.contexture/tmp"]));
    let driver = root
        .join(".contexture/storage/drivers/posix")
        .join(format!("driver{}", std::env::consts::EXE_SUFFIX));
    if let Some(parent) = driver.parent() {
        fs::create_dir_all(parent).expect("the driver folder");
    }
    fs::write(&driver, b"").expect("the driver file");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&driver, fs::Permissions::from_mode(0o755)).expect("the driver mode");
    }
    let root_b = os_bytes(root.as_os_str());
    let drawer = q(&[&root_b, b"/.contexture"]);
    let tmp = q(&[&root_b, b"/.contexture/tmp"]);
    let opened = Opened::new(
        root_b.clone(),
        drawer.clone(),
        tmp.clone(),
        Waits::product(),
        Vec::new(),
    );
    let edge = FrontEdge {
        pwd: root_b.clone(),
        me: b"/no/ctx".to_vec(),
        help: false,
        env_driver: Vec::new(),
        scratch_root: tmp,
        stop: ctx_storage::stop::Stop::none(),
        move_token: Vec::new(),
        pid: b"4242".to_vec(),
        start_token: None,
        local_time: fixed_time,
        env_paths: EnvPaths::default(),
        nonce_seed: 1,
        driver: None,
    };
    let config_file = q(&[&drawer, b"/config"]);
    Inputs {
        root: root_b,
        drawer,
        opened,
        edge,
        ctx_bin: Vec::new(),
        now: NOW.to_vec(),
        date: DATE.to_vec(),
        epoch: b"1790467200".to_vec(),
        datetime: b"20261226-100000".to_vec(),
        seed: 1,
        who: 4242,
        storage_driver: Vec::new(),
        config: Config {
            file: config_file,
            text: ConfigText::Text(b"record.format: 2\n".to_vec()),
        },
        legacy: ConfigText::Absent,
    }
}

fn seed_store(inputs: &Inputs, record: bool) {
    let store = Store::open(&inputs.opened, &inputs.edge, b"store");
    store
        .record_put(b"_decl/items", DECL)
        .expect("the migrated declaration");
    if record {
        store
            .record_put(b"items/one", OLD)
            .expect("the standing record");
    }
}

fn store_job(kind: &str) -> Job {
    match kind {
        "put" => Job::StorePut(StorePut {
            caller: Caller::default(),
            namespace: b"store".to_vec(),
            container: b"items".to_vec(),
            id: b"new".to_vec(),
            actions: vec![Action::Set(b"what".to_vec(), b"w".to_vec())],
            now: NOW.to_vec(),
            date: DATE.to_vec(),
            seed: 1,
            who: 4242,
            counter: 0,
            migrated: Some(DECL.to_vec()),
        }),
        "set" => Job::StoreSet(StoreSet {
            caller: Caller::default(),
            namespace: b"store".to_vec(),
            container: b"items".to_vec(),
            id: b"one".to_vec(),
            actions: vec![Action::Set(b"what".to_vec(), b"new".to_vec())],
            now: NOW.to_vec(),
            date: DATE.to_vec(),
            migrated: Some(DECL.to_vec()),
        }),
        "delete" => Job::StoreDelete(StoreDelete {
            caller: Caller::default(),
            namespace: b"store".to_vec(),
            container: b"items".to_vec(),
            id: b"one".to_vec(),
            reason: b"test reason".to_vec(),
            now: NOW.to_vec(),
            migrated: Some(DECL.to_vec()),
        }),
        other => panic!("unknown store job {other}"),
    }
}

fn describe_ranch(ran: Ran) -> String {
    match ran {
        Ran::Answered { answer, notice } => {
            format!("answered {:?} notice {:?}", answer, notice)
        }
        Ran::Refused(r) => format!("refused {:?}", r),
        Ran::Failed { rc, err } => {
            format!("failed rc={rc} err={}", String::from_utf8_lossy(&err))
        }
    }
}

fn tree(root: &Path, rel: &str) -> Vec<(String, Vec<u8>)> {
    fn walk(base: &Path, dir: &Path, out: &mut Vec<(String, Vec<u8>)>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        let mut names: Vec<_> = entries
            .filter_map(|e| e.ok())
            .map(|e| e.file_name())
            .collect();
        names.sort();
        for name in names {
            let at = dir.join(&name);
            if at.is_dir() {
                walk(base, &at, out);
            } else if let Ok(bytes) = fs::read(&at) {
                let key = at
                    .strip_prefix(base)
                    .unwrap_or(&at)
                    .to_string_lossy()
                    .into_owned();
                out.push((key, bytes));
            }
        }
    }
    let base = root.join(rel);
    let mut out = Vec::new();
    walk(&base, &base, &mut out);
    out
}

fn lock_leftovers(root: &Path) -> Vec<String> {
    fn walk(dir: &Path, out: &mut Vec<String>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.filter_map(|e| e.ok()) {
            let name = entry.file_name().to_string_lossy().into_owned();
            let at = entry.path();
            if name.ends_with(".lock") || name.starts_with("store-batch.") {
                out.push(name);
            }
            if at.is_dir() {
                walk(&at, out);
            }
        }
    }
    let mut out = Vec::new();
    walk(&root.join(".contexture/tmp"), &mut out);
    out.sort();
    out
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

fn lib_lock(root: &Path, ns: &[u8]) -> Vec<u8> {
    q(&[
        &os_bytes(root.as_os_str()),
        b"/.contexture/tmp/locks/lib/",
        ns,
        b".lock",
    ])
}

fn contended_store_job(kind: &str) -> (String, Vec<(String, Vec<u8>)>) {
    let base_root = scratch(&format!("base-{kind}"));
    let base_inputs = inputs(&base_root, false);
    seed_store(&base_inputs, kind != "put");
    let base_outcome = describe_ranch(wire::job(&base_inputs, &store_job(kind)));
    let base_tree = tree(&base_root, ".contexture/store");

    let root = scratch(&format!("held-{kind}"));
    let job_inputs = inputs(&root, false);
    seed_store(&job_inputs, kind != "put");
    let lock = lib_lock(&root, b"store");
    let holder = LibLock::take_waiting(
        &os_bytes(root.as_os_str()),
        b"store",
        700,
        Duration::from_secs(2),
    )
    .expect("the same-program holder");
    assert_eq!(
        fs::read(root.join(".contexture/tmp/locks/lib/store.lock/pid")).expect("the holder pid"),
        b"700\n"
    );
    let (tx, rx) = mpsc::channel();
    let job = store_job(kind);
    let worker = std::thread::spawn(move || {
        let ran = wire::job(&job_inputs, &job);
        let _ = tx.send(describe_ranch(ran));
    });
    assert!(
        wait_until(
            || registry::waiters(Floor::Turn, &lock) == 1,
            Duration::from_secs(2)
        ),
        "{kind}: the store job waits in memory on the library lock"
    );
    assert_eq!(registry::occupancy().turns, 1);
    assert_eq!(registry::occupancy().holds, 0);
    assert_eq!(
        fs::read(root.join(".contexture/tmp/locks/lib/store.lock/pid")).expect("the holder pid"),
        b"700\n",
        "{kind}: the waiting store job touched no disk lock before the grant"
    );
    assert!(
        rx.try_recv().is_err(),
        "{kind}: the job has not entered yet"
    );
    let released = Instant::now();
    drop(holder);
    assert!(
        wait_until(
            || registry::waiters(Floor::Turn, &lock) == 0,
            Duration::from_secs(2)
        ),
        "{kind}: the waiter was granted the turn"
    );
    let elapsed = released.elapsed();
    assert!(
        elapsed < Duration::from_millis(100),
        "{kind}: the store job woke promptly after the release: {elapsed:?}"
    );
    let outcome = rx
        .recv_timeout(Duration::from_secs(5))
        .expect("the store job result");
    worker.join().expect("the store job thread");
    assert_eq!(outcome, base_outcome, "{kind}: the same answer bytes");
    assert!(
        outcome.starts_with("answered"),
        "{kind}: the plan landed: {outcome}"
    );
    let held_tree = tree(&root, ".contexture/store");
    assert_eq!(held_tree, base_tree, "{kind}: the same stored bytes");
    assert_eq!(registry::occupancy().turns, 0);
    assert_eq!(registry::occupancy().holds, 0);
    assert_eq!(lock_leftovers(&root), Vec::<String>::new());
    let _ = remove_tree(&os_bytes(base_root.as_os_str()));
    let _ = remove_tree(&os_bytes(root.as_os_str()));
    (outcome, held_tree)
}

#[test]
fn store_verbs_own_plan_takes_the_library_turn_in_memory_for_put_set_and_delete() {
    let _serial = serial();
    for kind in ["put", "set", "delete"] {
        let (outcome, _) = contended_store_job(kind);
        match kind {
            "put" => assert!(outcome.contains("StoreWrote"), "{outcome}"),
            "set" => assert!(outcome.contains("StoreWrote"), "{outcome}"),
            _ => assert!(outcome.contains("StoreDeleted"), "{outcome}"),
        }
    }
}

fn describe_outcome(outcome: Outcome) -> String {
    match outcome {
        Outcome::Answered { answer, .. } => match answer {
            CoreAnswer::RecordVerb { out, err, .. } => format!(
                "record-verb out={} err={}",
                String::from_utf8_lossy(&out),
                String::from_utf8_lossy(&err)
            ),
            other => format!("answered-other {other:?}"),
        },
        Outcome::Refused(r) => format!("refused {:?}", r),
        Outcome::LandingRefused { refusal, .. } => format!("landing-refused {:?}", refusal),
        Outcome::TurnFailed(f) => format!(
            "turn-failed rc={} err={}",
            f.rc,
            String::from_utf8_lossy(&f.stderr)
        ),
        Outcome::Unsupported(u) => format!("unsupported {u:?}"),
        Outcome::Unanswered(l) => format!("unanswered {l:?}"),
    }
}

fn rhythm_job() -> Job {
    Job::RecordRhythmWrite(RecordJob {
        caller: Caller::default(),
        operands: vec![b"probe".to_vec()],
        flags: Vec::new(),
        stdin: RHYTHM_TEXT.to_vec(),
        now: NOW.to_vec(),
        today: DATE.to_vec(),
        lane: None,
        json: false,
    })
}

fn run_rhythm(inputs: &Inputs) -> String {
    let store = Store::open(
        &inputs.opened,
        &inputs.edge,
        ctx_core::rhythm_records::RHYTHM_NS,
    );
    let job = rhythm_job();
    let outcome = Loop::new(
        store,
        inputs.who,
        inputs.ctx_bin.clone(),
        ctx_storage::LOCK_WAIT,
    )
    .run(&job);
    describe_outcome(outcome)
}

#[test]
fn the_shared_plan_takes_the_rhythm_library_turn_in_memory_with_the_same_bytes() {
    let _serial = serial();
    let base_root = scratch("rhythm-base");
    let base_inputs = inputs(&base_root, true);
    let base_outcome = run_rhythm(&base_inputs);
    assert!(
        base_outcome.starts_with("record-verb "),
        "the baseline rhythm write landed: {base_outcome}"
    );
    let base_tree = tree(&base_root, ".contexture/rhythms");
    assert!(!base_tree.is_empty(), "the rhythm record landed");

    let root = scratch("rhythm-held");
    let job_inputs = inputs(&root, true);
    let lock = lib_lock(&root, b"rhythm");
    let holder = LibLock::take_waiting(
        &os_bytes(root.as_os_str()),
        b"rhythm",
        700,
        Duration::from_secs(2),
    )
    .expect("the same-program holder");
    assert_eq!(
        fs::read(root.join(".contexture/tmp/locks/lib/rhythm.lock/pid")).expect("the holder pid"),
        b"700\n"
    );
    let (tx, rx) = mpsc::channel();
    let worker = std::thread::spawn(move || {
        let _ = tx.send(run_rhythm(&job_inputs));
    });
    assert!(
        wait_until(
            || registry::waiters(Floor::Turn, &lock) == 1,
            Duration::from_secs(2)
        ),
        "the rhythm write waits in memory on the library lock"
    );
    assert_eq!(registry::occupancy().turns, 1);
    assert_eq!(registry::occupancy().holds, 0);
    assert_eq!(
        fs::read(root.join(".contexture/tmp/locks/lib/rhythm.lock/pid")).expect("the holder pid"),
        b"700\n",
        "the waiting rhythm write touched no disk lock before the grant"
    );
    assert!(rx.try_recv().is_err(), "the write has not entered yet");
    let released = Instant::now();
    drop(holder);
    assert!(
        wait_until(
            || registry::waiters(Floor::Turn, &lock) == 0,
            Duration::from_secs(2)
        ),
        "the waiter was granted the turn"
    );
    let elapsed = released.elapsed();
    assert!(
        elapsed < Duration::from_millis(100),
        "the rhythm write woke promptly after the release: {elapsed:?}"
    );
    let outcome = rx
        .recv_timeout(Duration::from_secs(5))
        .expect("the rhythm write result");
    worker.join().expect("the rhythm write thread");
    assert_eq!(outcome, base_outcome, "the same answer bytes");
    let held_tree = tree(&root, ".contexture/rhythms");
    assert_eq!(held_tree, base_tree, "the same stored bytes");
    assert_eq!(registry::occupancy().turns, 0);
    assert_eq!(registry::occupancy().holds, 0);
    assert_eq!(lock_leftovers(&root), Vec::<String>::new());
    let _ = remove_tree(&os_bytes(base_root.as_os_str()));
    let _ = remove_tree(&os_bytes(root.as_os_str()));
}
