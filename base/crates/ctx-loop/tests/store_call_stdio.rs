//! The loop's storage call with a refusing resolver: the caller ignores SIGPIPE before it writes
//! the resolver's stdin, so a resolver that prints its refusal line and exits without reading the
//! input leaves the caller to relay that exact code and line instead of dying by signal 13, and
//! the call answers nothing on stdout.

#![cfg(test)]

mod common;

use ctx_loop::store::Store;
use ctx_storage::sys::{mkdir_p, path_of, q, remove_tree};

const REFUSAL: &[u8] =
    b"driver-resolver: ERROR: store.put refused before reading its input (ERR_INVALID_ARGUMENT)\n";
const START: &[u8] = b"<<<CTX_STORE_CALL_START>>>";
const END: &[u8] = b"<<<CTX_STORE_CALL_END>>>";

const RESOLVER: &str = r##"
use std::io::Write;

fn main() {
    let _ = std::io::stderr().write_all(b"driver-resolver: ERROR: store.put refused before reading its input (ERR_INVALID_ARGUMENT)\n");
    let _ = std::io::stderr().flush();
    std::process::exit(2);
}
"##;

fn scratch(name: &str) -> Vec<u8> {
    let root = q(&[
        env!("CARGO_MANIFEST_DIR").as_bytes(),
        b"/../../../.contexture/tmp/build-sigpipe/store-call-",
        name.as_bytes(),
        b"-",
        std::process::id().to_string().as_bytes(),
    ]);
    remove_tree(&root);
    mkdir_p(&root);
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
    // The product's entry restores default SIGPIPE when its caller left it default; this child
    // takes that same state before it writes through the loop's storage call.
    ctx_storage::entry::sigpipe();
    let store = Store::open(root.as_bytes(), b"unit");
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

// [the-engine-r-mvf01] the loop's storage call ignores SIGPIPE before it writes the resolver's
// stdin, so a resolver that refuses before reading leaves the caller to relay its exact code
// and line, with nothing on stdout
#[test]
fn store_call_ignores_sigpipe_and_relays_a_refused_resolvers_code_and_line() {
    let root = scratch("refused");
    common::place(&root, "store-call-stdio", RESOLVER);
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
