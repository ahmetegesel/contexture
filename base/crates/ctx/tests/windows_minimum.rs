//! The Windows safety minimum on the hosted runner: the path grammar over drive and UNC roots,
//! the placed names and the drawer entered from a drive path holding a space, a put and a get
//! through the placed resolver, the namespace and configuration locks (a live holder waited on,
//! a reused pid taken at once, and a pid created within the five second slack still live), the
//! storage freeze, the rename retries and the refusal past the budget, liveness with a reused
//! pid, an upward walk ending at a drive root under a timeout, and local time.
// clippy reads the file as test code, so the test allowances cover its helper functions
#![cfg(test)]
#![cfg(windows)]

use std::ffi::OsString;
use std::fs;
use std::io::{Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant, SystemTime};

use ctx_storage::sys;

fn workspace(name: &str) -> PathBuf {
    let w = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("windows-minimum")
        .join(name);
    let _ = fs::remove_dir_all(&w);
    fs::create_dir_all(&w).unwrap();
    w
}

/// The seven placed storage and data tools of one machine drawer, plus the unit and m
/// declarations. The drawer holds a configuration with record.format 1, so the lookup finds it;
/// it carries no engine entry, so the drawer reads format 1.
fn place(ws: &Path) {
    let bin = env!("CARGO_BIN_EXE_ctx");
    let ctx = ws.join(".contexture");
    fs::create_dir_all(&ctx).unwrap();
    fs::write(ctx.join("config"), "record.format: 1\n").unwrap();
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
    assert_eq!(sys::enter(&sys::q(&[&b, b"/sub/.."])), Some(b));
    assert_eq!(sys::enter(b"C:/"), Some(b"C:/".to_vec()));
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
    assert!(epoch > 1_700_000_000, "{epoch}");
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
        t.elapsed() < Duration::from_millis(1000),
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
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert!(
        t.elapsed() < Duration::from_millis(1000),
        "the put took {:?} past the holder's end",
        t.elapsed()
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
        t.elapsed() < Duration::from_millis(2500),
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
        t.elapsed() < Duration::from_millis(1000),
        "the write took {:?} past the holder's end",
        t.elapsed()
    );
    assert_eq!(
        fs::read_to_string(w.join(".contexture/config")).unwrap(),
        "record.format: 1\nsearch.timeout: 11\n"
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
        "record.format: 1\n",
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
        t.elapsed() < Duration::from_millis(1000),
        "the write took {:?} past the holder's end",
        t.elapsed()
    );
    assert_eq!(
        fs::read_to_string(w.join(".contexture/config")).unwrap(),
        "record.format: 1\nsearch.timeout: 11\n"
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
        t.elapsed() < Duration::from_millis(2500),
        "a reused pid was waited on {:?}",
        t.elapsed()
    );
    assert_eq!(
        fs::read_to_string(w.join(".contexture/config")).unwrap(),
        "record.format: 1\nsearch.timeout: 11\n"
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
