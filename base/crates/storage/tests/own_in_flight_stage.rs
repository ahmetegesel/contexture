//! Recovery beside a live stage of this same process: an own-pid batch stage named by the
//! process's in-flight batch list and holding records refuses with the exact locked line, as a
//! foreign live pid stage holding records does. After the case the process lists read empty and
//! the disk holds no lock, stage, or temp.

#![cfg(test)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

use ctx_storage::front::{Admission, EnvPaths, FrontEdge, Opened, OpenedCall};
use ctx_storage::posix::{Answer, Nonce, Sink, Waits};
use ctx_storage::registry::{self, Occupancy};
use ctx_storage::stop::Stop;
use ctx_storage::sys::{os_bytes, q};
use ctx_storage::text::line_escape;

const EMPTY: Occupancy = Occupancy {
    driver_locks: 0,
    batches: 0,
    turns: 0,
    holds: 0,
};

fn fixed_time(_format: &str) -> Vec<u8> {
    b"20260101-000000".to_vec()
}

fn scratch(label: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("own-in-flight-{label}"));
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

fn short_waits(lock_ms: u64) -> Waits {
    let mut waits = Waits::product();
    waits.lock = std::time::Duration::from_millis(lock_ms);
    waits.poll = std::time::Duration::from_millis(5);
    waits.grace = 2;
    waits.release_step = std::time::Duration::from_millis(1);
    waits.test_stop_hold = std::time::Duration::from_millis(80);
    waits.sharing_budget = std::time::Duration::from_secs(2);
    waits.sharing_cap = std::time::Duration::from_millis(250);
    waits
}

fn opened_for(root: &Path, fallback: &Path, waits: Waits) -> Opened {
    let r = os_bytes(root.as_os_str());
    let drawer = q(&[&r, b"/.contexture"]);
    let fb = os_bytes(fallback.as_os_str());
    Opened::new(r, drawer, fb, waits, Vec::new())
}

fn edge_for(root: &Path) -> FrontEdge {
    let r = os_bytes(root.as_os_str());
    let tmp = q(&[&r, b"/.contexture/tmp"]);
    FrontEdge {
        pwd: r,
        me: b"/no/ctx".to_vec(),
        help: false,
        env_driver: Vec::new(),
        scratch_root: tmp,
        stop: Stop::none(),
        move_token: Vec::new(),
        pid: std::process::id().to_string().into_bytes(),
        start_token: None,
        local_time: fixed_time,
        env_paths: EnvPaths::default(),
        nonce_seed: 4242,
        driver: None,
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

fn plant_stage(
    root: &Path,
    name: &str,
    pid: &[u8],
    recs: &str,
    backups: &[(&str, &[u8])],
) -> PathBuf {
    let stage = root.join(".contexture/tmp").join(name);
    let _ = fs::remove_dir_all(&stage);
    fs::create_dir_all(&stage).expect("the stage folder");
    let mut log = b"posix-batch 1 ".to_vec();
    log.extend_from_slice(pid);
    log.extend_from_slice(b" notes ");
    log.extend_from_slice(&line_escape(&os_bytes(root.as_os_str())));
    log.push(b'\n');
    log.extend_from_slice(recs.as_bytes());
    fs::write(stage.join("log"), log).expect("the stage log");
    for (n, bytes) in backups {
        fs::write(stage.join(n), bytes).expect("the stage backup");
    }
    stage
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

struct LiveChild(Child);

impl Drop for LiveChild {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn live_foreign_child() -> LiveChild {
    #[cfg(unix)]
    let child = Command::new("sleep")
        .arg("30")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("the foreign live helper child");
    #[cfg(windows)]
    let child = Command::new("ping")
        .args(["-n", "31", "127.0.0.1"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("the foreign live helper child");
    LiveChild(child)
}

#[test]
fn own_pid_in_flight_batch_stage_refuses_and_foreign_live_still_refuses() {
    let root = scratch("own");
    let fallback = root.join(".contexture/tmp/contexture-fallback");
    let waits = short_waits(2000);
    let opened = opened_for(&root, &fallback, waits);
    let edge = edge_for(&root);
    fs::write(root.join(".contexture/notes/a1"), b"alpha\n").expect("the stage target");
    let own = std::process::id().to_string().into_bytes();
    let stage = plant_stage(
        &root,
        "store-batch.Live01",
        &own,
        "p bak.1 .contexture/notes/a1\n",
        &[("bak.1", b"old\n")],
    );
    let key = registry::identity(&os_bytes(stage.as_os_str()));
    assert!(registry::claim_batch(&key, registry::change_id()));
    assert!(registry::batch_in_flight(&key));
    let log_before = fs::read(stage.join("log")).expect("the stage log");
    let wire = "action=put\nkey=b1\nvalue_b64=YWxwaGEK\n";
    let answer = opened_call(
        &opened,
        &edge,
        &["store.batch", "notes"],
        wire.as_bytes(),
        77,
    );
    let expect = format!(
        "store.batch: error: the namespace 'notes' holds a batch whose writer pid {} is live but holds no lock, so it is left as it is; retry once that process ends (ERR_STORAGE_LOCKED)\n",
        String::from_utf8_lossy(&own)
    );
    assert_eq!(
        answer,
        Answer {
            rc: 2,
            stdout: Vec::new(),
            stderr: expect.as_bytes().to_vec(),
        },
        "the own-pid in-flight stage with records refuses"
    );
    assert!(
        !root.join(".contexture/notes/b1").exists(),
        "no key lands over the in-flight stage"
    );
    assert_eq!(
        fs::read(root.join(".contexture/notes/a1")).expect("a1"),
        b"alpha\n"
    );
    assert_eq!(
        fs::read(stage.join("log")).expect("the stage log"),
        log_before
    );
    assert_eq!(
        fs::read(stage.join("bak.1")).expect("the stage backup"),
        b"old\n"
    );
    assert_eq!(
        registry::occupancy(),
        Occupancy {
            batches: 1,
            ..EMPTY
        }
    );
    registry::release_batch(&key);
    assert_eq!(registry::occupancy(), EMPTY);
    let _ = fs::remove_dir_all(&stage);
    disk_clean(&root, &fallback);
    let _ = fs::remove_dir_all(&root);

    let root = scratch("foreign");
    let fallback = root.join(".contexture/tmp/contexture-fallback");
    let opened = opened_for(&root, &fallback, waits);
    let edge = edge_for(&root);
    fs::write(root.join(".contexture/notes/a1"), b"alpha\n").expect("the stage target");
    let child = live_foreign_child();
    let foreign = child.0.id().to_string().into_bytes();
    let stage = plant_stage(
        &root,
        "store-batch.Foreign01",
        &foreign,
        "p bak.1 .contexture/notes/a1\n",
        &[("bak.1", b"old\n")],
    );
    let answer = opened_call(
        &opened,
        &edge,
        &["store.batch", "notes"],
        wire.as_bytes(),
        78,
    );
    drop(child);
    assert_eq!(answer.rc, 2);
    let expect = format!(
        "store.batch: error: the namespace 'notes' holds a batch whose writer pid {} is live but holds no lock, so it is left as it is; retry once that process ends (ERR_STORAGE_LOCKED)\n",
        String::from_utf8_lossy(&foreign)
    );
    assert_eq!(answer.stderr, expect.as_bytes());
    assert!(stage.is_dir(), "the foreign live stage stays");
    assert!(!root.join(".contexture/notes/b1").exists());
    assert_eq!(registry::occupancy(), EMPTY);
    let _ = fs::remove_dir_all(&stage);
    disk_clean(&root, &fallback);
    let _ = fs::remove_dir_all(&root);
}
