//! A portable storage resolver for the loop's tests: a small Rust program compiled at test runtime
//! by rustc into the drawer where the store finds it, so the tests run on every platform with no
//! shell script and no unix file modes.

use std::ffi::OsString;
use std::fs;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use ctx_loop::store::Store;
use ctx_storage::front::{EnvPaths, FrontEdge, Opened};
use ctx_storage::posix::Waits;
use ctx_storage::sys::{mkdir_p, path_of, q};

/// Makes each placed program's temporary names unique within the process.
static NEXT_TMP: AtomicUsize = AtomicUsize::new(0);

/// A fixed clock for opened call edges.
pub fn fixed_time(_format: &str) -> Vec<u8> {
    b"20260101-000000".to_vec()
}

fn append(a: &[u8], b: &[u8]) -> Vec<u8> {
    let mut v = a.to_vec();
    v.extend_from_slice(b);
    v
}

/// The storage opened for one test workspace root and the edge values an app reads once.
pub fn opened(root: &[u8]) -> (Opened, FrontEdge) {
    let drawer = append(root, b"/.contexture");
    let tmp = append(root, b"/.contexture/tmp");
    let opened = Opened::new(
        root.to_vec(),
        drawer,
        tmp.clone(),
        Waits::product(),
        Vec::new(),
    );
    let edge = FrontEdge {
        pwd: root.to_vec(),
        me: append(root, b"/me"),
        help: false,
        env_driver: Vec::new(),
        scratch_root: tmp,
        stop: ctx_storage::stop::Stop::none(),
        move_token: Vec::new(),
        pid: b"4242".to_vec(),
        start_token: None,
        local_time: fixed_time,
        env_paths: EnvPaths::default(),
        nonce_seed: 4242,
        driver: None,
    };
    (opened, edge)
}

/// One store opened over a test workspace root for the namespace.
pub fn store(root: &[u8], ns: &[u8]) -> Store {
    let (o, e) = opened(root);
    Store::open(&o, &e, ns)
}

/// Make the drawer folders, format 2, and the placeable core driver for a soft workspace.
pub fn init_workspace(root: &[u8]) {
    mkdir_p(&q(&[root, b"/.contexture/tmp"]));
    mkdir_p(&q(&[root, b"/.contexture/storage/drivers/posix"]));
    fs::write(
        path_of(&q(&[root, b"/.contexture/config"])),
        b"record.format: 2\n",
    )
    .expect("the config");
    let driver = q(&[
        root,
        b"/.contexture/storage/drivers/posix/driver",
        std::env::consts::EXE_SUFFIX.as_bytes(),
    ]);
    fs::write(path_of(&driver), b"").expect("the driver file");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path_of(&driver), fs::Permissions::from_mode(0o755))
            .expect("the driver mode");
    }
}

/// Declare one module namespace and its data file.
pub fn declare(root: &[u8], ns: &str, data: &str) {
    let dir = q(&[root, b"/.contexture/modules/", ns.as_bytes()]);
    mkdir_p(&dir);
    fs::write(
        path_of(&q(&[&dir, b"/module"])),
        format!("# summary: {ns}\n# data-format: 1\n"),
    )
    .expect("the module manifest");
    fs::write(path_of(&q(&[&dir, b"/data"])), data).expect("the data file");
}

/// Plant one file under a workspace root, making its parent folders.
pub fn plant(root: &[u8], rel: &[u8], bytes: &[u8]) {
    let at = q(&[root, b"/", rel]);
    if let Some(slash) = at.iter().rposition(|&c| c == b'/') {
        mkdir_p(&at[..slash]);
    }
    fs::write(path_of(&at), bytes).expect("the plant");
}

/// Place one labeled resolver source in the drawer where the store finds the scripts entry: the
/// compiled program is placed at `driver-resolver` (with the host's `.exe` suffix on Windows), a
/// plain file of its own per drawer, so no test shares a started program's file with another.
pub fn place(root: &[u8], label: &str, source: &str) {
    let at = q(&[root, b"/.contexture/storage/scripts"]);
    mkdir_p(&at);
    let dest = q(&[
        &at,
        b"/driver-resolver",
        std::env::consts::EXE_SUFFIX.as_bytes(),
    ]);
    place_at(&dest, label, source);
}

/// Place one labeled program source at the exact path given, creating its folder first: rustc
/// compiles the source to a unique temporary sibling and the parent only renames it into place, so
/// the parent never holds a write descriptor on an executable file another test thread's child
/// could inherit. The placed file is a plain file of its own, its name already carrying the host's
/// `.exe` suffix where the caller asks for one.
pub fn place_at(dest: &[u8], label: &str, source: &str) {
    let dest = path_of(dest);
    let parent = dest.parent().expect("the placed program's folder");
    fs::create_dir_all(parent).expect("the placed program's folder");
    let n = NEXT_TMP.fetch_add(1, Ordering::Relaxed);
    let suffix = std::env::consts::EXE_SUFFIX;
    let name = dest
        .file_name()
        .expect("the placed program's name")
        .to_string_lossy()
        .into_owned();
    let stem = name.strip_suffix(suffix).unwrap_or(&name);
    let tmp_bin = parent.join(format!(
        ".{stem}.tmp.{}.{}{}",
        std::process::id(),
        n,
        suffix
    ));
    let tmp_src = parent.join(format!("{label}-src-{}-{}.rs", std::process::id(), n));
    fs::write(&tmp_src, source).expect("the placed program's source");
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| OsString::from("rustc"));
    let status = Command::new(rustc)
        .arg("--edition=2021")
        .arg("-o")
        .arg(&tmp_bin)
        .arg(&tmp_src)
        .status()
        .expect("rustc compiles the test resolver");
    let _ = fs::remove_file(&tmp_src);
    assert!(status.success(), "the test resolver compiled");
    #[cfg(windows)]
    if dest.exists() {
        fs::remove_file(&dest).expect("the old placed program");
    }
    fs::rename(&tmp_bin, &dest).expect("the placed program");
}
