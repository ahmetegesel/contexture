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
    use super::{handoff, known_command, product_driver, scan_flip_seams, trim_trailing_slashes};
    use ctx_storage::sys::{os_bytes, placed};
    use std::ffi::OsString;
    use std::path::PathBuf;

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
            scan_flip_seams(std::ffi::OsStr::new(&argv0), &part_b, &args)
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
}
