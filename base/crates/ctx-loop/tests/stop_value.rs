//! The stop value as a per-store call value: a store carrying a callback sees its points, a
//! sibling store and the base store see none, and two stores with different callbacks on two
//! threads each see only its own points while their puts land.

#![cfg(test)]

pub mod common;

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use ctx_loop::store::Store;
use ctx_storage::front::Opened;
use ctx_storage::posix::Waits;
use ctx_storage::stop::{Stop, StopPoint};
use ctx_storage::sys::{path_of, q, remove_tree};

static NEXT: AtomicUsize = AtomicUsize::new(0);

fn scratch(label: &str) -> Vec<u8> {
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("stop-value-{label}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("test scratch");
    let bytes = root.to_string_lossy().as_bytes().to_vec();
    common::init_workspace(&bytes);
    common::declare(&bytes, "note", "root: .contexture/notes\nkey: <id>\n");
    bytes
}

fn short_opened(root: &[u8]) -> (Opened, ctx_storage::front::FrontEdge) {
    let (opened, edge) = common::opened(root);
    let mut waits = Waits::product();
    waits.lock = std::time::Duration::from_secs(2);
    waits.poll = std::time::Duration::from_millis(5);
    waits.release_step = std::time::Duration::from_millis(1);
    let short = Opened::new(
        opened.root,
        opened.drawer,
        opened.fallback_tmp,
        waits,
        opened.place,
    );
    (short, edge)
}

fn record(points: &Arc<Mutex<Vec<StopPoint>>>) -> Stop {
    let points = Arc::clone(points);
    Stop::callback(move |point| {
        points.lock().unwrap_or_else(|e| e.into_inner()).push(point);
    })
}

fn points_of(points: &Arc<Mutex<Vec<StopPoint>>>) -> Vec<StopPoint> {
    points.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

#[test]
fn with_stop_rides_one_store_copy_and_other_stores_see_no_callback() {
    let root = scratch("with-stop");
    let (opened, edge) = short_opened(&root);
    let base = Store::open(&opened, &edge, b"note");
    let seen = Arc::new(Mutex::new(Vec::new()));
    let watched = base.with_stop(record(&seen));
    let quiet = base.with_stop(Stop::none());

    quiet.put(b"quiet", b"one\n").expect("the quiet put");
    base.put(b"base", b"one\n").expect("the base put");
    assert!(
        points_of(&seen).is_empty(),
        "neither the quiet copy nor the base store reaches the watched callback"
    );

    watched.put(b"watched", b"one\n").expect("the watched put");
    assert_eq!(
        points_of(&seen),
        vec![StopPoint::Locked, StopPoint::Staged, StopPoint::Committed],
        "the watched store hits its callback at every point of its put"
    );

    base.put(b"base2", b"two\n").expect("the base put after");
    assert_eq!(
        points_of(&seen),
        vec![StopPoint::Locked, StopPoint::Staged, StopPoint::Committed],
        "the base store keeps its own stop unchanged"
    );
    let quiet_answer = quiet.get(b"quiet").expect("the quiet read");
    assert_eq!(quiet_answer.as_deref(), Some(&b"one\n"[..]));
    let _ = remove_tree(&root);
}

#[test]
fn two_stores_on_two_threads_keep_their_own_stops() {
    let root = scratch("threads");
    let (opened, edge) = short_opened(&root);
    let base = Store::open(&opened, &edge, b"note");
    let seen_a = Arc::new(Mutex::new(Vec::new()));
    let seen_b = Arc::new(Mutex::new(Vec::new()));
    let store_a = base.with_stop(record(&seen_a));
    let store_b = base.with_stop(record(&seen_b));
    let a = std::thread::spawn(move || {
        for i in 0..8 {
            let key = format!("a{i}");
            store_a
                .put(key.as_bytes(), b"a\n")
                .expect("the thread a put");
        }
    });
    let b = std::thread::spawn(move || {
        for i in 0..8 {
            let key = format!("b{i}");
            store_b
                .put(key.as_bytes(), b"b\n")
                .expect("the thread b put");
        }
    });
    a.join().expect("thread a");
    b.join().expect("thread b");
    let expected = [StopPoint::Locked, StopPoint::Staged, StopPoint::Committed].repeat(8);
    assert_eq!(
        points_of(&seen_a),
        expected,
        "thread a sees only its own points"
    );
    assert_eq!(
        points_of(&seen_b),
        expected,
        "thread b sees only its own points"
    );
    let check = Store::open(&opened, &edge, b"note");
    for i in 0..8 {
        let key = format!("a{i}");
        assert_eq!(
            check.get(key.as_bytes()).expect("the a read").as_deref(),
            Some(&b"a\n"[..])
        );
        let key = format!("b{i}");
        assert_eq!(
            check.get(key.as_bytes()).expect("the b read").as_deref(),
            Some(&b"b\n"[..])
        );
    }
    let lock = q(&[&root, b"/.contexture/tmp/locks/store-note.lock"]);
    assert!(
        !path_of(&lock).exists(),
        "the namespace lock folder is gone"
    );
    assert!(
        std::fs::read_dir(path_of(&q(&[&root, b"/.contexture/tmp"])))
            .expect("the scratch folder")
            .filter_map(|e| e.ok())
            .all(|e| !e.file_name().to_string_lossy().starts_with("store-batch."))
    );
    let _ = remove_tree(&root);
}
