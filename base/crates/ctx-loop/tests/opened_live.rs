//! The opened storage live in one process: format and configured driver re-read at every call,
//! option values a snapshot of the edge, the freeze token, the help override, the hook family's
//! scrub and stderr kept, the notice and absent rules, modes/has/data_reader/diagnose in process,
//! and no child started by any of them.

#![cfg(test)]

pub mod common;

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use ctx_loop::store::Store;
use ctx_storage::sys::{path_of, q, remove_tree};

static NEXT: AtomicUsize = AtomicUsize::new(0);
static ENV_LOCK: Mutex<()> = Mutex::new(());

const MODES: &[u8] =
    b"exact\ta case-insensitive substring of one line, the first matching line as the snippet, alike on every driver\n";
const GHOST: &[u8] = b"driver-resolver: ERROR: storage driver 'ghost' is neither the core posix driver nor an installed driver package (ERR_DRIVER_NOT_FOUND)\n";

fn scratch(label: &str) -> Vec<u8> {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("opened-live-{label}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("test scratch");
    let bytes = root.to_string_lossy().as_bytes().to_vec();
    common::init_workspace(&bytes);
    common::declare(&bytes, "note", "root: .contexture/notes\nkey: <id>\n");
    bytes
}

fn write_config(root: &[u8], text: &str) {
    std::fs::write(
        path_of(&q(&[root, b"/.contexture/config"])),
        text.as_bytes(),
    )
    .expect("the config");
}

fn plant_freeze_marker(root: &[u8], pid: &[u8]) {
    let mark = q(&[root, b"/.contexture/tmp/locks/storage-moving"]);
    ctx_storage::sys::mkdir_p(&mark);
    std::fs::write(path_of(&q(&[&mark, b"/pid"])), pid).expect("the pid");
    std::fs::write(path_of(&q(&[&mark, b"/target"])), b"posix\n").expect("the target");
    std::fs::write(path_of(&q(&[&mark, b"/source"])), b"posix\n").expect("the source");
}

#[test]
fn one_open_store_rereads_the_record_format_at_every_call() {
    let root = scratch("format");
    let store = common::store(&root, b"note");
    store.put(b"a", b"one\n").expect("the first put");
    assert_eq!(store.get(b"a").expect("the read"), Some(b"one\n".to_vec()));

    write_config(&root, "record.format: 3\nrecord.written-by: 9.9.9\n");
    let newer = "driver-resolver: error: this drawer's record.format is 3, written by ctx 9.9.9, newer than this ctx reads (2); update ctx to a version that reads it (ERR_INVALID_TRANSITION)\n";
    let refused = store
        .list(b"")
        .expect_err("the newer format refuses the read");
    assert_eq!(refused.rc, 1);
    assert_eq!(String::from_utf8_lossy(&refused.stderr), newer);
    let write_refused = store
        .put(b"a", b"lost\n")
        .expect_err("the newer format refuses the write");
    assert_eq!(write_refused.rc, 1);
    assert_eq!(String::from_utf8_lossy(&write_refused.stderr), newer);

    write_config(&root, "record.format: not-a-number\n");
    let malformed = store.list(b"").expect_err("the malformed format refuses");
    assert_ne!(malformed.rc, 0);
    assert!(
        String::from_utf8_lossy(&malformed.stderr).contains("record.format"),
        "{}",
        String::from_utf8_lossy(&malformed.stderr)
    );

    write_config(&root, "record.format: 1\n");
    store
        .put(b"a", b"two\n")
        .expect("format 1 stays provisionally admitted");
    assert_eq!(store.get(b"a").expect("the read"), Some(b"two\n".to_vec()));

    write_config(&root, "record.format: 2\n");
    store.put(b"a", b"three\n").expect("format 2 lands");
    assert_eq!(
        store.get(b"a").expect("the read"),
        Some(b"three\n".to_vec())
    );
    remove_tree(&root);
}

#[test]
fn one_open_store_rereads_the_configured_driver_at_every_call() {
    let root = scratch("driver");
    let store = common::store(&root, b"note");
    store.put(b"a", b"one\n").expect("the posix put");

    write_config(&root, "record.format: 2\nstorage.driver: ghost\n");
    let ghost = store.get(b"a").expect_err("ghost refuses");
    assert_eq!(ghost.rc, 2);
    assert_eq!(ghost.stderr, GHOST);

    write_config(&root, "record.format: 2\nstorage.driver: ../bad\n");
    let bad = store
        .list(b"")
        .expect_err("the malformed driver name refuses");
    assert_ne!(bad.rc, 0);
    assert!(
        String::from_utf8_lossy(&bad.stderr).contains("malformed storage driver name"),
        "{}",
        String::from_utf8_lossy(&bad.stderr)
    );

    write_config(&root, "record.format: 2\nstorage.driver: posix\n");
    assert_eq!(store.get(b"a").expect("the read"), Some(b"one\n".to_vec()));
    remove_tree(&root);
}

#[test]
fn option_values_are_a_snapshot_and_change_of_environment_after_build_changes_no_call() {
    let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let root = scratch("options");
    let (opened, edge) = common::opened(&root);
    let store = Store::open(&opened, &edge, b"note");
    store.put(b"a", b"one\n").expect("the put before");

    std::env::set_var("CTX_STORAGE_DRIVER", "ghost");
    std::env::set_var("CTX_HELP", "1");
    std::env::set_var(
        "CTX_SCRATCH_ROOT",
        path_of(&q(&[&root, b"/no-such-scratch"])),
    );
    std::env::set_var("CTX_BATCH_TEST_STOP", "action:1");
    std::env::set_var("CTX_STORAGE_MOVE", "tok");
    let got = store.get(b"a").expect("the read after");
    let put = store.put(b"b", b"two\n");
    std::env::remove_var("CTX_STORAGE_DRIVER");
    std::env::remove_var("CTX_HELP");
    std::env::remove_var("CTX_SCRATCH_ROOT");
    std::env::remove_var("CTX_BATCH_TEST_STOP");
    std::env::remove_var("CTX_STORAGE_MOVE");

    assert_eq!(got, Some(b"one\n".to_vec()));
    put.expect("the write after");
    assert_eq!(store.get(b"b").expect("the read"), Some(b"two\n".to_vec()));
    remove_tree(&root);
}

#[test]
fn help_mode_override_is_a_call_value() {
    let root = scratch("help");
    let (opened, edge) = common::opened(&root);
    let store = Store::open(&opened, &edge, b"note");
    let helping = store.with_help(true);
    let refused = helping
        .put(b"a", b"one\n")
        .expect_err("help refuses writes");
    assert_eq!(refused.rc, 1);
    assert_eq!(
        refused.stderr,
        b"driver-resolver: ERROR: store.put refused in help mode: help writes nothing (ERR_INVALID_ARGUMENT)\n"
    );
    helping.get(b"a").expect("help reads");

    let mut edge_help = common::opened(&root).1;
    edge_help.help = true;
    let store = Store::open(&opened, &edge_help, b"note");
    store.get(b"a").expect("a read under edge help mode");
    let plain = store.with_help(false);
    plain.put(b"a", b"one\n").expect("the override writes");
    remove_tree(&root);
}

#[test]
fn freeze_token_as_a_call_value_passes_a_live_marker_and_is_empty_when_unfrozen() {
    let root = scratch("freeze");
    let pid = std::process::id().to_string().into_bytes();
    plant_freeze_marker(&root, &pid);
    let store = common::store(&root, b"note");
    let refused = store
        .put(b"a", b"one\n")
        .expect_err("the marker refuses the unfrozen call");
    assert_eq!(refused.rc, 2);
    assert_eq!(
        refused.stderr,
        b"store.put: error: storage is being moved to another driver; retry after the move ends (ERR_STORAGE_LOCKED)\n"
    );
    let frozen = store.with_freeze(Some(pid));
    frozen.put(b"a", b"one\n").expect("the frozen write passes");
    assert_eq!(frozen.get(b"a").expect("the read"), Some(b"one\n".to_vec()));
    remove_tree(&root);
}

#[test]
fn notice_relays_on_success_and_rc_one_reads_as_absent() {
    let root = scratch("notice");
    common::declare(
        &root,
        "note",
        "root: .contexture/new\nfallback_root: .contexture/old\nkey: <id>\n",
    );
    common::plant(&root, b".contexture/old/k", b"legacy\n");
    let store = common::store(&root, b"note");
    assert!(store.notice.borrow().is_empty());
    assert_eq!(
        store.get(b"k").expect("the read"),
        Some(b"legacy\n".to_vec())
    );
    let notice = String::from_utf8_lossy(&store.notice.borrow()).into_owned();
    assert!(
        notice.contains("was read from its deprecated fallback root"),
        "{notice}"
    );
    store.notice.borrow_mut().clear();
    assert_eq!(
        store.get(b"no-such-key").expect("absent is not a failure"),
        None
    );
    assert!(store.notice.borrow().is_empty());
    remove_tree(&root);
}

#[test]
fn modes_has_data_reader_and_diagnose_answer_in_process() {
    let root = scratch("diagnose");
    let store = common::store(&root, b"note");
    store.put(b"a", b"one\n").expect("the put");
    assert_eq!(store.modes().expect("the modes"), MODES);
    assert!(store.has(b"store").expect("the capability"));
    assert!(!store.has(b"no.such").expect("the absent capability"));

    let direct = ctx_storage::store_data::answer(Some(&root), b"", &[b"note", b"--with-fields"]);
    assert_eq!(direct.rc, 0);
    assert_eq!(
        store
            .data_reader(b"note", b"--with-fields")
            .expect("the data reader answer"),
        direct.stdout
    );
    let missing = ctx_storage::store_data::answer(Some(&root), b"", &[b"nosuch", b"--with-fields"]);
    let failed = store
        .data_reader(b"nosuch", b"--with-fields")
        .expect_err("the missing namespace refuses");
    assert_eq!(failed.rc, missing.rc);
    assert_eq!(failed.stderr, missing.stderr);
    assert!(
        String::from_utf8_lossy(&failed.stderr).contains("declared by no module data file"),
        "{}",
        String::from_utf8_lossy(&failed.stderr)
    );

    let capability = ctx_loop::diagnose::call(&store, b"capability", &[]);
    assert_eq!(capability.code, 0);
    assert!(
        String::from_utf8_lossy(&capability.out).contains("\"driver\":\"posix\""),
        "{}",
        String::from_utf8_lossy(&capability.out)
    );
    assert_eq!(ctx_loop::diagnose::modes(&store), MODES);
    let health = ctx_loop::diagnose::call(&store, b"storage.health", &[b"note"]);
    assert_eq!(health.code, 0);
    assert!(String::from_utf8_lossy(&health.out).contains("\"health\":\"ok\""));

    write_config(&root, "record.format: 2\nstorage.driver: ghost\n");
    let mapped = ctx_loop::diagnose::call(&store, b"capability", &[]);
    assert_eq!(mapped.code, 2);
    assert_eq!(mapped.out, Vec::<u8>::new());
    assert_eq!(mapped.err, GHOST);
    assert_eq!(ctx_loop::diagnose::modes(&store), Vec::<u8>::new());
    remove_tree(&root);
}

#[test]
fn hook_family_scrubs_edge_env_driver_keeps_edge_help_and_keeps_driver_stderr() {
    let root = scratch("hook");
    let (opened, mut edge) = common::opened(&root);
    edge.env_driver = b"ghost".to_vec();
    let store = Store::open(&opened, &edge, b"note");

    let resolved = store.resolve_driver(b"posix");
    assert_eq!(resolved.code, 0);
    assert!(!resolved.out.is_empty());
    let move_state = store.move_state();
    assert_eq!(
        move_state.code,
        0,
        "the edge's ghost driver value is scrubbed: {}",
        String::from_utf8_lossy(&move_state.out)
    );
    let keys = store.driver_keys(b"posix", b"note");
    assert_eq!(keys.code, 0);
    assert!(String::from_utf8_lossy(&keys.out).contains("\"keys\""));
    let decls = store.declaration_list();
    assert_eq!(decls.code, 0);
    assert!(String::from_utf8_lossy(&decls.out).contains("note"));
    let bad = store.resolve_driver(b"../bad");
    assert_ne!(bad.code, 0);
    assert!(
        !bad.err.is_empty(),
        "the hook family keeps the driver's stderr"
    );
    let ghost = store.resolve_driver(b"ghost");
    assert_eq!(ghost.code, 2);
    assert_eq!(ghost.out, Vec::<u8>::new());
    assert_eq!(ghost.err, GHOST);
    remove_tree(&root);
}

#[test]
fn store_and_diagnose_calls_start_no_child_and_count_storage_calls() {
    let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let root = scratch("no-child");
    let storage_log = path_of(&q(&[&root, b"/storage.log"]));
    let child_log = path_of(&q(&[&root, b"/children.log"]));
    std::env::set_var("CTX_TEST_STORAGE_LOG", &storage_log);
    std::env::set_var("CTX_TEST_CHILD_LOG", &child_log);
    let store = common::store(&root, b"note");
    store.put(b"a", b"one\n").expect("the put");
    store.get(b"a").expect("the get");
    store.modes().expect("the modes");
    store.has(b"store").expect("the has");
    store
        .data_reader(b"note", b"--with-fields")
        .expect("the data reader");
    let _ = ctx_loop::diagnose::call(&store, b"capability", &[]);
    let _ = ctx_loop::diagnose::modes(&store);
    std::env::remove_var("CTX_TEST_STORAGE_LOG");
    std::env::remove_var("CTX_TEST_CHILD_LOG");

    let calls = std::fs::read_to_string(&storage_log).unwrap_or_default();
    assert!(
        !calls.trim().is_empty(),
        "the storage counter saw the in-process calls"
    );
    assert!(
        std::fs::read(&child_log).unwrap_or_default().is_empty(),
        "no child started through entry::child"
    );
    remove_tree(&root);
}

#[test]
fn store_diagnose_and_opened_call_paths_read_no_environment_and_start_no_process() {
    let store_src = include_str!("../src/store.rs");
    let impl_slice = {
        let start = store_src.find("impl Store {").expect("the store impl");
        let end = store_src
            .find("pub use crate::turn::LibLock;")
            .expect("the store impl end");
        &store_src[start..end]
    };
    for forbidden in [
        "Command::new",
        "Stdio",
        "entry::child",
        "std::process",
        "env_bytes(",
        "shell_pwd(",
        "current_exe(",
        "std::env",
        "CTX_STORE_RESOLVER",
        "fn resolver(",
        "hook_resolver",
        "struct Flight",
    ] {
        assert!(
            !impl_slice.contains(forbidden),
            "the Store impl names {forbidden}"
        );
    }
    let hook_start = impl_slice
        .find("fn hook_call(")
        .expect("the hook call slice");
    let hook_end = impl_slice[hook_start..]
        .find("/// Whether the configured driver resolves")
        .expect("the hook call slice end")
        + hook_start;
    let hook_slice = &impl_slice[hook_start..hook_end];
    assert!(
        hook_slice.contains("env_driver: Some(Vec::new())"),
        "the hook family scrubs the edge driver value"
    );
    assert!(
        hook_slice.contains("err: answer.stderr"),
        "the hook family keeps the driver's stderr for the configuration hook's relay"
    );
    let diag_src = include_str!("../src/diagnose.rs");
    let diag_prod = diag_src.split("#[cfg(test)]").next().unwrap_or(diag_src);
    for forbidden in [
        "Command::new",
        "Stdio",
        "entry::child",
        "std::process",
        "env_bytes(",
        "shell_pwd(",
        "current_exe(",
        "std::env",
    ] {
        assert!(
            !diag_prod.contains(forbidden),
            "diagnose production names {forbidden}"
        );
    }
    let front_src = include_str!("../../storage/src/front.rs");
    let opened_slice = {
        let start = front_src.find("impl Opened {").expect("the opened impl");
        let end = front_src
            .find("/// The option values one app reads once")
            .expect("the opened impl end");
        &front_src[start..end]
    };
    for forbidden in [
        "Command::new",
        "Stdio",
        "entry::child",
        "std::process",
        "env_bytes(",
        "shell_pwd(",
        "current_exe(",
        "std::env",
    ] {
        assert!(
            !opened_slice.contains(forbidden),
            "the Opened call path names {forbidden}"
        );
    }
}
