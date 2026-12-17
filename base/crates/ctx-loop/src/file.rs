//! The workspace file the configuration family reads and writes: the file's text, its absence,
//! or the file that is there and cannot be read; and its one locked write, the stage beside the
//! file and the rename onto it under the drawer's configuration lock the turn already holds.
//! The path is relative to the workspace root the store carries; an absolute path is read as it
//! is. Nothing here composes a sentence: the core names the fault from the answer.

use std::io::Write;

use ctx_core::contract::FileAnswer;
use ctx_storage::sys::{create_new, dirname, is_file, path_of, q, readable, replace};

use crate::store::Fail;

/// The configuration's stage cannot be opened: today's writer's line.
const STAGE_FAIL: &[u8] =
    b"config: error: cannot stage the workspace configuration (ERR_STORAGE_WRITE)\n";
/// The configuration's stage cannot be written or renamed: today's writer's line.
const WRITE_FAIL: &[u8] =
    b"config: error: cannot write the workspace configuration (ERR_STORAGE_WRITE)\n";

/// The file at a workspace-relative path: its text, absent when there is no regular file, or
/// unreadable when the file is there and cannot be opened.
pub fn read(root: &[u8], path: &[u8]) -> FileAnswer {
    let full = full(root, path);
    if !is_file(&full) {
        return FileAnswer::Absent;
    }
    if !readable(&full) {
        return FileAnswer::Unreadable;
    }
    match std::fs::read(path_of(&full)) {
        Ok(b) => FileAnswer::Text(b),
        Err(_) => FileAnswer::Unreadable,
    }
}

/// The path a workspace-relative name reads at: an absolute name as it is, a relative one under
/// the root.
pub fn full(root: &[u8], path: &[u8]) -> Vec<u8> {
    if absolute(path) {
        path.to_vec()
    } else {
        q(&[root, b"/", path])
    }
}

fn absolute(p: &[u8]) -> bool {
    p.first() == Some(&b'/') || (p.len() > 2 && p[1] == b':' && matches!(p[2], b'/' | b'\\'))
}

/// The configuration lock's folder for a workspace file: the file's own folder plus tmp/locks,
/// as today's drawer's lock folder stood beside the configuration it wrote.
pub fn lock_dir(root: &[u8], path: &[u8]) -> Vec<u8> {
    q(&[&dirname(&full(root, path)), b"/tmp/locks"])
}

/// The stage a workspace file's write makes beside it: the file's own name plus `.tmp.` and the
/// holder, as today's writer staged config.tmp.<pid>.
fn stage_path(root: &[u8], path: &[u8], who: u32) -> Vec<u8> {
    q(&[&full(root, path), b".tmp.", who.to_string().as_bytes()])
}

/// One held stage file: removed when the write fails or a signal interrupts it, forgotten once
/// it lands.
struct Stage<'a> {
    path: &'a [u8],
    armed: bool,
}

impl Drop for Stage<'_> {
    fn drop(&mut self) {
        if self.armed {
            let _ = std::fs::remove_file(path_of(self.path));
        }
        crate::clean::release_file(self.path);
    }
}

/// The stage opened under the cleanup registry: made exclusively, or a stale name opened and
/// truncated, as today's writer opened it. None when it cannot be opened; the name then not the
/// writer's.
fn open_stage(stage: &[u8]) -> Option<std::fs::File> {
    crate::clean::hold_file(stage);
    let made = create_new(stage);
    let f = match made {
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => std::fs::OpenOptions::new()
            .write(true)
            .truncate(true)
            .open(path_of(stage)),
        r => r,
    };
    if f.is_err() {
        crate::clean::release_file(stage);
    }
    f.ok()
}

/// One workspace file's whole new text, staged beside it and renamed onto it; the caller holds
/// the configuration lock (the file turn took it before the core's first read). A failure keeps
/// today's writer's line and exit code and leaves the file as it was.
///
/// # Errors
///
/// [`Fail`] when the stage cannot be opened, written, or renamed onto the file.
pub fn write(root: &[u8], path: &[u8], text: &[u8], who: u32) -> Result<(), Fail> {
    let file = full(root, path);
    let stage = stage_path(root, path, who);
    let existed = is_file(&file);
    let Some(mut f) = open_stage(&stage) else {
        return Err(Fail {
            rc: 2,
            stderr: STAGE_FAIL.to_vec(),
        });
    };
    let mut guard = Stage {
        path: &stage,
        armed: true,
    };
    if f.write_all(text).is_err() {
        return Err(Fail {
            rc: 2,
            stderr: if existed { STAGE_FAIL } else { WRITE_FAIL }.to_vec(),
        });
    }
    drop(f);
    if replace(&stage, &file).is_err() {
        return Err(Fail {
            rc: 2,
            stderr: WRITE_FAIL.to_vec(),
        });
    }
    guard.armed = false;
    Ok(())
}
