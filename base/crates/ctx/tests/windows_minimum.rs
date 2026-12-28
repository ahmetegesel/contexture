//! The Windows safety minimum on the hosted runner: the path grammar over drive and UNC roots,
//! the placed names and the drawer entered from a drive path holding a space, a put and a get
//! through the placed resolver, the namespace and configuration locks (a live holder waited on,
//! a reused pid taken at once, and a pid created within the five second slack still live), the
//! storage freeze, the rename retries and the refusal past the budget, liveness with a reused
//! pid, an upward walk ending at a drive root under a timeout, the eight non-resolver upward
//! walks each through its product surface under a timeout, and local time.
// clippy reads the file as test code, so the test allowances cover its helper functions
#![cfg(test)]
#![cfg(windows)]

use std::ffi::OsString;
use std::fs;
use std::io::{Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use ctx_storage::sys;

// Generous against runner scheduling stalls and still far below the 60 s lock wait timeout.
const LOCK_TAKEOVER_BOUND: Duration = Duration::from_secs(15);

fn workspace(name: &str) -> PathBuf {
    let w = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("windows-minimum")
        .join(name);
    let _ = fs::remove_dir_all(&w);
    fs::create_dir_all(&w).unwrap();
    w
}

/// The seven placed storage and data tools of one machine drawer, plus the unit and m
/// declarations. The drawer holds a configuration with the current record.format 2, so the
/// lookup finds it and the format 1 gate never refuses the daily verbs under test; it carries
/// no engine entry, so the drawer reads format 2.
fn place(ws: &Path) {
    let bin = env!("CARGO_BIN_EXE_ctx");
    let ctx = ws.join(".contexture");
    fs::create_dir_all(&ctx).unwrap();
    fs::write(ctx.join("config"), "record.format: 2\n").unwrap();
    for rel in [
        "storage/scripts/driver-resolver.exe",
        "storage/scripts/store-data.exe",
        "storage/scripts/store-clear.exe",
        "storage/scripts/store-move.exe",
        "storage/scripts/driver-behavior.exe",
        "storage/drivers/posix/driver.exe",
        "modules/unit/scripts/data.exe",
    ] {
        let to = ctx.join(rel);
        fs::create_dir_all(to.parent().unwrap()).unwrap();
        fs::copy(bin, &to).unwrap();
    }
    let unit = ctx.join("modules/unit");
    fs::create_dir_all(&unit).unwrap();
    fs::write(
        unit.join("data"),
        "root: .contexture/units\nsuffix: .md\nkey: <unit>/<path...>\n",
    )
    .unwrap();
    let m = ctx.join("modules/m");
    fs::create_dir_all(&m).unwrap();
    fs::write(m.join("data"), "root: data\nsuffix: .md\nkey: <path...>\n").unwrap();
}

/// The running binary, not a copy in the drawer: it finds the machine drawer from its cwd.
fn ctx(ws: &Path) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_ctx"));
    c.current_dir(ws);
    c
}

