//! The unit module's data script keeps its caller's broken-stdout policy after a store call: a
//! default-SIGPIPE caller writing to a broken stdout dies by SIGPIPE (141), so the answer is
//! never silently lost with rc 0.
#![cfg(test)]
#![cfg(unix)]

use std::fs;
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT: AtomicUsize = AtomicUsize::new(0);

fn workspace(name: &str) -> PathBuf {
    let w = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("harden-sigpipe-scope")
        .join(name);
    let _ = fs::remove_dir_all(&w);
    let c = w.join(".contexture");
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.contexture/modules");
    for (module, files) in [
        ("unit", &["module", "data"][..]),
        ("lane", &["module"][..]),
        ("rhythm", &["module"][..]),
        ("store", &["module", "data"][..]),
    ] {
        fs::create_dir_all(c.join("modules").join(module)).unwrap();
        for f in files {
            fs::copy(
                src.join(module).join(f),
                c.join("modules").join(module).join(f),
            )
            .unwrap();
        }
    }
    fs::write(c.join("config"), "record.format: 1\n").unwrap();
    fs::create_dir_all(c.join("tmp")).unwrap();
    for p in [
        "storage/scripts/driver-resolver",
        "storage/scripts/store-data",
        "storage/drivers/posix/driver",
        "modules/unit/scripts/data",
    ] {
        let d = c.join(p);
        fs::create_dir_all(d.parent().unwrap()).unwrap();
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let tmp = d.with_file_name(format!(
            ".{}.tmp.{}.{n}",
            d.file_name().unwrap().to_string_lossy(),
            std::process::id()
        ));
        fs::copy(env!("CARGO_BIN_EXE_ctx"), &tmp).unwrap();
        #[cfg(windows)]
        {
            let _ = fs::remove_file(&d);
        }
        fs::rename(&tmp, &d).unwrap();
    }
    w
}

fn data_script(w: &Path) -> Command {
    let mut c = Command::new(w.join(".contexture/modules/unit/scripts/data"));
    c.arg("session.list")
        .current_dir(w)
        .env_clear()
        .env("PWD", w)
        .env("CTX_ROOT", w)
        .env("CTX_STORE_ROOT", w)
        .env(
            "CTX_STORE_RESOLVER",
            w.join(".contexture/storage/scripts/driver-resolver"),
        )
        .env("TMPDIR", w.join(".contexture/tmp"));
    c.stdin(Stdio::null()).stderr(Stdio::piped());
    c
}

#[test]
fn the_data_script_returns_141_on_broken_stdout_after_a_store_call() {
    let w = workspace("data-script-broken");
    let normal = data_script(&w).stdout(Stdio::piped()).output().unwrap();
    assert_eq!(
        (
            normal.status.code(),
            normal.stdout.as_slice(),
            String::from_utf8_lossy(&normal.stderr).into_owned()
        ),
        (
            Some(0),
            b"{\"store\":\"absent\",\"units\":[]}\n".as_slice(),
            String::new()
        )
    );
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    let broken = data_script(&w).stdout(writer).output().unwrap();
    assert_eq!(
        broken.status.signal(),
        Some(13),
        "the default-SIGPIPE data script dies by SIGPIPE on broken stdout: {:?} stderr {}",
        broken.status,
        String::from_utf8_lossy(&broken.stderr)
    );
    assert!(
        broken.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&broken.stderr)
    );
    let _ = fs::remove_dir_all(&w);
}
