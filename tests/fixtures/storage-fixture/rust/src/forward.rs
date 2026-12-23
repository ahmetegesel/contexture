//! The thin second driver's forwarder: computes the part's name and place, answers the suite's
//! switches, and calls the product file driver's named entry directly in this process. The scan
//! flips capture the driver's answer by starting this binary again in a hidden direct-call mode
//! with the name and place on its own argv, change a successful answer, and write it out.

use std::ffi::{OsStr, OsString};
use std::io::Write;
use std::process::{Command, Stdio};

use ctx_storage::fail::Refusal;
use ctx_storage::sys::{os_bytes, path_of, status_rc};

use crate::place::fixture_place;
use crate::seam;

const WRITE: &str = "ERR_STORAGE_WRITE";

/// The hidden first argument of the internal direct-call mode the scan flip's capture starts.
pub(crate) const DIRECT_CALL: &str = "--thin-driver-direct-call";

/// The command a call names: the method plus its operands are argv without argv0.
fn command_bytes(args: &[OsString]) -> Vec<u8> {
    args.first().map(|a| os_bytes(a)).unwrap_or_default()
}

fn refuse(rc: i32, label: &[u8], code: &str, msg: &[u8]) -> i32 {
    let line = Refusal::new(rc, code, msg).render(label);
    let _ = std::io::stderr().write_all(&line);
    rc
}

fn spawn_failure(label: &[u8], _err: &std::io::Error) -> i32 {
    refuse(
        2,
        label,
        "ERR_DRIVER_NOT_FOUND",
        b"the driver cannot be started",
    )
}

/// Whether this call is the hidden internal direct-call mode: the marker leads the arguments.
pub(crate) fn is_direct_capture(args: &[OsString]) -> bool {
    args.first()
        .is_some_and(|a| os_bytes(a) == DIRECT_CALL.as_bytes())
}

/// The hidden internal direct-call mode: the arguments after the marker are the validated name,
/// the validated place, and the driver call's own arguments, handed directly to `main_named`.
pub(crate) fn direct_capture(args: &[OsString]) -> i32 {
    if args.len() < 2 {
        return refuse(
            2,
            b"driver",
            "ERR_INVALID_ARGUMENT",
            b"the internal direct call takes a name and a place",
        );
    }
    let name = os_bytes(&args[0]);
    let place = os_bytes(&args[1]);
    ctx_storage::posix::main_named(&args[2..], &name, &place)
}

fn known_command(cmd: &[u8]) -> bool {
    matches!(
        cmd,
        b"store.list"
            | b"store.get"
            | b"store.put"
            | b"store.delete"
            | b"store.cond"
            | b"store.batch"
            | b"store.scan"
            | b"store.promote"
            | b"storage.health"
            | b"storage.healths"
            | b"storage.leftovers"
            | b"storage.place"
            | b"storage.sweep"
    )
}

/// Whether this call may answer through the scan flip: only a store.scan with its namespace.
fn scan_flip_seams(argv0: &OsStr, part: &[u8], args: &[OsString]) -> Option<(Vec<u8>, bool, bool)> {
    if args.len() != 2 || os_bytes(&args[0]) != b"store.scan" {
        return None;
    }
    let ns = os_bytes(&args[1]);
    let declared = seam::declared_flip(part, &ns);
    let live = seam::on(argv0, "flip-scan");
    (declared || live).then_some((ns, declared, live))
}

/// One forwarded call: the unchanged argv and the validated name and place the driver runs with.
struct Target<'a> {
    args: &'a [OsString],
    name: &'a [u8],
    place: &'a [u8],
    cmd: &'a [u8],
}

/// The command that starts this binary again in the hidden internal direct-call mode, with the
/// name and place on its own argv and its standard output captured.
#[cfg(not(test))]
fn capture_command(name: &[u8], place: &[u8], args: &[OsString]) -> std::io::Result<Command> {
    let exe = std::env::current_exe()?;
    let mut c = Command::new(exe);
    c.arg(DIRECT_CALL)
        .arg(path_of(name))
        .arg(path_of(place))
        .args(args);
    c.stdout(Stdio::piped());
    Ok(c)
}

