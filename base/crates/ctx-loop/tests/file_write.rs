//! The workspace file's one locked write: the stage beside it, the rename onto it, the lock the
//! turn holds, a refused write leaving the file as it was, and the land guard refusing a file
//! plan outside its set.

#![cfg(test)]

use std::time::{Duration, Instant};

use ctx_core::contract::{Function, Landed, Plan, TurnSet, Write};
use ctx_loop::file;
use ctx_loop::land::{land, Stopped};
use ctx_loop::store::Store;
use ctx_loop::turn::FileTurn;
use ctx_storage::lockdir;
use ctx_storage::sys::{is_dir, is_file, mkdir_p, path_of, q, remove_tree};

fn scratch(name: &str) -> Vec<u8> {
    let root = q(&[
        env!("CARGO_MANIFEST_DIR").as_bytes(),
        b"/../../../.contexture/tmp/config-set-unset/",
        name.as_bytes(),
        b"-",
        std::process::id().to_string().as_bytes(),
    ]);
    remove_tree(&root);
    mkdir_p(&q(&[&root, b"/.contexture"]));
    root
}

fn conf(root: &[u8]) -> Vec<u8> {
    q(&[root, b"/.contexture/config"])
}

#[test]
fn a_file_write_lands_through_its_stage_and_rename_under_the_turn() {
    let root = scratch("file-land");
    std::fs::write(path_of(&conf(&root)), b"old: 1\n").expect("the file");
    let turn = FileTurn::take(&root, b".contexture/config", 4242, ctx_storage::LOCK_WAIT)
        .expect("the turn");
    let lock = q(&[&root, b"/.contexture/tmp/locks/config.lock"]);
    assert!(is_dir(&lock));
    file::write(&root, b".contexture/config", b"new: 2\n", 4242).expect("the write");
    assert_eq!(
        std::fs::read(path_of(&conf(&root))).expect("the file"),
        b"new: 2\n"
    );
    assert!(!is_file(&q(&[&root, b"/.contexture/config.tmp.4242"])));
    drop(turn);
    assert!(!is_dir(&lock));
    remove_tree(&root);
}

#[test]
fn a_stale_stage_is_reopened_as_todays_writer_opened_it() {
    let root = scratch("file-stale");
    std::fs::write(
        path_of(&q(&[&root, b"/.contexture/config.tmp.4242"])),
        b"stale",
    )
    .expect("the stage plant");
    let _turn = FileTurn::take(&root, b".contexture/config", 4242, ctx_storage::LOCK_WAIT)
        .expect("the turn");
    file::write(&root, b".contexture/config", b"fresh\n", 4242).expect("the write");
    assert_eq!(
        std::fs::read(path_of(&conf(&root))).expect("the file"),
        b"fresh\n"
    );
    assert!(!is_file(&q(&[&root, b"/.contexture/config.tmp.4242"])));
    remove_tree(&root);
}

#[test]
fn a_refused_write_leaves_the_file_as_it_was() {
    let root = scratch("file-refused");
    std::fs::write(path_of(&conf(&root)), b"keep: 1\n").expect("the file");
    // a folder at the stage name refuses the open, as the writer's own failure did
    let stage = q(&[&root, b"/.contexture/config.tmp.4242"]);
    mkdir_p(&stage);
    let _turn = FileTurn::take(&root, b".contexture/config", 4242, ctx_storage::LOCK_WAIT)
        .expect("the turn");
    let err = file::write(&root, b".contexture/config", b"lost\n", 4242).expect_err("the refusal");
    assert_eq!(err.rc, 2);
    assert_eq!(
        err.stderr,
        b"config: error: cannot stage the workspace configuration (ERR_STORAGE_WRITE)\n"
    );
    assert_eq!(
        std::fs::read(path_of(&conf(&root))).expect("the file"),
        b"keep: 1\n"
    );
    remove_tree(&root);
}

#[test]
fn a_dead_holder_is_taken_over_and_a_live_holders_folder_is_never_removed() {
    let root = scratch("file-dead");
    let dir = q(&[&root, b"/.contexture/tmp/locks"]);
    mkdir_p(&dir);
    let lock = q(&[&dir, b"/config.lock"]);
    std::fs::create_dir(path_of(&lock)).expect("the dead lock");
    std::fs::write(path_of(&q(&[&lock, b"/pid"])), b"999999\n").expect("the dead pid");
    let turn = FileTurn::take(&root, b".contexture/config", 4242, ctx_storage::LOCK_WAIT)
        .expect("the takeover");
    assert_eq!(
        std::fs::read(path_of(&q(&[&lock, b"/pid"]))).expect("the pid"),
        b"4242\n"
    );
    drop(turn);
    assert!(!is_dir(&lock));
    remove_tree(&root);
}

#[test]
fn the_land_lands_one_file_plan_and_guards_it_outside_its_set() {
    let root = scratch("file-land-guard");
    let store = Store::open(&root, b"unit");
    let plan = Plan::write(vec![Write::File {
        path: b".contexture/config".to_vec(),
        text: b"a: 1\n".to_vec(),
    }]);
    // outside the file's set the guard refuses before anything lands
    match land(
        &store,
        &plan,
        Function::ConfigSet,
        &TurnSet::Units(Vec::new()),
        4242,
    ) {
        Err(Stopped::OutOfTurn(r)) => assert_eq!(r.code.as_bytes(), b"ERR_CAPABILITY_UNSUPPORTED"),
        other => panic!("expected the guard's refusal, got {other:?}"),
    }
    assert!(!is_file(&conf(&root)));
    // the file's own set lands it through the writer
    let landed = land(
        &store,
        &plan,
        Function::ConfigSet,
        &TurnSet::File(b".contexture/config".to_vec()),
        4242,
    )
    .expect("the file lands");
    assert_eq!(landed, Landed::All);
    assert_eq!(
        std::fs::read(path_of(&conf(&root))).expect("the file"),
        b"a: 1\n"
    );
    remove_tree(&root);
}

