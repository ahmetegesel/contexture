//! Several changes at once in one process at the loop level: one unit whose shared-plan changes in
//! place serialize through the unit turn in memory with short waits, a paused holder with one
//! waiter waking promptly after the release, both write plans running concurrently with harness
//! callers landing on every trace, same-record contention serialized to a version chain or refused
//! explicitly and never lost in silence, a record door removal and an equal write, a panic abort
//! rolling back with no trace or partial record, and direct front door calls mixed with loop jobs
//! on one opened storage sharing one process registry and one disk lock. A trace walk runs after
//! every case: one trace per change in place holding the old bytes, none for a birth or an equal
//! write, one fixed removal record at a removal, caller lines the handed harness callers, and the
//! process lists empty with no lock folder, stage folder, put temp, or configuration stage.

#![cfg(test)]

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use ctx_core::job::{
    Caller, DataJob, DataOp, Job, RecordFlag, RecordJob, StoreDelete, StorePut, StoreSet,
};
use ctx_core::store_text::Action;
use ctx_core::unit_records::declarations::unit_declarations;
use ctx_loop::store::Store;
use ctx_loop::{Loop, Outcome};
use ctx_storage::front::{Admission, EnvPaths, FrontEdge, Opened, OpenedCall};
use ctx_storage::posix::{Nonce, Sink, Waits};
use ctx_storage::registry::{self, Floor, Occupancy};
use ctx_storage::stop::{Stop, StopPoint};
use ctx_storage::sys::{mkdir_p, os_bytes, q};

static SERIAL: Mutex<()> = Mutex::new(());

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

fn serial() -> std::sync::MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(|e| e.into_inner())
}

fn fixed_time(_format: &str) -> Vec<u8> {
    b"20260101-000000".to_vec()
}

fn scratch(label: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("threads-changes-{label}"));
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

fn store_put_job(caller: Caller, id: &str, what: &str) -> Job {
    Job::StorePut(StorePut {
        caller,
        namespace: b"store".to_vec(),
        container: b"items".to_vec(),
        id: id.as_bytes().to_vec(),
        actions: vec![Action::Set(b"what".to_vec(), what.as_bytes().to_vec())],
        now: NOW.to_vec(),
        date: TODAY.to_vec(),
        seed: 1,
        who: 600,
        counter: 0,
        migrated: Some(STORE_DECL.to_vec()),
    })
}

