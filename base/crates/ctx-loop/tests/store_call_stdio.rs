//! The loop's storage call against the opened driver in process: a refusal keeps its exact code
//! and line with nothing on stdout, and a call reads no standard input so the caller's broken
//! stdout signal policy is untouched.

#![cfg(test)]

pub mod common;

use ctx_storage::sys::{mkdir_p, path_of, q, remove_tree};

const REFUSAL: &[u8] =
    b"driver-resolver: ERROR: storage driver 'ghost' is neither the core posix driver nor an installed driver package (ERR_DRIVER_NOT_FOUND)\n";
const START: &[u8] = b"<<<CTX_STORE_CALL_START>>>";
const END: &[u8] = b"<<<CTX_STORE_CALL_END>>>";

fn scratch(name: &str) -> Vec<u8> {
    let root = q(&[
        env!("CARGO_MANIFEST_DIR").as_bytes(),
        b"/../../../.contexture/tmp/harden-sigpipe-scope/store-call-",
        name.as_bytes(),
        b"-",
        std::process::id().to_string().as_bytes(),
    ]);
    remove_tree(&root);
    mkdir_p(&root);
    common::init_workspace(&root);
    common::declare(
        &root,
        "unit",
        "root: .contexture/units\nsuffix: .md\nkey: <unit...>\n",
    );
    root
}

fn between(out: &[u8]) -> Vec<u8> {
    let Some(s) = out.windows(START.len()).position(|w| w == START) else {
        return out.to_vec();
    };
    let rest = &out[s + START.len()..];
    match rest.windows(END.len()).position(|w| w == END) {
        Some(e) => rest[..e].to_vec(),
        None => rest.to_vec(),
    }
}

#[test]
fn store_call_stdio_child() {
    let Ok(root) = std::env::var("CTX_SIGPIPE_ROOT") else {
        return;
    };
    let mut out = std::io::stdout();
    {
        use std::io::Write;
        let _ = out.write_all(START);
        let _ = out.flush();
    }
    ctx_storage::entry::sigpipe();
    let store = common::store(root.as_bytes(), b"unit");
    let value = vec![b'x'; 1 << 20];
    let result = store.put(b"unit/k", &value);
    let report = match result {
        Ok(()) => b"rc=0\n".to_vec(),
        Err(f) => {
            let mut r = format!("rc={}\n", f.rc).into_bytes();
            r.extend_from_slice(&f.stderr);
            r
        }
    };
    std::fs::write(std::path::Path::new(&root).join("result"), report).expect("the result");
    {
        use std::io::Write;
        let _ = out.write_all(END);
        let _ = out.flush();
    }
}

// [the-engine-r-mvf01] a refused in-process call relays the driver's exact code and line, with
// nothing on stdout and no child started
#[test]
fn store_call_relays_a_refused_drivers_code_and_line() {
    let root = scratch("refused");
    std::fs::write(
        path_of(&q(&[&root, b"/.contexture/config"])),
        b"record.format: 2\nstorage.driver: ghost\n",
    )
    .expect("the config");
    let root_text = String::from_utf8(root.clone()).expect("the scratch path is utf-8");
    let mut cmd =
        std::process::Command::new(std::env::current_exe().expect("the test executable's path"));
    cmd.args([
        "--exact",
        "store_call_stdio_child",
        "--quiet",
        "--nocapture",
    ])
    .env("CTX_SIGPIPE_ROOT", root_text)
    .env_remove("CTX_STORE_RESOLVER")
    .env_remove("CTX_DIR")
    .env_remove("CTX_STORE_WORKSPACE")
    .env_remove("CTX_STORAGE_DRIVER")
    .stdout(std::process::Stdio::piped())
    .stderr(std::process::Stdio::piped());
    let out = cmd.output().expect("the storage call child");
    let result = std::fs::read(path_of(&q(&[&root, b"/result"]))).unwrap_or_default();
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        assert_eq!(
            out.status.signal(),
            None,
            "the child died by signal {:?} instead of relaying the refusal; result {:?}",
            out.status.signal(),
            String::from_utf8_lossy(&result)
        );
    }
    assert_eq!(
        between(&out.stdout),
        b"",
        "the call answers nothing on stdout: {}",
        String::from_utf8_lossy(&between(&out.stdout))
    );
    let mut expected = b"rc=2\n".to_vec();
    expected.extend_from_slice(REFUSAL);
    assert_eq!(
        (out.status.code(), result.as_slice()),
        (Some(0), expected.as_slice()),
        "stderr: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    remove_tree(&root);
}

