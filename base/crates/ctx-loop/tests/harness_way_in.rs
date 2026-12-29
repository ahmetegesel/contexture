//! The harness's way in through public surfaces alone: an external consumer test that touches
//! only ctx-core, ctx-storage, and ctx-loop public items. It opens storage and calls the front
//! door, lands loop jobs with harness callers whose traces name them, takes the unit turn, the
//! library lock, and the configuration turn on disk with a configuration write under it, and
//! drives a two-thread stop pause/resume and panic abort, asserting the process lists empty and
//! the disk clean after every case.

#![cfg(test)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use ctx_core::contract::FileAnswer;
use ctx_core::job::{Caller, DataJob, DataOp, Job, RecordFlag, RecordJob, StoreSet};
use ctx_core::store_text::Action;
use ctx_core::unit_records::declarations::unit_declarations;
use ctx_loop::file;
use ctx_loop::run::{Loop, Outcome};
use ctx_loop::store::Store;
use ctx_loop::turn::{FileTurn, LibLock, Turn};
use ctx_storage::front::{
    self, Admission, EnvPaths, FrontCall, FrontEdge, FrontWorkspace, Opened, OpenedCall,
};
use ctx_storage::posix::{Answer, Nonce, Sink, Waits};
use ctx_storage::registry::{self, Floor, Occupancy};
use ctx_storage::stop::{Stop, StopPoint};
use ctx_storage::sys::{is_dir, mkdir_p, os_bytes, q};

const EMPTY: Occupancy = Occupancy {
    driver_locks: 0,
    batches: 0,
    turns: 0,
    holds: 0,
};

const NOW: &[u8] = b"2026-12-25T10:00:00.000001Z";
const TODAY: &[u8] = b"2026-12-25";
const DOOR_NOW: &[u8] = b"2026-12-26T10:00:00.000000Z";
const DOOR_DATE: &[u8] = b"2026-12-26";

const UNIT_DATA: &str =
    "root: .contexture/units\nfallback_root: .contexture/sessions\nsuffix: .md\nkey: <unit...>\n";
const STORE_DATA: &str = "root: .contexture/store\nkey: <container>/<id>\n";
const NOTES_DATA: &str = "# the notes module's own drawer\nroot: .contexture/notes\nkey: <id>\nfield: what: required block\nfield: note: optional line\n";

const STORE_DECL: &[u8] = b"module: \"store\"\nparent: \"\"\nname: \"items\"\ndescription: \"items\"\nminting: \"given\"\nfields: \"what: required line\"\n_born: \"2026-12-25T09:40:03.120544Z\"\n_changed: \"2026-12-25T09:40:03.120544Z\"\n_change: \"not_said\"\n_version: \"1\"\n";
const STORE_OLD: &[u8] = b"what: \"old\"\n_change: \"not_said\"\n_version: \"1\"\n";
const NOTE_DECL: &str = "module: \"notes\"\nparent: \"\"\nname: \"note\"\ndescription: \"a note in notes\"\nminting: \"given\"\nfields: \"what: required block\"\nfields: \"note: optional line\"\n_born: \"2026-12-25T09:00:00.000000Z\"\n_changed: \"2026-12-25T09:00:00.000000Z\"\n_change: \"not_said\"\n_version: \"1\"\n";

fn fixed_time(_format: &str) -> Vec<u8> {
    b"20260101-000000".to_vec()
}

fn scratch(label: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("harness-way-in-{label}"));
    let _ = fs::remove_dir_all(&root);
    let c = root.join(".contexture");
    fs::create_dir_all(c.join("tmp")).expect("the scratch folder");
    fs::create_dir_all(c.join("storage/drivers/posix")).expect("the driver folder");
    fs::write(c.join("config"), "record.format: 2\n").expect("the drawer config");
    let driver = c.join("storage/drivers/posix/driver");
    fs::write(&driver, b"").expect("the core driver file");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&driver, fs::Permissions::from_mode(0o755)).expect("the driver mode");
    }
    root
}