/// In the crate's own tests the binary is the test harness, so the same direct-call mode is
/// selected by the harness's exact test and receives the marker and values after `--`.
#[cfg(test)]
fn capture_command(name: &[u8], place: &[u8], args: &[OsString]) -> std::io::Result<Command> {
    let exe = std::env::current_exe()?;
    let mut c = Command::new(exe);
    c.args([
        "--exact",
        "forward::tests::child_direct_call",
        "--nocapture",
        "--",
        DIRECT_CALL,
    ])
    .arg(path_of(name))
    .arg(path_of(place))
    .args(args);
    c.stdout(Stdio::piped());
    Ok(c)
}

/// The driver answers in a child of this binary in the hidden direct-call mode with its standard
/// output captured, passed through stdin and stderr; on a successful answer the scan flip
/// condition applies to the captured bytes, which are written unchanged otherwise, and the
/// child's exit code is ours.
fn run_capture(target: &Target<'_>, ws: &[u8], ns: &[u8], declared: bool, live: bool) -> i32 {
    let mut c = match capture_command(target.name, target.place, target.args) {
        Ok(c) => c,
        Err(err) => return spawn_failure(target.cmd, &err),
    };
    let child = match c.spawn() {
        Ok(child) => child,
        Err(err) => return spawn_failure(target.cmd, &err),
    };
    let out = match child.wait_with_output() {
        Ok(out) => out,
        Err(err) => return spawn_failure(target.cmd, &err),
    };
    let rc = status_rc(out.status);
    let mut answer = out.stdout;
    if rc == 0 && (declared || (live && seam::live_flip(ws, ns))) {
        answer = seam::flip_values(&answer);
    }
    let mut stdout = std::io::stdout();
    if stdout.write_all(&answer).is_err() {
        return refuse(2, target.cmd, WRITE, b"the answer cannot be written");
    }
    let _ = stdout.flush();
    rc
}

/// The thin second driver's entry: the suite's switches and hooks first, the name and place
/// computed and validated, then the product file driver's named entry in this process.
pub fn main(argv0: &OsStr, args: &[OsString]) -> i32 {
    let cmd = command_bytes(args);
    let name = seam::part_name(argv0);
    let part = seam::part_dir(argv0);
    if seam::on(argv0, "fail-behavior") {
        return 2;
    }
    if seam::on(argv0, "slow-behavior") {
        seam::hold(argv0, "twin-behavior.pid");
        return 2;
    }
    if cmd == b"store.batch" {
        if seam::on(argv0, "fail-batch") {
            let line = b"store.batch: error: the twin refuses this batch (ERR_STORAGE_WRITE)\n";
            let _ = std::io::stderr().write_all(line);
            return 2;
        }
        if seam::on(argv0, "slow-batch") {
            seam::hold(argv0, "twin-batch.pid");
            return 2;
        }
    }
    if cmd == b"store.scan"
        && seam::on(argv0, "slow-check")
        && seam::configured(&seam::workspace(), &name)
    {
        seam::hold(argv0, "twin-scan.pid");
        return 2;
    }
    let ws = seam::workspace();
    let place = match fixture_place(&ws, &part, &name) {
        Ok(place) => place,
        Err((rc, code, msg)) => {
            if !known_command(&cmd) {
                Vec::new()
            } else {
                let line = Refusal::new(rc, code, &msg).render(&cmd);
                let _ = std::io::stderr().write_all(&line);
                return rc;
            }
        }
    };
    let target = Target {
        args,
        name: &name,
        place: &place,
        cmd: &cmd,
    };
    if let Some((ns, declared, live)) = scan_flip_seams(argv0, &part, args) {
        return run_capture(&target, &ws, &ns, declared, live);
    }
    ctx_storage::posix::main_named(args, &name, &place)
}

#[cfg(test)]
mod tests {
    use super::{
        direct_capture, is_direct_capture, known_command, main as forward_main, scan_flip_seams,
        DIRECT_CALL,
    };
    use ctx_storage::sys::{os_bytes, path_of};
    use std::ffi::{OsStr, OsString};
    use std::io::{Read, Write};
    use std::path::{Path, PathBuf};
    use std::process::{Child, Command, Output, Stdio};
    use std::time::{Duration, Instant};

