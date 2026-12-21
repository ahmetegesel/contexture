//! The thin second driver's forwarder: resolves the product file driver for this workspace,
//! computes the part's name and place, and runs the product file driver under that name at that
//! place with argv unchanged. The fail and slow switches answer in this process before the
//! product driver starts; the scan flips capture the product driver's answer, change it, and
//! write it out. Every other call replaces this process with the product driver on unix, keeping
//! the entry state, and starts it with inherited streams on Windows.

use std::ffi::OsStr;
use std::io::Write;
use std::process::{Command, Stdio};

use ctx_storage::drawer;
use ctx_storage::fail::Refusal;
use ctx_storage::sys::{
    env_bytes, is_file, os_bytes, path_of, placed, q, searchable, shell_pwd, status_rc,
};

use crate::place::fixture_place;
use crate::seam;

const WRITE: &str = "ERR_STORAGE_WRITE";

/// The command a call names: the method plus its operands are argv without argv0.
fn command_bytes(args: &[std::ffi::OsString]) -> Vec<u8> {
    args.first().map(|a| os_bytes(a)).unwrap_or_default()
}

fn trim_trailing_slashes(mut p: Vec<u8>) -> Vec<u8> {
    while p.len() > 1 && p.last() == Some(&b'/') {
        p.pop();
    }
    p
}

/// The drawer folder the product file driver is read from: `CTX_DIR` when the resolver handed
/// the validated drawer in, else `CTX_ROOT/.contexture`, else the drawer lookup from the working
/// folder, else `.contexture` under the working folder.
fn drawer_dir() -> Vec<u8> {
    let ctx_dir = env_bytes("CTX_DIR");
    if !ctx_dir.is_empty() {
        return ctx_dir;
    }
    let root = env_bytes("CTX_ROOT");
    if !root.is_empty() {
        return q(&[&trim_trailing_slashes(root), b"/.contexture"]);
    }
    match drawer::find(&shell_pwd()) {
        Ok(dir) => dir,
        Err(_) => q(&[&trim_trailing_slashes(shell_pwd()), b"/.contexture"]),
    }
}

/// The product file driver's placed path in the drawer, or its base mirror beside the drawer.
fn product_driver(drawer: &[u8]) -> Option<Vec<u8>> {
    let candidates = [
        placed(&q(&[drawer, b"/storage/drivers/posix/driver"])),
        placed(&q(&[
            drawer,
            b"/../base/.contexture/storage/drivers/posix/driver",
        ])),
    ];
    candidates.into_iter().find(|p| is_file(p) && searchable(p))
}

/// The two internal handoff values a starter adds to the inherited environment.
fn handoff(name: &[u8], place: &[u8]) -> [(std::ffi::OsString, std::ffi::OsString); 2] {
    [
        (
            std::ffi::OsString::from("CTX_DRIVER_NAME"),
            path_of(name).into_os_string(),
        ),
        (
            std::ffi::OsString::from("CTX_DRIVER_PLACE"),
            path_of(place).into_os_string(),
        ),
    ]
}

/// The product driver's command with argv unchanged and the name and place added to the
/// inherited environment; no inherited variable is removed or rewritten.
fn product_command(
    product: &[u8],
    args: &[std::ffi::OsString],
    name: &[u8],
    place: &[u8],
) -> Command {
    let mut c = Command::new(path_of(product));
    c.args(args);
    for (key, value) in handoff(name, place) {
        c.env(key, value);
    }
    c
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
        b"the product file driver cannot be started",
    )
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
fn scan_flip_seams(
    argv0: &OsStr,
    part: &[u8],
    args: &[std::ffi::OsString],
) -> Option<(Vec<u8>, bool, bool)> {
    if args.len() != 2 || os_bytes(&args[0]) != b"store.scan" {
        return None;
    }
    let ns = os_bytes(&args[1]);
    let declared = seam::declared_flip(part, &ns);
    let live = seam::on(argv0, "flip-scan");
    (declared || live).then_some((ns, declared, live))
}