fn resolver(ws: &Path, args: &[&str], input: &str) -> Output {
    let mut c = Command::new(ws.join(".contexture/storage/scripts/driver-resolver.exe"));
    c.args(args)
        .current_dir(ws)
        .env("CTX_ROOT", ws)
        .env_remove("CTX_DIR")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = c.spawn().unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

/// A process the test ends at will: a ping held for half a minute.
fn holder() -> Child {
    let mut c = Command::new("ping");
    c.args(["-n", "30", "127.0.0.1"])
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    c.spawn().unwrap()
}

fn end(mut c: Child) {
    let _ = c.kill();
    let _ = c.wait();
}

fn lock(ws: &Path, name: &str, pid: u32) -> PathBuf {
    let d = ws.join(".contexture/tmp/locks").join(name);
    fs::create_dir_all(&d).unwrap();
    let p = d.join("pid");
    fs::write(&p, format!("{pid}\n")).unwrap();
    p
}

#[test]
fn root_grammar_over_drive_and_unc_roots() {
    assert_eq!(sys::root_len(b"C:/"), 3);
    assert_eq!(sys::root_len(b"C:/a"), 3);
    assert_eq!(sys::root_len(b"a/b"), 0);
    assert!(sys::is_root(b"C:/"));
    assert_eq!(sys::dirname(b"C:/"), b"C:/".as_slice());
    assert_eq!(sys::dirname(b"C:/a"), b"C:/".as_slice());
    assert_eq!(sys::dirname(b"C:/a/b"), b"C:/a".as_slice());
    assert_eq!(sys::logical(b"C:/a/../b"), b"C:/b".as_slice());
    assert_eq!(sys::logical(b"C:/.."), b"C:/".as_slice());
    assert_eq!(sys::root_len(b"//server/share/"), 15);
    assert!(sys::is_root(b"//server/share/"));
    assert_eq!(
        sys::dirname(b"//server/share/x"),
        b"//server/share/".as_slice()
    );
    assert_eq!(
        sys::logical(b"//server/share/a/../b"),
        b"//server/share/b".as_slice()
    );
    assert_eq!(
        sys::base_name(&OsString::from("C:\\ws\\.contexture\\ctx.exe")),
        b"ctx".as_slice()
    );
    assert_eq!(
        sys::base_name(&OsString::from("C:\\ws\\CTX.EXE")),
        b"CTX".as_slice()
    );
    assert_eq!(
        sys::placed(b"C:/ws/.contexture/ctx"),
        b"C:/ws/.contexture/ctx.exe".as_slice()
    );
    let w = workspace("enter");
    let b = sys::os_bytes(w.as_os_str());
    fs::create_dir_all(w.join("sub")).unwrap();
    assert_eq!(sys::enter(&b), Some(b.clone()));
    assert_eq!(sys::enter(&sys::q(&[&b, b"/sub/.."])), Some(b.clone()));
    assert_eq!(sys::enter(b"C:/"), Some(b"C:/".to_vec()));
    // the drive grammar: a drive-relative and a device shape never enter, a configuration path
    // decodes to the one spelling, and the writable test reads the folder's right, not existence
    assert_eq!(sys::bad_path(b"C:work"), Some(sys::BadPath::DriveRelative));
    assert_eq!(sys::enter(b"C:work"), None);
    assert_eq!(sys::enter(b"//./C:/x"), None);
    assert_eq!(sys::enter(b"GlobalRoot/Device/HarddiskVolume1"), None);
    assert_eq!(sys::enter(b"//??/C:/x"), None);
    assert_eq!(sys::decode_path(b"C:\\ws\\x"), b"C:/ws/x".to_vec());
    assert!(sys::writable(&b));
    assert!(!sys::writable(&sys::q(&[&b, b"/absent"])));
}

#[test]
fn a_junction_reads_as_a_reparse_point() {
    let w = workspace("junction");
    let target = w.join("target");
    fs::create_dir_all(&target).unwrap();
    let link = w.join("junction");
    let o = Command::new("cmd")
        .args([
            "/C",
            "mklink",
            "/J",
            link.to_str().unwrap(),
            target.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let b = sys::os_bytes(link.as_os_str());
    // std reads a junction as a symlink too; the reparse attribute is the one test that names
    // every link shape the init guards must refuse
    assert!(sys::is_reparse(&b), "the reparse attribute names it");
    assert!(!sys::is_reparse(&sys::os_bytes(target.as_os_str())));
}

// The probe asks a folder for FILE_ADD_FILE, which a token holding an enabled restore privilege is
// granted past an explicit deny. The hosted runner runs as an administrator, so the case can show
// the deny is set and not that the probe reads it there; the storage audit (F18) and phase D's
// hosted proof own the probe. The ACL and the probe answer are printed on a failure.
#[ignore = "the hosted runner's administrator token is granted FILE_ADD_FILE past an explicit Everyone deny through its restore privilege; the storage audit (F18) owns the probe"]
#[test]
fn a_folder_denied_write_reads_unwritable() {
    let w = workspace("writable");
    let b = sys::os_bytes(w.as_os_str());
    assert!(sys::writable(&b));
    // the inherited allow from the parent temp folder would answer the access check before the
    // deny on some hosts, so the case leaves one deny for every token as the folder's only ACE
    let o = Command::new("icacls")
        .args([
            w.to_str().unwrap(),
            "/inheritance:r",
            "/deny",
            "*S-1-1-0:(W)",
        ])
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&o.stdout);
    assert!(o.status.success(), "{said}");
    assert!(said.contains("Successfully processed 1 file"), "{said}");
    let acl = Command::new("icacls")
        .arg(w.to_str().unwrap())
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    assert!(
        !sys::writable(&b),
        "a denied write is not writable\n{said}\n{acl}"
    );
}

#[test]
fn a_drive_relative_ctx_dir_is_refused_naming_its_absolute_form() {
    let w = workspace("ctxdir-shape");
    place(&w);
    let o = Command::new(env!("CARGO_BIN_EXE_ctx"))
        .args(["unit", "list"])
        .current_dir(&w)
        .env("CTX_DIR", "C:work")
        .output()
        .unwrap();
    assert_eq!(
        o.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let e = String::from_utf8_lossy(&o.stderr);
    assert!(e.contains("CTX_DIR"), "{e}");
    assert!(e.contains("C:/work"), "{e}");
    assert!(e.contains("ERR_INVALID_ARGUMENT"), "{e}");
}

#[test]
fn migrate_refuses_a_runtime_anchor_past_the_child_start_limit() {
    let base = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("windows-minimum");
    let b = sys::os_bytes(base.as_os_str());
    assert!(
        b.len() < 240,
        "the case needs headroom under the limit, the base is {} characters",
        b.len()
    );
    let name_len = 245 - b.len() - 1;
    let root = base.join("f".repeat(name_len));
    fs::create_dir_all(root.join(".contexture")).unwrap();
    // record.format 1: the case tests ctx migrate --dry-run, so it keeps the old format it
    // migrates from.
    fs::write(root.join(".contexture/config"), "record.format: 1\n").unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_ctx"))
        .args(["migrate", "--dry-run"])
        .current_dir(&root)
        .env_remove("CTX_DIR")
        .env_remove("CTX_ROOT")
        .output()
        .unwrap();
    assert_eq!(
        o.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let e = String::from_utf8_lossy(&o.stderr);
    assert!(e.contains("the runtime anchor"), "{e}");
    assert!(e.contains("child-start limit of 259"), "{e}");
}

#[test]
fn local_time_reads_a_dated_stamp() {
    let stamp = sys::local_time("%Y%m%d-%H%M%S");
    assert_eq!(stamp.len(), 15, "{}", String::from_utf8_lossy(&stamp));
    assert_eq!(stamp[8], b'-');
    assert!(stamp
        .iter()
        .enumerate()
        .all(|(i, c)| (i == 8 && *c == b'-') || c.is_ascii_digit()));
    let day = sys::local_time("%Y-%m-%d");
    assert_eq!(day.len(), 10);
    assert_eq!((day[4], day[7]), (b'-', b'-'));
    let epoch = String::from_utf8(sys::local_time("%s"))
        .unwrap()
        .parse::<u64>()
        .unwrap();
    // The universal epoch, not the local clock's fields rendered as seconds: a local offset
    // answer is hours away from now and reads red here.
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs();
    assert!(
        epoch.abs_diff(now) <= 5,
        "local_time(\"%s\") gave {epoch}, universal now is {now}"
    );
}

#[test]
fn the_running_ctx_enters_a_drawer_from_a_path_holding_a_space() {
    let w = workspace("a b");
    place(&w);
    let o = ctx(&w).args(["unit", "list"]).output().unwrap();
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&o.stdout), "no units yet\n");
}

#[test]
fn a_placed_put_and_get_answer() {
    let w = workspace("put-get");
    place(&w);
    let o = resolver(&w, &["store.put", "m", "x/q"], "q\n");
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert_eq!(fs::read(w.join("data/x/q.md")).unwrap(), b"q\n".to_vec());
    let o = resolver(&w, &["store.get", "m", "x/q"], "");
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert_eq!(o.stdout, b"q\n".to_vec());
    assert!(
        !w.join(".contexture/tmp/driver-verdicts").exists(),
        "the core posix driver skips the handshake"
    );
}

#[test]
fn a_live_namespace_lock_is_waited_on_and_taken_over_at_its_holders_end() {
    let w = workspace("lock-live");
    place(&w);
    let live = holder();
    lock(&w, "store-m.lock", live.id());
    let mut c = Command::new(w.join(".contexture/storage/scripts/driver-resolver.exe"));
    c.args(["store.put", "m", "z/q"])
        .current_dir(&w)
        .env("CTX_ROOT", &w)
        .env_remove("CTX_DIR")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut put = c.spawn().unwrap();
    put.stdin.take().unwrap().write_all(b"q\n").unwrap();
    std::thread::sleep(Duration::from_millis(300));
    let t = Instant::now();
    end(live);
    let o = put.wait_with_output().unwrap();
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert!(
        t.elapsed() < LOCK_TAKEOVER_BOUND,
        "the put took {:?} past the holder's end",
        t.elapsed()
    );
    assert_eq!(fs::read(w.join("data/z/q.md")).unwrap(), b"q\n".to_vec());
}

#[test]
fn a_lock_naming_a_process_created_within_the_slack_is_waited_on() {
    let w = workspace("lock-slack");
    place(&w);
    let live = holder();
    let pid = lock(&w, "store-m.lock", live.id());
    let old = SystemTime::now() - Duration::from_secs(1);
    fs::OpenOptions::new()
        .write(true)
        .open(&pid)
        .unwrap()
        .set_modified(old)
        .unwrap();
    let mut c = Command::new(w.join(".contexture/storage/scripts/driver-resolver.exe"));
    c.args(["store.put", "m", "z/q"])
        .current_dir(&w)
        .env("CTX_ROOT", &w)
        .env_remove("CTX_DIR")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut put = c.spawn().unwrap();
    put.stdin.take().unwrap().write_all(b"q\n").unwrap();
    std::thread::sleep(Duration::from_millis(300));
    assert!(
        !w.join("data/z/q.md").exists(),
        "a live holder inside the slack is not taken over"
    );
    let t = Instant::now();
    end(live);
    let o = put.wait_with_output().unwrap();
    let elapsed = t.elapsed();
    let line = format!(
        "windows_minimum timing: a_lock_naming_a_process_created_within_the_slack_is_waited_on elapsed={} ms\n",
        elapsed.as_millis()
    );
    let _ = std::io::stderr().write_all(line.as_bytes());
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert!(
        elapsed < LOCK_TAKEOVER_BOUND,
        "the put took {:?} past the holder's end",
        elapsed
    );
    assert_eq!(fs::read(w.join("data/z/q.md")).unwrap(), b"q\n".to_vec());
}

#[test]
fn a_lock_naming_a_process_created_after_its_file_is_taken_at_once() {
    let w = workspace("lock-reused");
    place(&w);
    let live = holder();
    let pid = lock(&w, "store-m.lock", live.id());
    let old = SystemTime::now() - Duration::from_secs(10);
    fs::OpenOptions::new()
        .write(true)
        .open(&pid)
        .unwrap()
        .set_modified(old)
        .unwrap();
    let t = Instant::now();
    let o = resolver(&w, &["store.put", "m", "z/q"], "q\n");
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert!(
        t.elapsed() < LOCK_TAKEOVER_BOUND,
        "a reused pid was waited on {:?}",
        t.elapsed()
    );
    assert_eq!(fs::read(w.join("data/z/q.md")).unwrap(), b"q\n".to_vec());
    end(live);
}

#[test]
fn a_live_configuration_lock_is_waited_on_and_taken_over_at_its_holders_end() {
    let w = workspace("config-lock");
    place(&w);
    let live = holder();
    lock(&w, "config.lock", live.id());
    let mut cmd = ctx(&w);
    cmd.args(["search", "config", "set", "timeout", "11"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let c = cmd.spawn().unwrap();
    std::thread::sleep(Duration::from_millis(300));
    let t = Instant::now();
    end(live);
    let o = c.wait_with_output().unwrap();
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert!(
        t.elapsed() < LOCK_TAKEOVER_BOUND,
        "the write took {:?} past the holder's end",
        t.elapsed()
    );
    assert_eq!(
        fs::read_to_string(w.join(".contexture/config")).unwrap(),
        "record.format: 2\nsearch.timeout: 11\n"
    );
}

#[test]
fn a_configuration_lock_naming_a_process_created_within_the_slack_is_waited_on() {
    let w = workspace("config-slack");
    place(&w);
    let live = holder();
    let pid = lock(&w, "config.lock", live.id());
    let old = SystemTime::now() - Duration::from_secs(1);
    fs::OpenOptions::new()
        .write(true)
        .open(&pid)
        .unwrap()
        .set_modified(old)
        .unwrap();
    let mut cmd = ctx(&w);
    cmd.args(["search", "config", "set", "timeout", "11"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let c = cmd.spawn().unwrap();
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(
        fs::read_to_string(w.join(".contexture/config")).unwrap(),
        "record.format: 2\n",
        "a live holder inside the slack is not taken over"
    );
    let t = Instant::now();
    end(live);
    let o = c.wait_with_output().unwrap();
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert!(
        t.elapsed() < LOCK_TAKEOVER_BOUND,
        "the write took {:?} past the holder's end",
        t.elapsed()
    );
    assert_eq!(
        fs::read_to_string(w.join(".contexture/config")).unwrap(),
        "record.format: 2\nsearch.timeout: 11\n"
    );
}

#[test]
fn a_configuration_lock_naming_a_process_created_after_its_file_is_taken_at_once() {
    let w = workspace("config-reused");
    place(&w);
    let live = holder();
    let pid = lock(&w, "config.lock", live.id());
    let old = SystemTime::now() - Duration::from_secs(10);
    fs::OpenOptions::new()
        .write(true)
        .open(&pid)
        .unwrap()
        .set_modified(old)
        .unwrap();
    let t = Instant::now();
    let o = ctx(&w)
        .args(["search", "config", "set", "timeout", "11"])
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert!(
        t.elapsed() < LOCK_TAKEOVER_BOUND,
        "a reused pid was waited on {:?}",
        t.elapsed()
    );
    assert_eq!(
        fs::read_to_string(w.join(".contexture/config")).unwrap(),
        "record.format: 2\nsearch.timeout: 11\n"
    );
    end(live);
}

#[test]
fn move_freeze_refuses_a_dead_holder_and_takes_a_live_one() {
    let w = workspace("move-freeze");
    place(&w);
    let o = resolver(
        &w,
        &["--driver=posix", "move-freeze", "99999999", "posix"],
        "",
    );
    assert_eq!(o.status.code(), Some(1));
    assert!(
        String::from_utf8_lossy(&o.stderr).contains("names no live process"),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let live = holder();
    let pid = live.id().to_string();
    let o = resolver(&w, &["--driver=posix", "move-freeze", &pid, "posix"], "");
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert!(w.join(".contexture/tmp/locks/storage-moving/pid").is_file());
    let o = resolver(&w, &["--driver=posix", "move-release", &pid], "");
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert!(!w.join(".contexture/tmp/locks/storage-moving").exists());
    end(live);
}

#[test]
fn a_rename_onto_a_held_file_lands_after_the_hold_ends() {
    let w = workspace("replace-short");
    place(&w);
    assert_eq!(
        resolver(&w, &["store.put", "m", "x/q"], "old\n")
            .status
            .code(),
        Some(0)
    );
    let held = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(w.join("data/x/q.md"))
        .unwrap();
    let mut c = Command::new(w.join(".contexture/storage/scripts/driver-resolver.exe"));
    c.args(["store.put", "m", "x/q"])
        .current_dir(&w)
        .env("CTX_ROOT", &w)
        .env_remove("CTX_DIR")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut put = c.spawn().unwrap();
    put.stdin.take().unwrap().write_all(b"new\n").unwrap();
    std::thread::sleep(Duration::from_millis(300));
    drop(held);
    let o = put.wait_with_output().unwrap();
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert_eq!(fs::read(w.join("data/x/q.md")).unwrap(), b"new\n".to_vec());
}

#[test]
fn a_rename_onto_a_file_held_past_the_budget_refuses_with_the_old_value() {
    let w = workspace("replace-long");
    place(&w);
    assert_eq!(
        resolver(&w, &["store.put", "m", "x/q"], "old\n")
            .status
            .code(),
        Some(0)
    );
    let held = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(w.join("data/x/q.md"))
        .unwrap();
    let mut c = Command::new(w.join(".contexture/storage/scripts/driver-resolver.exe"));
    c.args(["store.put", "m", "x/q"])
        .current_dir(&w)
        .env("CTX_ROOT", &w)
        .env_remove("CTX_DIR")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut put = c.spawn().unwrap();
    put.stdin.take().unwrap().write_all(b"new\n").unwrap();
    std::thread::sleep(Duration::from_millis(2600));
    let o = put.wait_with_output().unwrap();
    assert_eq!(
        o.status.code(),
        Some(2),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    drop(held);
    assert_eq!(
        fs::read(w.join("data/x/q.md")).unwrap(),
        b"old\n".to_vec(),
        "the old value stays whole"
    );
}

#[test]
fn alive_since_tells_a_reused_pid_off_by_the_file_it_names() {
    let w = workspace("alive");
    let live = holder();
    let f = w.join("writer.pid");
    fs::write(&f, format!("{}\n", live.id())).unwrap();
    assert!(
        sys::alive_since(
            live.id().to_string().as_bytes(),
            &sys::os_bytes(f.as_os_str())
        ),
        "a fresh file names its live writer"
    );
    fs::OpenOptions::new()
        .write(true)
        .open(&f)
        .unwrap()
        .set_modified(SystemTime::now() - Duration::from_secs(1))
        .unwrap();
    assert!(
        sys::alive_since(
            live.id().to_string().as_bytes(),
            &sys::os_bytes(f.as_os_str())
        ),
        "a process created within the five seconds still names its writer"
    );
    fs::OpenOptions::new()
        .write(true)
        .open(&f)
        .unwrap()
        .set_modified(SystemTime::now() - Duration::from_secs(10))
        .unwrap();
    assert!(
        sys::alive(live.id().to_string().as_bytes()),
        "the process is still alive"
    );
    assert!(
        !sys::alive_since(
            live.id().to_string().as_bytes(),
            &sys::os_bytes(f.as_os_str())
        ),
        "a process created ten seconds after the file is a reused pid"
    );
    let dead = {
        let mut c = Command::new(env!("CARGO_BIN_EXE_ctx"));
        c.arg("--version")
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let mut c = c.spawn().unwrap();
        let pid = c.id();
        c.wait().unwrap();
        pid
    };
    assert!(!sys::alive(dead.to_string().as_bytes()));
    end(live);
}

#[test]
fn an_upward_walk_ends_at_a_drive_root() {
    let dir = std::env::temp_dir().join(format!("ctx-no-drawer-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let exe = dir.join("driver-resolver.exe");
    fs::copy(env!("CARGO_BIN_EXE_ctx"), &exe).unwrap();
    let mut c = Command::new(&exe);
    c.current_dir(&dir)
        .env_remove("CTX_DIR")
        .env_remove("CTX_ROOT")
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    let mut child = c.spawn().unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            let mut err = String::new();
            child
                .stderr
                .take()
                .unwrap()
                .read_to_string(&mut err)
                .unwrap();
            assert_eq!(status.code(), Some(1), "{err}");
            assert!(err.contains("no drawer found from"), "{err}");
            assert!(err.contains("run ctx init to set up a workspace"), "{err}");
            break;
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("the upward walk did not end at the drive root");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = fs::remove_dir_all(&dir);
}

/// One case's deadline: the walk's child ends within the bound, or it is killed and the case
/// fails. A walk that does not stop at a drive root hangs here instead of escaping the tree.
fn finish(mut child: Child, bound: Duration) -> Result<Output, ()> {
    let deadline = Instant::now() + bound;
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            let mut stdout = Vec::new();
            let mut stderr = Vec::new();
            if let Some(mut o) = child.stdout.take() {
                o.read_to_end(&mut stdout).unwrap();
            }
            if let Some(mut e) = child.stderr.take() {
                e.read_to_end(&mut stderr).unwrap();
            }
            return Ok(Output {
                status,
                stdout,
                stderr,
            });
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            return Err(());
        }
        std::thread::sleep(Duration::from_millis(25));
    }
}

/// A scratch folder outside every drawer: under the system temp, never under the checkout, so
/// the walk from it climbs to the drive root with no `.contexture` on the way.
fn walk_scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ctx-walk-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// One substituted drive whose root is the workspace: `X:/` and the workspace root are the same
/// folder, so each walk's climb ends at a drive root.
struct Drive {
    letter: char,
    real: PathBuf,
}

impl Drive {
    fn root(&self) -> PathBuf {
        PathBuf::from(format!("{}:/", self.letter))
    }
}

impl Drop for Drive {
    fn drop(&mut self) {
        let _ = Command::new("subst")
            .arg(format!("{}:", self.letter))
            .arg("/D")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let _ = fs::remove_dir_all(&self.real);
    }
}

static DRIVE_LOCK: Mutex<()> = Mutex::new(());

/// Map a free drive letter to a fresh folder and seed that folder as the workspace at its root:
/// the machine drawer's seven tools, the unit and module data files, and the core law source.
fn drive_workspace(name: &str) -> (std::sync::MutexGuard<'static, ()>, Drive) {
    let guard = DRIVE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let real = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("windows-minimum")
        .join(format!("{name}-drive"));
    let _ = fs::remove_dir_all(&real);
    fs::create_dir_all(&real).unwrap();
    for letter in ['X', 'W', 'Y', 'Z', 'V', 'U', 'T', 'S'] {
        let _ = Command::new("subst")
            .arg(format!("{letter}:"))
            .arg("/D")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let ok = Command::new("subst")
            .arg(format!("{letter}:"))
            .arg(&real)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if ok {
            let d = Drive { letter, real };
            place(&d.root());
            seed_law(&d.root());
            seed_store(&d.root());
            return (guard, d);
        }
    }
    panic!("no free drive letter for the walk case");
}

/// The core law source the installer's compose reads, so a hand built drawer can install and
/// uninstall an extension without `ctx init`.
fn seed_law(root: &Path) {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.contexture/laws/core.md");
    let dst = root.join(".contexture/laws/core.md");
    fs::create_dir_all(dst.parent().unwrap()).unwrap();
    fs::copy(&src, &dst).unwrap();
}

/// The store module's namespace declaration, so an install or uninstall finds the store scan.
fn seed_store(root: &Path) {
    let d = root.join(".contexture/modules/store");
    fs::create_dir_all(&d).unwrap();
    fs::write(
        d.join("data"),
        "root: .contexture/store\nkey: <container>/<id>\n",
    )
    .unwrap();
}

/// Start a child whose stdin is the input, then close it, with both streams piped.
fn spawn_with(c: &mut Command, input: &[u8]) -> Child {
    c.stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = c.spawn().unwrap();
    let mut stdin = child.stdin.take().unwrap();
    if !input.is_empty() {
        stdin.write_all(input).unwrap();
    }
    drop(stdin);
    child
}

/// A driver install runs the storage core's behavior test, whose own bound is 60 s; the case
/// gives the install twice that before the deadline kills it.
const DRIVER_INSTALL_BOUND: Duration = Duration::from_secs(120);

/// Run the binary in a workspace under the case's deadline.
fn run_ctx(ws: &Path, args: &[&str], bound: Duration) -> Output {
    let mut c = Command::new(env!("CARGO_BIN_EXE_ctx"));
    c.args(args)
        .current_dir(ws)
        .env_remove("CTX_DIR")
        .env_remove("CTX_ROOT")
        .env_remove("CTX_CEILING_DIRECTORIES")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    finish(c.spawn().unwrap(), bound).expect("the ctx case ended within its deadline")
}

/// The walk extension fixture: one feature extension holding a module part with a copied
/// program, and the named stale file on request. The install and uninstall prune walks work on
/// it at the current record format; no driver extension is involved.
fn walk_extension(dir: &Path, version: &str, stale: bool) {
    let _ = fs::remove_dir_all(dir);
    let part = dir.join(".contexture/extensions/modules/walk");
    fs::create_dir_all(&part).unwrap();
    fs::write(
        dir.join("manifest"),
        format!(
            "# summary: the walk extension fixture\n# version: {version}\n# kind: feature\n# part: module modules/walk\n"
        ),
    )
    .unwrap();
    fs::copy(env!("CARGO_BIN_EXE_ctx"), part.join("walk.exe")).unwrap();
    if stale {
        fs::create_dir_all(part.join("sub")).unwrap();
        fs::write(part.join("sub/old.txt"), "stale\n").unwrap();
    }
}

/// The plant: a test seam that walks without `is_root` and without the `dirname(p) == p` stop.
/// It spins at the case's drive root; the same deadline that guards the product case kills it.
/// Each walk case runs it first, so the case's instrument is proven to see a non-stopping walk.
fn plant_walk_without_the_root_stop(start: &Path) {
    let mut c = Command::new(std::env::current_exe().unwrap());
    c.args([
        "--ignored",
        "--exact",
        "a_walk_body_without_the_root_stop",
        "--nocapture",
    ])
    .env("CTX_WALK_PLANT_START", start)
    .stdin(Stdio::null())
    .stdout(Stdio::null())
    .stderr(Stdio::null());
    let child = c.spawn().unwrap();
    assert!(
        finish(child, Duration::from_secs(1)).is_err(),
        "a walk body without the root stop must not end"
    );
}

/// The planted walk body, run only by `plant_walk_without_the_root_stop`; it never returns.
#[test]
#[ignore]
fn a_walk_body_without_the_root_stop() {
    let start = std::env::var_os("CTX_WALK_PLANT_START").expect("the plant start");
    let mut cur = sys::os_bytes(start.as_os_str());
    loop {
        cur = sys::dirname(&cur);
    }
}

#[test]
fn the_config_walk_ends_at_a_drive_root() {
    let dir = walk_scratch("config");
    plant_walk_without_the_root_stop(&dir);
    let mut c = Command::new(env!("CARGO_BIN_EXE_ctx"));
    c.args(["config", "load"])
        .current_dir(&dir)
        .env_remove("CTX_DIR")
        .env_remove("CTX_ROOT")
        .env_remove("CTX_CEILING_DIRECTORIES")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let o = finish(c.spawn().unwrap(), Duration::from_secs(5))
        .expect("the config drawer walk ended at the drive root");
    assert_eq!(
        o.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("no drawer found from"), "{err}");
    assert!(err.contains("run ctx init to set up a workspace"), "{err}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_posix_driver_walk_ends_at_a_drive_root() {
    let dir = walk_scratch("driver");
    plant_walk_without_the_root_stop(&dir);
    let exe = dir.join("driver.exe");
    fs::copy(env!("CARGO_BIN_EXE_ctx"), &exe).unwrap();
    let mut c = Command::new(&exe);
    c.args(["store.get", "m", "k"])
        .current_dir(&dir)
        .env_remove("CTX_DIR")
        .env_remove("CTX_ROOT")
        .env_remove("CTX_CEILING_DIRECTORIES")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let o = finish(c.spawn().unwrap(), Duration::from_secs(5))
        .expect("the posix driver's workspace walk ended at the drive root");
    assert_eq!(
        o.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("no drawer found from"), "{err}");
    assert!(err.contains("run ctx init to set up a workspace"), "{err}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_posix_unlock_walk_ends_at_a_drive_root() {
    let (_serial, d) = drive_workspace("unlock");
    let ws = d.root();
    fs::create_dir_all(ws.join("sub")).unwrap();
    plant_walk_without_the_root_stop(&ws);
    let mut c = Command::new(ws.join(".contexture/storage/drivers/posix/driver.exe"));
    c.args(["store.put", "m", "k"])
        .current_dir(ws.join("sub"))
        .env_remove("CTX_DIR")
        .env_remove("CTX_ROOT")
        .env_remove("CTX_CEILING_DIRECTORIES");
    let child = spawn_with(&mut c, b"v\n");
    let o = finish(child, Duration::from_secs(10))
        .expect("the posix unlock walk ended at the drive root");
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert_eq!(fs::read(ws.join("data/k.md")).unwrap(), b"v\n".to_vec());
    assert!(
        !ws.join(".contexture/tmp/locks/store-m.lock").exists(),
        "the unlock gave the namespace lock back"
    );
}

#[test]
fn the_gate_declaration_walk_ends_at_a_drive_root() {
    let (_serial, d) = drive_workspace("gate");
    let ws = d.root();
    fs::create_dir_all(ws.join("sub")).unwrap();
    plant_walk_without_the_root_stop(&ws);
    let mut c = Command::new(ws.join(".contexture/storage/scripts/driver-resolver.exe"));
    // m declares suffix .md and key <path...>, so a.md/b is refused only when the declaration
    // at the drive root is read; a walk that falls back to the sub folder accepts it.
    c.args(["store.put", "m", "a.md/b"])
        .current_dir(ws.join("sub"))
        .env_remove("CTX_DIR")
        .env_remove("CTX_ROOT")
        .env_remove("CTX_CEILING_DIRECTORIES");
    let child = spawn_with(&mut c, b"v\n");
    let o = finish(child, Duration::from_secs(10))
        .expect("the gate declaration walk ended at the drive root");
    assert_eq!(
        o.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let err = String::from_utf8_lossy(&o.stderr);
    assert!(err.contains("malformed key 'a.md/b'"), "{err}");
    assert!(
        !ws.join("data/a.md/b.md").exists(),
        "a refused key writes nothing"
    );
}

#[test]
fn the_store_data_walk_ends_at_a_drive_root() {
    let dir = walk_scratch("store-data");
    plant_walk_without_the_root_stop(&dir);
    let exe = dir.join("store-data.exe");
    fs::copy(env!("CARGO_BIN_EXE_ctx"), &exe).unwrap();
    let mut c = Command::new(&exe);
    c.args(["m"])
        .current_dir(&dir)
        .env_remove("CTX_STORE_WORKSPACE")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let o = finish(c.spawn().unwrap(), Duration::from_secs(5))
        .expect("the data reader's workspace walk ended at the drive root");
    assert_eq!(
        o.status.code(),
        Some(2),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert!(
        String::from_utf8_lossy(&o.stderr).contains("no module drawer at the workspace root"),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let _ = fs::remove_dir_all(&dir);

    // The same walk from a sub folder must test the drive root's .contexture before it stops,
    // so the data reader finds m instead of falling back to the sub folder.
    let (_serial, d) = drive_workspace("store-data-root");
    let ws = d.root();
    fs::create_dir_all(ws.join("sub")).unwrap();
    let mut c = Command::new(ws.join(".contexture/storage/scripts/store-data.exe"));
    c.args(["m"])
        .current_dir(ws.join("sub"))
        .env_remove("CTX_STORE_WORKSPACE")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let o = finish(c.spawn().unwrap(), Duration::from_secs(5))
        .expect("the data reader's drive-root drawer walk ended");
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let out = String::from_utf8_lossy(&o.stdout);
    assert!(out.starts_with("m\ndata\n.md\n<path...>\n"), "{out}");
    assert!(out.contains(".contexture/modules/m/data"), "{out}");
}

#[test]
fn the_tool_workspace_walk_ends_at_a_drive_root() {
    let dir = walk_scratch("tool");
    plant_walk_without_the_root_stop(&dir);
    for name in ["store-clear.exe", "driver-resolver.exe"] {
        fs::copy(env!("CARGO_BIN_EXE_ctx"), dir.join(name)).unwrap();
    }
    let mut c = Command::new(dir.join("store-clear.exe"));
    c.args(["count", "m"])
        .current_dir(&dir)
        .env_remove("CTX_DIR")
        .env_remove("CTX_ROOT")
        .env_remove("CTX_CEILING_DIRECTORIES")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let o = finish(c.spawn().unwrap(), Duration::from_secs(5))
        .expect("the storage tool's workspace walk ended at the drive root");
    assert_eq!(
        o.status.code(),
        Some(2),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert!(
        String::from_utf8_lossy(&o.stderr).contains("no workspace drawer above the working folder"),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_install_prune_walk_ends_at_a_drive_root() {
    let (_serial, d) = drive_workspace("install");
    let ws = d.root();
    plant_walk_without_the_root_stop(&ws);
    let fixture = walk_scratch("install-pkg").join("walkdrv");
    walk_extension(&fixture, "1.0.0", true);
    let o = run_ctx(
        &ws,
        &["extension", "install", fixture.to_str().unwrap()],
        DRIVER_INSTALL_BOUND,
    );
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let sub = ws.join(".contexture/extensions/modules/walk/sub");
    assert!(sub.exists(), "the first install carries the stale folder");
    walk_extension(&fixture, "1.1.0", false);
    let o = run_ctx(
        &ws,
        &["extension", "install", fixture.to_str().unwrap()],
        DRIVER_INSTALL_BOUND,
    );
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert!(
        !sub.exists(),
        "the install prune removed the emptied stale folder"
    );
    assert!(
        ws.join(".contexture/extensions/modules/walk/walk.exe")
            .exists(),
        "the extension part stays"
    );
    assert!(
        ws.join(".contexture/extensions").is_dir(),
        "the prune stops at the extension root"
    );
}

/// The storage core's behavior test run directly on the fixture part in the substituted-drive
/// workspace, with its test seam on: a refusal names the resolver's exact answer and the
/// expected driver path in this case's failure, where the install's own message leaves a
/// path-naming reason out.
#[test]
fn the_behavior_diagnostic_names_the_driver_paths() {
    let (_serial, d) = drive_workspace("behavior");
    let ws = d.root();
    let part = ws.join("candidate/walk");
    fs::create_dir_all(&part).unwrap();
    fs::copy(env!("CARGO_BIN_EXE_ctx"), part.join("driver.exe")).unwrap();
    let part = part.to_string_lossy().replace('\\', "/");
    let mut c = Command::new(ws.join(".contexture/storage/scripts/driver-behavior.exe"));
    c.arg(&part)
        .current_dir(&ws)
        .env_remove("CTX_DIR")
        .env_remove("CTX_CEILING_DIRECTORIES")
        .env("CTX_ROOT", &ws)
        .env("CTX_BEHAVIOR_DEBUG", "1")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let o = finish(c.spawn().unwrap(), DRIVER_INSTALL_BOUND)
        .expect("the behavior diagnostic ended within its deadline");
    let out = String::from_utf8_lossy(&o.stdout);
    let err = String::from_utf8_lossy(&o.stderr);
    assert_eq!(
        o.status.code(),
        Some(0),
        "the behavior test refused at the drive root:\nstdout:\n{out}\nstderr:\n{err}"
    );
}

#[test]
fn the_uninstall_prune_walk_ends_at_a_drive_root() {
    let (_serial, d) = drive_workspace("uninstall");
    let ws = d.root();
    plant_walk_without_the_root_stop(&ws);
    let fixture = walk_scratch("uninstall-pkg").join("walkdrv");
    walk_extension(&fixture, "1.0.0", false);
    let o = run_ctx(
        &ws,
        &["extension", "install", fixture.to_str().unwrap()],
        DRIVER_INSTALL_BOUND,
    );
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let walk = ws.join(".contexture/extensions/modules/walk");
    assert!(
        walk.exists(),
        "the extension part stands before the uninstall"
    );
    let o = run_ctx(
        &ws,
        &["extension", "uninstall", "walkdrv", "--keep-data"],
        Duration::from_secs(10),
    );
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert!(
        !walk.exists(),
        "the uninstall prune removed the emptied extension folders"
    );
    assert!(
        ws.join(".contexture/extensions").is_dir(),
        "the prune stops at the extension root, never a byte-past spelling of it"
    );
}

#[test]
fn a_unc_drawer_enters_where_the_runner_reaches_one() {
    let base = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("windows-minimum")
        .join("unc");
    let b = sys::os_bytes(base.as_os_str());
    if b.len() < 3 || b[0] != b'C' || b[1] != b':' || b[2] != b'/' {
        return;
    }
    let rest = String::from_utf8_lossy(&b[3..]).replace('/', "\\");
    let unc = PathBuf::from(format!(r"\\localhost\C$\{rest}"));
    if fs::create_dir_all(unc.join(".contexture")).is_err() {
        return;
    }
    let w = unc;
    place(&w);
    assert!(
        sys::enter(&sys::os_bytes(w.as_os_str())).is_some(),
        "a UNC drawer enters"
    );
    let o = ctx(&w).args(["unit", "list"]).output().unwrap();
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&o.stdout), "no units yet\n");
}

/// The module m with a module file, a help file per command, and the scripts given, so
/// ctx m <command> dispatches to each.
fn module_scripts(ws: &Path, files: &[(&str, &str, &str)]) {
    let m = ws.join(".contexture/modules/m");
    fs::create_dir_all(m.join("scripts")).unwrap();
    fs::create_dir_all(m.join("help")).unwrap();
    let mut manifest = String::from("# summary: the Windows script cases\n");
    for (command, script, body) in files {
        manifest.push_str(&format!("# command: {command} scripts/{script}\n"));
        fs::write(m.join("scripts").join(script), body).unwrap();
        fs::write(
            m.join("help").join(command),
            format!("summary: the {command} verb\n"),
        )
        .unwrap();
    }
    fs::write(m.join("module"), manifest).unwrap();
}

fn verb(w: &Path, name: &str) -> Output {
    ctx(w)
        .args(["m", name])
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

#[test]
fn a_sh_verb_runs() {
    let w = workspace("shell-sh");
    place(&w);
    module_scripts(&w, &[("hello", "hello", "#!/bin/sh\necho hi\n")]);
    let o = verb(&w, "hello");
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&o.stdout), "hi\n");
}

#[test]
fn a_computed_help_hook_runs() {
    let w = workspace("shell-helpfrom");
    place(&w);
    module_scripts(&w, &[("computed", "computed", "#!/bin/sh\n[ \"${CTX_HELP:-}\" = 1 ] && { echo \"computed help ran\"; exit 0; }\necho ran\n")]);
    fs::write(
        w.join(".contexture/modules/m/help/computed"),
        "summary: a verb with computed help\nhelp-from: code\n",
    )
    .unwrap();
    let o = ctx(&w)
        .args(["m", "help", "computed"])
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert!(
        String::from_utf8_lossy(&o.stdout).contains("computed help ran"),
        "{}",
        String::from_utf8_lossy(&o.stdout)
    );
    let o = verb(&w, "computed");
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&o.stdout), "ran\n");
}

#[test]
fn a_module_search_child_runs() {
    let w = workspace("shell-search");
    place(&w);
    module_scripts(
        &w,
        &[(
            "search",
            "search",
            "#!/bin/sh\nprintf '{\"total\":0,\"rows\":[]}\\n'\n",
        )],
    );
    let o = ctx(&w)
        .args(["search", "anything", "--module=m"])
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert!(
        String::from_utf8_lossy(&o.stdout).contains("m:"),
        "{}",
        String::from_utf8_lossy(&o.stdout)
    );
}

/// The unit data program is placed as `data.exe`; the migrate sweep resolves it through
/// `sys::placed`, so a Windows drawer sweeps instead of reading the program missing. The search
/// reads the records' documents itself now, so it answers and starts no data program: with the
/// placed data.exe moved aside, the search still answers and the sweep, once it is back, reads
/// the placed program.
#[test]
fn the_search_starts_no_data_program_and_the_sweep_reads_the_placed_data_exe() {
    let w = workspace("search-sweep-data");
    place(&w);
    fs::write(
        w.join(".contexture/modules/unit/module"),
        "# summary: the unit module\n",
    )
    .unwrap();
    fs::write(
        w.join(".contexture/modules/unit/data"),
        "root: .contexture/units\n\
         fallback_root: .contexture/sessions\n\
         suffix: .md\n\
         key: <unit>/<path...>\n\
         unsearched: <unit>/state\n\
         unsearched: <unit>/backlog\n\
         unsearched: <unit>/knowledge\n\
         unsearched: <unit>/journal\n\
         unsearched: <unit>/lanes/<lane>/recipe\n\
         unsearched: <unit>/lanes/<lane>/journal\n\
         unsearched: <unit>/lanes/<lane>/report\n",
    )
    .unwrap();
    let run = |args: &[&str]| -> Output {
        // the scratch's own config is written above; the ceiling keeps the lookup from ever
        // walking past it to an enclosing drawer
        ctx(&w)
            .env("CTX_CEILING_DIRECTORIES", &w)
            .args(args)
            .stdin(Stdio::null())
            .output()
            .unwrap()
    };
    let o = run(&["unit", "bootstrap", "u", "a Windows drawer"]);
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let o = run(&["unit", "record", "u", "--what=zzwindows probe"]);
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let data_exe = w.join(".contexture/modules/unit/scripts/data.exe");
    let data_off = w.join(".contexture/modules/unit/scripts/data.exe.off");
    fs::rename(&data_exe, &data_off).unwrap();
    let o = run(&["unit", "search", "zzwindows"]);
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert!(
        String::from_utf8_lossy(&o.stdout).contains("unit#u/entry/"),
        "{}",
        String::from_utf8_lossy(&o.stdout)
    );
    fs::rename(&data_off, &data_exe).unwrap();
    let o = run(&["unit", "migrate", "--sweep", "--dry-run", "--all"]);
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert!(
        String::from_utf8_lossy(&o.stdout).contains("unit u: nothing beyond the documents"),
        "{}",
        String::from_utf8_lossy(&o.stdout)
    );
}

#[test]
fn a_child_started_through_the_git_root_gets_its_usr_bin_first() {
    let sh = sys::which(b"sh").expect("the Windows runner has Git for Windows' sh");
    let root = sh
        .root
        .clone()
        .expect("sh resolves at the Git for Windows root");
    let w = workspace("which-path");
    let script = w.join("echo-path");
    fs::write(&script, "#!/bin/sh\nprintf '%s\\n' \"$PATH\"\n").unwrap();
    let mut c = sys::program(&sys::os_bytes(script.as_os_str())).unwrap();
    c.stdout(Stdio::piped()).stderr(Stdio::piped());
    let o = c.output().unwrap();
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let line = String::from_utf8_lossy(&o.stdout)
        .lines()
        .next()
        .unwrap_or("")
        .to_string();
    let first = line.split(':').next().unwrap_or("");
    let want = format!("{}/usr/bin", String::from_utf8_lossy(&root));
    assert!(
        first == "/usr/bin" || first.replace('\\', "/").eq_ignore_ascii_case(&want),
        "the child PATH opens with {first}, wanted {want} in {line}"
    );
}

#[test]
fn a_crlf_shebang_verb_runs() {
    let w = workspace("shell-crlf");
    place(&w);
    module_scripts(&w, &[("crlf", "crlf", "#!/bin/sh\r\necho crlf\r\n")]);
    let o = verb(&w, "crlf");
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert!(
        String::from_utf8_lossy(&o.stdout).contains("crlf"),
        "{}",
        String::from_utf8_lossy(&o.stdout)
    );
}

#[test]
fn a_verb_with_no_shebang_runs_through_sh() {
    let w = workspace("shell-plain");
    place(&w);
    module_scripts(&w, &[("plain", "plain", "echo plain\n")]);
    let o = verb(&w, "plain");
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&o.stdout), "plain\n");
}

#[test]
fn a_cmd_verb_runs() {
    let w = workspace("shell-cmd");
    place(&w);
    module_scripts(&w, &[("win", "win.cmd", "@echo cmdy\r\n@exit /b 0\r\n")]);
    let o = verb(&w, "win");
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert!(
        String::from_utf8_lossy(&o.stdout).contains("cmdy"),
        "{}",
        String::from_utf8_lossy(&o.stdout)
    );
}

#[test]
fn a_verb_whose_interpreter_is_found_nowhere_answers_127_naming_it() {
    let w = workspace("shell-missing");
    place(&w);
    module_scripts(&w, &[("nope", "nope", "#!/no/such/interp\necho never\n")]);
    let o = verb(&w, "nope");
    assert_eq!(
        o.status.code(),
        Some(127),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    let e = String::from_utf8_lossy(&o.stderr);
    assert!(
        e.lines()
            .any(|l| l.starts_with("ctx: ") && l.contains("interpreter interp not found")),
        "{e}"
    );
    assert!(!e.contains("ctx: ctx: "), "one prefix: {e}");
    assert!(
        e.contains("Git for Windows provides sh, bash, and awk"),
        "{e}"
    );
    assert!(o.stdout.is_empty());
}

#[test]
fn a_bat_verb_runs() {
    let w = workspace("shell-bat");
    place(&w);
    module_scripts(
        &w,
        &[("hello", "hello.bat", "@echo batty\r\n@exit /b 0\r\n")],
    );
    let o = verb(&w, "hello");
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert!(
        String::from_utf8_lossy(&o.stdout).contains("batty"),
        "{}",
        String::from_utf8_lossy(&o.stdout)
    );
}

#[test]
fn ctx_run_resolves_a_cmd_through_pathext() {
    let w = workspace("shell-pathext");
    place(&w);
    let tools = w.join("tools");
    fs::create_dir_all(&tools).unwrap();
    fs::write(tools.join("say.cmd"), "@echo pathext\r\n").unwrap();
    let mut c = ctx(&w);
    c.args(["run", "say"]).stdin(Stdio::null()).env(
        "PATH",
        format!(
            "{};{}",
            tools.display(),
            std::env::var("PATH").unwrap_or_default()
        ),
    );
    let o = c.output().unwrap();
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert!(
        String::from_utf8_lossy(&o.stdout).contains("pathext"),
        "{}",
        String::from_utf8_lossy(&o.stdout)
    );
}