fn declare_module(root: &Path, ns: &str, data: &str) {
    let dir = root.join(".contexture/modules").join(ns);
    fs::create_dir_all(&dir).expect("the module folder");
    fs::write(
        dir.join("module"),
        format!("# summary: {ns}\n# data-format: 1\n"),
    )
    .expect("the module manifest");
    fs::write(dir.join("data"), data).expect("the data file");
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

fn opened_for(root: &Path, waits: Waits) -> Opened {
    let r = os_bytes(root.as_os_str());
    let drawer = q(&[&r, b"/.contexture"]);
    let fallback = q(&[&r, b"/.contexture/tmp/contexture-fallback"]);
    Opened::new(r, drawer, fallback, waits, Vec::new())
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
        pid: std::process::id().to_string().into_bytes(),
        start_token: None,
        local_time: fixed_time,
        env_paths: EnvPaths::default(),
        nonce_seed: 4242,
    }
}

fn record_job(unit: &str, flags: &[(&str, Option<&str>)], caller: Caller) -> RecordJob {
    RecordJob {
        caller,
        operands: vec![unit.as_bytes().to_vec()],
        flags: flags
            .iter()
            .map(|(name, value)| RecordFlag {
                name: name.as_bytes().to_vec(),
                value: value.map(|v| v.as_bytes().to_vec()),
            })
            .collect(),
        stdin: Vec::new(),
        now: NOW.to_vec(),
        today: TODAY.to_vec(),
        lane: None,
        json: false,
    }
}

fn begin_job(unit: &str) -> Job {
    Job::RecordUnitBegin(record_job(
        unit,
        &[("objective", Some("the first objective"))],
        Caller::default(),
    ))
}

fn update_job(unit: &str, value: &str, why: &str, caller: Caller) -> Job {
    Job::RecordUnitUpdate(record_job(
        unit,
        &[
            ("part", Some("objective")),
            ("set", Some(value)),
            ("changed", Some(why)),
        ],
        caller,
    ))
}

fn store_set_job(caller: Caller, id: &str, what: &str) -> Job {
    Job::StoreSet(StoreSet {
        caller,
        namespace: b"store".to_vec(),
        container: b"items".to_vec(),
        id: id.as_bytes().to_vec(),
        actions: vec![Action::Set(b"what".to_vec(), what.as_bytes().to_vec())],
        now: NOW.to_vec(),
        date: TODAY.to_vec(),
        migrated: Some(STORE_DECL.to_vec()),
    })
}

fn record_write_job(caller: Caller, wire: &str) -> Job {
    Job::RecordWrite(DataJob {
        caller,
        namespace: b"notes".to_vec(),
        op: DataOp::RecordWrite {
            wire: wire.as_bytes().to_vec(),
            now: DOOR_NOW.to_vec(),
            date: DOOR_DATE.to_vec(),
        },
    })
}