/// One forwarded call: the product driver found, the unchanged argv, and the values handed over.
struct Target<'a> {
    product: &'a [u8],
    args: &'a [std::ffi::OsString],
    name: &'a [u8],
    place: &'a [u8],
    cmd: &'a [u8],
}

impl<'a> Target<'a> {
    fn command(&self) -> Command {
        product_command(self.product, self.args, self.name, self.place)
    }
}

/// The call ends through the product driver with argv unchanged. On unix the process is
/// replaced, so the entry state crosses into the product driver; on Windows it runs with
/// inherited streams and its own exit code becomes ours.
#[cfg(unix)]
fn run_plain(target: &Target<'_>) -> i32 {
    use std::os::unix::process::CommandExt;
    let mut c = target.command();
    let err = c.exec();
    spawn_failure(target.cmd, &err)
}

#[cfg(not(unix))]
fn run_plain(target: &Target<'_>) -> i32 {
    let mut c = target.command();
    match c.status() {
        Ok(status) => status_rc(status),
        Err(err) => spawn_failure(target.cmd, &err),
    }
}

/// The product driver runs with its standard output captured, passed through stdin and stderr;
/// on a successful answer the scan flip condition applies to the captured bytes, which are
/// written unchanged otherwise, and the child's exit code is ours.
fn run_capture(target: &Target<'_>, ws: &[u8], ns: &[u8], declared: bool, live: bool) -> i32 {
    let mut c = target.command();
    c.stdout(Stdio::piped());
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

/// The thin second driver's entry: the suite's switches and hooks first, the place computed and
/// handed over, then the product file driver.
pub fn main(argv0: &OsStr, args: &[std::ffi::OsString]) -> i32 {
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
    let drawer = drawer_dir();
    let Some(product) = product_driver(&drawer) else {
        let label: &[u8] = if cmd.is_empty() { b"driver" } else { &cmd };
        return refuse(
            2,
            label,
            "ERR_DRIVER_NOT_FOUND",
            b"the product file driver is missing from the workspace storage drivers",
        );
    };
    let target = Target {
        product: &product,
        args,
        name: &name,
        place: &place,
        cmd: &cmd,
    };
    if let Some((ns, declared, live)) = scan_flip_seams(argv0, &part, args) {
        return run_capture(&target, &ws, &ns, declared, live);
    }
    run_plain(&target)
}

#[cfg(test)]
mod tests {
    use super::{
        handoff, known_command, main as forward_main, product_command, product_driver, run_capture,
        scan_flip_seams, trim_trailing_slashes, Target,
    };
    use ctx_storage::sys::{os_bytes, path_of, placed};
    use std::ffi::{OsStr, OsString};
    use std::io::Read;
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

    fn make_driver(path: PathBuf) -> Vec<u8> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).expect("the fixture test's driver folder");
        }
        std::fs::write(&path, b"driver\n").expect("the fixture test's driver file");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
                .expect("the fixture test's driver mode");
        }
        os_bytes(path.as_os_str())
    }

    #[test]
    fn the_handoff_adds_only_the_name_and_the_place() {
        let pairs = handoff(b"fixture", b".contexture/fixture");
        assert_eq!(pairs.len(), 2);
        assert_eq!(pairs[0].0, "CTX_DRIVER_NAME");
        assert_eq!(os_bytes(&pairs[0].1), b"fixture");
        assert_eq!(pairs[1].0, "CTX_DRIVER_PLACE");
        assert_eq!(os_bytes(&pairs[1].1), b".contexture/fixture");
    }

    #[test]
    fn the_product_driver_is_found_in_the_drawer_else_its_base_mirror() {
        let root = scratch("drawer");
        let drawer = root.join(".contexture");
        let missing = os_bytes(drawer.as_os_str());
        assert_eq!(product_driver(&missing), None);
        let expected = make_driver(
            root.join(".contexture/storage/drivers/posix")
                .join(String::from_utf8_lossy(&placed(b"driver")).into_owned()),
        );
        assert_eq!(product_driver(&missing), Some(expected.clone()));
        let mirror = scratch("mirror");
        let drawer = mirror.join(".contexture");
        std::fs::create_dir_all(&drawer).expect("the fixture test's mirror drawer");
        let mirrored = make_driver(
            mirror
                .join("base/.contexture/storage/drivers/posix")
                .join(String::from_utf8_lossy(&placed(b"driver")).into_owned()),
        );
        let drawer_b = os_bytes(drawer.as_os_str());
        assert_eq!(
            product_driver(&drawer_b),
            Some(ctx_storage::sys::q(&[
                &drawer_b,
                b"/../base/.contexture/storage/drivers/posix/driver",
                if cfg!(windows) { b".exe" } else { b"" },
            ]))
        );
        assert!(ctx_storage::sys::is_file(&mirrored));
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&mirror);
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
    fn trailing_slashes_are_trimmed_but_a_root_stays() {
        assert_eq!(trim_trailing_slashes(b"/a/b//".to_vec()), b"/a/b");
        assert_eq!(trim_trailing_slashes(b"/".to_vec()), b"/");
    }

    const HARNESS: &[u8] = b"\nrunning 1 test\n";
    const SCAN_ANSWER: &[u8] = br#"{"namespace":"n","items":[{"key":"a","value_b64":"YQ=="}]}"#;
    const FLIPPED_ANSWER: &[u8] =
        br#"{"namespace":"n","items":[{"key":"a","value_b64":"QUFBYQ=="}]}"#;

    const FAKE_SCAN: &str = r##"
