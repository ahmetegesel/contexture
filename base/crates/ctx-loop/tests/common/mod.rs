//! A portable storage resolver for the loop's tests: a small Rust program compiled at test runtime
//! by rustc into the cargo target's temp folder and copied into the drawer where the store finds
//! it, so the tests run on every platform with no shell script and no unix file modes.

use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use ctx_storage::sys::{mkdir_p, path_of, q};

/// Serializes one label's first compile, so concurrent tests share one source and one output file.
static COMPILE: Mutex<()> = Mutex::new(());

/// Makes each placed program's temporary sibling name unique within the process.
static NEXT_TMP: AtomicUsize = AtomicUsize::new(0);

/// Compile one labeled resolver source once into the cargo target's temp folder and hand back the
/// compiled program's path. It is a plain rustc build with no dependencies, the same form the
/// engine tests' wrapper resolver takes.
fn compiled(label: &str, source: &str) -> PathBuf {
    let _guard = COMPILE.lock().unwrap_or_else(|e| e.into_inner());
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("ctx-loop-resolvers-{}", std::process::id()));
    fs::create_dir_all(&dir).expect("the resolver folder");
    let out = dir.join(format!("{label}{}", std::env::consts::EXE_SUFFIX));
    if !out.is_file() {
        let src = dir.join(format!("{label}.rs"));
        fs::write(&src, source).expect("the resolver source");
        let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| OsString::from("rustc"));
        let status = Command::new(rustc)
            .arg("--edition=2021")
            .arg("-o")
            .arg(&out)
            .arg(&src)
            .status()
            .expect("rustc compiles the test resolver");
        assert!(status.success(), "the test resolver compiled");
    }
    out
}

/// Place one labeled resolver source in the drawer where the store finds the scripts entry: the
/// compiled program is copied to `driver-resolver` (with the host's `.exe` suffix on Windows), a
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

/// Place one labeled program source at the exact path given, creating its folder first: the
/// compiled program is copied there as a plain file of its own, its name already carrying the
/// host's `.exe` suffix where the caller asks for one.
pub fn place_at(dest: &[u8], label: &str, source: &str) {
    let dest = path_of(dest);
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).expect("the placed program's folder");
    }
    let mut tmp_name = OsString::from(".");
    tmp_name.push(dest.file_name().expect("the placed program's name"));
    tmp_name.push(format!(
        ".tmp.{}.{}",
        std::process::id(),
        NEXT_TMP.fetch_add(1, Ordering::Relaxed)
    ));
    let tmp = dest.with_file_name(tmp_name);
    fs::copy(compiled(label, source), &tmp).expect("the placed program");
    #[cfg(windows)]
    if dest.exists() {
        fs::remove_file(&dest).expect("the old placed program");
    }
    fs::rename(&tmp, &dest).expect("the placed program");
}