fn answered(outcome: &Outcome) -> bool {
    matches!(outcome, Outcome::Answered { .. })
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

fn front_call_direct(root: &Path, args: &[&str], input: &[u8], nonce: u64) -> Answer {
    let r = os_bytes(root.as_os_str());
    let workspace = FrontWorkspace {
        root: r.clone(),
        drawer: q(&[&r, b"/.contexture"]),
        fallback_tmp: q(&[&r, b"/.contexture/tmp/contexture-fallback"]),
        waits: short_waits(5000),
        place: Vec::new(),
    };
    let argv: Vec<Vec<u8>> = args.iter().map(|a| a.as_bytes().to_vec()).collect();
    let mut slice: &[u8] = input;
    front::call(FrontCall {
        workspace: Ok(workspace),
        pwd: r.clone(),
        me: b"/no/ctx".to_vec(),
        admission: Admission::Module,
        args: &argv,
        input: &mut slice,
        help: false,
        move_token: Vec::new(),
        env_driver: Vec::new(),
        scratch_root: q(&[&r, b"/.contexture/tmp"]),
        stop: Stop::none(),
        pid: std::process::id().to_string().into_bytes(),
        start_token: None,
        nonce: Nonce::fixed(nonce),
        local_time: fixed_time,
        env_paths: EnvPaths::default(),
        arm: None,
        driver: None,
        out: Sink::capture(),
        err: Sink::capture(),
    })
}

fn unit_root(label: &str, waits: Waits) -> (PathBuf, Opened, FrontEdge) {
    let root = scratch(label);
    let r = os_bytes(root.as_os_str());
    mkdir_p(&q(&[&r, b"/.contexture/units"]));
    declare_module(&root, "unit", UNIT_DATA);
    let opened = opened_for(&root, waits);
    let edge = edge_for(&root, Stop::none());
    let store = Store::open(&opened, &edge, b"unit");
    for declaration in unit_declarations(NOW) {
        let key = declaration.key().expect("the declaration key");
        store
            .record_put(&key, &declaration.emit())
            .expect("the declaration seed lands");
    }
    (root, opened, edge)
}

fn begin_unit(opened: &Opened, edge: &FrontEdge, unit: &str) {
    let store = Store::open(opened, edge, b"unit");
    let outcome = Loop::new(store, 500, Vec::new(), Duration::from_secs(2)).run(&begin_job(unit));
    assert!(answered(&outcome), "the unit begins: {outcome:?}");
}

fn store_root(label: &str, waits: Waits) -> (PathBuf, Opened, FrontEdge) {
    let root = scratch(label);
    let r = os_bytes(root.as_os_str());
    mkdir_p(&q(&[&r, b"/.contexture/store"]));
    declare_module(&root, "store", STORE_DATA);
    let opened = opened_for(&root, waits);
    let edge = edge_for(&root, Stop::none());
    let store = Store::open(&opened, &edge, b"store");
    store
        .record_put(b"_decl/items", STORE_DECL)
        .expect("the store declaration seed");
    store
        .record_put(b"items/one", STORE_OLD)
        .expect("the standing record seed");
    store
        .record_put(b"items/del", STORE_OLD)
        .expect("the removable record seed");
    (root, opened, edge)
}

fn notes_root(label: &str, waits: Waits) -> (PathBuf, Opened, FrontEdge) {
    let root = scratch(label);
    let r = os_bytes(root.as_os_str());
    mkdir_p(&q(&[&r, b"/.contexture/notes"]));
    declare_module(&root, "notes", NOTES_DATA);
    let opened = opened_for(&root, waits);
    let edge = edge_for(&root, Stop::none());
    let store = Store::open(&opened, &edge, b"notes");
    store
        .record_put(b"_decl/note", NOTE_DECL.as_bytes())
        .expect("the note declaration seed");
    (root, opened, edge)
}

fn line_value(text: &str, name: &str) -> Option<String> {
    let prefix = format!("{name}: \"");
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix(&prefix) {
            if let Some(value) = rest.strip_suffix('"') {
                return Some(value.to_string());
            }
        }
    }
    None
}

fn whole_bytes(trace: &[u8]) -> Vec<u8> {
    let text = String::from_utf8_lossy(trace);
    let marker = "whole ::\n";
    let at = text.find(marker).expect("a trace carries a whole block");
    let rest = &text[at + marker.len()..];
    let mut lines: Vec<&str> = rest.split('\n').collect();
    if lines.last() == Some(&"") {
        lines.pop();
    }
    let mut out = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let body = line
            .strip_prefix("  ")
            .unwrap_or_else(|| panic!("a whole line keeps its two-space indent: {line:?}"));
        if i > 0 {
            out.push(b'\n');
        }
        out.extend_from_slice(body.as_bytes());
    }
    out.push(b'\n');
    out
}

