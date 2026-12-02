//! The binary's start owns the state its caller left it in, for every entry, as the shell files
//! they replace: a closed stdout refuses the answer rc 2, a closed stdin refuses a payload rc 2,
//! an ignored SIGPIPE stays ignored through the exec of the driver, and a signal blocked on entry
//! stays blocked, never trapped.
#![cfg(unix)]

use std::fs;
use std::io::Write;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::Duration;

extern "C" {
    fn close(fd: i32) -> i32;
    fn signal(sig: i32, handler: usize) -> usize;
    fn kill(pid: i32, sig: i32) -> i32;
    fn sigemptyset(set: *mut [u64; 16]) -> i32;
    fn sigaddset(set: *mut [u64; 16], sig: i32) -> i32;
    fn pthread_sigmask(how: i32, set: *const [u64; 16], old: *mut [u64; 16]) -> i32;
}

#[cfg(target_os = "linux")]
const SIG_BLOCK: i32 = 0;
#[cfg(not(target_os = "linux"))]
const SIG_BLOCK: i32 = 1;

/// A workspace whose drawer declares the namespace m, the binary copied to the resolver's, the
/// data reader's, and the posix driver's paths, as the build places it.
fn workspace(name: &str) -> PathBuf {
    let w = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("entry-state")
        .join(name);
    let _ = fs::remove_dir_all(&w);
    let c = w.join(".contexture");
    fs::create_dir_all(c.join("modules/m")).unwrap();
    fs::write(c.join("modules/m/data"), "key: <a>/<b>\n").unwrap();
    fs::create_dir_all(c.join("tmp")).unwrap();
    for p in [
        "storage/scripts/driver-resolver",
        "storage/scripts/store-data",
        "storage/drivers/posix/driver",
    ] {
        let d = c.join(p);
        fs::create_dir_all(d.parent().unwrap()).unwrap();
        fs::copy(env!("CARGO_BIN_EXE_ctx"), &d).unwrap();
    }
    w
}

fn tool(w: &Path, rel: &str, args: &[&str]) -> Command {
    let mut c = Command::new(w.join(".contexture").join(rel));
    c.args(args)
        .current_dir(w)
        .env_clear()
        .env("PWD", w)
        .env("CTX_ROOT", w)
        .env("TMPDIR", w.join(".contexture/tmp"));
    c.stdout(Stdio::piped()).stderr(Stdio::piped());
    c
}

const RESOLVER: &str = "storage/scripts/driver-resolver";
const DRIVER: &str = "storage/drivers/posix/driver";

fn put(w: &Path, key: &str, value: &str) {
    let mut c = tool(w, RESOLVER, &["store.put", "m", key])
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    c.stdin.take().unwrap().write_all(value.as_bytes()).unwrap();
    let o = c.wait_with_output().unwrap();
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
}

fn get(w: &Path, key: &str) -> Output {
    tool(w, RESOLVER, &["store.get", "m", key])
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

/// The command started with the descriptor closed, as a shell's `<&-` or `>&-` starts it.
fn closing(mut c: Command, fd: i32) -> Output {
    // SAFETY: the closure runs in the forked child and only closes a descriptor
    unsafe {
        c.pre_exec(move || {
            close(fd);
            Ok(())
        });
    }
    c.output().unwrap()
}

fn refused(o: &Output, line: &str) {
    assert_eq!(
        (
            o.status.code(),
            String::from_utf8_lossy(&o.stderr).into_owned()
        ),
        (Some(2), format!("{line}\n"))
    );
}

#[test]
fn a_closed_stdout_refuses_the_answer_rc_2() {
    let w = workspace("closed-stdout");
    put(&w, "a/k", "v\n");
    let read = "store.get: error: cannot read key 'a/k' in namespace 'm' (ERR_STORAGE_READ)";
    refused(
        &closing(tool(&w, RESOLVER, &["store.get", "m", "a/k"]), 1),
        read,
    );
    refused(
        &closing(tool(&w, DRIVER, &["store.get", "m", "a/k"]), 1),
        read,
    );
    refused(
        &closing(tool(&w, RESOLVER, &["store.list", "m"]), 1),
        "store.list: error: the answer cannot be written (ERR_STORAGE_WRITE)",
    );
    refused(
        &closing(tool(&w, "storage/scripts/store-data", &["m"]), 1),
        "store-data: the answer cannot be written",
    );
}

#[test]
fn a_closed_stdin_refuses_a_payload_rc_2_writing_nothing() {
    let w = workspace("closed-stdin");
    refused(
        &closing(tool(&w, RESOLVER, &["store.put", "m", "a/k"]), 0),
        "store.put: error: cannot stage the payload (ERR_STORAGE_WRITE)",
    );
    refused(
        &closing(tool(&w, RESOLVER, &["store.batch", "m"]), 0),
        "store.batch: error: cannot stage the payload (ERR_STORAGE_WRITE)",
    );
    refused(
        &closing(tool(&w, DRIVER, &["store.put", "m", "a/x"]), 0),
        "store.put: error: the storage write of key 'a/x' failed (ERR_STORAGE_WRITE)",
    );
    for k in ["a/k", "a/x"] {
        assert_eq!(get(&w, k).status.code(), Some(1), "{k}");
    }
}

#[test]
fn an_ignored_sigpipe_stays_ignored_through_the_exec_of_the_driver() {
    let w = workspace("sigpipe");
    put(&w, "a/k", "v\n");
    let broken = |ignore: bool| {
        let (reader, writer) = std::io::pipe().unwrap();
        drop(reader);
        let mut c = tool(&w, RESOLVER, &["store.get", "m", "a/k"]);
        c.stdin(Stdio::null()).stdout(writer);
        if ignore {
            // SAFETY: the closure runs in the forked child and only sets one signal's action
            unsafe {
                c.pre_exec(|| {
                    signal(13, 1);
                    Ok(())
                });
            }
        }
        c.output().unwrap()
    };
    refused(
        &broken(true),
        "store.get: error: cannot read key 'a/k' in namespace 'm' (ERR_STORAGE_READ)",
    );
    let o = broken(false);
    assert_eq!(o.status.signal(), Some(13), "{:?}", o.status);
}

#[test]
fn a_signal_blocked_on_entry_stays_blocked_and_untrapped() {
    let w = workspace("blocked");
    let mut c = tool(&w, RESOLVER, &["store.put", "m", "a/t"]);
    c.stdin(Stdio::piped());
    // SAFETY: the closure runs in the forked child and only blocks one signal
    unsafe {
        c.pre_exec(|| {
            let mut s = [0u64; 16];
            sigemptyset(&mut s);
            sigaddset(&mut s, 15);
            pthread_sigmask(SIG_BLOCK, &s, std::ptr::null_mut());
            Ok(())
        });
    }
    let mut child = c.spawn().unwrap();
    std::thread::sleep(Duration::from_millis(300));
    // SAFETY: the pid is the child this test started and has not reaped
    unsafe { kill(child.id() as i32, 15) };
    std::thread::sleep(Duration::from_millis(300));
    assert!(
        child.try_wait().unwrap().is_none(),
        "a TERM blocked on entry ended the put"
    );
    child.stdin.take().unwrap().write_all(b"t\n").unwrap();
    let o = child.wait_with_output().unwrap();
    assert_eq!(
        o.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&o.stderr)
    );
    assert_eq!(get(&w, "a/t").stdout, b"t\n");
}
