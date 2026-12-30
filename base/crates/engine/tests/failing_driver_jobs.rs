//! The five families' jobs under a failing driver handed in at the first read: unit, lane,
//! rhythm, store, and configuration. Every job ends with exit code 2 and the storage's own line
//! under its verb label, the turn is given back, the process lists read empty, and no lock, stage,
//! or temporary file is left on disk.

#![cfg(test)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use ctx_core::config::ConfigKind;
use ctx_core::contract::{Ask, FileAnswer, RefusalKind, ERR_STORAGE_READ};
use ctx_core::job::{
    Caller, ConfigLoad, Job, LaneGet, RecordFlag, RecordJob, RhythmCurrent, RhythmList, RhythmShow,
    StoreDelete, StoreGet, StoreList, StorePut, StoreSearch, StoreSet,
};
use ctx_core::store_text::Action;
use ctx_core::unit_records::declarations::unit_declarations;
use ctx_engine::inputs::{Config, ConfigText, Inputs};
use ctx_engine::stream::Output;
use ctx_loop::run::{Loop, Outcome};
use ctx_loop::store::Store;
use ctx_record::refusal::{exit_class, line as refusal_line, Form};
use ctx_storage::front::{DriverCall, DriverSeam, DriverValue, EnvPaths, FrontEdge, Opened};
use ctx_storage::posix::{Answer, Waits};
use ctx_storage::registry::{self, Occupancy};
use ctx_storage::stop::Stop;
use ctx_storage::sys::{os_bytes, q};

static SERIAL: Mutex<()> = Mutex::new(());
static NEXT: AtomicUsize = AtomicUsize::new(0);

const NOW: &[u8] = b"2026-12-25T10:00:00.000001Z";
const TODAY: &[u8] = b"2026-12-25";
const EMPTY: Occupancy = Occupancy {
    driver_locks: 0,
    batches: 0,
    turns: 0,
    holds: 0,
};

const UNIT_DATA: &str =
    "root: .contexture/units\nfallback_root: .contexture/sessions\nsuffix: .md\nkey: <unit...>\n";
const STORE_DATA: &str = "root: .contexture/store\nkey: <container>/<id>\n";
const RHYTHM_DATA: &str = "root: .contexture/rhythms\nsuffix: .md\nkey: <name...>\n";
const HELD_CONFIG: &str =
    "location: optional string default here\n  Where the held driver keeps its store.\n";

const STORE_DECL: &[u8] = b"module: \"store\"\nparent: \"\"\nname: \"items\"\ndescription: \"items\"\nminting: \"given\"\nfields: \"what: required line\"\n_born: \"2026-12-25T09:40:03.120544Z\"\n_changed: \"2026-12-25T09:40:03.120544Z\"\n_change: \"not_said\"\n_version: \"1\"\n";
const STORE_OLD: &[u8] = b"what: \"old\"\n_change: \"not_said\"\n_version: \"1\"\n";
const CARD: &[u8] = br#"{"driver":"held","version":"6.0.0","contract":"6","store":["list","get","put","delete","batch","scan"],"search_modes":[{"name":"exact","description":"exact match"}]}"#;

const RHYTHM_TEXT: &[u8] = b"@rhythm probe\n  use when: the test needs a probe\n  activation: propose\n  1. OPEN: open it\n  2. CLOSE: close it\n";

fn fixed_time(_format: &str) -> Vec<u8> {
    b"20260101-000000".to_vec()
}

fn serial() -> MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(|e| e.into_inner())
}

struct FaultDriver {
    calls: AtomicUsize,
}

impl FaultDriver {
    fn new() -> (DriverSeam, Arc<FaultDriver>) {
        let driver = Arc::new(FaultDriver {
            calls: AtomicUsize::new(0),
        });
        (DriverSeam(driver.clone()), driver)
    }

    fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl DriverValue for FaultDriver {
    fn call(&self, call: DriverCall<'_>) -> Answer {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let method = call.args.first().map(Vec::as_slice).unwrap_or(b"");
        if method == b"capability" {
            return Answer {
                rc: 0,
                stdout: CARD.to_vec(),
                stderr: Vec::new(),
            };
        }
        let mut stderr = method.to_vec();
        stderr.extend_from_slice(b": error: driver refused (ERR_STORAGE_READ)\n");
        Answer {
            rc: 2,
            stdout: Vec::new(),
            stderr,
        }
    }
}

fn base_root(label: &str) -> PathBuf {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!(
        "failing-driver-jobs-{label}-{}-{n}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&root);
    for sub in [
        ".contexture/tmp",
        ".contexture/storage/drivers/posix",
        ".contexture/units",
        ".contexture/store",
        ".contexture/rhythms",
        ".contexture/modules/unit",
        ".contexture/modules/store",
        ".contexture/modules/rhythm",
        ".contexture/extensions/storage/drivers/held",
    ] {
        fs::create_dir_all(root.join(sub)).expect("the scratch drawer");
    }
    fs::write(root.join(".contexture/config"), "record.format: 2\n").expect("the drawer config");
    let driver = root.join(format!(
        ".contexture/storage/drivers/posix/driver{}",
        std::env::consts::EXE_SUFFIX
    ));
    fs::write(&driver, b"").expect("the core driver file");
    make_executable(&driver);
    declare_module(&root, "unit", UNIT_DATA);
    declare_module(&root, "store", STORE_DATA);
    declare_module(&root, "rhythm", RHYTHM_DATA);
    fs::write(
        root.join(".contexture/extensions/storage/drivers/held/config"),
        HELD_CONFIG,
    )
    .expect("the held driver schema");
    let held = root.join(format!(
        ".contexture/extensions/storage/drivers/held/driver{}",
        std::env::consts::EXE_SUFFIX
    ));
    fs::write(&held, b"").expect("the held driver file");
    make_executable(&held);
    root
}

fn make_executable(path: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).expect("the entry mode");
    }
    #[cfg(not(unix))]
    let _ = path;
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

fn short_wait() -> Duration {
    Duration::from_secs(2)
}

fn opened_for(root: &Path) -> Opened {
    let r = os_bytes(root.as_os_str());
    let drawer = q(&[&r, b"/.contexture"]);
    let fallback = q(&[&r, b"/.contexture/tmp/contexture-fallback"]);
    let mut waits = Waits::product();
    waits.lock = Duration::from_secs(2);
    waits.poll = Duration::from_millis(5);
    waits.grace = 2;
    waits.release_step = Duration::from_millis(1);
    waits.sharing_budget = Duration::from_secs(2);
    waits.sharing_cap = Duration::from_millis(250);
    Opened::new(r, drawer, fallback, waits, Vec::new())
}

fn edge_for(root: &Path, seam: Option<DriverSeam>) -> FrontEdge {
    let r = os_bytes(root.as_os_str());
    FrontEdge {
        pwd: r.clone(),
        me: b"/no/ctx".to_vec(),
        help: false,
        env_driver: Vec::new(),
        scratch_root: q(&[&r, b"/.contexture/tmp"]),
        stop: Stop::none(),
        move_token: Vec::new(),
        pid: b"4242".to_vec(),
        start_token: None,
        local_time: fixed_time,
        env_paths: EnvPaths::default(),
        nonce_seed: 4242,
        driver: seam,
    }
}

fn record_job(operands: &[&str], flags: &[(&str, Option<&str>)]) -> RecordJob {
    RecordJob {
        caller: Caller::default(),
        operands: operands.iter().map(|s| s.as_bytes().to_vec()).collect(),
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
        &[unit],
        &[("objective", Some("the failing driver unit"))],
    ))
}

fn delegate_job(unit: &str, lane: &str) -> Job {
    Job::RecordLaneDelegate(record_job(
        &[unit, lane],
        &[
            ("goal", Some("the lane goal")),
            ("branch", Some("the test branch")),
            ("writes", Some("the lane's files")),
            ("scope", Some("answer the test question")),
            ("report", Some("VERDICT :: done")),
        ],
    ))
}

fn normal_loop(root: &Path, ns: &[u8]) -> Loop {
    let opened = opened_for(root);
    let edge = edge_for(root, None);
    Loop::new(
        Store::open(&opened, &edge, ns),
        4242,
        Vec::new(),
        short_wait(),
    )
}