fn record_version(bytes: &[u8]) -> Option<u64> {
    let text = String::from_utf8_lossy(bytes);
    let line = text.lines().find(|l| l.starts_with("_version: "))?;
    let value = line.strip_prefix("_version: \"")?.strip_suffix('"')?;
    value.parse().ok()
}

fn trace_at(ns_root: &Path, record: &str, version: &str) -> Vec<u8> {
    fs::read(ns_root.join("_trace").join(record).join(version)).expect("the trace file")
}

fn assert_caller_trace(trace: &[u8], expected: &str, old: &[u8]) {
    let text = String::from_utf8_lossy(trace).into_owned();
    assert_eq!(
        line_value(&text, "caller").as_deref(),
        Some(expected),
        "the trace carries the handed caller line"
    );
    assert!(
        text.contains(&format!("caller: \"{expected}\"\n")),
        "the trace names the caller exactly"
    );
    let caller_pos = text.find("caller: \"").expect("the caller line position");
    let fingerprint_pos = text
        .find("fingerprint: \"")
        .expect("the fingerprint line position");
    assert!(
        caller_pos < fingerprint_pos,
        "the caller line stands before the fingerprint"
    );
    if let Some(part_pos) = text.find("part: \"") {
        assert!(
            part_pos < caller_pos,
            "the caller line stands after the part line"
        );
    }
    assert_eq!(
        line_value(&text, "fingerprint").expect("the trace carries a fingerprint"),
        String::from_utf8_lossy(&ctx_storage::sha256::hex(old)).into_owned(),
        "the trace fingerprint is the sha256 hex of the whole old bytes"
    );
    assert_eq!(
        whole_bytes(trace),
        old,
        "the trace whole block holds the exact old bytes"
    );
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

fn scan_dot_temps(base: &Path, at: &Path, out: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(at) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        if path.is_dir() {
            scan_dot_temps(base, &path, out);
        } else if name.starts_with('.') {
            let rel = path
                .strip_prefix(base)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            out.push(rel);
        }
    }
}

fn locks_clean(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        if path.is_dir() {
            assert!(
                !name.ends_with(".lock"),
                "a lock folder is left: {}",
                path.display()
            );
            locks_clean(&path);
        } else {
            assert!(
                name.ends_with(".take"),
                "unexpected file under locks: {}",
                path.display()
            );
        }
    }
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

fn disk_clean(root: &Path) {
    assert_eq!(
        registry::occupancy(),
        EMPTY,
        "the process lists read empty after the case"
    );
    let c = root.join(".contexture");
    locks_clean(&c.join("tmp/locks"));
    assert!(
        stage_names(&c.join("tmp")).is_empty(),
        "no stage folder is left: {:?}",
        stage_names(&c.join("tmp"))
    );
    for ns in ["units", "store", "notes"] {
        let mut temps = Vec::new();
        scan_dot_temps(&c.join(ns), &c.join(ns), &mut temps);
        assert!(temps.is_empty(), "no put temp is left in {ns}: {temps:?}");
    }
    if let Ok(entries) = fs::read_dir(&c) {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            assert!(
                !name.starts_with("config.tmp."),
                "a configuration stage is left: {name}"
            );
        }
    }
}

