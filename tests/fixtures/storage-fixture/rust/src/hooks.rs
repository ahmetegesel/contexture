//! The thin second driver's install and uninstall hooks: prepare refuses a place a move cannot
//! fill, finish backs up or deletes the old copy, and cleanup removes what a failed move made.
//! The binary is invoked by the hook's file name, so each hook is a copy of it. The suite's
//! twin helper adds the test seams, the notes of the CTX_ environment and the held steps.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use crate::place::fixture_place;
use crate::seam;
use ctx_storage::sys::{os_bytes, q};

/// The hook's one stderr line.
fn say(msg: &[u8]) {
    use std::io::Write;
    let _ = std::io::stderr().write_all(&q(&[msg, b"\n"]));
}

fn workspace() -> PathBuf {
    PathBuf::from(String::from_utf8_lossy(&seam::workspace()).into_owned())
}

/// The part's place as a path under the workspace, its refusal line printed.
fn place(ws: &Path, part: &[u8], name: &[u8], wrap: &[u8]) -> Option<PathBuf> {
    let ws_b = os_bytes(ws.as_os_str());
    match fixture_place(&ws_b, part, name) {
        Ok(p) => Some(ws.join(Path::new(&String::from_utf8_lossy(&p).into_owned()))),
        Err((_rc, _code, _msg)) => {
            say(wrap);
            None
        }
    }
}

fn is_link(p: &Path) -> bool {
    std::fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink())
}

#[cfg(unix)]
fn writable_dir(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(p).is_ok_and(|m| {
        let mode = m.permissions().mode();
        m.is_dir() && mode & 0o222 != 0 && mode & 0o111 != 0
    })
}

#[cfg(not(unix))]
fn writable_dir(p: &Path) -> bool {
    std::fs::metadata(p).is_ok_and(|m| m.is_dir() && !m.permissions().readonly())
}

pub fn prepare(argv0: &OsStr) -> i32 {
    let ws = workspace();
    let part = seam::part_dir(argv0);
    let name = seam::part_name(argv0);
    seam::note_env(&seam::workspace(), "twin-prepare.env");
    if seam::on(argv0, "prepare-refuse") {
        say(b"the twin refuses to prepare");
        return 1;
    }
    if seam::on(argv0, "slow-prepare") {
        seam::hold(argv0, "twin-prepare.pid");
        return 1;
    }
    if seam::on(argv0, "slow-prepare-child") {
        seam::hold_child(&seam::workspace(), "twin-prepare-child.pid");
        return 1;
    }
    let Some(p) = place(
        &ws,
        &part,
        &name,
        b"the configured place leaves the workspace: name a folder inside it with --driver-config=root=<folder>",
    ) else {
        return 1;
    };
    if is_link(&p)
        || (p.exists() && (!p.is_dir() || p.read_dir().is_ok_and(|mut d| d.next().is_some())))
    {
        say(b"a store already sits at the configured place and a move fills an empty store only: move it away, or name another place with --driver-config=root=<folder>");
        return 1;
    }
    let Some(up) = p.parent() else {
        say(b"the folder above the configured place does not exist: make it, or name another place with --driver-config=root=<folder>");
        return 1;
    };
    if !up.is_dir() {
        say(b"the folder above the configured place does not exist: make it, or name another place with --driver-config=root=<folder>");
        return 1;
    }
    if !writable_dir(up) {
        say(b"the folder above the configured place is not writable: fix its permissions, or name another place with --driver-config=root=<folder>");
        return 1;
    }
    0
}

pub fn finish(argv0: &OsStr) -> i32 {
    let direction = std::env::var_os("CTX_DRIVER_DIRECTION").unwrap_or_default();
    let direction = direction.to_string_lossy();
    seam::note_env(&seam::workspace(), &format!("twin-finish.env.{direction}"));
    match direction.as_ref() {
        "in" => return 0,
        "out" => {}
        _ => {
            say(b"the finish hook takes the direction in or out");
            return 2;
        }
    }
    if seam::on(argv0, "finish-fail") {
        say(b"the twin cannot finish");
        return 2;
    }
    let ws = workspace();
    let part = seam::part_dir(argv0);
    let name = seam::part_name(argv0);
    let Some(p) = place(
        &ws,
        &part,
        &name,
        b"the configured place leaves the workspace",
    ) else {
        return 2;
    };
    let ans = std::env::var_os("CTX_DRIVER_OLD_COPY").unwrap_or_default();
    match ans.to_string_lossy().as_ref() {
        "backup" => {
            let backup = std::env::var_os("CTX_DRIVER_BACKUP").unwrap_or_default();
            let backup = PathBuf::from(backup);
            if backup.as_os_str().is_empty() || !backup.is_dir() {
                say(b"the old copy is to be backed up, but no backup folder was given");
                return 2;
            }
            if p.exists() || is_link(&p) {
                let Some(name) = seam::backup_name(&part, &p) else {
                    say(b"the place cannot be moved into the backup");
                    return 2;
                };
                if std::fs::rename(
                    &p,
                    backup.join(Path::new(&String::from_utf8_lossy(&name).into_owned())),
                )
                .is_err()
                {
                    say(b"the place cannot be moved into the backup");
                    return 2;
                }
            }
        }
        "delete" => {
            remove_all(&p);
            if p.exists() || is_link(&p) {
                say(b"the place cannot be deleted");
                return 2;
            }
        }
        _ => {
            say(b"the old copy answer is backup or delete");
            return 2;
        }
    }
    0
}

pub fn cleanup(argv0: &OsStr) -> i32 {
    seam::note_env(&seam::workspace(), "twin-cleanup.env");
    if seam::on(argv0, "slow-cleanup") {
        seam::hold(argv0, "twin-cleanup.pid");
        return 1;
    }
    let ws = workspace();
    let part = seam::part_dir(argv0);
    let name = seam::part_name(argv0);
    let ws_b = os_bytes(ws.as_os_str());
    let Ok(p) = fixture_place(&ws_b, &part, &name) else {
        return 0;
    };
    let p = ws.join(Path::new(&String::from_utf8_lossy(&p).into_owned()));
    remove_all(&p);
    if p.exists() || is_link(&p) {
        say(b"the place the move made cannot be removed");
        return 2;
    }
    0
}

fn remove_all(p: &Path) {
    if p.is_dir() && !is_link(p) {
        let _ = std::fs::remove_dir_all(p);
    } else if p.exists() || is_link(p) {
        let _ = std::fs::remove_file(p);
    }
}