fn run_job(root: &Path, ns: &[u8], job: &Job) -> (Vec<u8>, Vec<u8>, i32) {
    let (seam, _driver) = FaultDriver::new();
    let opened = opened_for(root);
    let edge = edge_for(root, Some(seam));
    let outcome = Loop::new(
        Store::open(&opened, &edge, ns),
        4242,
        Vec::new(),
        short_wait(),
    )
    .run(job);
    match outcome {
        Outcome::Refused(r) => (Vec::new(), refusal_line(&r, Form::Line), exit_class(&r)),
        other => panic!("expected a refusal, got {other:?}"),
    }
}

fn locks_clean(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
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

fn assert_clean(root: &Path) {
    assert_eq!(registry::occupancy(), EMPTY, "the process lists are empty");
    let tmp = root.join(".contexture/tmp");
    locks_clean(&tmp.join("locks"));
    let names: Vec<String> = fs::read_dir(&tmp)
        .expect("the scratch folder")
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    let stages: Vec<&String> = names
        .iter()
        .filter(|n| n.starts_with("store-batch."))
        .collect();
    assert!(stages.is_empty(), "no batch stage is left: {stages:?}");
    let drawer: Vec<String> = fs::read_dir(root.join(".contexture"))
        .expect("the drawer folder")
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    let temps: Vec<&String> = drawer
        .iter()
        .filter(|n| n.starts_with("config.tmp."))
        .collect();
    assert!(
        temps.is_empty(),
        "no configuration stage is left: {temps:?}"
    );
}

fn expect_refusal(got: (Vec<u8>, Vec<u8>, i32), expected: &[u8], label: &str) {
    assert_eq!(got.0, Vec::<u8>::new(), "{label}: stdout is empty");
    assert_eq!(got.2, 2, "{label}: exit code 2");
    assert_eq!(
        String::from_utf8_lossy(&got.1),
        String::from_utf8_lossy(expected),
        "{label}: exact relay line"
    );
}

fn storage_refusal(label: &str) -> Vec<u8> {
    format!("{label}: error: driver refused (ERR_STORAGE_READ)\n").into_bytes()
}

fn unit_root(label: &str, unit: &str) -> PathBuf {
    let root = base_root(label);
    let opened = opened_for(&root);
    let edge = edge_for(&root, None);
    let store = Store::open(&opened, &edge, b"unit");
    for declaration in unit_declarations(NOW) {
        let key = declaration.key().expect("the declaration key");
        store
            .record_put(&key, &declaration.emit())
            .expect("the declaration seed lands");
    }
    let outcome = normal_loop(&root, b"unit").run(&begin_job(unit));
    assert!(
        matches!(outcome, Outcome::Answered { .. }),
        "the unit begins: {outcome:?}"
    );
    root
}

fn store_root(label: &str) -> PathBuf {
    let root = base_root(label);
    let opened = opened_for(&root);
    let edge = edge_for(&root, None);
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
    root
}

fn inputs_for(root: &Path, edge: FrontEdge) -> Inputs {
    let r = os_bytes(root.as_os_str());
    let drawer = q(&[&r, b"/.contexture"]);
    let opened = opened_for(root);
    Inputs {
        root: r,
        drawer: drawer.clone(),
        opened,
        edge,
        ctx_bin: Vec::new(),
        now: NOW.to_vec(),
        date: TODAY.to_vec(),
        epoch: b"1790467200".to_vec(),
        datetime: b"20260927-000000".to_vec(),
        seed: 1,
        who: 4242,
        storage_driver: Vec::new(),
        config: Config {
            file: q(&[&drawer, b"/config"]),
            text: ConfigText::Text(b"record.format: 2\n".to_vec()),
        },
        legacy: ConfigText::Absent,
    }
}

fn run_engine(
    run: fn(&Inputs, &[Vec<u8>], &mut Output) -> i32,
    inputs: &Inputs,
    args: &[&str],
) -> (Vec<u8>, Vec<u8>, i32) {
    let words: Vec<Vec<u8>> = args.iter().map(|a| a.as_bytes().to_vec()).collect();
    let mut out = Output::capture();
    let rc = run(inputs, &words, &mut out);
    (out.out_text().to_vec(), out.err_text().to_vec(), rc)
}

#[test]
fn unit_family_jobs_end_with_the_storage_line_and_give_the_turn_back() {
    let _serial = serial();
    let root = unit_root("unit", "u");

    let load = run_job(&root, b"unit", &Job::RecordLoad(record_job(&["u"], &[])));
    expect_refusal(load, &storage_refusal("load"), "unit read RecordLoad");
    assert_clean(&root);

    let note = run_job(
        &root,
        b"unit",
        &Job::RecordNoteAdd(record_job(&["u"], &[("what", Some("x"))])),
    );
    expect_refusal(
        note,
        &storage_refusal("note.add"),
        "unit write RecordNoteAdd",
    );
    assert_clean(&root);

    let scope = run_job(
        &root,
        b"unit",
        &Job::RecordScopeBegin(record_job(&["u", "s"], &[("objective", Some("o"))])),
    );
    expect_refusal(
        scope,
        &storage_refusal("scope.begin"),
        "unit write RecordScopeBegin",
    );
    assert_clean(&root);

    let (seam, _driver) = FaultDriver::new();
    let inputs = inputs_for(&root, edge_for(&root, Some(seam)));
    let note_verb = run_engine(
        ctx_engine::unit_verbs::note::run,
        &inputs,
        &["add", "u", "--what=x"],
    );
    expect_refusal(note_verb, &storage_refusal("note.add"), "engine note add");
    assert_clean(&root);
    let scope_verb = run_engine(
        ctx_engine::unit_verbs::scope::run,
        &inputs,
        &["begin", "u", "s", "--objective=o"],
    );
    expect_refusal(
        scope_verb,
        &storage_refusal("scope.begin"),
        "engine scope begin",
    );
    assert_clean(&root);

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn lane_family_jobs_end_with_the_storage_line_and_give_the_turn_back() {
    let _serial = serial();
    let root = unit_root("lane", "u");
    let outcome = normal_loop(&root, b"unit").run(&delegate_job("u", "l"));
    assert!(
        matches!(outcome, Outcome::Answered { .. }),
        "the lane delegates: {outcome:?}"
    );

    let get = run_job(
        &root,
        b"unit",
        &Job::RecordGet(record_job(&["unit#u/lane/l/report"], &[])),
    );
    expect_refusal(get, &storage_refusal("record.get"), "lane read RecordGet");
    assert_clean(&root);

    let old = run_job(
        &root,
        b"unit",
        &Job::LaneGet(LaneGet {
            caller: Caller::default(),
            unit: b"u".to_vec(),
            lane: b"l".to_vec(),
            art: b"report".to_vec(),
        }),
    );
    expect_refusal(old, &storage_refusal("lane.get"), "old lane read LaneGet");
    assert_clean(&root);

    let delegate = run_job(&root, b"unit", &delegate_job("u", "l2"));
    expect_refusal(
        delegate,
        &storage_refusal("lane.delegate"),
        "lane write RecordLaneDelegate",
    );
    assert_clean(&root);

    let record = run_job(
        &root,
        b"unit",
        &Job::RecordLaneRecord(record_job(&["u", "l"], &[("what", Some("x"))])),
    );
    expect_refusal(
        record,
        &storage_refusal("lane.entry_record"),
        "lane write RecordLaneRecord",
    );
    assert_clean(&root);

    let mut report_job = record_job(&["u", "l"], &[]);
    report_job.stdin = b"VERDICT :: done\n".to_vec();
    let report = run_job(&root, b"unit", &Job::RecordLaneReport(report_job));
    expect_refusal(
        report,
        &storage_refusal("lane.report"),
        "lane write RecordLaneReport",
    );
    assert_clean(&root);

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn rhythm_family_jobs_end_with_the_storage_line_and_give_the_turn_back() {
    let _serial = serial();
    let root = base_root("rhythm");

    let list = run_job(&root, b"rhythm", &Job::RhythmList(RhythmList));
    expect_refusal(
        list,
        &storage_refusal("rhythm.list"),
        "rhythm read RhythmList",
    );
    assert_clean(&root);

    let current = run_job(
        &root,
        b"rhythm",
        &Job::RhythmCurrent(RhythmCurrent {
            caller: Caller::default(),
            unit: b"u".to_vec(),
        }),
    );
    expect_refusal(
        current,
        &storage_refusal("entry.list"),
        "rhythm read RhythmCurrent",
    );
    assert_clean(&root);

    let show = run_job(
        &root,
        b"rhythm",
        &Job::RhythmShow(RhythmShow {
            caller: Caller::default(),
            name: b"probe".to_vec(),
        }),
    );
    expect_refusal(
        show,
        &storage_refusal("rhythm show"),
        "rhythm read RhythmShow",
    );
    assert_clean(&root);

    let mut write_job = record_job(&["probe"], &[]);
    write_job.stdin = RHYTHM_TEXT.to_vec();
    let write = run_job(&root, b"rhythm", &Job::RecordRhythmWrite(write_job));
    expect_refusal(
        write,
        &storage_refusal("rhythm.write"),
        "rhythm write RecordRhythmWrite",
    );
    assert_clean(&root);

    let (seam, _driver) = FaultDriver::new();
    let inputs = inputs_for(&root, edge_for(&root, Some(seam)));
    let list_verb = run_engine(ctx_engine::rhythm_verbs::list::run, &inputs, &[]);
    expect_refusal(
        list_verb,
        &storage_refusal("rhythm.list"),
        "engine rhythm list",
    );
    assert_clean(&root);

    let show_verb = run_engine(ctx_engine::rhythm_verbs::show::run, &inputs, &["probe"]);
    expect_refusal(
        show_verb,
        &storage_refusal("rhythm show"),
        "engine rhythm show",
    );
    assert_clean(&root);

    let current_verb = run_engine(ctx_engine::rhythm_verbs::current::run, &inputs, &["u"]);
    expect_refusal(
        current_verb,
        &storage_refusal("rhythm.current"),
        "engine rhythm current",
    );
    assert_clean(&root);

    let words = vec![b"probe".to_vec()];
    let mut out = Output::capture();
    let rc = ctx_engine::rhythm_verbs::write::run_with_stdin(
        &inputs,
        &words,
        &mut out,
        RHYTHM_TEXT.to_vec(),
    );
    expect_refusal(
        (out.out_text().to_vec(), out.err_text().to_vec(), rc),
        &storage_refusal("rhythm.write"),
        "engine rhythm write",
    );
    assert_clean(&root);

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn store_family_jobs_end_with_the_storage_line_and_give_the_turn_back() {
    let _serial = serial();
    let root = store_root("store");

    let get = run_job(
        &root,
        b"store",
        &Job::StoreGet(StoreGet {
            caller: Caller::default(),
            container: b"items".to_vec(),
            id: b"one".to_vec(),
            declaration: Some(STORE_DECL.to_vec()),
        }),
    );
    expect_refusal(get, &storage_refusal("store get"), "store read StoreGet");
    assert_clean(&root);

    let list = run_job(
        &root,
        b"store",
        &Job::StoreList(StoreList {
            caller: Caller::default(),
            container: b"items".to_vec(),
            declaration: Some(STORE_DECL.to_vec()),
            filters: Vec::new(),
        }),
    );
    expect_refusal(list, &storage_refusal("store list"), "store read StoreList");
    assert_clean(&root);

    let search = run_job(
        &root,
        b"store",
        &Job::StoreSearch(StoreSearch {
            caller: Caller::default(),
            query: b"x".to_vec(),
            container: b"items".to_vec(),
            etype: Vec::new(),
            mode: b"exact".to_vec(),
            fanout: false,
            migrated_live: vec![b"items".to_vec()],
        }),
    );
    expect_refusal(
        search,
        &storage_refusal("store search"),
        "store read StoreSearch",
    );
    assert_clean(&root);

    let put = run_job(
        &root,
        b"store",
        &Job::StorePut(StorePut {
            caller: Caller::default(),
            namespace: b"store".to_vec(),
            container: b"items".to_vec(),
            id: b"new".to_vec(),
            actions: vec![Action::Set(b"what".to_vec(), b"v".to_vec())],
            now: NOW.to_vec(),
            date: TODAY.to_vec(),
            seed: 1,
            who: 4242,
            counter: 0,
            migrated: Some(STORE_DECL.to_vec()),
        }),
    );
    expect_refusal(put, &storage_refusal("store put"), "store write StorePut");
    assert_clean(&root);

    let set = run_job(
        &root,
        b"store",
        &Job::StoreSet(StoreSet {
            caller: Caller::default(),
            namespace: b"store".to_vec(),
            container: b"items".to_vec(),
            id: b"one".to_vec(),
            actions: vec![Action::Set(b"what".to_vec(), b"v".to_vec())],
            now: NOW.to_vec(),
            date: TODAY.to_vec(),
            migrated: Some(STORE_DECL.to_vec()),
        }),
    );
    expect_refusal(set, &storage_refusal("store set"), "store write StoreSet");
    assert_clean(&root);

    let delete = run_job(
        &root,
        b"store",
        &Job::StoreDelete(StoreDelete {
            caller: Caller::default(),
            namespace: b"store".to_vec(),
            container: b"items".to_vec(),
            id: b"one".to_vec(),
            reason: b"the test removal".to_vec(),
            now: NOW.to_vec(),
            migrated: Some(STORE_DECL.to_vec()),
        }),
    );
    expect_refusal(
        delete,
        &storage_refusal("store delete"),
        "store write StoreDelete",
    );
    assert_clean(&root);

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn configuration_write_ends_with_the_storage_line_and_gives_the_turn_back() {
    let _serial = serial();
    let root = base_root("config");
    let (seam, driver) = FaultDriver::new();
    let inputs = inputs_for(&root, edge_for(&root, Some(seam)));
    let got = run_engine(
        ctx_engine::store_verbs::config::run,
        &inputs,
        &["set", "location", "there"],
    );
    assert!(driver.calls() > 0, "the failing driver was asked its keys");
    assert_eq!(got.0, Vec::<u8>::new(), "config write stdout is empty");
    assert_eq!(got.2, 2, "config write exit code 2");
    assert_eq!(
        String::from_utf8_lossy(&got.1),
        "ctx store config: error: driver refused (ERR_STORAGE_READ)\n",
        "config write exact relay line"
    );
    assert_eq!(
        fs::read_to_string(root.join(".contexture/config")).expect("the config text"),
        "record.format: 2\n",
        "the refused write left the configuration unchanged"
    );
    assert_clean(&root);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn configuration_reads_make_no_driver_call_and_an_unreadable_config_refuses_rc2() {
    let _serial = serial();
    let root = base_root("config-read");
    let (seam, driver) = FaultDriver::new();
    let opened = opened_for(&root);
    let edge = edge_for(&root, Some(seam));
    let place = ctx_core::config::ConfigPlace {
        drawer: b".contexture".to_vec(),
        official: Vec::new(),
        modules: Vec::new(),
        extension_modules: Vec::new(),
        driver_dirs: Vec::new(),
        state_names: Vec::new(),
        builtin_modules: Vec::new(),
        reserved_names: Vec::new(),
    };
    let job = Job::ConfigLoad(ConfigLoad {
        caller: Caller::default(),
        place,
        module: b"storage".to_vec(),
        owner: true,
    });
    let seed = vec![Ask::File {
        path: b".contexture/config".to_vec(),
        answer: FileAnswer::Unreadable,
    }];
    let outcome = Loop::new(
        Store::open(&opened, &edge, b"unit"),
        4242,
        Vec::new(),
        short_wait(),
    )
    .run_seeded(&job, seed);
    let r = match outcome {
        Outcome::Refused(r) => r,
        other => panic!("expected a refusal, got {other:?}"),
    };
    assert_eq!(r.code, ERR_STORAGE_READ, "the refusal code");
    assert_eq!(exit_class(&r), 2, "the refusal exit class is 2");
    assert!(
        matches!(
            r.kind,
            RefusalKind::Config {
                kind: ConfigKind::ConfigUnreadable
            }
        ),
        "the configuration read refuses as ConfigUnreadable: {:?}",
        r.kind
    );
    assert_eq!(driver.calls(), 0, "a configuration read calls no driver");
    assert_clean(&root);
    let _ = fs::remove_dir_all(&root);
}
