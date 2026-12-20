//! The data door's unit turn refused without a wait: a lock folder that cannot be made refuses
//! the write through the data door and the shared loop at once, with the door's exact line, its
//! exit code, and nothing landed, on every platform.

#![cfg(test)]

mod support;

use std::fs;
use std::time::{Duration, Instant};

const U: &str = "tw";

#[test]
fn the_data_door_refuses_a_unit_lock_folder_it_cannot_make_with_the_exact_line() {
    let sb = support::root("turn-waiting-folder");
    support::ok(
        &sb,
        "session.create",
        U,
        &[],
        &[
            ("objective", "turn waiting unit"),
            ("attention", "turn waiting test"),
        ],
    );
    let locks = sb.join(".contexture/tmp/locks");
    let _ = fs::remove_dir_all(&locks);
    fs::write(&locks, b"not a folder\n").expect("the lock folder plant");
    let backlog = sb.join(".contexture/units").join(U).join("backlog.md");
    let journal = sb.join(".contexture/units").join(U).join("journal.md");
    let before = fs::read(&backlog).expect("the empty backlog");
    let journal_before = fs::read(&journal).expect("the journal");
    let started = Instant::now();
    let failed = support::call(&sb, "task.add", U, &["t1"], &[("objective", "one")], b"")
        .expect_err("a task.add under an unmakeable lock folder refuses");
    let elapsed = started.elapsed();
    assert_eq!(failed.rc, 2, "the refusal exit code");
    assert_eq!(
        failed.stderr, b"task.add: error: cannot create the lock folder (ERR_STORAGE_WRITE)\n",
        "the door's relay line"
    );
    assert!(
        elapsed < Duration::from_secs(5),
        "the no-wait refusal elapsed: {elapsed:?}"
    );
    assert_eq!(
        fs::read(&backlog).expect("the backlog after"),
        before,
        "a refused turn wrote the backlog"
    );
    assert_eq!(
        fs::read(&journal).expect("the journal after"),
        journal_before,
        "a refused turn wrote the journal"
    );
    assert!(
        fs::metadata(&locks)
            .expect("the planted lock file")
            .is_file(),
        "the planted lock file changed"
    );
    let _ = fs::remove_file(&locks);
}