#[test]
fn harness_way_in_opens_calls_lands_takes_turns_and_stops() {
    let (root, opened, edge) = store_root("front", short_waits(5000));
    let put = opened_call(
        &opened,
        &edge,
        &["store.put", "store", "manual/one"],
        b"what: \"front\"\n",
        11,
    );
    assert_eq!(put.rc, 0, "{:?}", String::from_utf8_lossy(&put.stderr));
    assert!(put.stderr.is_empty());
    let got = opened_call(
        &opened,
        &edge,
        &["store.get", "store", "manual/one"],
        b"",
        12,
    );
    assert_eq!(got.rc, 0);
    assert_eq!(got.stdout, b"what: \"front\"\n");
    let one = front_call_direct(&root, &["store.get", "store", "items/one"], b"", 13);
    assert_eq!(one.rc, 0, "{:?}", String::from_utf8_lossy(&one.stderr));
    assert_eq!(one.stdout, STORE_OLD);
    assert_eq!(
        fs::read(root.join(".contexture/store/manual/one")).expect("the stored record"),
        b"what: \"front\"\n"
    );
    disk_clean(&root);
    let _ = fs::remove_dir_all(&root);

    let (root, opened, edge) = store_root("loop-store", short_waits(5000));
    let store = Store::open(&opened, &edge, b"store");
    let outcome = Loop::new(store, 700, Vec::new(), Duration::from_secs(2)).run(&store_set_job(
        Caller::harness(b"ses_store".to_vec()),
        "one",
        "changed by harness",
    ));
    assert!(answered(&outcome), "the store set lands: {outcome:?}");
    let changed = fs::read(root.join(".contexture/store/items/one")).expect("items/one");
    assert_eq!(record_version(&changed), Some(2));
    assert!(String::from_utf8_lossy(&changed).contains("what: \"changed by harness\"\n"));
    let trace = trace_at(&root.join(".contexture/store"), "items/one", "1");
    assert_caller_trace(&trace, "harness:ses_store", STORE_OLD);
    disk_clean(&root);
    let _ = fs::remove_dir_all(&root);

    let (root, opened, edge) = notes_root("loop-notes", short_waits(5000));
    let notes_dir = root.join(".contexture/notes");
    let create =
        "item=record\ncontainer=note\naddress=d1\nif-version=absent\nwhat ::\n  the first value\n";
    let store = Store::open(&opened, &edge, b"notes");
    let outcome = Loop::record_door(store, 710, Vec::new(), Duration::from_secs(2)).run(
        &record_write_job(Caller::harness(b"ses_door".to_vec()), create),
    );
    assert!(answered(&outcome), "the door create lands: {outcome:?}");
    let v1 = fs::read(notes_dir.join("d1")).expect("d1");
    assert_eq!(record_version(&v1), Some(1));
    assert!(
        !notes_dir.join("_trace/d1").exists(),
        "a birth leaves no trace"
    );
    let change = "item=record\ncontainer=note\naddress=d1\nif-version=1\nwhy=the own door change\nwhat ::\n  the second value\n";
    let store = Store::open(&opened, &edge, b"notes");
    let outcome = Loop::door(store, 711, Duration::from_secs(2)).run(&record_write_job(
        Caller::harness(b"ses_door_own".to_vec()),
        change,
    ));
    assert!(answered(&outcome), "the own door change lands: {outcome:?}");
    let v2 = fs::read(notes_dir.join("d1")).expect("d1");
    assert_eq!(record_version(&v2), Some(2));
    let trace = trace_at(&notes_dir, "d1", "1");
    assert_caller_trace(&trace, "harness:ses_door_own", &v1);
    disk_clean(&root);
    let _ = fs::remove_dir_all(&root);

    let root = scratch("turns");
    let r = os_bytes(root.as_os_str());
    let turn =
        Turn::take_waiting(&r, b"cu", 701, Duration::from_millis(500)).expect("the unit turn");
    let unit_lock = root.join(".contexture/tmp/locks/unit/cu.lock");
    assert!(unit_lock.is_dir(), "the unit turn lock folder stands");
    assert_eq!(
        fs::read(unit_lock.join("pid")).expect("the unit lock pid"),
        b"701\n"
    );
    assert_eq!(registry::occupancy().turns, 1);
    drop(turn);
    assert!(!unit_lock.exists(), "the unit turn lock folder is gone");
    assert_eq!(registry::occupancy(), EMPTY);

    let lib = LibLock::take_waiting(&r, b"store", 702, Duration::from_millis(500))
        .expect("the library lock");
    let lib_lock = root.join(".contexture/tmp/locks/lib/store.lock");
    assert!(lib_lock.is_dir(), "the library lock folder stands");
    assert_eq!(
        fs::read(lib_lock.join("pid")).expect("the library lock pid"),
        b"702\n"
    );
    assert_eq!(registry::occupancy().turns, 1);
    drop(lib);
    assert!(!lib_lock.exists(), "the library lock folder is gone");
    assert_eq!(registry::occupancy(), EMPTY);

    let opened = opened_for(&root, short_waits(5000));
    let edge = edge_for(&root, Stop::none());
    let store = Store::open(&opened, &edge, b"store");
    let store_lock = store
        .lock(703, Duration::from_millis(500))
        .expect("the store lock");
    assert!(lib_lock.is_dir(), "the store lock folder stands");
    assert_eq!(
        fs::read(lib_lock.join("pid")).expect("the store lock pid"),
        b"703\n"
    );
    drop(store_lock);
    assert!(!lib_lock.exists(), "the store lock folder is gone");
    assert_eq!(registry::occupancy(), EMPTY);

    let config_lock = root.join(".contexture/tmp/locks/config.lock");
    let config_text = b"record.format: 2\nalpha.x: one\n";
    let file_turn = FileTurn::take(&r, b".contexture/config", 704, Duration::from_millis(500))
        .expect("the configuration turn");
    assert!(is_dir(&os_bytes(config_lock.as_os_str())));
    assert_eq!(
        fs::read(config_lock.join("pid")).expect("the config lock pid"),
        b"704\n"
    );
    file::write(&r, b".contexture/config", config_text, 704).expect("the configuration write");
    assert_eq!(
        fs::read(root.join(".contexture/config")).expect("the configuration"),
        config_text
    );
    assert_eq!(
        file::read(&r, b".contexture/config"),
        FileAnswer::Text(config_text.to_vec())
    );
    assert!(
        !root.join(".contexture/config.tmp.704").exists(),
        "the configuration stage is gone after the write"
    );
    assert!(
        config_lock.is_dir(),
        "the configuration lock stands until the turn drops"
    );
    drop(file_turn);
    assert!(!config_lock.exists(), "the configuration lock is gone");
    disk_clean(&root);
    let _ = fs::remove_dir_all(&root);

    let (root, opened, edge) = unit_root("stop-pause", short_waits(5000));
    begin_unit(&opened, &edge, "cu");
    let units = root.join(".contexture/units");
    let initial = fs::read(units.join("cu.md")).expect("the unit record");
    let g = gate();
    let holder_stop = paused_stop(StopPoint::Locked, Arc::clone(&g));
    let holder_opened = opened.clone();
    let holder_edge = edge.clone();
    let holder = std::thread::spawn(move || {
        let store = Store::open(&holder_opened, &holder_edge, b"unit").with_stop(holder_stop);
        let job = update_job(
            "cu",
            "holder objective",
            "holder change",
            Caller::harness(b"ses_holder".to_vec()),
        );
        Loop::new(store, 701, Vec::new(), Duration::from_secs(2)).run(&job)
    });
    wait_entered(&g);
    let unit_lock = root.join(".contexture/tmp/locks/unit/cu.lock");
    assert!(
        unit_lock.is_dir(),
        "the unit turn lock folder stands while the holder is paused"
    );
    assert_eq!(
        fs::read(unit_lock.join("pid")).expect("the unit lock pid"),
        b"701\n"
    );
    let occ = registry::occupancy();
    assert_eq!(occ.turns, 1, "the holder holds the unit turn");
    assert_eq!(occ.driver_locks, 1, "the holder holds the driver lease");
    let unit_lock_bytes = os_bytes(unit_lock.as_os_str());
    let (tx, rx) = mpsc::channel();
    let waiter_opened = opened.clone();
    let waiter_edge = edge.clone();
    let waiter = std::thread::spawn(move || {
        let store = Store::open(&waiter_opened, &waiter_edge, b"unit");
        let job = update_job(
            "cu",
            "waiter objective",
            "waiter change",
            Caller::harness(b"ses_waiter".to_vec()),
        );
        let outcome = Loop::new(store, 702, Vec::new(), Duration::from_secs(2)).run(&job);
        let _ = tx.send(outcome);
    });
    assert!(
        wait_until(
            || registry::waiters(Floor::Turn, &unit_lock_bytes) == 1,
            Duration::from_secs(3)
        ),
        "the second thread waits on the unit turn"
    );
    assert!(
        rx.try_recv().is_err(),
        "the second change has not entered while the first is paused"
    );
    assert!(
        unit_lock.is_dir(),
        "the unit turn lock folder still names the holder"
    );
    release_gate(&g);
    let holder_outcome = holder.join().expect("holder thread");
    assert!(
        answered(&holder_outcome),
        "the holder change lands: {holder_outcome:?}"
    );
    let waiter_outcome = rx
        .recv_timeout(Duration::from_secs(5))
        .expect("the waiter outcome");
    waiter.join().expect("waiter thread");
    assert!(
        answered(&waiter_outcome),
        "the waiter change lands: {waiter_outcome:?}"
    );
    let final_bytes = fs::read(units.join("cu.md")).expect("the unit record");
    assert_eq!(record_version(&final_bytes), Some(3));
    let trace1 = trace_at(&units, "cu", "1.md");
    assert_caller_trace(&trace1, "harness:ses_holder", &initial);
    let trace2 = trace_at(&units, "cu", "2.md");
    let trace2_text = String::from_utf8_lossy(&trace2).into_owned();
    assert_eq!(
        line_value(&trace2_text, "caller").as_deref(),
        Some("harness:ses_waiter")
    );
    assert!(
        String::from_utf8_lossy(&whole_bytes(&trace2))
            .contains("objective: \"holder objective\"\n"),
        "the second trace holds the holder's whole bytes"
    );
    disk_clean(&root);
    let _ = fs::remove_dir_all(&root);

    let (root, opened, edge) = unit_root("stop-abort", short_waits(5000));
    begin_unit(&opened, &edge, "cu");
    let units = root.join(".contexture/units");
    let before = fs::read(units.join("cu.md")).expect("the unit record");
    let abort_opened = opened.clone();
    let abort_edge = edge.clone();
    let aborted = std::thread::spawn(move || {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let stop = Stop::callback(|point| {
                if point == StopPoint::Staged {
                    panic!("abort at Staged");
                }
            });
            let store = Store::open(&abort_opened, &abort_edge, b"unit").with_stop(stop);
            let job = update_job(
                "cu",
                "aborted objective",
                "aborted change",
                Caller::harness(b"ses_abort".to_vec()),
            );
            Loop::new(store, 701, Vec::new(), Duration::from_secs(2)).run(&job)
        }));
        result.is_err()
    });
    assert!(
        aborted.join().expect("the abort thread"),
        "the callback panics at Staged"
    );
    assert_eq!(
        fs::read(units.join("cu.md")).expect("the unit record"),
        before,
        "the unit record stands unchanged after the abort"
    );
    assert!(
        !units.join("_trace/cu").exists(),
        "the aborted change leaves no trace"
    );
    disk_clean(&root);
    let store = Store::open(&opened, &edge, b"unit");
    let outcome = Loop::new(store, 702, Vec::new(), Duration::from_secs(2)).run(&update_job(
        "cu",
        "after abort",
        "after the abort",
        Caller::harness(b"ses_next".to_vec()),
    ));
    assert!(
        answered(&outcome),
        "the next change lands after the abort: {outcome:?}"
    );
    let after = fs::read(units.join("cu.md")).expect("the unit record");
    assert_eq!(record_version(&after), Some(2));
    assert!(String::from_utf8_lossy(&after).contains("objective: \"after abort\"\n"));
    let trace = trace_at(&units, "cu", "1.md");
    assert_caller_trace(&trace, "harness:ses_next", &before);
    disk_clean(&root);
    let _ = fs::remove_dir_all(&root);
}