fn store_delete_job(caller: Caller, id: &str) -> Job {
    Job::StoreDelete(StoreDelete {
        caller,
        namespace: b"store".to_vec(),
        container: b"items".to_vec(),
        id: id.as_bytes().to_vec(),
        reason: b"test reason".to_vec(),
        now: NOW.to_vec(),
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

fn refused(outcome: &Outcome) -> bool {
    matches!(
        outcome,
        Outcome::Refused(_) | Outcome::LandingRefused { .. }
    )
}

fn run_unit(opened: &Opened, edge: &FrontEdge, who: u32, wait: Duration, job: &Job) -> Outcome {
    let store = Store::open(opened, edge, b"unit");
    Loop::new(store, who, Vec::new(), wait).run(job)
}

fn run_store(opened: &Opened, edge: &FrontEdge, who: u32, wait: Duration, job: &Job) -> Outcome {
    let store = Store::open(opened, edge, b"store");
    Loop::new(store, who, Vec::new(), wait).run(job)
}

fn run_door(opened: &Opened, edge: &FrontEdge, who: u32, wait: Duration, job: &Job) -> Outcome {
    let store = Store::open(opened, edge, b"notes");
    Loop::record_door(store, who, Vec::new(), wait).run(job)
}

fn opened_call(
    opened: &Opened,
    edge: &FrontEdge,
    args: &[&str],
    input: &[u8],
    nonce: u64,
) -> ctx_storage::posix::Answer {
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
    let outcome = run_unit(opened, edge, 500, Duration::from_secs(2), &begin_job(unit));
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

fn collect_files(base: &Path, at: &Path, out: &mut Vec<(String, Vec<u8>)>) {
    let Ok(entries) = fs::read_dir(at) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_files(base, &path, out);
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

fn tree(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    collect_files(dir, dir, &mut out);
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

struct Walk {
    records: BTreeMap<String, Vec<u8>>,
    traces: BTreeMap<String, BTreeMap<String, Vec<u8>>>,
}

fn walk_root(root: &Path, suffix: &str) -> Walk {
    let mut files = Vec::new();
    collect_files(root, root, &mut files);
    files.sort_by(|a, b| a.0.cmp(&b.0));
    let mut records = BTreeMap::new();
    let mut traces: BTreeMap<String, BTreeMap<String, Vec<u8>>> = BTreeMap::new();
    for (rel, bytes) in files {
        if rel == "_decl" || rel.starts_with("_decl/") {
            continue;
        }
        if let Some(rest) = rel.strip_prefix("_trace/") {
            let Some(cut) = rest.rfind('/') else {
                continue;
            };
            let record = &rest[..cut];
            if record.starts_with("_decl/") || record.starts_with("_trace/") {
                continue;
            }
            let mut version = rest[cut + 1..].to_string();
            if !suffix.is_empty() && version.ends_with(suffix) {
                version.truncate(version.len() - suffix.len());
            }
            traces
                .entry(record.to_string())
                .or_default()
                .insert(version, bytes);
        } else {
            let mut name = rel;
            if !suffix.is_empty() && name.ends_with(suffix) {
                name.truncate(name.len() - suffix.len());
            }
            records.insert(name, bytes);
        }
    }
    Walk { records, traces }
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

fn parse_trace(
    trace: &[u8],
    module: &str,
    record: &str,
    version: u64,
    removal: Option<(&str, &str)>,
) -> String {
    let text = String::from_utf8_lossy(trace).into_owned();
    assert_eq!(
        line_value(&text, "record"),
        Some(format!("{module}#{record}")),
        "the trace names its record"
    );
    assert_eq!(
        line_value(&text, "version"),
        Some(version.to_string()),
        "the trace names the version it replaced"
    );
    let caller = line_value(&text, "caller").expect("the trace carries a caller line");
    let fingerprint = line_value(&text, "fingerprint").expect("the trace carries a fingerprint");
    let whole = whole_bytes(trace);
    assert_eq!(
        fingerprint,
        String::from_utf8_lossy(&ctx_storage::sha256::hex(&whole)).into_owned(),
        "the trace fingerprint is the sha256 hex of the whole old bytes"
    );
    assert_eq!(
        record_version(&whole),
        Some(version),
        "the whole block holds the record at the replaced version"
    );
    let caller_pos = text.find("caller: \"").expect("the caller line position");
    let fingerprint_pos = text
        .find("fingerprint: \"")
        .expect("the fingerprint line position");
    assert!(
        caller_pos < fingerprint_pos,
        "the caller line stands before the fingerprint"
    );
    if let Some((why, at)) = removal {
        assert_eq!(line_value(&text, "change").as_deref(), Some("not_said"));
        assert_eq!(line_value(&text, "why").as_deref(), Some(why));
        assert_eq!(line_value(&text, "at").as_deref(), Some(at));
        assert!(line_value(&text, "part").is_none());
    } else if let Some(part_pos) = text.find("part: \"") {
        assert!(
            part_pos < caller_pos,
            "the caller line stands after the part line"
        );
    }
    caller
}

fn assert_trace_invariant(
    walk: &Walk,
    module: &str,
    allowed: &dyn Fn(&str, &str) -> bool,
) -> Vec<(String, String)> {
    let mut seen = Vec::new();
    for (record, bytes) in &walk.records {
        let Some(version) = record_version(bytes) else {
            assert!(
                !walk.traces.contains_key(record),
                "{record}: a raw record holds no trace"
            );
            continue;
        };
        assert!(version >= 1, "{record}: a record holds a positive version");
        let count = (version - 1) as usize;
        let Some(tset) = walk.traces.get(record) else {
            assert_eq!(
                count, 0,
                "{record}: version {version} requires {count} traces"
            );
            continue;
        };
        assert!(
            !tset.contains_key("removed"),
            "{record}: a live record holds no removal record"
        );
        assert_eq!(
            tset.len(),
            count,
            "{record}: exactly {count} traces for version {version}: {:?}",
            tset.keys().collect::<Vec<_>>()
        );
        for v in 1..version {
            let key = v.to_string();
            let trace = tset
                .get(&key)
                .unwrap_or_else(|| panic!("{record}: trace {key} exists"));
            let caller = parse_trace(trace, module, record, v, None);
            assert!(
                allowed(record, &caller),
                "{record}#{key}: caller {caller} was handed in"
            );
            seen.push((record.clone(), caller));
        }
    }
    for (record, tset) in &walk.traces {
        if walk.records.contains_key(record) {
            continue;
        }
        let removed = tset
            .get("removed")
            .unwrap_or_else(|| panic!("{record}: a removed record holds a fixed removal record"));
        let removed_text = String::from_utf8_lossy(removed).into_owned();
        assert!(
            !removed_text.contains("caller"),
            "{record}: the fixed removal record carries no caller"
        );
        let why = line_value(&removed_text, "why").expect("the removal why");
        let at = line_value(&removed_text, "at").expect("the removal at");
        assert_eq!(
            removed_text,
            format!("removed: \"true\"\nwhy: \"{why}\"\nat: \"{at}\"\n"),
            "{record}: the fixed removal record holds only removed, why, and at"
        );
        let mut versions: Vec<u64> = tset.keys().filter_map(|k| k.parse().ok()).collect();
        versions.sort();
        assert!(
            !versions.is_empty(),
            "{record}: a removed record held changes before its removal"
        );
        let max = *versions.last().expect("the last removed version");
        assert_eq!(
            versions,
            (1..=max).collect::<Vec<u64>>(),
            "{record}: removal traces are contiguous 1..={max}"
        );
        assert_eq!(
            tset.len(),
            versions.len() + 1,
            "{record}: only version traces and the removal record stand"
        );
        for v in &versions {
            let trace = &tset[&v.to_string()];
            let removal_fields = if *v == max {
                Some((why.as_str(), at.as_str()))
            } else {
                None
            };
            let caller = parse_trace(trace, module, record, *v, removal_fields);
            assert!(
                allowed(record, &caller),
                "{record}#{v}: caller {caller} was handed in"
            );
            seen.push((record.clone(), caller));
        }
    }
    seen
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
        assert!(
            dot_temps(&c.join(ns)).is_empty(),
            "no put temp is left in {ns}: {:?}",
            dot_temps(&c.join(ns))
        );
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

fn caller_counts(seen: &[(String, String)]) -> BTreeMap<String, usize> {
    let mut out = BTreeMap::new();
    for (_, caller) in seen {
        *out.entry(caller.clone()).or_insert(0) += 1;
    }
    out
}

#[test]
fn unit_shared_plan_threads_serialize_versions_and_traces_carry_harness_callers() {
    let _serial = serial();
    let (root, opened, edge) = unit_root("case5-chain", short_waits(5000));
    begin_unit(&opened, &edge, "cu");
    let unit_root_dir = root.join(".contexture/units");
    let initial = fs::read(unit_root_dir.join("cu.md")).expect("the unit record");
    assert_eq!(record_version(&initial), Some(1));

    let threads = 4usize;
    let steps = 2usize;
    let mut expected_whys: BTreeMap<String, String> = BTreeMap::new();
    let mut handles = Vec::new();
    for i in 0..threads {
        let opened = opened.clone();
        let edge = edge.clone();
        let mut jobs = Vec::new();
        for j in 0..steps {
            let why = format!("thread {i} step {j}");
            let value = format!("objective from thread {i} step {j}");
            expected_whys.insert(why.clone(), value.clone());
            jobs.push(update_job(
                "cu",
                &value,
                &why,
                Caller::harness(format!("ses_{i}").into_bytes()),
            ));
        }
        handles.push(std::thread::spawn(move || -> Result<(), String> {
            for (j, job) in jobs.iter().enumerate() {
                let outcome = run_unit(
                    &opened,
                    &edge,
                    600 + (i as u32) * 10 + j as u32,
                    Duration::from_secs(2),
                    job,
                );
                if !answered(&outcome) {
                    return Err(format!("thread {i} step {j}: {outcome:?}"));
                }
            }
            Ok(())
        }));
    }
    for handle in handles {
        handle
            .join()
            .expect("the worker thread")
            .expect("no refusal");
    }
    let final_bytes = fs::read(unit_root_dir.join("cu.md")).expect("the unit record");
    assert_eq!(
        record_version(&final_bytes),
        Some(1 + (threads * steps) as u64),
        "every unit update landed one version"
    );
    let walk = walk_root(&unit_root_dir, ".md");
    let allowed: BTreeSet<String> = (0..threads).map(|i| format!("harness:ses_{i}")).collect();
    let seen = assert_trace_invariant(&walk, "unit", &|_, caller| allowed.contains(caller));
    assert_eq!(seen.len(), threads * steps);
    let counts = caller_counts(&seen);
    for i in 0..threads {
        assert_eq!(
            counts.get(&format!("harness:ses_{i}")),
            Some(&steps),
            "thread {i} has one trace per change it landed"
        );
    }
    let traces = walk.traces.get("cu").expect("the unit traces");
    let mut observed_whys = BTreeSet::new();
    for v in 1..=(threads * steps) as u64 {
        let trace = traces
            .get(&v.to_string())
            .unwrap_or_else(|| panic!("trace {v} stands"));
        let text = String::from_utf8_lossy(trace).into_owned();
        let why = line_value(&text, "why").expect("the trace why");
        let value = expected_whys
            .get(&why)
            .unwrap_or_else(|| panic!("the why {why} was handed in"));
        observed_whys.insert(why);
        assert!(
            line_value(&text, "part").is_some_and(|p| p.starts_with("objective")),
            "the trace names the objective part"
        );
        let whole = String::from_utf8_lossy(&whole_bytes(trace)).into_owned();
        if v == 1 {
            assert!(whole.contains("objective: \"the first objective\"\n"));
        }
        if v < (threads * steps) as u64 {
            let next = traces
                .get(&(v + 1).to_string())
                .expect("the next trace stands");
            let next_whole = String::from_utf8_lossy(&whole_bytes(next)).into_owned();
            assert!(
                next_whole.contains(&format!("objective: \"{value}\"\n")),
                "trace {v}'s change stands in version {}'s bytes",
                v + 1
            );
        } else {
            let final_text = String::from_utf8_lossy(&final_bytes).into_owned();
            assert!(
                final_text.contains(&format!("objective: \"{value}\"\n")),
                "the last change stands in the final record"
            );
        }
    }
    assert_eq!(
        observed_whys,
        expected_whys.keys().cloned().collect::<BTreeSet<_>>()
    );
    disk_clean(&root);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn unit_turn_pauses_with_one_waiter_and_wakes_promptly_under_the_short_wait() {
    let _serial = serial();
    let (root, opened, edge) = unit_root("case5-pause", short_waits(2000));
    begin_unit(&opened, &edge, "cu");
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
        let outcome = Loop::new(store, 701, Vec::new(), Duration::from_secs(2)).run(&job);
        (outcome, Instant::now())
    });
    wait_entered(&g);
    let locks = root.join(".contexture/tmp/locks");
    let unit_lock = locks.join("unit/cu.lock");
    let driver_lock = locks.join("store-unit.lock");
    assert!(unit_lock.is_dir(), "the unit turn lock folder stands");
    assert_eq!(
        fs::read(unit_lock.join("pid")).expect("the unit lock pid"),
        b"701\n"
    );
    assert!(
        driver_lock.is_dir(),
        "the driver lock folder stands at Locked"
    );
    let occ = registry::occupancy();
    assert_eq!(occ.turns, 1, "the holder holds the unit turn");
    assert_eq!(occ.driver_locks, 1, "the holder holds the driver lease");
    assert_eq!(occ.holds, 0, "no cleanup hold is registered");

    let waiter_opened = opened.clone();
    let waiter_edge = edge.clone();
    let (tx, rx) = mpsc::channel();
    let waiter = std::thread::spawn(move || {
        let outcome = run_unit(
            &waiter_opened,
            &waiter_edge,
            702,
            Duration::from_secs(2),
            &update_job(
                "cu",
                "waiter objective",
                "waiter change",
                Caller::harness(b"ses_waiter".to_vec()),
            ),
        );
        let _ = tx.send(outcome);
    });
    let unit_lock_bytes = os_bytes(unit_lock.as_os_str());
    assert!(
        wait_until(
            || registry::waiters(Floor::Turn, &unit_lock_bytes) == 1,
            Duration::from_secs(3)
        ),
        "the second unit change waits in memory on the unit turn"
    );
    assert!(
        rx.try_recv().is_err(),
        "the waiter has not entered while the holder is paused"
    );
    assert_eq!(
        fs::read(unit_lock.join("pid")).expect("the unit lock pid"),
        b"701\n",
        "the unit lock stays the holder's"
    );
    assert_eq!(registry::occupancy().turns, 1);
    assert_eq!(registry::occupancy().driver_locks, 1);
    let released = Instant::now();
    release_gate(&g);
    let waiter_outcome = rx
        .recv_timeout(Duration::from_secs(3))
        .expect("the waiter outcome arrives after the release");
    let elapsed = released.elapsed();
    let (holder_outcome, _) = holder.join().expect("the holder thread");
    waiter.join().expect("the waiter thread");
    assert!(
        answered(&holder_outcome),
        "the holder lands: {holder_outcome:?}"
    );
    assert!(
        answered(&waiter_outcome),
        "the waiter lands: {waiter_outcome:?}"
    );
    assert!(
        elapsed < Duration::from_millis(100),
        "the waiter woke promptly after the release: {elapsed:?}"
    );
    let units = root.join(".contexture/units");
    let final_bytes = fs::read(units.join("cu.md")).expect("the unit record");
    assert_eq!(record_version(&final_bytes), Some(3));
    let final_text = String::from_utf8_lossy(&final_bytes).into_owned();
    assert!(final_text.contains("objective: \"waiter objective\"\n"));
    let walk = walk_root(&units, ".md");
    let allowed: BTreeSet<String> = [
        "harness:ses_holder".to_string(),
        "harness:ses_waiter".to_string(),
    ]
    .into_iter()
    .collect();
    let seen = assert_trace_invariant(&walk, "unit", &|_, caller| allowed.contains(caller));
    let counts = caller_counts(&seen);
    assert_eq!(counts.get("harness:ses_holder"), Some(&1));
    assert_eq!(counts.get("harness:ses_waiter"), Some(&1));
    let traces = walk.traces.get("cu").expect("the unit traces");
    let trace1 = String::from_utf8_lossy(&traces["1"]).into_owned();
    assert!(trace1.contains("why: \"holder change\"\n"));
    assert!(trace1.contains("caller: \"harness:ses_holder\"\n"));
    let trace2 = String::from_utf8_lossy(&traces["2"]).into_owned();
    assert!(trace2.contains("why: \"waiter change\"\n"));
    assert!(trace2.contains("caller: \"harness:ses_waiter\"\n"));
    assert!(String::from_utf8_lossy(&whole_bytes(&traces["2"]))
        .contains("objective: \"holder objective\"\n"));
    disk_clean(&root);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn both_plans_run_concurrently_with_harness_callers_and_leave_clean_lists() {
    let _serial = serial();
    let root = scratch("case6-both");
    let r = os_bytes(root.as_os_str());
    mkdir_p(&q(&[&r, b"/.contexture/units"]));
    mkdir_p(&q(&[&r, b"/.contexture/store"]));
    declare_module(&root, "unit", UNIT_DATA);
    declare_module(&root, "store", STORE_DATA);
    let opened = opened_for(&root, short_waits(5000));
    let edge = edge_for(&root, Stop::none());
    let unit_store = Store::open(&opened, &edge, b"unit");
    for declaration in unit_declarations(NOW) {
        let key = declaration.key().expect("the declaration key");
        unit_store
            .record_put(&key, &declaration.emit())
            .expect("the declaration seed lands");
    }
    let store_ns = Store::open(&opened, &edge, b"store");
    store_ns
        .record_put(b"_decl/items", STORE_DECL)
        .expect("the store declaration seed");
    store_ns
        .record_put(b"items/one", STORE_OLD)
        .expect("the standing record seed");
    store_ns
        .record_put(b"items/del", STORE_OLD)
        .expect("the removable record seed");
    begin_unit(&opened, &edge, "cu");

    let mut handles = Vec::new();
    for (thread_index, name) in ["u1", "u2"].iter().enumerate() {
        let opened = opened.clone();
        let edge = edge.clone();
        let name = name.to_string();
        handles.push(std::thread::spawn(move || -> Result<(), String> {
            for step in 0..2usize {
                let value = format!("unit {name} step {step}");
                let why = format!("unit {name} step {step}");
                let job = update_job(
                    "cu",
                    &value,
                    &why,
                    Caller::harness(format!("ses_{name}").into_bytes()),
                );
                let outcome = run_unit(
                    &opened,
                    &edge,
                    700 + (thread_index as u32) * 10 + step as u32,
                    Duration::from_secs(2),
                    &job,
                );
                if !answered(&outcome) {
                    return Err(format!("unit {name} step {step}: {outcome:?}"));
                }
            }
            Ok(())
        }));
    }
    {
        let opened = opened.clone();
        let edge = edge.clone();
        handles.push(std::thread::spawn(move || -> Result<(), String> {
            let outcome = run_store(
                &opened,
                &edge,
                810,
                Duration::from_secs(2),
                &store_set_job(Caller::harness(b"ses_s1".to_vec()), "one", "alpha"),
            );
            if answered(&outcome) {
                Ok(())
            } else {
                Err(format!("store set s1: {outcome:?}"))
            }
        }));
    }
    {
        let opened = opened.clone();
        let edge = edge.clone();
        handles.push(std::thread::spawn(move || -> Result<(), String> {
            let outcome = run_store(
                &opened,
                &edge,
                811,
                Duration::from_secs(2),
                &store_set_job(Caller::harness(b"ses_s2".to_vec()), "one", "beta"),
            );
            if answered(&outcome) {
                Ok(())
            } else {
                Err(format!("store set s2: {outcome:?}"))
            }
        }));
    }
    {
        let opened = opened.clone();
        let edge = edge.clone();
        handles.push(std::thread::spawn(move || -> Result<(), String> {
            let outcome = run_store(
                &opened,
                &edge,
                812,
                Duration::from_secs(2),
                &store_put_job(Caller::harness(b"ses_s3".to_vec()), "new", "born"),
            );
            if answered(&outcome) {
                Ok(())
            } else {
                Err(format!("store put s3: {outcome:?}"))
            }
        }));
    }
    {
        let opened = opened.clone();
        let edge = edge.clone();
        handles.push(std::thread::spawn(move || -> Result<(), String> {
            let outcome = run_store(
                &opened,
                &edge,
                813,
                Duration::from_secs(2),
                &store_delete_job(Caller::harness(b"ses_sdel".to_vec()), "del"),
            );
            if answered(&outcome) {
                Ok(())
            } else {
                Err(format!("store delete: {outcome:?}"))
            }
        }));
    }
    for handle in handles {
        handle
            .join()
            .expect("the worker thread")
            .expect("no refusal");
    }

    let units = root.join(".contexture/units");
    let unit_final = fs::read(units.join("cu.md")).expect("the unit record");
    assert_eq!(record_version(&unit_final), Some(5));
    let unit_walk = walk_root(&units, ".md");
    let unit_allowed: BTreeSet<String> =
        ["harness:ses_u1".to_string(), "harness:ses_u2".to_string()]
            .into_iter()
            .collect();
    let unit_seen = assert_trace_invariant(&unit_walk, "unit", &|_, caller| {
        unit_allowed.contains(caller)
    });
    assert_eq!(unit_seen.len(), 4);
    let unit_counts = caller_counts(&unit_seen);
    assert_eq!(unit_counts.get("harness:ses_u1"), Some(&2));
    assert_eq!(unit_counts.get("harness:ses_u2"), Some(&2));

    let store_dir = root.join(".contexture/store");
    let one = fs::read(store_dir.join("items/one")).expect("the standing record");
    assert_eq!(
        record_version(&one),
        Some(3),
        "both store set changes serialized on the library turn"
    );
    let one_text = String::from_utf8_lossy(&one).into_owned();
    assert!(
        one_text.contains("what: \"alpha\"\n") || one_text.contains("what: \"beta\"\n"),
        "the standing record holds one of the competing values"
    );
    let born = fs::read(store_dir.join("items/new")).expect("the born record");
    assert_eq!(record_version(&born), Some(1));
    assert!(!store_dir.join("items/del").exists());
    let store_walk = walk_root(&store_dir, "");
    let store_allowed: BTreeSet<String> = [
        "harness:ses_s1".to_string(),
        "harness:ses_s2".to_string(),
        "harness:ses_s3".to_string(),
        "harness:ses_sdel".to_string(),
    ]
    .into_iter()
    .collect();
    let store_seen = assert_trace_invariant(&store_walk, "store", &|_, caller| {
        store_allowed.contains(caller)
    });
    let store_counts = caller_counts(&store_seen);
    assert_eq!(store_counts.get("harness:ses_s1"), Some(&1));
    assert_eq!(store_counts.get("harness:ses_s2"), Some(&1));
    assert_eq!(store_counts.get("harness:ses_sdel"), Some(&1));
    assert_eq!(
        store_counts.get("harness:ses_s3"),
        None,
        "a birth leaves no trace"
    );
    let one_traces = store_walk
        .traces
        .get("items/one")
        .expect("the record traces");
    assert_eq!(one_traces.len(), 2);
    let del_traces = store_walk
        .traces
        .get("items/del")
        .expect("the removal traces");
    assert!(del_traces.contains_key("removed"));
    assert!(del_traces.contains_key("1"));
    disk_clean(&root);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn record_door_threads_contend_explicitly_and_the_trace_invariant_holds() {
    let _serial = serial();
    let (root, opened, edge) = notes_root("case7-door", short_waits(5000));
    let notes_root_dir = root.join(".contexture/notes");
    let create =
        "item=record\ncontainer=note\naddress=d1\nif-version=absent\nwhat ::\n  the first value\n";
    let outcome = run_door(
        &opened,
        &edge,
        900,
        Duration::from_secs(2),
        &record_write_job(Caller::harness(b"ses_creator".to_vec()), create),
    );
    assert!(answered(&outcome), "the create lands: {outcome:?}");
    let v1 = fs::read(notes_root_dir.join("d1")).expect("d1");
    assert_eq!(record_version(&v1), Some(1));
    let walk = walk_root(&notes_root_dir, "");
    assert!(!walk.traces.contains_key("d1"), "a birth leaves no trace");

    let equal_create =
        "item=record\ncontainer=note\naddress=d1\nif-version=1\nwhat ::\n  the first value\n";
    let outcome = run_door(
        &opened,
        &edge,
        901,
        Duration::from_secs(2),
        &record_write_job(Caller::harness(b"ses_creator".to_vec()), equal_create),
    );
    assert!(
        answered(&outcome),
        "the equal write lands as unchanged: {outcome:?}"
    );
    assert_eq!(
        fs::read(notes_root_dir.join("d1")).expect("d1"),
        v1,
        "an equal write leaves the stored bytes unchanged"
    );
    let walk = walk_root(&notes_root_dir, "");
    assert!(
        !walk.traces.contains_key("d1"),
        "an equal write leaves no trace"
    );

    let change_c1 = "item=record\ncontainer=note\naddress=d1\nif-version=1\nwhy=the c1 change\nwhat ::\n  the c1 value\n";
    let change_c2 = "item=record\ncontainer=note\naddress=d1\nif-version=1\nwhy=the c2 change\nwhat ::\n  the c2 value\n";
    let opened_c1 = opened.clone();
    let edge_c1 = edge.clone();
    let handle_c1 = std::thread::spawn(move || {
        run_door(
            &opened_c1,
            &edge_c1,
            910,
            Duration::from_secs(2),
            &record_write_job(Caller::harness(b"ses_c1".to_vec()), change_c1),
        )
    });
    let opened_c2 = opened.clone();
    let edge_c2 = edge.clone();
    let handle_c2 = std::thread::spawn(move || {
        run_door(
            &opened_c2,
            &edge_c2,
            911,
            Duration::from_secs(2),
            &record_write_job(Caller::harness(b"ses_c2".to_vec()), change_c2),
        )
    });
    let outcome_c1 = handle_c1.join().expect("the c1 thread");
    let outcome_c2 = handle_c2.join().expect("the c2 thread");
    let (winner_caller, loser, winner_value) = if answered(&outcome_c1) && refused(&outcome_c2) {
        ("harness:ses_c1", &outcome_c2, "the c1 value")
    } else if answered(&outcome_c2) && refused(&outcome_c1) {
        ("harness:ses_c2", &outcome_c1, "the c2 value")
    } else {
        panic!("exactly one change lands and the other is refused explicitly: c1={outcome_c1:?} c2={outcome_c2:?}");
    };
    assert!(refused(loser), "the loser is refused explicitly: {loser:?}");
    let v2 = fs::read(notes_root_dir.join("d1")).expect("d1");
    assert_eq!(record_version(&v2), Some(2));
    let v2_text = String::from_utf8_lossy(&v2).into_owned();
    assert!(
        v2_text.contains(&format!("  {winner_value}\n")),
        "the standing record holds the winner's block value: {v2_text}"
    );
    let walk = walk_root(&notes_root_dir, "");
    let allowed: BTreeSet<String> = [
        "harness:ses_creator".to_string(),
        "harness:ses_c1".to_string(),
        "harness:ses_c2".to_string(),
        "harness:ses_remover".to_string(),
    ]
    .into_iter()
    .collect();
    let seen = assert_trace_invariant(&walk, "notes", &|_, caller| allowed.contains(caller));
    assert_eq!(seen.len(), 1);
    assert_eq!(seen[0].1, winner_caller);
    let trace1 = String::from_utf8_lossy(&walk.traces["d1"]["1"]).into_owned();
    assert!(trace1.contains(&format!("caller: \"{winner_caller}\"\n")));
    assert!(
        String::from_utf8_lossy(&whole_bytes(&walk.traces["d1"]["1"]))
            == String::from_utf8_lossy(&v1)
    );

    let equal = format!(
        "item=record\ncontainer=note\naddress=d1\nif-version=2\nwhy=the equal write\nwhat ::\n  {winner_value}\n"
    );
    let outcome = run_door(
        &opened,
        &edge,
        912,
        Duration::from_secs(2),
        &record_write_job(Caller::harness(b"ses_equal".to_vec()), &equal),
    );
    assert!(
        answered(&outcome),
        "the equal write at version 2 lands unchanged: {outcome:?}"
    );
    assert_eq!(
        fs::read(notes_root_dir.join("d1")).expect("d1"),
        v2,
        "the equal write leaves the record bytes unchanged"
    );
    let walk = walk_root(&notes_root_dir, "");
    assert_eq!(walk.traces["d1"].len(), 1, "the equal write adds no trace");

    let remove =
        "item=remove\ncontainer=note\naddress=d1\nif-version=2\nreason=the door removed it\n";
    let outcome = run_door(
        &opened,
        &edge,
        913,
        Duration::from_secs(2),
        &record_write_job(Caller::harness(b"ses_remover".to_vec()), remove),
    );
    assert!(answered(&outcome), "the removal lands: {outcome:?}");
    assert!(!notes_root_dir.join("d1").exists());
    let walk = walk_root(&notes_root_dir, "");
    let seen = assert_trace_invariant(&walk, "notes", &|_, caller| allowed.contains(caller));
    let counts = caller_counts(&seen);
    assert_eq!(counts.get(winner_caller), Some(&1));
    assert_eq!(counts.get("harness:ses_remover"), Some(&1));
    let d1_traces = walk.traces.get("d1").expect("the removal traces");
    assert!(d1_traces.contains_key("2"));
    assert!(d1_traces.contains_key("removed"));
    let trace2 = String::from_utf8_lossy(&d1_traces["2"]).into_owned();
    assert!(trace2.contains("caller: \"harness:ses_remover\"\n"));
    assert!(String::from_utf8_lossy(&whole_bytes(&d1_traces["2"])) == String::from_utf8_lossy(&v2));
    let removed = String::from_utf8_lossy(&d1_traces["removed"]).into_owned();
    assert!(removed.starts_with("removed: \"true\"\nwhy: \"the door removed it\"\nat: "));
    disk_clean(&root);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn unit_update_abort_leaves_no_trace_and_the_next_change_lands() {
    let _serial = serial();
    for (label, target) in [
        ("locked", StopPoint::Locked),
        ("staged", StopPoint::Staged),
        ("action1", StopPoint::BatchAction(1)),
        ("before", StopPoint::BeforeCommit),
    ] {
        let (root, opened, edge) = unit_root(&format!("case7-abort-{label}"), short_waits(2000));
        begin_unit(&opened, &edge, "cu");
        let units = root.join(".contexture/units");
        let before = fs::read(units.join("cu.md")).expect("the unit record");
        let before_tree = tree(&units);
        let abort_opened = opened.clone();
        let abort_edge = edge.clone();
        let abort = std::thread::spawn(move || {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                let stop = Stop::callback(move |point| {
                    if point == target {
                        panic!("abort at {target:?}");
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
            abort.join().expect("the abort thread"),
            "the callback panics at {target:?}"
        );
        assert_eq!(
            fs::read(units.join("cu.md")).expect("the unit record"),
            before,
            "the unit record stands unchanged after the abort at {target:?}"
        );
        assert_eq!(
            tree(&units),
            before_tree,
            "no trace or partial record is left after the abort at {target:?}"
        );
        let walk = walk_root(&units, ".md");
        assert!(
            !walk.traces.contains_key("cu"),
            "the aborted change left no trace at {target:?}"
        );
        disk_clean(&root);

        let outcome = run_unit(
            &opened,
            &edge,
            702,
            Duration::from_secs(2),
            &update_job(
                "cu",
                "after abort",
                "after the abort",
                Caller::harness(b"ses_next".to_vec()),
            ),
        );
        assert!(
            answered(&outcome),
            "the next change lands after the abort at {target:?}: {outcome:?}"
        );
        let after = fs::read(units.join("cu.md")).expect("the unit record");
        assert_eq!(record_version(&after), Some(2));
        assert!(String::from_utf8_lossy(&after).contains("objective: \"after abort\"\n"));
        let walk = walk_root(&units, ".md");
        let allowed: BTreeSet<String> = ["harness:ses_next".to_string()].into_iter().collect();
        let seen = assert_trace_invariant(&walk, "unit", &|_, caller| allowed.contains(caller));
        assert_eq!(seen.len(), 1);
        let trace1 = walk.traces["cu"].get("1").expect("the next change's trace");
        assert_eq!(
            whole_bytes(trace1),
            before,
            "the landed trace holds the exact pre-abort bytes"
        );
        assert!(String::from_utf8_lossy(trace1).contains("caller: \"harness:ses_next\"\n"));
        disk_clean(&root);
        let _ = fs::remove_dir_all(&root);
    }
}

#[test]
fn mixed_direct_front_door_and_loop_jobs_share_one_registry_and_lock() {
    let _serial = serial();
    let (root, opened, edge) = store_root("case8-mixed", short_waits(5000));
    let store_dir = root.join(".contexture/store");
    let driver_lock = root.join(".contexture/tmp/locks/store-store.lock");
    let lib_lock = root.join(".contexture/tmp/locks/lib/store.lock");

    let g = gate();
    let holder_edge = edge_for(&root, paused_stop(StopPoint::Locked, Arc::clone(&g)));
    let holder_opened = opened.clone();
    let holder = std::thread::spawn(move || {
        opened_call(
            &holder_opened,
            &holder_edge,
            &["store.put", "store", "manual/held"],
            b"held\n",
            11,
        )
    });
    wait_entered(&g);
    assert!(driver_lock.is_dir(), "the direct put holds the driver lock");
    assert_eq!(registry::occupancy().driver_locks, 1);

    let (tx, rx) = mpsc::channel();
    let loop_opened = opened.clone();
    let loop_edge = edge.clone();
    let loop_thread = std::thread::spawn(move || {
        let outcome = run_store(
            &loop_opened,
            &loop_edge,
            800,
            Duration::from_secs(2),
            &store_set_job(Caller::harness(b"ses_loop".to_vec()), "one", "changed"),
        );
        let _ = tx.send(outcome);
    });
    let (tx_direct, rx_direct) = mpsc::channel();
    let direct_opened = opened.clone();
    let direct_edge = edge.clone();
    let direct_thread = std::thread::spawn(move || {
        let answer = opened_call(
            &direct_opened,
            &direct_edge,
            &["store.put", "store", "manual/waiting"],
            b"waiting\n",
            12,
        );
        let _ = tx_direct.send(answer);
    });
    let driver_lock_bytes = os_bytes(driver_lock.as_os_str());
    assert!(
        wait_until(
            || registry::waiters(Floor::Driver, &driver_lock_bytes) == 2,
            Duration::from_secs(3)
        ),
        "the loop job and the direct call both wait on the one driver lock"
    );
    assert!(rx.try_recv().is_err(), "the loop job has not entered");
    assert!(
        rx_direct.try_recv().is_err(),
        "the direct call has not entered"
    );
    let occ = registry::occupancy();
    assert_eq!(occ.driver_locks, 1, "one driver slot holds both waiters");
    assert_eq!(occ.turns, 1, "the loop job holds the library turn");
    assert!(
        lib_lock.is_dir(),
        "the loop job's library lock folder stands"
    );
    release_gate(&g);
    let holder_answer = holder.join().expect("holder thread");
    assert_eq!(
        holder_answer.rc,
        0,
        "{:?}",
        String::from_utf8_lossy(&holder_answer.stderr)
    );
    let loop_outcome = rx
        .recv_timeout(Duration::from_secs(5))
        .expect("the loop job outcome");
    loop_thread.join().expect("the loop job thread");
    assert!(
        answered(&loop_outcome),
        "the loop job lands: {loop_outcome:?}"
    );
    let direct_answer = rx_direct
        .recv_timeout(Duration::from_secs(5))
        .expect("the direct call answer");
    direct_thread.join().expect("the direct call thread");
    assert_eq!(
        direct_answer.rc,
        0,
        "{:?}",
        String::from_utf8_lossy(&direct_answer.stderr)
    );
    assert_eq!(
        fs::read(store_dir.join("manual/held")).expect("manual/held"),
        b"held\n"
    );
    assert_eq!(
        fs::read(store_dir.join("manual/waiting")).expect("manual/waiting"),
        b"waiting\n"
    );
    let one = fs::read(store_dir.join("items/one")).expect("items/one");
    assert_eq!(record_version(&one), Some(2));
    assert!(String::from_utf8_lossy(&one).contains("what: \"changed\"\n"));

    let mut handles = Vec::new();
    for i in 0..2usize {
        let opened = opened.clone();
        let edge = edge.clone();
        handles.push(std::thread::spawn(move || -> Result<(), String> {
            let key = format!("manual/raw{i}");
            let value = format!("raw{i}\n");
            let answer = opened_call(
                &opened,
                &edge,
                &["store.put", "store", &key],
                value.as_bytes(),
                20 + i as u64,
            );
            if answer.rc == 0 && answer.stderr.is_empty() {
                Ok(())
            } else {
                Err(format!(
                    "raw put {key}: rc {} {}",
                    answer.rc,
                    String::from_utf8_lossy(&answer.stderr)
                ))
            }
        }));
    }
    {
        let opened = opened.clone();
        let edge = edge.clone();
        handles.push(std::thread::spawn(move || -> Result<(), String> {
            let wire = "action=put\nkey=manual/b1\nvalue_b64=YWxwaGEK\naction=put\nkey=manual/b2\nvalue_b64=YmV0YQo=\n";
            let answer = opened_call(&opened, &edge, &["store.batch", "store"], wire.as_bytes(), 30);
            if answer.rc == 0 && answer.stderr.is_empty() {
                Ok(())
            } else {
                Err(format!("raw batch: rc {} {}", answer.rc, String::from_utf8_lossy(&answer.stderr)))
            }
        }));
    }
    for (who, caller, what) in [
        (820u32, b"ses_l1".to_vec(), "second"),
        (821u32, b"ses_l2".to_vec(), "third"),
    ] {
        let opened = opened.clone();
        let edge = edge.clone();
        handles.push(std::thread::spawn(move || -> Result<(), String> {
            let outcome = run_store(
                &opened,
                &edge,
                who,
                Duration::from_secs(2),
                &store_set_job(Caller::harness(caller), "one", what),
            );
            if answered(&outcome) {
                Ok(())
            } else {
                Err(format!("loop set {what}: {outcome:?}"))
            }
        }));
    }
    {
        let opened = opened.clone();
        let edge = edge.clone();
        handles.push(std::thread::spawn(move || -> Result<(), String> {
            let outcome = run_store(
                &opened,
                &edge,
                822,
                Duration::from_secs(2),
                &store_put_job(Caller::harness(b"ses_l3".to_vec()), "born", "new"),
            );
            if answered(&outcome) {
                Ok(())
            } else {
                Err(format!("loop put born: {outcome:?}"))
            }
        }));
    }
    for handle in handles {
        handle
            .join()
            .expect("the mixed worker thread")
            .expect("no refusal");
    }
    let one = fs::read(store_dir.join("items/one")).expect("items/one");
    assert_eq!(
        record_version(&one),
        Some(4),
        "the two loop changes serialized on the library turn after the first"
    );
    assert_eq!(
        fs::read(store_dir.join("items/born")).expect("items/born"),
        b"what: \"new\"\n_born: \"2026-12-25T10:00:00.000001Z\"\n_changed: \"2026-12-25T10:00:00.000001Z\"\n_change: \"not_said\"\n_version: \"1\"\n"
    );
    assert_eq!(
        fs::read(store_dir.join("manual/raw0")).expect("manual/raw0"),
        b"raw0\n"
    );
    assert_eq!(
        fs::read(store_dir.join("manual/raw1")).expect("manual/raw1"),
        b"raw1\n"
    );
    assert_eq!(
        fs::read(store_dir.join("manual/b1")).expect("manual/b1"),
        b"alpha\n"
    );
    assert_eq!(
        fs::read(store_dir.join("manual/b2")).expect("manual/b2"),
        b"beta\n"
    );
    let walk = walk_root(&store_dir, "");
    let allowed: BTreeSet<String> = [
        "harness:ses_loop".to_string(),
        "harness:ses_l1".to_string(),
        "harness:ses_l2".to_string(),
        "harness:ses_l3".to_string(),
    ]
    .into_iter()
    .collect();
    let seen = assert_trace_invariant(&walk, "store", &|_, caller| allowed.contains(caller));
    let counts = caller_counts(&seen);
    assert_eq!(counts.get("harness:ses_loop"), Some(&1));
    assert_eq!(counts.get("harness:ses_l1"), Some(&1));
    assert_eq!(counts.get("harness:ses_l2"), Some(&1));
    assert_eq!(
        counts.get("harness:ses_l3"),
        None,
        "a birth leaves no trace"
    );
    assert!(
        !walk.traces.contains_key("manual/raw0")
            && !walk.traces.contains_key("manual/raw1")
            && !walk.traces.contains_key("manual/b1"),
        "direct raw writes leave no trace"
    );
    disk_clean(&root);
    let _ = fs::remove_dir_all(&root);
}
