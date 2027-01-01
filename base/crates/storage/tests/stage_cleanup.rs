//! A batch whose stage cannot be removed when its lock is about to be given back keeps the lock
//! and stage until a later change of the same process settles them, and a second change after the
//! block is gone lands with the stage and lock removed. After the case the process lists read
//! empty and the disk holds no lock, stage, or temp.

#![cfg(test)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use ctx_storage::front::{Admission, EnvPaths, FrontEdge, Opened, OpenedCall};
use ctx_storage::posix::{Answer, Nonce, Sink, Waits};
use ctx_storage::registry::{self, Occupancy};
use ctx_storage::stop::{Stop, StopPoint};
use ctx_storage::sys::{os_bytes, q};

const EMPTY: Occupancy = Occupancy {
    driver_locks: 0,
    batches: 0,
    turns: 0,
    holds: 0,
};

const ALPHA: &[u8] = b"alpha\n";

fn fixed_time(_format: &str) -> Vec<u8> {
    b"20260101-000000".to_vec()
}

fn scratch(label: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("stage-cleanup-{label}"));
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
    let driver = c.join("storage/drivers/posix/driver");
    fs::write(&driver, b"").expect("the core driver file");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&driver, fs::Permissions::from_mode(0o755)).expect("the driver mode");
    }
    root
}

fn short_waits() -> Waits {
    let mut waits = Waits::product();
    waits.lock = std::time::Duration::from_millis(500);
    waits.poll = std::time::Duration::from_millis(5);
    waits.grace = 2;
    waits.release_step = std::time::Duration::from_millis(1);
    waits.test_stop_hold = std::time::Duration::from_millis(80);
    waits.sharing_budget = std::time::Duration::from_millis(20);
    waits.sharing_cap = std::time::Duration::from_millis(5);
    waits
}

fn opened_for(root: &Path, fallback: &Path, waits: Waits) -> Opened {
    let r = os_bytes(root.as_os_str());
    let drawer = q(&[&r, b"/.contexture"]);
    let fb = os_bytes(fallback.as_os_str());
    Opened::new(r, drawer, fb, waits, Vec::new())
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
        driver: None,
    }
}

fn opened_call(opened: &Opened, edge: &FrontEdge, input: &[u8], nonce: u64) -> Answer {
    let argv: Vec<Vec<u8>> = [b"store.batch".to_vec(), b"notes".to_vec()].to_vec();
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
}

#[cfg(unix)]
struct BlockStage {
    stage: PathBuf,
}

#[cfg(unix)]
impl BlockStage {
    fn block(stage: PathBuf) -> Self {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&stage, fs::Permissions::from_mode(0o555)).expect("the stage mode");
        BlockStage { stage }
    }
}

#[cfg(unix)]
impl Drop for BlockStage {
    fn drop(&mut self) {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&self.stage, fs::Permissions::from_mode(0o755));
    }
}

#[cfg(windows)]
struct BlockStage {
    _dir: fs::File,
}

#[cfg(windows)]
impl BlockStage {
    fn block(stage: PathBuf) -> Self {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .custom_flags(0x0200_0000)
            .open(&stage)
            .expect("the stage folder held open");
        BlockStage { _dir: dir }
    }
}

fn block_stage_callback(root: &Path, slot: Arc<Mutex<Option<BlockStage>>>) -> Stop {
    let tmp = root.join(".contexture/tmp");
    Stop::callback(move |point| {
        if point != StopPoint::Committed {
            return;
        }
        let names = stage_names(&tmp);
        assert_eq!(names.len(), 1, "one stage folder stands at Committed");
        let mut held = slot.lock().unwrap_or_else(|e| e.into_inner());
        *held = Some(BlockStage::block(tmp.join(&names[0])));
    })
}

#[test]
fn a_stage_that_cannot_be_removed_keeps_the_lock_until_a_later_change_settles_it() {
    let root = scratch("keeps-lock");
    let fallback = root.join(".contexture/tmp/contexture-fallback");
    let waits = short_waits();
    let opened = opened_for(&root, &fallback, waits);
    let slot = Arc::new(Mutex::new(None));
    let stop = block_stage_callback(&root, Arc::clone(&slot));
    let edge = edge_for(&root, stop);
    let wire = "action=put\nkey=b1\nvalue_b64=YWxwaGEK\n";
    let answer = opened_call(&opened, &edge, wire.as_bytes(), 70);
    assert_eq!(
        answer,
        Answer {
            rc: 0,
            stdout: b"{\"namespace\":\"notes\",\"actions\":1}\n".to_vec(),
            stderr: Vec::new(),
        },
        "the batch lands even though its stage cannot be removed yet"
    );
    assert_eq!(
        fs::read(root.join(".contexture/notes/b1")).expect("b1"),
        ALPHA
    );
    let tmp = root.join(".contexture/tmp");
    assert_eq!(
        stage_names(&tmp).len(),
        1,
        "the undeletable stage still stands"
    );
    assert!(
        tmp.join("locks/store-notes.lock").is_dir(),
        "the lock stays held while the stage stands"
    );
    assert_eq!(
        registry::occupancy(),
        EMPTY,
        "the memory lists are free while the retained lock and stage stand"
    );
    let next_edge = edge_for(&root, Stop::none());
    let next_wire = "action=put\nkey=b2\nvalue_b64=YmV0YQo=\n";
    let blocked_next = opened_call(&opened, &next_edge, next_wire.as_bytes(), 71);
    assert_eq!(
        blocked_next,
        Answer {
            rc: 2,
            stdout: Vec::new(),
            stderr: b"store.batch: error: the stage of the batch a dead writer left in namespace 'notes' cannot be removed (ERR_STORAGE_WRITE)\nstore.batch: error: the batch in namespace 'notes' left a stage that could not be removed; its lock and stage stay held and the next change there tries again (ERR_STORAGE_WRITE)\n".to_vec(),
        },
        "the next change refuses while the stage still cannot be removed"
    );
    assert_eq!(
        stage_names(&tmp).len(),
        1,
        "the blocked stage still stands after the refused change"
    );
    assert!(
        tmp.join("locks/store-notes.lock").is_dir(),
        "the lock stays held after the refused change"
    );
    assert!(
        !root.join(".contexture/notes/b2").exists(),
        "no key lands over the unremoved stage"
    );
    assert_eq!(
        fs::read(root.join(".contexture/notes/b1")).expect("b1"),
        ALPHA
    );
    assert_eq!(registry::occupancy(), EMPTY);
    drop(slot.lock().unwrap_or_else(|e| e.into_inner()).take());
    let next = opened_call(&opened, &next_edge, next_wire.as_bytes(), 72);
    assert_eq!(
        next,
        Answer {
            rc: 0,
            stdout: b"{\"namespace\":\"notes\",\"actions\":1}\n".to_vec(),
            stderr: Vec::new(),
        },
        "the next change settles the stage and lands once the block is gone"
    );
    assert_eq!(
        fs::read(root.join(".contexture/notes/b2")).expect("b2"),
        b"beta\n"
    );
    assert_eq!(
        fs::read(root.join(".contexture/notes/b1")).expect("b1"),
        ALPHA
    );
    assert!(!tmp.join("locks/store-notes.lock").is_dir());
    disk_clean(&root, &fallback);
    let _ = fs::remove_dir_all(&root);
}
