//! Resolver entry counting: the standing record and trace written before any gate, with the
//! raw first token as the operation and a batch's action count from the raw stdin bytes.

#![cfg(test)]

#[cfg(unix)]
use std::ffi::OsString;

#[cfg(unix)]
const VARS: [&str; 3] = [
    "CTX_TEST_STORAGE_LOG",
    "CTX_TEST_STORAGE_TRACE",
    "CTX_TEST_CHILD_LOG",
];

#[cfg(unix)]
#[test]
fn resolver_entry_counts_before_gates() {
    use std::os::fd::AsFd;
    use std::sync::Mutex;

    static ENV: Mutex<()> = Mutex::new(());
    let _lock = ENV.lock().unwrap_or_else(|e| e.into_inner());
    let root = std::env::temp_dir().join(format!("ctx-callcount-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("test scratch");
    let log = root.join("storage.log");
    let trace = root.join("trace.jsonl");
    let saved_pwd = std::env::var_os("PWD");
    let saved_ceil = std::env::var_os("CTX_CEILING_DIRECTORIES");
    let saved_dir = std::env::var_os("CTX_DIR");
    let saved_cwd = std::env::current_dir().expect("test cwd");
    for key in VARS {
        std::env::remove_var(key);
    }
    std::env::set_var("CTX_TEST_STORAGE_LOG", &log);
    std::env::set_var("CTX_TEST_STORAGE_TRACE", &trace);
    std::env::set_var("CTX_CEILING_DIRECTORIES", &root);
    std::env::remove_var("CTX_DIR");
    std::env::remove_var("PWD");
    std::env::set_current_dir(&root).expect("test cwd");
    let saved_stdin = std::io::stdin()
        .as_fd()
        .try_clone_to_owned()
        .map(std::fs::File::from)
        .expect("stdin clone");
    let argv0 = OsString::from("driver-resolver");
    let run = |items: &[&str]| {
        let a: Vec<OsString> = items.iter().map(OsString::from).collect();
        ctx_storage::resolver::main(&argv0, &a)
    };
    assert_eq!(run(&["store.get", "unit", "u/state"]), 1);
    assert_eq!(run(&["store.list", "unit", "scope/"]), 1);
    let wire = root.join("wire");
    std::fs::write(
        &wire,
        b"action=put\nkey=a\nvalue_b64=QQ==\nnoise\naction=delete\nkey=b\naction=put\nkey=c\nvalue_b64=QQ==\n",
    )
    .expect("wire file");
    let wire_file = std::fs::File::open(&wire).expect("wire open");
    assert!(ctx_storage::sys::stdin_from(&wire_file));
    assert_eq!(run(&["store.batch", "unit"]), 1);
    assert!(ctx_storage::sys::stdin_from(&saved_stdin));
    assert_eq!(run(&["--driver=fixture"]), 1);
    std::env::set_current_dir(&saved_cwd).expect("test cwd");
    match saved_pwd {
        Some(p) => std::env::set_var("PWD", p),
        None => std::env::remove_var("PWD"),
    }
    match saved_ceil {
        Some(p) => std::env::set_var("CTX_CEILING_DIRECTORIES", p),
        None => std::env::remove_var("CTX_CEILING_DIRECTORIES"),
    }
    match saved_dir {
        Some(p) => std::env::set_var("CTX_DIR", p),
        None => std::env::remove_var("CTX_DIR"),
    }
    let stood = String::from_utf8(std::fs::read(&log).expect("log")).expect("utf8 log");
    assert_eq!(
        stood,
        "store.get\nstore.list\nstore.batch 3\n--driver=fixture\n"
    );
    let traced = String::from_utf8(std::fs::read(&trace).expect("trace")).expect("utf8 trace");
    assert_eq!(
        traced,
        concat!(
            "{\"op\":\"store.get\",\"args\":[\"unit\",\"u/state\"]}\n",
            "{\"op\":\"store.list\",\"args\":[\"unit\",\"scope/\"]}\n",
            "{\"op\":\"store.batch\",\"args\":[\"unit\"],\"writes\":3}\n",
            "{\"op\":\"--driver=fixture\",\"args\":[]}\n"
        )
    );
    for key in VARS {
        std::env::remove_var(key);
    }
    let _ = std::fs::remove_dir_all(&root);
}