#[test]
fn the_file_turn_refuses_a_live_holder_at_the_short_wait_with_the_exact_line() {
    let root = scratch("file-short-hold");
    let dir = q(&[&root, b"/.contexture/tmp/locks"]);
    mkdir_p(&dir);
    let at = q(&[&dir, b"/config.lock"]);
    std::fs::create_dir(path_of(&at)).expect("the lock folder");
    let holder = format!("{}\n", std::process::id()).into_bytes();
    std::fs::write(path_of(&q(&[&at, b"/pid"])), &holder).expect("the holder");
    let started = Instant::now();
    let err = FileTurn::take(
        &root,
        b".contexture/config",
        4242,
        Duration::from_millis(150),
    )
    .expect_err("the held file turn");
    let elapsed = started.elapsed();
    assert_eq!(err.rc, 2);
    assert_eq!(
        err.stderr,
        b"config.lock: error: the configuration lock is held (60 s timeout) (ERR_STORAGE_LOCKED)\n"
    );
    assert!(
        elapsed >= Duration::from_millis(100),
        "the short wait was spent: {elapsed:?}"
    );
    assert!(
        elapsed < Duration::from_secs(5),
        "the short wait bounded the refusal: {elapsed:?}"
    );
    assert!(is_dir(&at), "the live holder's lock folder is kept");
    assert_eq!(
        std::fs::read(path_of(&q(&[&at, b"/pid"]))).expect("the holder"),
        holder,
        "the live holder's pid is untouched"
    );
    remove_tree(&root);
}

#[test]
fn the_file_turn_takes_over_a_dead_holder_at_the_short_wait() {
    let root = scratch("file-dead-short");
    let dir = q(&[&root, b"/.contexture/tmp/locks"]);
    mkdir_p(&dir);
    let at = q(&[&dir, b"/config.lock"]);
    std::fs::create_dir(path_of(&at)).expect("the dead lock folder");
    std::fs::write(path_of(&q(&[&at, b"/pid"])), b"999999999\n").expect("the dead holder");
    let started = Instant::now();
    let turn = FileTurn::take(
        &root,
        b".contexture/config",
        4242,
        Duration::from_millis(150),
    )
    .expect("the dead holder's file turn");
    let elapsed = started.elapsed();
    assert!(
        elapsed < Duration::from_secs(5),
        "the dead holder is taken over at once: {elapsed:?}"
    );
    assert_eq!(
        std::fs::read(path_of(&q(&[&at, b"/pid"]))).expect("the holder"),
        b"4242\n"
    );
    drop(turn);
    assert!(!is_dir(&at), "the configuration lock is given back");
    remove_tree(&root);
}

#[test]
fn a_pidless_configuration_lock_gets_its_ten_poll_grace_and_is_taken_over() {
    let root = scratch("file-pidless-grace");
    let dir = q(&[&root, b"/.contexture/tmp/locks"]);
    mkdir_p(&dir);
    let at = q(&[&dir, b"/config.lock"]);
    std::fs::create_dir(path_of(&at)).expect("the pidless lock folder");
    let started = Instant::now();
    let turn = FileTurn::take(
        &root,
        b".contexture/config",
        4242,
        Duration::from_millis(1500),
    )
    .expect("the pidless lock's grace");
    let elapsed = started.elapsed();
    assert!(
        elapsed >= Duration::from_millis(800),
        "the ten poll grace was spent: {elapsed:?}"
    );
    assert!(
        elapsed < Duration::from_secs(5),
        "the short wait bounded the grace: {elapsed:?}"
    );
    assert_eq!(
        std::fs::read(path_of(&q(&[&at, b"/pid"]))).expect("the holder"),
        b"4242\n"
    );
    drop(turn);
    assert!(!is_dir(&at), "the configuration lock is given back");
    remove_tree(&root);
}

#[test]
fn the_file_turn_refuses_a_configuration_lock_folder_it_cannot_make() {
    let root = scratch("file-folder-failure");
    mkdir_p(&q(&[&root, b"/.contexture/tmp"]));
    std::fs::write(path_of(&q(&[&root, b"/.contexture/tmp/locks"])), b"file")
        .expect("the folder blocker");
    let started = Instant::now();
    let err = FileTurn::take(
        &root,
        b".contexture/config",
        4242,
        Duration::from_millis(150),
    )
    .expect_err("the folder refusal");
    let elapsed = started.elapsed();
    assert_eq!(err.rc, 2);
    assert_eq!(
        err.stderr,
        b"config.lock: error: cannot create the configuration lock folder (ERR_STORAGE_WRITE)\n"
    );
    assert!(
        elapsed < Duration::from_secs(5),
        "the folder refusal does not wait: {elapsed:?}"
    );
    remove_tree(&root);
}

#[test]
fn the_file_turn_states_the_holder_pid_and_timeout_refusal_lines() {
    let holder = FileTurn::refusal(lockdir::Fail::HolderPid);
    assert_eq!(holder.rc, 2);
    assert_eq!(
        holder.stderr,
        b"config.lock: error: cannot write the configuration lock holder pid (ERR_STORAGE_WRITE)\n"
    );
    let timeout = FileTurn::refusal(lockdir::Fail::Timeout);
    assert_eq!(timeout.rc, 2);
    assert_eq!(
        timeout.stderr,
        b"config.lock: error: the configuration lock is held (60 s timeout) (ERR_STORAGE_LOCKED)\n"
    );
}
