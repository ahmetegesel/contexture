//! A portable storage resolver for the loop's tests: a small Rust program compiled at test runtime
//! by rustc into the drawer where the store finds it, so the tests run on every platform with no
//! shell script and no unix file modes.

use std::ffi::OsString;
use std::fs;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use ctx_storage::sys::{mkdir_p, path_of, q};

/// Makes each placed program's temporary names unique within the process.
static NEXT_TMP: AtomicUsize = AtomicUsize::new(0);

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