use std::io::Write;
fn main() {
    let fail = std::env::args().any(|a| a == "fail");
    let answer = br#"{"namespace":"n","items":[{"key":"a","value_b64":"YQ=="}]}"#;
    let _ = std::io::stdout().write_all(answer);
    let _ = std::io::stdout().flush();
    std::process::exit(if fail { 3 } else { 0 });
}
"##;

    const FAKE_COMMAND: &str = r#"
use std::io::Write;
fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let name = std::env::var("CTX_DRIVER_NAME").unwrap_or_default();
    let place = std::env::var("CTX_DRIVER_PLACE").unwrap_or_default();
    let path = std::env::var_os("PATH").filter(|v| !v.is_empty()).map(|_| "yes").unwrap_or("no");
    let out = format!("args={}\nname={name}\nplace={place}\npath={path}\n", args.join("|"));
    let _ = std::io::stdout().write_all(out.as_bytes());
}
"#;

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

    fn build_helper(root: &Path, name: &str, source: &str) -> Vec<u8> {
        let src = root.join(format!("{name}.rs"));
        std::fs::write(&src, source).expect("the fake product source");
        let exe = root.join(format!("{name}{}", if cfg!(windows) { ".exe" } else { "" }));
        let out = Command::new("rustc")
            .args(["--edition=2021", "-O", "-o"])
            .arg(&exe)
            .arg(&src)
            .output()
            .expect("rustc for the fake product");
        assert!(
            out.status.success(),
            "rustc failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        os_bytes(exe.as_os_str())
    }

    fn place_product(path: &Path, bytes: &[u8]) {
        std::fs::create_dir_all(path.parent().expect("the product folder"))
            .expect("the product folder");
        std::fs::copy(path_of(bytes), path).expect("copy the fake product");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))
                .expect("the fake product mode");
        }
    }

    fn after_harness(out: &[u8]) -> &[u8] {
        assert!(
            out.starts_with(HARNESS),
            "unexpected harness header: {:?}",
            String::from_utf8_lossy(out)
        );
        &out[HARNESS.len()..]
    }

    fn run_capture_child(
        product: &[u8],
        ws: &Path,
        ns: &str,
        declared: bool,
        live: bool,
        args: &[&str],
    ) -> Output {
        let mut c = child_command("forward::tests::child_run_capture");
        c.env("FIXTURE_TEST_PRODUCT", path_of(product));
        c.env("FIXTURE_TEST_WS", ws);
        c.env("FIXTURE_TEST_NS", ns);
        c.env("FIXTURE_TEST_DECLARED", if declared { "1" } else { "0" });
        c.env("FIXTURE_TEST_LIVE", if live { "1" } else { "0" });
        c.env("FIXTURE_TEST_ARGS", args.join("\n"));
        c.output().expect("the capture child run")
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
    fn child_run_capture() {
        if std::env::var_os("FIXTURE_TEST_CHILD").is_none() {
            return;
        }
        let product = os_bytes(OsStr::new(
            &std::env::var("FIXTURE_TEST_PRODUCT").expect("the product env"),
        ));
        let ws = os_bytes(OsStr::new(
            &std::env::var("FIXTURE_TEST_WS").expect("the workspace env"),
        ));
        let ns = os_bytes(OsStr::new(
            &std::env::var("FIXTURE_TEST_NS").unwrap_or_default(),
        ));
        let declared = std::env::var("FIXTURE_TEST_DECLARED").unwrap_or_default() == "1";
        let live = std::env::var("FIXTURE_TEST_LIVE").unwrap_or_default() == "1";
        let args_text = std::env::var("FIXTURE_TEST_ARGS").unwrap_or_default();
        let args: Vec<OsString> = if args_text.is_empty() {
            Vec::new()
        } else {
            args_text.split('\n').map(OsString::from).collect()
        };
        let cmd = b"store.scan";
        let target = Target {
            product: &product,
            args: &args,
            name: b"fixture",
            place: b".contexture/fixture",
            cmd,
        };
        let rc = run_capture(&target, &ws, &ns, declared, live);
        std::process::exit(rc);
    }

    #[test]
    fn the_missing_product_driver_refuses_rc_two_with_its_one_line() {
        let ws = scratch("missing-driver");
        std::fs::create_dir_all(ws.join(".contexture")).expect("the drawer");
        let part = ws.join("part/twin/driver");
        let out = run_forward(&ws, &part, &["store.list"], &[]);
        assert_eq!(
            out.status.code(),
            Some(2),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(
            out.stderr,
            b"store.list: error: the product file driver is missing from the workspace storage drivers (ERR_DRIVER_NOT_FOUND)\n"
        );
        let out = run_forward(&ws, &part, &[], &[]);
        assert_eq!(out.status.code(), Some(2));
        assert_eq!(
            out.stderr,
            b"driver: error: the product file driver is missing from the workspace storage drivers (ERR_DRIVER_NOT_FOUND)\n"
        );
        let _ = std::fs::remove_dir_all(&ws);
    }

    #[test]
    fn product_command_keeps_argv_and_adds_only_the_name_and_the_place() {
        let root = scratch("command");
        let product = build_helper(&root, "fake-command", FAKE_COMMAND);
        let args: Vec<OsString> = ["store.put", "ns", "key with space", "é"]
            .iter()
            .map(OsString::from)
            .collect();
        let mut c = product_command(&product, &args, b"fixture", b".contexture/fixture");
        assert_eq!(os_bytes(c.get_program()), product);
        let got_args: Vec<Vec<u8>> = c.get_args().map(os_bytes).collect();
        assert_eq!(
            got_args,
            args.iter().map(|a| os_bytes(a)).collect::<Vec<_>>()
        );
        let envs: Vec<(Vec<u8>, Option<Vec<u8>>)> = c
            .get_envs()
            .map(|(k, v)| (os_bytes(k), v.map(os_bytes)))
            .collect();
        assert_eq!(
            envs,
            vec![
                (b"CTX_DRIVER_NAME".to_vec(), Some(b"fixture".to_vec())),
                (
                    b"CTX_DRIVER_PLACE".to_vec(),
                    Some(b".contexture/fixture".to_vec())
                ),
            ]
        );
        let out = c.output().expect("the fake product run");
        assert_eq!(
            out.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(
            out.stdout,
            "args=store.put|ns|key with space|é\nname=fixture\nplace=.contexture/fixture\npath=yes\n"
                .as_bytes()
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn pre_exec_fail_batch_refuses_before_the_place_and_only_for_a_batch() {
        let ws = scratch("fail-batch");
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
        let out = run_forward(&ws, &part, &["store.list"], &[]);
        assert_eq!(out.status.code(), Some(2));
        assert_eq!(
            out.stderr,
            b"store.list: error: the product file driver is missing from the workspace storage drivers (ERR_DRIVER_NOT_FOUND)\n"
        );
        std::fs::remove_file(seams.join("fail-batch")).expect("remove the seam");
        let out = run_forward(&ws, &part, &["store.batch"], &[]);
        assert_eq!(out.status.code(), Some(2));
        assert_eq!(
            out.stderr,
            b"store.batch: error: the product file driver is missing from the workspace storage drivers (ERR_DRIVER_NOT_FOUND)\n"
        );
        let _ = std::fs::remove_dir_all(&ws);
    }

    #[test]
    fn pre_exec_fail_behavior_answers_only_for_a_scratch_copy() {
        let ws = scratch("fail-behavior");
        let seams = ws.join(".contexture/twin-seams");
        std::fs::create_dir_all(&seams).expect("the seam folder");
        std::fs::write(seams.join("fail-behavior"), "1\n").expect("the fail-behavior seam");
        let scratch_part = ws.join(".contexture/tmp/behavior/twin/driver");
        let out = run_forward(&ws, &scratch_part, &["store.list"], &[]);
        assert_eq!(out.status.code(), Some(2));
        assert_eq!(out.stderr, b"");
        let live_part = ws.join("part/twin/driver");
        let out = run_forward(&ws, &live_part, &["store.list"], &[]);
        assert_eq!(out.status.code(), Some(2));
        assert_eq!(
            out.stderr,
            b"store.list: error: the product file driver is missing from the workspace storage drivers (ERR_DRIVER_NOT_FOUND)\n"
        );
        let _ = std::fs::remove_dir_all(&ws);
    }

    #[test]
    fn pre_exec_slow_batch_holds_its_pid_only_for_a_batch() {
        let ws = scratch("slow-batch");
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
        let bounded = run_forward_bounded(&ws, &part, &["store.list"], &[], 5)
            .expect("the non-batch call finished without holding");
        assert_eq!(bounded.0, 2);
        assert_eq!(
            bounded.1,
            b"store.list: error: the product file driver is missing from the workspace storage drivers (ERR_DRIVER_NOT_FOUND)\n"
        );
        let _ = std::fs::remove_dir_all(&ws);
    }

    #[test]
    fn pre_exec_slow_check_holds_its_pid_only_when_the_driver_is_configured() {
        let ws = scratch("slow-check");
        std::fs::create_dir_all(ws.join(".contexture")).expect("the drawer");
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
        assert_eq!(bounded.0, 2);
        assert_eq!(
            bounded.1,
            b"store.scan: error: the product file driver is missing from the workspace storage drivers (ERR_DRIVER_NOT_FOUND)\n"
        );
        let bounded = run_forward_bounded(&ws, &part, &["store.list"], &[], 5)
            .expect("the non-scan call finished without holding");
        assert_eq!(bounded.0, 2);
        let _ = std::fs::remove_dir_all(&ws);
    }

    #[test]
    fn pre_exec_slow_behavior_holds_its_pid_for_a_scratch_copy() {
        let ws = scratch("slow-behavior");
        let seams = ws.join(".contexture/twin-seams");
        std::fs::create_dir_all(&seams).expect("the seam folder");
        std::fs::write(seams.join("slow-behavior"), "1\n").expect("the slow-behavior seam");
        let scratch_part = ws.join(".contexture/tmp/behavior/twin/driver");
        let mut c = forward_child(&ws, &scratch_part, &["store.list"], &[]);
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
        let bounded =
            run_forward_bounded(&ws, &ws.join("part/twin/driver"), &["store.list"], &[], 5)
                .expect("the non-scratch call finished without holding");
        assert_eq!(bounded.0, 2);
        assert_eq!(
            bounded.1,
            b"store.list: error: the product file driver is missing from the workspace storage drivers (ERR_DRIVER_NOT_FOUND)\n"
        );
        let _ = std::fs::remove_dir_all(&ws);
    }

    #[test]
    fn run_capture_flips_only_a_successful_declared_scan_answer() {
        let root = scratch("capture");
        let product = build_helper(&root, "fake-scan", FAKE_SCAN);
        let ws = root.join("ws");
        std::fs::create_dir_all(&ws).expect("the capture workspace");
        let out = run_capture_child(&product, &ws, "docs", true, false, &[]);
        assert_eq!(out.status.code(), Some(0));
        assert_eq!(after_harness(&out.stdout), FLIPPED_ANSWER);
        let out = run_capture_child(&product, &ws, "docs", false, false, &[]);
        assert_eq!(out.status.code(), Some(0));
        assert_eq!(after_harness(&out.stdout), SCAN_ANSWER);
        let out = run_capture_child(&product, &ws, "docs", true, false, &["fail"]);
        assert_eq!(out.status.code(), Some(3));
        assert_eq!(after_harness(&out.stdout), SCAN_ANSWER);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn run_capture_applies_the_live_flip_from_the_second_scan() {
        let root = scratch("capture-live");
        let product = build_helper(&root, "fake-scan", FAKE_SCAN);
        let ws = root.join("ws");
        std::fs::create_dir_all(&ws).expect("the capture workspace");
        let out = run_capture_child(&product, &ws, "docs", false, true, &[]);
        assert_eq!(out.status.code(), Some(0));
        assert_eq!(after_harness(&out.stdout), SCAN_ANSWER);
        let out = run_capture_child(&product, &ws, "docs", false, true, &[]);
        assert_eq!(out.status.code(), Some(0));
        assert_eq!(after_harness(&out.stdout), FLIPPED_ANSWER);
        let counter = ws.join(".contexture/tmp/twin-scans.docs");
        assert_eq!(
            std::fs::read_to_string(counter).expect("the live flip counter"),
            "2\n"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_scan_flip_routes_through_main_with_argv_unchanged_and_the_captured_prefix() {
        let ws = scratch("flip-main");
        std::fs::create_dir_all(ws.join(".contexture")).expect("the drawer");
        let helpers = ws.join("helpers");
        std::fs::create_dir_all(&helpers).expect("the helper folder");
        let product = build_helper(&helpers, "fake-scan", FAKE_SCAN);
        let placed_path = ws
            .join(".contexture/storage/drivers/posix")
            .join(String::from_utf8_lossy(&placed(b"driver")).into_owned());
        place_product(&placed_path, &product);
        let part = ws.join("part/twin");
        std::fs::create_dir_all(&part).expect("the part folder");
        std::fs::write(part.join("scan-flip"), "docs\n").expect("the declared flip");
        let argv0 = part.join("driver");
        let out = run_forward(&ws, &argv0, &["store.scan", "docs"], &[]);
        assert_eq!(
            out.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(after_harness(&out.stdout), FLIPPED_ANSWER);
        let out = run_forward(&ws, &argv0, &["store.scan", "other"], &[]);
        assert_eq!(out.status.code(), Some(0));
        assert_eq!(after_harness(&out.stdout), SCAN_ANSWER);
        let out = run_forward(&ws, &argv0, &["store.list", "docs"], &[]);
        assert_eq!(out.status.code(), Some(0));
        assert_eq!(after_harness(&out.stdout), SCAN_ANSWER);
        std::fs::remove_file(part.join("scan-flip")).expect("remove the declared flip");
        let seams = ws.join(".contexture/twin-seams");
        std::fs::create_dir_all(&seams).expect("the seam folder");
        std::fs::write(seams.join("flip-scan"), "1\n").expect("the live flip seam");
        let out = run_forward(&ws, &argv0, &["store.scan", "docs"], &[]);
        assert_eq!(out.status.code(), Some(0));
        assert_eq!(after_harness(&out.stdout), SCAN_ANSWER);
        let out = run_forward(&ws, &argv0, &["store.scan", "docs"], &[]);
        assert_eq!(out.status.code(), Some(0));
        assert_eq!(after_harness(&out.stdout), FLIPPED_ANSWER);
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
        assert_eq!(out.status.code(), Some(2));
        assert_eq!(
            out.stderr,
            b"capability: error: the product file driver is missing from the workspace storage drivers (ERR_DRIVER_NOT_FOUND)\n"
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