#[cfg(unix)]
#[test]
fn store_call_broken_stdout_child() {
    let Ok(root) = std::env::var("CTX_SIGPIPE_STDOUT_ROOT") else {
        return;
    };
    let (reader, writer) = std::io::pipe().expect("a broken stdout pipe");
    drop(reader);
    // SAFETY: writer is an open descriptor; dup2 makes standard output its write end
    let moved = unsafe { dup2(std::os::unix::io::AsRawFd::as_raw_fd(&writer), 1) };
    assert_eq!(moved, 1, "the broken pipe takes standard output");
    drop(writer);
    if std::env::var_os("CTX_SIGPIPE_STDOUT_IGNORED").is_some() {
        ctx_storage::sys::ignore_sigpipe();
    } else {
        ctx_storage::entry::sigpipe();
    }
    let store = common::store(root.as_bytes(), b"unit");
    let called = match store.put(b"unit/k", b"payload\n") {
        Ok(()) => b"rc=0\n".to_vec(),
        Err(f) => {
            let mut r = format!("rc={}\n", f.rc).into_bytes();
            r.extend_from_slice(&f.stderr);
            r
        }
    };
    std::fs::write(std::path::Path::new(&root).join("called"), called)
        .expect("the call result marker");
    {
        use std::io::Write;
        let mut out = std::io::stdout();
        let _ = out.write_all(b"the answer\n");
        let _ = out.flush();
    }
    if std::env::var_os("CTX_SIGPIPE_STDOUT_IGNORED").is_none() {
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    std::fs::write(
        std::path::Path::new(&root).join("after"),
        b"reached past the broken stdout write\n",
    )
    .expect("the after marker");
    std::process::exit(0);
}

#[cfg(unix)]
extern "C" {
    fn dup2(old: std::os::raw::c_int, new: std::os::raw::c_int) -> std::os::raw::c_int;
}

// [the-engine-r-mvf01] an in-process storage call touches no standard output descriptor, so the
// caller's broken-stdout policy is kept: a default-SIGPIPE caller dies by SIGPIPE after the call
// while an ignored caller keeps its answer rc and survives
#[cfg(unix)]
#[test]
fn store_call_restores_the_callers_broken_stdout_sigpipe_policy() {
    let run = |name: &str, ignored: bool| -> (std::process::Output, Vec<u8>, Vec<u8>) {
        let root = scratch(name);
        let root_text = String::from_utf8(root.clone()).expect("the scratch path is utf-8");
        let mut cmd = std::process::Command::new(
            std::env::current_exe().expect("the test executable's path"),
        );
        cmd.args([
            "--exact",
            "store_call_broken_stdout_child",
            "--quiet",
            "--nocapture",
        ])
        .env("CTX_SIGPIPE_STDOUT_ROOT", &root_text)
        .env_remove("CTX_STORE_RESOLVER")
        .env_remove("CTX_DIR")
        .env_remove("CTX_STORE_WORKSPACE")
        .env_remove("CTX_STORAGE_DRIVER")
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
        if ignored {
            cmd.env("CTX_SIGPIPE_STDOUT_IGNORED", "1");
        } else {
            cmd.env_remove("CTX_SIGPIPE_STDOUT_IGNORED");
        }
        let out = cmd.output().expect("the storage call child");
        let called = std::fs::read(path_of(&q(&[&root, b"/called"]))).unwrap_or_default();
        let after = std::fs::read(path_of(&q(&[&root, b"/after"]))).unwrap_or_default();
        remove_tree(&root);
        (out, called, after)
    };
    let (default, called, after) = run("broken-stdout-default", false);
    assert_eq!(
        called,
        b"rc=0\n",
        "the default caller completed the store call: stderr {}",
        String::from_utf8_lossy(&default.stderr)
    );
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        assert_eq!(
            default.status.signal(),
            Some(13),
            "a default-SIGPIPE caller writing a broken stdout after a store call dies by SIGPIPE; after marker {:?}",
            String::from_utf8_lossy(&after)
        );
        assert!(
            after.is_empty(),
            "the broken stdout write ended the default caller: {:?}",
            String::from_utf8_lossy(&after)
        );
    }
    let (ignored, called, after) = run("broken-stdout-ignored", true);
    assert_eq!(
        called,
        b"rc=0\n",
        "the ignored caller completed the store call: stderr {}",
        String::from_utf8_lossy(&ignored.stderr)
    );
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        assert_eq!(ignored.status.signal(), None);
    }
    assert_eq!(
        (ignored.status.code(), after.as_slice()),
        (
            Some(0),
            b"reached past the broken stdout write\n".as_slice()
        ),
        "an ignored-SIGPIPE caller returns its answer rc: stderr {}",
        String::from_utf8_lossy(&ignored.stderr)
    );
}