    fn scratch(label: &str) -> PathBuf {
        let root = std::env::current_dir()
            .expect("the fixture test's working folder")
            .join("target")
            .join(format!("fixture-forward-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("the fixture test's scratch");
        root
    }

    /// A scratch workspace with a drawer, its configuration, and one declared namespace.
    fn ws_ready(label: &str, ns: &str) -> PathBuf {
        let ws = scratch(label);
        let drawer = ws.join(".contexture");
        let module = drawer.join("modules").join(ns);
        std::fs::create_dir_all(&module).expect("the fixture workspace modules");
        std::fs::write(drawer.join("config"), "record.format: 1\n")
            .expect("the fixture workspace config");
        std::fs::write(
            module.join("module"),
            format!("# summary: {ns}\n# data-format: 1\n"),
        )
        .expect("the fixture module file");
        std::fs::write(
            module.join("data"),
            format!("root: .contexture/{ns}\nkey: <id>\n"),
        )
        .expect("the fixture data file");
        ws
    }

    /// Places a key's stored value under the twin's placed root.
    fn put_file(ws: &Path, ns: &str, key: &str, value: &[u8]) {
        let path = ws.join(".contexture/twin/.contexture").join(ns).join(key);
        std::fs::create_dir_all(path.parent().expect("the key folder")).expect("the key folder");
        std::fs::write(path, value).expect("the stored key");
    }

    const HARNESS: &[u8] = b"\nrunning 1 test\n";
    const RAW_SCAN: &[u8] =
        b"{\"namespace\":\"n\",\"items\":[{\"key\":\"k1\",\"value_b64\":\"b25lCg==\"}]}\n";
    const FLIPPED_SCAN: &[u8] =
        b"{\"namespace\":\"n\",\"items\":[{\"key\":\"k1\",\"value_b64\":\"QUFBb25lCg==\"}]}\n";
    const LIST_ANSWER: &[u8] = b"{\"namespace\":\"n\",\"keys\":[\"k1\"]}\n";

    fn child_command(test: &str) -> Command {
        let exe = std::env::current_exe().expect("the fixture test binary");
        let mut c = Command::new(exe);
        c.args(["--exact", test, "--nocapture"]);
        for (key, _) in std::env::vars_os() {
            if os_bytes(&key).starts_with(b"CTX_") {
                c.env_remove(key);
            }
        }
        c.env("FIXTURE_TEST_CHILD", "1");
        c
    }

    fn forward_child(ws: &Path, argv0: &Path, args: &[&str], env: &[(&str, OsString)]) -> Command {
        let mut c = child_command("forward::tests::child_forward_main");
        c.current_dir(ws);
        c.env("CTX_ROOT", ws);
        c.env("FIXTURE_TEST_ARGV0", path_of(&os_bytes(argv0.as_os_str())));
        c.env("FIXTURE_TEST_ARGS", args.join("\n"));
        for (key, value) in env {
            c.env(key, value);
        }
        c
    }

    fn run_forward(ws: &Path, argv0: &Path, args: &[&str], env: &[(&str, OsString)]) -> Output {
        forward_child(ws, argv0, args, env)
            .output()
            .expect("the forward child run")
    }

    fn run_forward_input(
        ws: &Path,
        argv0: &Path,
        args: &[&str],
        input: &[u8],
        env: &[(&str, OsString)],
    ) -> Output {
        let mut c = forward_child(ws, argv0, args, env);
        c.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = c.spawn().expect("the forward child");
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(input);
        }
        child.wait_with_output().expect("the forward child output")
    }

    fn run_forward_bounded(
        ws: &Path,
        argv0: &Path,
        args: &[&str],
        env: &[(&str, OsString)],
        seconds: u64,
    ) -> Option<(i32, Vec<u8>)> {
        let mut c = forward_child(ws, argv0, args, env);
        c.stdout(Stdio::null());
        c.stderr(Stdio::piped());
        let mut child = c.spawn().expect("the bounded forward child");
        let start = Instant::now();
        loop {
            match child.try_wait().expect("try_wait") {
                Some(status) => {
                    let mut err = Vec::new();
                    if let Some(mut stream) = child.stderr.take() {
                        stream.read_to_end(&mut err).expect("read child stderr");
                    }
                    return Some((status.code().unwrap_or(-1), err));
                }
                None => {
                    if start.elapsed() > Duration::from_secs(seconds) {
                        let _ = child.kill();
                        let _ = child.wait();
                        return None;
                    }
                    std::thread::sleep(Duration::from_millis(10));
                }
            }
        }
    }

    struct ChildGuard(Option<Child>);

    impl ChildGuard {
        fn child(&mut self) -> &mut Child {
            self.0.as_mut().expect("the held child")
        }

        fn stop(&mut self) {
            if let Some(mut child) = self.0.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }

    impl Drop for ChildGuard {
        fn drop(&mut self) {
            self.stop();
        }
    }

    fn wait_pid_file(child: &mut Child, file: &Path, seconds: u64) -> bool {
        let expected = format!("{}\n", child.id());
        let start = Instant::now();
        loop {
            if std::fs::read_to_string(file).is_ok_and(|text| text == expected) {
                return true;
            }
            if start.elapsed() > Duration::from_secs(seconds) {
                return false;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn after_harness(mut out: &[u8]) -> &[u8] {
        let original = out;
        while let Some(rest) = out.strip_prefix(HARNESS) {
            out = rest;
        }
        assert!(
            out.len() < original.len(),
            "unexpected harness header: {:?}",
            String::from_utf8_lossy(original)
        );
        out
    }

    #[test]
    fn the_flip_seam_applies_only_to_a_scan_with_its_namespace() {
        let root = scratch("flip");
        let part = root.join("part");
        std::fs::create_dir_all(&part).expect("the fixture test's part");
        let part_b = os_bytes(part.as_os_str());
        std::fs::write(part.join("scan-flip"), "docs\n").expect("the fixture test's scan flip");
        let argv0 = OsString::from("/w/drivers/twin/driver");
        let scan = |args: &[&str]| -> Option<(Vec<u8>, bool, bool)> {
            // (namespace, declared flip, live flip)
            let args: Vec<OsString> = args.iter().map(OsString::from).collect();
            scan_flip_seams(OsStr::new(&argv0), &part_b, &args)
        };
        let (ns, declared, _live) = scan(&["store.scan", "docs"]).expect("the declared flip");
        assert_eq!((ns, declared), (b"docs".to_vec(), true));
        assert_eq!(scan(&["store.scan"]), None);
        assert_eq!(scan(&["store.list", "docs"]), None);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn only_the_drivers_known_commands_take_a_place_and_hooks_are_not_commands() {
        for c in [
            &b"store.list"[..],
            b"store.scan",
            b"storage.health",
            b"storage.healths",
            b"storage.sweep",
        ] {
            assert!(known_command(c), "{:?}", String::from_utf8_lossy(c));
        }
        for c in [&b"capability"[..], b"store.search", b"prepare"] {
            assert!(!known_command(c), "{:?}", String::from_utf8_lossy(c));
        }
    }

    #[test]
    fn child_forward_main() {
        if std::env::var_os("FIXTURE_TEST_CHILD").is_none() {
            return;
        }
        let argv0 = OsString::from(std::env::var("FIXTURE_TEST_ARGV0").unwrap_or_default());
        let args_text = std::env::var("FIXTURE_TEST_ARGS").unwrap_or_default();
        let args: Vec<OsString> = if args_text.is_empty() {
            Vec::new()
        } else {
            args_text.split('\n').map(OsString::from).collect()
        };
        let rc = forward_main(OsStr::new(&argv0), &args);
        std::process::exit(rc);
    }

    #[test]
    fn child_direct_call() {
        let args: Vec<OsString> = std::env::args_os().collect();
        let Some(at) = args
            .iter()
            .position(|a| os_bytes(a) == DIRECT_CALL.as_bytes())
        else {
            return;
        };
        let rc = direct_capture(&args[at + 1..]);
        std::process::exit(rc);
    }

    #[cfg(unix)]
    #[test]
    fn child_entry_state() {
        let Ok(case) = std::env::var("FIXTURE_ENTRY_CASE") else {
            return;
        };
        crate::enter();
        // set ignore to read the action in force, then put it back
        // SAFETY: the child sets one signal's action and restores the previous one; no handler runs
        let previous = unsafe { signal(13, 1) };
        // SAFETY: the previous action was just read from the same signal
        unsafe {
            signal(13, previous);
        }
        match case.as_str() {
            "ignored" => {
                assert!(
                    ctx_storage::entry::pipe_ignored(),
                    "the caller's ignored signal was recorded"
                );
                assert_eq!(previous, 1, "the ignored signal stayed ignored");
                std::process::exit(0);
            }
            "default" => {
                assert!(
                    !ctx_storage::entry::pipe_ignored(),
                    "the caller's default signal was recorded"
                );
                assert_eq!(previous, 0, "the default signal was restored");
                std::process::exit(0);
            }
            _ => std::process::exit(99),
        }
    }

    #[cfg(unix)]
    extern "C" {
        fn signal(sig: i32, handler: usize) -> usize;
    }

    #[cfg(unix)]
    fn set_pipe(handler: usize) -> std::io::Result<()> {
        // SAFETY: the child sets one signal's action before exec; no handler runs
        unsafe {
            signal(13, handler);
        }
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn entry_state_records_the_caller_and_keeps_its_sigpipe_policy() {
        use std::os::unix::process::CommandExt;
        let run = |case: &str, ignored: bool| -> Output {
            let mut c = child_command("forward::tests::child_entry_state");
            c.env("FIXTURE_ENTRY_CASE", case);
            c.stdout(Stdio::piped()).stderr(Stdio::piped());
            // SAFETY: pre_exec runs the closure in the forked child before exec
            unsafe {
                c.pre_exec(move || set_pipe(if ignored { 1 } else { 0 }));
            }
            c.output().expect("the entry-state child")
        };
        for (case, ignored) in [("ignored", true), ("default", false)] {
            let out = run(case, ignored);
            assert_eq!(
                out.status.code(),
                Some(0),
                "{case}: {}",
                String::from_utf8_lossy(&out.stderr)
            );
            assert_eq!(out.stderr, b"", "{case}");
        }
    }

    #[test]
    fn direct_call_hands_argv_name_and_place_to_the_driver() {
        let ws = ws_ready("direct", "notes");
        let part = ws.join("part/custom");
        std::fs::create_dir_all(&part).expect("the part folder");
        std::fs::write(part.join("place"), "alt/place\n").expect("the part place");
        let argv0 = part.join("driver");
        assert!(is_direct_capture(&[OsString::from(DIRECT_CALL)]));
        assert!(!is_direct_capture(&[OsString::from("store.list")]));
        let put = run_forward_input(&ws, &argv0, &["store.put", "notes", "k1"], b"one\n", &[]);
        assert_eq!(
            put.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&put.stderr)
        );
        assert_eq!(
            after_harness(&put.stdout),
            b"{\"namespace\":\"notes\",\"key\":\"k1\"}\n"
        );
        assert_eq!(
            std::fs::read(ws.join("alt/place/.contexture/notes/k1")).expect("the placed key"),
            b"one\n"
        );
        let get = run_forward(&ws, &argv0, &["store.get", "notes", "k1"], &[]);
        assert_eq!(get.status.code(), Some(0));
        assert_eq!(after_harness(&get.stdout), b"one\n");
        let place = run_forward(&ws, &argv0, &["storage.place", "notes"], &[]);
        assert_eq!(place.status.code(), Some(0));
        assert_eq!(
            after_harness(&place.stdout),
            b"{\"namespace\":\"notes\",\"root\":\"alt/place/.contexture/notes\"}\n"
        );
        let card = run_forward(&ws, &argv0, &["capability"], &[]);
        assert_eq!(card.status.code(), Some(0));
        assert_eq!(
            after_harness(&card.stdout),
            b"{\"driver\":\"custom\",\"version\":\"5.0.0\",\"contract\":\"5\",\"store\":[\"list\",\"get\",\"put\",\"delete\",\"batch\",\"scan\"],\"search_modes\":[{\"name\":\"exact\",\"description\":\"a case-insensitive substring of one line, the first matching line as the snippet, alike on every driver\"}],\"optional\":[\"store\",\"store.promote\",\"store.cond\"]}\n"
        );
        let _ = std::fs::remove_dir_all(&ws);
    }

    #[test]
    fn pre_exec_fail_batch_refuses_before_the_place_and_only_for_a_batch() {
        let ws = ws_ready("fail-batch", "n");
        let seams = ws.join(".contexture/twin-seams");
        std::fs::create_dir_all(&seams).expect("the seam folder");
        std::fs::write(seams.join("fail-batch"), "1\n").expect("the fail-batch seam");
        let part = ws.join("part/twin/driver");
        let out = run_forward(&ws, &part, &["store.batch"], &[]);
        assert_eq!(out.status.code(), Some(2));
        assert_eq!(
            out.stderr,
            b"store.batch: error: the twin refuses this batch (ERR_STORAGE_WRITE)\n"
        );
        let out = run_forward(&ws, &part, &["store.list", "n"], &[]);
        assert_eq!(
            out.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(
            after_harness(&out.stdout),
            b"{\"namespace\":\"n\",\"keys\":[]}\n"
        );
        std::fs::remove_file(seams.join("fail-batch")).expect("remove the seam");
        let out = run_forward(&ws, &part, &["store.batch"], &[]);
        assert_eq!(out.status.code(), Some(1));
        assert_eq!(
            out.stderr,
            b"store.batch: error: store.batch takes one argument, the namespace (ERR_INVALID_ARGUMENT)\n"
        );
        let _ = std::fs::remove_dir_all(&ws);
    }

    #[test]
    fn pre_exec_fail_behavior_answers_only_for_a_scratch_copy() {
        let ws = ws_ready("fail-behavior", "n");
        let seams = ws.join(".contexture/twin-seams");
        std::fs::create_dir_all(&seams).expect("the seam folder");
        std::fs::write(seams.join("fail-behavior"), "1\n").expect("the fail-behavior seam");
        let scratch_part = ws.join(".contexture/tmp/behavior/twin/driver");
        let out = run_forward(&ws, &scratch_part, &["store.list", "n"], &[]);
        assert_eq!(out.status.code(), Some(2));
        assert_eq!(out.stderr, b"");
        let live_part = ws.join("part/twin/driver");
        let out = run_forward(&ws, &live_part, &["store.list", "n"], &[]);
        assert_eq!(
            out.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(
            after_harness(&out.stdout),
            b"{\"namespace\":\"n\",\"keys\":[]}\n"
        );
        let _ = std::fs::remove_dir_all(&ws);
    }

    #[test]
    fn pre_exec_slow_batch_holds_its_pid_only_for_a_batch() {
        let ws = ws_ready("slow-batch", "n");
        let seams = ws.join(".contexture/twin-seams");
        std::fs::create_dir_all(&seams).expect("the seam folder");
        std::fs::write(seams.join("slow-batch"), "1\n").expect("the slow-batch seam");
        let part = ws.join("part/twin/driver");
        let mut c = forward_child(&ws, &part, &["store.batch"], &[]);
        c.stdout(Stdio::null());
        c.stderr(Stdio::null());
        let mut guard = ChildGuard(Some(c.spawn().expect("the slow batch child")));
        assert!(
            wait_pid_file(guard.child(), &ws.join(".contexture/tmp/twin-batch.pid"), 5),
            "the slow-batch hold did not note its pid"
        );
        assert!(
            guard.child().try_wait().expect("try_wait").is_none(),
            "the slow-batch child should still be held"
        );
        guard.stop();
        let bounded = run_forward_bounded(&ws, &part, &["store.list", "n"], &[], 5)
            .expect("the non-batch call finished without holding");
        assert_eq!(bounded.0, 0);
        assert_eq!(bounded.1, b"");
        let _ = std::fs::remove_dir_all(&ws);
    }

    #[test]
    fn pre_exec_slow_check_holds_its_pid_only_when_the_driver_is_configured() {
        let ws = ws_ready("slow-check", "docs");
        let seams = ws.join(".contexture/twin-seams");
        std::fs::create_dir_all(&seams).expect("the seam folder");
        std::fs::write(seams.join("slow-check"), "1\n").expect("the slow-check seam");
        std::fs::write(
            ws.join(".contexture/config"),
            "record.format: 1\nstorage.driver: twin\n",
        )
        .expect("the configured driver");
        let part = ws.join("part/twin/driver");
        let mut c = forward_child(&ws, &part, &["store.scan", "docs"], &[]);
        c.stdout(Stdio::null());
        c.stderr(Stdio::null());
        let mut guard = ChildGuard(Some(c.spawn().expect("the slow check child")));
        assert!(
            wait_pid_file(guard.child(), &ws.join(".contexture/tmp/twin-scan.pid"), 5),
            "the slow-check hold did not note its pid"
        );
        assert!(
            guard.child().try_wait().expect("try_wait").is_none(),
            "the slow-check child should still be held"
        );
        guard.stop();
        std::fs::write(
            ws.join(".contexture/config"),
            "record.format: 1\nstorage.driver: other\n",
        )
        .expect("another configured driver");
        let bounded = run_forward_bounded(&ws, &part, &["store.scan", "docs"], &[], 5)
            .expect("the unconfigured scan finished without holding");
        assert_eq!(bounded.0, 0);
        assert_eq!(bounded.1, b"");
        let bounded = run_forward_bounded(&ws, &part, &["store.list", "docs"], &[], 5)
            .expect("the non-scan call finished without holding");
        assert_eq!(bounded.0, 0);
        let _ = std::fs::remove_dir_all(&ws);
    }

    #[test]
    fn pre_exec_slow_behavior_holds_its_pid_for_a_scratch_copy() {
        let ws = ws_ready("slow-behavior", "n");
        let seams = ws.join(".contexture/twin-seams");
        std::fs::create_dir_all(&seams).expect("the seam folder");
        std::fs::write(seams.join("slow-behavior"), "1\n").expect("the slow-behavior seam");
        let scratch_part = ws.join(".contexture/tmp/behavior/twin/driver");
        let mut c = forward_child(&ws, &scratch_part, &["store.list", "n"], &[]);
        c.stdout(Stdio::null());
        c.stderr(Stdio::null());
        let mut guard = ChildGuard(Some(c.spawn().expect("the slow behavior child")));
        assert!(
            wait_pid_file(
                guard.child(),
                &ws.join(".contexture/tmp/twin-behavior.pid"),
                5
            ),
            "the slow-behavior hold did not note its pid"
        );
        assert!(
            guard.child().try_wait().expect("try_wait").is_none(),
            "the slow-behavior child should still be held"
        );
        guard.stop();
        let bounded = run_forward_bounded(
            &ws,
            &ws.join("part/twin/driver"),
            &["store.list", "n"],
            &[],
            5,
        )
        .expect("the non-scratch call finished without holding");
        assert_eq!(bounded.0, 0);
        assert_eq!(bounded.1, b"");
        let _ = std::fs::remove_dir_all(&ws);
    }

    #[test]
    fn run_capture_flips_only_a_successful_declared_scan_answer() {
        let ws = ws_ready("capture", "n");
        put_file(&ws, "n", "k1", b"one\n");
        let part = ws.join("part/twin");
        std::fs::create_dir_all(&part).expect("the part folder");
        std::fs::write(part.join("scan-flip"), "n\n").expect("the declared flip");
        let argv0 = part.join("driver");
        let out = run_forward(&ws, &argv0, &["store.scan", "n"], &[]);
        assert_eq!(
            out.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(after_harness(&out.stdout), FLIPPED_SCAN);
        std::fs::remove_file(part.join("scan-flip")).expect("remove the declared flip");
        let out = run_forward(&ws, &argv0, &["store.scan", "n"], &[]);
        assert_eq!(out.status.code(), Some(0));
        assert_eq!(after_harness(&out.stdout), RAW_SCAN);
        std::fs::write(part.join("scan-flip"), "n\n").expect("the declared flip again");
        let mismatch = ws.join(".contexture/other");
        std::fs::create_dir_all(&mismatch).expect("the other drawer folder");
        let env = [(
            "CTX_DIR",
            path_of(&os_bytes(mismatch.as_os_str())).into_os_string(),
        )];
        let out = run_forward(&ws, &argv0, &["store.scan", "n"], &env);
        assert_eq!(
            out.status.code(),
            Some(1),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(after_harness(&out.stdout), b"");
        assert!(
            String::from_utf8_lossy(&out.stderr).contains("store.scan: error: CTX_DIR names "),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let _ = std::fs::remove_dir_all(&ws);
    }

    #[test]
    fn run_capture_applies_the_live_flip_from_the_second_scan() {
        let ws = ws_ready("capture-live", "n");
        put_file(&ws, "n", "k1", b"one\n");
        let part = ws.join("part/twin/driver");
        let seams = ws.join(".contexture/twin-seams");
        std::fs::create_dir_all(&seams).expect("the seam folder");
        std::fs::write(seams.join("flip-scan"), "1\n").expect("the live flip seam");
        let out = run_forward(&ws, &part, &["store.scan", "n"], &[]);
        assert_eq!(
            out.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(after_harness(&out.stdout), RAW_SCAN);
        let out = run_forward(&ws, &part, &["store.scan", "n"], &[]);
        assert_eq!(out.status.code(), Some(0));
        assert_eq!(after_harness(&out.stdout), FLIPPED_SCAN);
        let counter = ws.join(".contexture/tmp/twin-scans.n");
        assert_eq!(
            std::fs::read_to_string(counter).expect("the live flip counter"),
            "2\n"
        );
        let _ = std::fs::remove_dir_all(&ws);
    }

    #[test]
    fn the_scan_flip_routes_through_main_with_argv_unchanged_and_the_captured_prefix() {
        let ws = ws_ready("flip-main", "n");
        put_file(&ws, "n", "k1", b"one\n");
        let part = ws.join("part/twin");
        std::fs::create_dir_all(&part).expect("the part folder");
        std::fs::write(part.join("scan-flip"), "n\n").expect("the declared flip");
        let argv0 = part.join("driver");
        let out = run_forward(&ws, &argv0, &["store.scan", "n"], &[]);
        assert_eq!(
            out.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(after_harness(&out.stdout), FLIPPED_SCAN);
        let out = run_forward(&ws, &argv0, &["store.list", "n"], &[]);
        assert_eq!(out.status.code(), Some(0));
        assert_eq!(after_harness(&out.stdout), LIST_ANSWER);
        std::fs::remove_file(part.join("scan-flip")).expect("remove the declared flip");
        let seams = ws.join(".contexture/twin-seams");
        std::fs::create_dir_all(&seams).expect("the seam folder");
        std::fs::write(seams.join("flip-scan"), "1\n").expect("the live flip seam");
        let out = run_forward(&ws, &argv0, &["store.scan", "n"], &[]);
        assert_eq!(out.status.code(), Some(0));
        assert_eq!(after_harness(&out.stdout), RAW_SCAN);
        let out = run_forward(&ws, &argv0, &["store.scan", "n"], &[]);
        assert_eq!(out.status.code(), Some(0));
        assert_eq!(after_harness(&out.stdout), FLIPPED_SCAN);
        let _ = std::fs::remove_dir_all(&ws);
    }

    #[test]
    fn the_place_refusal_prints_under_a_known_command_and_is_skipped_for_other_commands() {
        let ws = scratch("place-refusal");
        std::fs::create_dir_all(ws.join(".contexture")).expect("the drawer");
        std::fs::write(
            ws.join(".contexture/config"),
            "record.format: 1\nstorage.root: ../outside\n",
        )
        .expect("the bad configured place");
        let part = ws.join("part/twin/driver");
        let out = run_forward(&ws, &part, &["store.list"], &[]);
        assert_eq!(out.status.code(), Some(1));
        assert_eq!(
            out.stderr,
            b"store.list: error: the fixture driver's place (storage.root) must name a folder inside the workspace (ERR_INVALID_ARGUMENT)\n"
        );
        let out = run_forward(&ws, &part, &["capability"], &[]);
        assert_eq!(
            out.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(
            after_harness(&out.stdout),
            b"{\"driver\":\"twin\",\"version\":\"5.0.0\",\"contract\":\"5\",\"store\":[\"list\",\"get\",\"put\",\"delete\",\"batch\",\"scan\"],\"search_modes\":[{\"name\":\"exact\",\"description\":\"a case-insensitive substring of one line, the first matching line as the snippet, alike on every driver\"}],\"optional\":[\"store\",\"store.promote\",\"store.cond\"]}\n"
        );
        std::fs::write(ws.join(".contexture/config"), [0xff, b'\n'])
            .expect("the unreadable configuration");
        let out = run_forward(&ws, &part, &["store.list"], &[]);
        assert_eq!(out.status.code(), Some(2));
        assert_eq!(
            out.stderr,
            b"store.list: error: cannot read the workspace configuration (ERR_STORAGE_READ)\n"
        );
        let _ = std::fs::remove_dir_all(&ws);
    }
}
