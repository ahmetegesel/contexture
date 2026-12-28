//! The loop's signal cleanup holds the process registry guard through the exit seam: the cut
//! mirror releases its holds before the seam, while the production clean_then_exit_with keeps
//! release threads blocked until the seam ends and the registry guard drops.

#![cfg(test)]

use std::path::{Path, PathBuf};
use std::sync::{mpsc, Arc, Barrier};
use std::time::{Duration, Instant};

use ctx_loop::clean;
use ctx_storage::registry;

const SEAM: Duration = Duration::from_millis(200);

fn scratch(tag: &str) -> PathBuf {
    let base = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("signal-hold-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).expect("the scratch root");
    base
}

fn bytes(p: &Path) -> Vec<u8> {
    p.to_string_lossy().as_bytes().to_vec()
}

struct SeamNote {
    end: Instant,
    early_file: bool,
    early_folder: bool,
    locked: bool,
    cleaned: bool,
}

struct Holds {
    root: PathBuf,
    stage: PathBuf,
    lock: PathBuf,
    stage_b: Vec<u8>,
    lock_b: Vec<u8>,
}

fn armed(tag: &str) -> Holds {
    let root = scratch(tag);
    let stage = root.join("stage");
    let lock = root.join("lock");
    std::fs::write(&stage, b"x").expect("the stage file");
    std::fs::create_dir(&lock).expect("the lock folder");
    let stage_b = bytes(&stage);
    let lock_b = bytes(&lock);
    clean::hold_file(&stage_b);
    clean::hold(&lock_b);
    Holds {
        root,
        stage,
        lock,
        stage_b,
        lock_b,
    }
}

fn release_threads(
    stage: Vec<u8>,
    lock: Vec<u8>,
) -> (
    Arc<Barrier>,
    mpsc::Receiver<Instant>,
    mpsc::Receiver<Instant>,
) {
    let barrier = Arc::new(Barrier::new(3));
    let (file_tx, file_rx) = mpsc::channel();
    let (folder_tx, folder_rx) = mpsc::channel();
    let b1 = Arc::clone(&barrier);
    std::thread::spawn(move || {
        b1.wait();
        clean::release_file(&stage);
        let _ = file_tx.send(Instant::now());
    });
    let b2 = Arc::clone(&barrier);
    std::thread::spawn(move || {
        b2.wait();
        clean::release(&lock);
        let _ = folder_tx.send(Instant::now());
    });
    (barrier, file_rx, folder_rx)
}

fn cut_mirror_drain(stage: &[u8], lock: &[u8]) {
    let _ = std::fs::remove_file(ctx_storage::sys::path_of(stage));
    clean::release_file(stage);
    ctx_storage::sys::remove_tree(lock);
    clean::release(lock);
}

#[test]
fn signal_cleanup_holds_the_registry_through_the_exit_seam() {
    registry::declare_app_handler();

    // The cut mirror: clean_now drained the held paths and returned, dropping its registry guard
    // before the exit seam, so the release threads ran to completion during the seam.
    let mirror = armed("mirror");
    let (barrier, file_rx, folder_rx) =
        release_threads(mirror.stage_b.clone(), mirror.lock_b.clone());
    let (note_tx, note_rx) = mpsc::channel();
    let stage_b = mirror.stage_b.clone();
    let lock_b = mirror.lock_b.clone();
    let mirror_root = mirror.root.clone();
    let mirror_stage = mirror.stage.clone();
    let mirror_lock = mirror.lock.clone();
    let seam = move |_code: i32| {
        barrier.wait();
        std::thread::sleep(SEAM);
        let end = Instant::now();
        let early_file = file_rx.try_recv().is_ok();
        let early_folder = folder_rx.try_recv().is_ok();
        let _ = note_tx.send(SeamNote {
            end,
            early_file,
            early_folder,
            locked: registry::is_locked(),
            cleaned: !mirror_stage.exists() && !mirror_lock.exists(),
        });
    };
    cut_mirror_drain(&stage_b, &lock_b);
    seam(143);
    let mirror_note = note_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("mirror note");
    assert!(
        mirror_note.early_file && mirror_note.early_folder,
        "the cut mirror lets both releases return during the seam"
    );
    assert!(
        !mirror_note.locked,
        "the cut mirror holds no registry guard during the seam"
    );
    let _ = std::fs::remove_dir_all(&mirror_root);

    // Production: clean_then_exit_with keeps the registry guard held through the seam, so both
    // release threads block until the seam returns and the guard drops.
    let prod = armed("production");
    let (barrier, file_rx, folder_rx) = release_threads(prod.stage_b.clone(), prod.lock_b.clone());
    let (note_tx, note_rx) = mpsc::channel();
    let stage = prod.stage.clone();
    let lock = prod.lock.clone();
    clean::clean_then_exit_with(143, |_code| {
        barrier.wait();
        std::thread::sleep(SEAM);
        let end = Instant::now();
        let early_file = file_rx.try_recv().is_ok();
        let early_folder = folder_rx.try_recv().is_ok();
        let _ = note_tx.send(SeamNote {
            end,
            early_file,
            early_folder,
            locked: registry::is_locked(),
            cleaned: !stage.exists() && !lock.exists(),
        });
    });
    let note = note_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("production note");
    assert!(
        note.locked,
        "the registry guard stays held while the exit seam runs"
    );
    assert!(
        note.cleaned,
        "the held stage file and lock folder are removed before the seam"
    );
    assert!(
        !note.early_file && !note.early_folder,
        "no release returns during the seam"
    );
    let file_returned = file_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("the file release returns after the guard drops");
    let folder_returned = folder_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("the folder release returns after the guard drops");
    assert!(
        file_returned >= note.end && folder_returned >= note.end,
        "both releases return only after the seam ended"
    );
    assert_eq!(registry::occupancy().holds, 0);
    let _ = std::fs::remove_dir_all(&prod.root);
}
