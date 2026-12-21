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

#[cfg(test)]
mod tests {
    use super::{cleanup, finish, prepare};
    use ctx_storage::sys::{os_bytes, path_of};
    use std::ffi::{OsStr, OsString};
    use std::path::{Path, PathBuf};
    use std::process::{Child, Command, Stdio};
    use std::time::{Duration, Instant};

    fn scratch(label: &str) -> PathBuf {
        let root = std::env::current_dir()
            .expect("the fixture test's working folder")
            .join("target")
            .join(format!("fixture-hooks-{label}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join(".contexture")).expect("the hook scratch");
        root
    }

    fn hook_child(hook: &str, ws: &Path, argv0: &Path) -> Command {
        let exe = std::env::current_exe().expect("the fixture test binary");
        let mut c = Command::new(exe);
        c.args(["--exact", "hooks::tests::child_hook", "--nocapture"]);
        for (key, _) in std::env::vars_os() {
            if os_bytes(&key).starts_with(b"CTX_") {
                c.env_remove(key);
            }
        }
        c.env("FIXTURE_TEST_CHILD", "1");
        c.env("FIXTURE_TEST_HOOK", hook);
        c.env("CTX_ROOT", ws);
        c.env("FIXTURE_TEST_ARGV0", path_of(&os_bytes(argv0.as_os_str())));
        c
    }

    fn note(ws: &Path, name: &str) -> String {
        std::fs::read_to_string(ws.join(".contexture/tmp").join(name)).expect("the hook env note")
    }

    fn sorted_env(pairs: &[(&str, &str)]) -> String {
        let mut sorted = pairs.to_vec();
        sorted.sort();
        let mut out = String::new();
        for (key, value) in sorted {
            out.push_str(key);
            out.push('=');
            out.push_str(value);
            out.push('\n');
        }
        out
    }

    struct ChildGuard(Option<Child>);

    impl ChildGuard {
        fn child(&mut self) -> &mut Child {
            self.0.as_mut().expect("the held child")
        }

        fn stop(&mut self) {
            if let Some(mut child) = self.0.take() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }

    impl Drop for ChildGuard {
        fn drop(&mut self) {
            self.stop();
        }
    }

    fn wait_pid_file(child: &mut Child, file: &Path, seconds: u64) -> bool {
        let expected = format!("{}\n", child.id());
        let start = Instant::now();
        loop {
            if std::fs::read_to_string(file).is_ok_and(|text| text == expected) {
                return true;
            }
            if start.elapsed() > Duration::from_secs(seconds) {
                return false;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn child_hook() {
        if std::env::var_os("FIXTURE_TEST_CHILD").is_none() {
            return;
        }
        let hook = std::env::var("FIXTURE_TEST_HOOK").unwrap_or_default();
        let argv0 = OsString::from(std::env::var("FIXTURE_TEST_ARGV0").unwrap_or_default());
        let rc = match hook.as_str() {
            "prepare" => prepare(OsStr::new(&argv0)),
            "finish" => finish(OsStr::new(&argv0)),
            "cleanup" => cleanup(OsStr::new(&argv0)),
            _ => 99,
        };
        std::process::exit(rc);
    }

    #[test]
    fn prepare_refuses_its_seam_place_occupied_and_missing_parent_lines_with_env_notes() {
        let ws = scratch("prepare");
        let argv0 = ws.join("part/twin/hooks/prepare");
        let seams = ws.join(".contexture/twin-seams");
        std::fs::create_dir_all(&seams).expect("the seam folder");
        std::fs::write(seams.join("prepare-refuse"), "1\n").expect("the prepare-refuse seam");
        let mut c = hook_child("prepare", &ws, &argv0);
        c.env("CTX_DRIVER_NAME", "fixture");
        let out = c.output().expect("the prepare child");
        assert_eq!(out.status.code(), Some(1));
        assert_eq!(out.stderr, b"the twin refuses to prepare\n");
        let ws_str = ws.to_string_lossy().into_owned();
        assert_eq!(
            note(&ws, "twin-prepare.env"),
            sorted_env(&[("CTX_DRIVER_NAME", "fixture"), ("CTX_ROOT", &ws_str)])
        );
        std::fs::remove_file(seams.join("prepare-refuse")).expect("remove the seam");
        std::fs::write(
            ws.join(".contexture/config"),
            "record.format: 1\nstorage.root: ../outside\n",
        )
        .expect("the bad configured place");
        let out = hook_child("prepare", &ws, &argv0)
            .output()
            .expect("the prepare child");
        assert_eq!(out.status.code(), Some(1));
        assert_eq!(
            out.stderr,
            b"the configured place leaves the workspace: name a folder inside it with --driver-config=root=<folder>\n"
        );
        std::fs::remove_file(ws.join(".contexture/config")).expect("remove the config");
        let place = ws.join(".contexture/twin");
        std::fs::create_dir_all(&place).expect("the occupied place");
        std::fs::write(place.join("state"), "x").expect("the occupied file");
        let out = hook_child("prepare", &ws, &argv0)
            .output()
            .expect("the prepare child");
        assert_eq!(out.status.code(), Some(1));
        assert_eq!(
            out.stderr,
            b"a store already sits at the configured place and a move fills an empty store only: move it away, or name another place with --driver-config=root=<folder>\n"
        );
        std::fs::remove_dir_all(&place).expect("clear the occupied place");
        std::fs::create_dir_all(&place).expect("the empty place");
        let out = hook_child("prepare", &ws, &argv0)
            .output()
            .expect("the prepare child");
        assert_eq!(out.status.code(), Some(0));
        assert_eq!(out.stderr, b"");
        std::fs::write(
            ws.join(".contexture/config"),
            "record.format: 1\nstorage.root: missing/place\n",
        )
        .expect("the missing parent place");
        let out = hook_child("prepare", &ws, &argv0)
            .output()
            .expect("the prepare child");
        assert_eq!(out.status.code(), Some(1));
        assert_eq!(
            out.stderr,
            b"the folder above the configured place does not exist: make it, or name another place with --driver-config=root=<folder>\n"
        );
        let _ = std::fs::remove_dir_all(&ws);
    }

    #[cfg(unix)]
    #[test]
    fn prepare_refuses_a_parent_that_is_not_writable() {
        use std::os::unix::fs::PermissionsExt;
        let ws = scratch("prepare-mode");
        let argv0 = ws.join("part/twin/hooks/prepare");
        std::fs::write(
            ws.join(".contexture/config"),
            "record.format: 1\nstorage.root: locked/place\n",
        )
        .expect("the locked place");
        let parent = ws.join("locked");
        std::fs::create_dir_all(&parent).expect("the locked parent");
        std::fs::set_permissions(&parent, std::fs::Permissions::from_mode(0o555))
            .expect("the read-only parent");
        let out = hook_child("prepare", &ws, &argv0)
            .output()
            .expect("the prepare child");
        std::fs::set_permissions(&parent, std::fs::Permissions::from_mode(0o755))
            .expect("restore the parent");
        assert_eq!(out.status.code(), Some(1));
        assert_eq!(
            out.stderr,
            b"the folder above the configured place is not writable: fix its permissions, or name another place with --driver-config=root=<folder>\n"
        );
        let _ = std::fs::remove_dir_all(&ws);
    }

    #[test]
    fn prepare_slow_seam_holds_its_pid() {
        let ws = scratch("prepare-slow");
        let argv0 = ws.join("part/twin/hooks/prepare");
        let seams = ws.join(".contexture/twin-seams");
        std::fs::create_dir_all(&seams).expect("the seam folder");
        std::fs::write(seams.join("slow-prepare"), "1\n").expect("the slow-prepare seam");
        let mut c = hook_child("prepare", &ws, &argv0);
        c.stdout(Stdio::null());
        c.stderr(Stdio::null());
        let mut guard = ChildGuard(Some(c.spawn().expect("the slow prepare child")));
        assert!(
            wait_pid_file(
                guard.child(),
                &ws.join(".contexture/tmp/twin-prepare.pid"),
                5
            ),
            "the slow-prepare hold did not note its pid"
        );
        assert!(
            guard.child().try_wait().expect("try_wait").is_none(),
            "the slow-prepare child should still be held"
        );
        guard.stop();
        let _ = std::fs::remove_dir_all(&ws);
    }

    #[test]
    fn finish_refuses_its_direction_seam_place_and_old_copy_lines_with_env_notes() {
        let ws = scratch("finish-lines");
        let argv0 = ws.join("part/twin/hooks/finish");
        let seams = ws.join(".contexture/twin-seams");
        std::fs::create_dir_all(&seams).expect("the seam folder");
        let ws_str = ws.to_string_lossy().into_owned();
        let mut c = hook_child("finish", &ws, &argv0);
        c.env("CTX_DRIVER_DIRECTION", "sideways");
        c.env("CTX_DRIVER_NAME", "fixture");
        let out = c.output().expect("the finish child");
        assert_eq!(out.status.code(), Some(2));
        assert_eq!(
            out.stderr,
            b"the finish hook takes the direction in or out\n"
        );
        assert_eq!(
            note(&ws, "twin-finish.env.sideways"),
            sorted_env(&[
                ("CTX_DRIVER_DIRECTION", "sideways"),
                ("CTX_DRIVER_NAME", "fixture"),
                ("CTX_ROOT", &ws_str),
            ])
        );
        let mut c = hook_child("finish", &ws, &argv0);
        c.env("CTX_DRIVER_DIRECTION", "in");
        let out = c.output().expect("the finish child");
        assert_eq!(out.status.code(), Some(0));
        assert_eq!(out.stderr, b"");
        assert_eq!(
            note(&ws, "twin-finish.env.in"),
            sorted_env(&[("CTX_DRIVER_DIRECTION", "in"), ("CTX_ROOT", &ws_str),])
        );
        std::fs::write(seams.join("finish-fail"), "1\n").expect("the finish-fail seam");
        let mut c = hook_child("finish", &ws, &argv0);
        c.env("CTX_DRIVER_DIRECTION", "out");
        let out = c.output().expect("the finish child");
        assert_eq!(out.status.code(), Some(2));
        assert_eq!(out.stderr, b"the twin cannot finish\n");
        std::fs::remove_file(seams.join("finish-fail")).expect("remove the seam");
        std::fs::write(
            ws.join(".contexture/config"),
            "record.format: 1\nstorage.root: ../outside\n",
        )
        .expect("the bad configured place");
        let mut c = hook_child("finish", &ws, &argv0);
        c.env("CTX_DRIVER_DIRECTION", "out");
        c.env("CTX_DRIVER_OLD_COPY", "delete");
        let out = c.output().expect("the finish child");
        assert_eq!(out.status.code(), Some(2));
        assert_eq!(out.stderr, b"the configured place leaves the workspace\n");
        std::fs::remove_file(ws.join(".contexture/config")).expect("remove the config");
        let mut c = hook_child("finish", &ws, &argv0);
        c.env("CTX_DRIVER_DIRECTION", "out");
        c.env("CTX_DRIVER_OLD_COPY", "keep");
        let out = c.output().expect("the finish child");
        assert_eq!(out.status.code(), Some(2));
        assert_eq!(out.stderr, b"the old copy answer is backup or delete\n");
        let mut c = hook_child("finish", &ws, &argv0);
        c.env("CTX_DRIVER_DIRECTION", "out");
        c.env("CTX_DRIVER_OLD_COPY", "backup");
        let out = c.output().expect("the finish child");
        assert_eq!(out.status.code(), Some(2));
        assert_eq!(
            out.stderr,
            b"the old copy is to be backed up, but no backup folder was given\n"
        );
        let _ = std::fs::remove_dir_all(&ws);
    }

    #[test]
    fn finish_backup_moves_the_old_place_under_its_name() {
        let ws = scratch("finish-backup");
        let argv0 = ws.join("part/twin/hooks/finish");
        let place = ws.join(".contexture/twin");
        std::fs::create_dir_all(&place).expect("the place");
        std::fs::write(place.join("old.txt"), "old bytes").expect("the old bytes");
        let backup = ws.join("backup");
        std::fs::create_dir_all(&backup).expect("the backup folder");
        let mut c = hook_child("finish", &ws, &argv0);
        c.env("CTX_DRIVER_DIRECTION", "out");
        c.env("CTX_DRIVER_OLD_COPY", "backup");
        c.env("CTX_DRIVER_BACKUP", &backup);
        let out = c.output().expect("the finish child");
        assert_eq!(
            out.status.code(),
            Some(0),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(out.stderr, b"");
        assert!(!place.exists());
        assert_eq!(
            std::fs::read(backup.join("twin/old.txt")).expect("the moved old copy"),
            b"old bytes"
        );
        let _ = std::fs::remove_dir_all(&ws);

        let ws = scratch("finish-backup-name");
        let argv0 = ws.join("part/twin/hooks/finish");
        let part = ws.join("part/twin");
        std::fs::create_dir_all(&part).expect("the part folder");
        std::fs::write(part.join("backup-name"), "saved-copy\n").expect("the backup-name file");
        let place = ws.join(".contexture/twin");
        std::fs::create_dir_all(&place).expect("the place");
        std::fs::write(place.join("old.txt"), "declared").expect("the old bytes");
        let backup = ws.join("backup");
        std::fs::create_dir_all(&backup).expect("the backup folder");
        let mut c = hook_child("finish", &ws, &argv0);
        c.env("CTX_DRIVER_DIRECTION", "out");
        c.env("CTX_DRIVER_OLD_COPY", "backup");
        c.env("CTX_DRIVER_BACKUP", &backup);
        let out = c.output().expect("the finish child");
        assert_eq!(out.status.code(), Some(0));
        assert_eq!(out.stderr, b"");
        assert!(!place.exists());
        assert_eq!(
            std::fs::read(backup.join("saved-copy/old.txt")).expect("the moved declared copy"),
            b"declared"
        );
        let _ = std::fs::remove_dir_all(&ws);
    }

    #[test]
    fn finish_delete_removes_the_old_place() {
        let ws = scratch("finish-delete");
        let argv0 = ws.join("part/twin/hooks/finish");
        let place = ws.join(".contexture/twin");
        std::fs::create_dir_all(place.join("nested")).expect("the place");
        std::fs::write(place.join("nested/old.txt"), "old").expect("the old bytes");
        let mut c = hook_child("finish", &ws, &argv0);
        c.env("CTX_DRIVER_DIRECTION", "out");
        c.env("CTX_DRIVER_OLD_COPY", "delete");
        let out = c.output().expect("the finish child");
        assert_eq!(out.status.code(), Some(0));
        assert_eq!(out.stderr, b"");
        assert!(!place.exists());
        let mut c = hook_child("finish", &ws, &argv0);
        c.env("CTX_DRIVER_DIRECTION", "out");
        c.env("CTX_DRIVER_OLD_COPY", "delete");
        let out = c.output().expect("the finish child");
        assert_eq!(out.status.code(), Some(0));
        assert_eq!(out.stderr, b"");
        let _ = std::fs::remove_dir_all(&ws);
    }

    #[cfg(unix)]
    #[test]
    fn finish_delete_refuses_when_the_place_cannot_be_removed() {
        use std::os::unix::fs::PermissionsExt;
        let ws = scratch("finish-delete-refusal");
        let argv0 = ws.join("part/twin/hooks/finish");
        let place = ws.join(".contexture/twin");
        std::fs::create_dir_all(&place).expect("the place");
        std::fs::write(place.join("old.txt"), "old").expect("the old bytes");
        let parent = ws.join(".contexture");
        std::fs::set_permissions(&parent, std::fs::Permissions::from_mode(0o555))
            .expect("the read-only parent");
        let mut c = hook_child("finish", &ws, &argv0);
        c.env("CTX_DRIVER_DIRECTION", "out");
        c.env("CTX_DRIVER_OLD_COPY", "delete");
        let out = c.output().expect("the finish child");
        std::fs::set_permissions(&parent, std::fs::Permissions::from_mode(0o755))
            .expect("restore the parent");
        if place.exists() {
            assert_eq!(out.status.code(), Some(2));
            assert_eq!(out.stderr, b"the place cannot be deleted\n");
        }
        let _ = std::fs::remove_dir_all(&ws);
    }

    #[test]
    fn cleanup_removes_the_place_it_made_and_notes_the_environment() {
        let ws = scratch("cleanup");
        let argv0 = ws.join("part/twin/hooks/cleanup");
        let place = ws.join(".contexture/twin");
        std::fs::create_dir_all(place.join("nested")).expect("the place");
        std::fs::write(place.join("nested/f.txt"), "x").expect("the file");
        let mut c = hook_child("cleanup", &ws, &argv0);
        c.env("CTX_DRIVER_NAME", "fixture");
        let out = c.output().expect("the cleanup child");
        assert_eq!(out.status.code(), Some(0));
        assert_eq!(out.stderr, b"");
        assert!(!place.exists());
        let ws_str = ws.to_string_lossy().into_owned();
        assert_eq!(
            note(&ws, "twin-cleanup.env"),
            sorted_env(&[("CTX_DRIVER_NAME", "fixture"), ("CTX_ROOT", &ws_str)])
        );
        std::fs::write(
            ws.join(".contexture/config"),
            "record.format: 1\nstorage.root: ../outside\n",
        )
        .expect("the bad configured place");
        let keep = ws.join("keep.txt");
        std::fs::write(&keep, "keep").expect("the kept file");
        let out = hook_child("cleanup", &ws, &argv0)
            .output()
            .expect("the cleanup child");
        assert_eq!(out.status.code(), Some(0));
        assert_eq!(out.stderr, b"");
        assert!(keep.exists());
        let _ = std::fs::remove_dir_all(&ws);
    }

    #[cfg(unix)]
    #[test]
    fn cleanup_refuses_when_the_place_cannot_be_removed() {
        use std::os::unix::fs::PermissionsExt;
        let ws = scratch("cleanup-refusal");
        let argv0 = ws.join("part/twin/hooks/cleanup");
        let place = ws.join(".contexture/twin");
        std::fs::create_dir_all(&place).expect("the place");
        std::fs::write(place.join("f.txt"), "x").expect("the file");
        let parent = ws.join(".contexture");
        std::fs::set_permissions(&parent, std::fs::Permissions::from_mode(0o555))
            .expect("the read-only parent");
        let out = hook_child("cleanup", &ws, &argv0)
            .output()
            .expect("the cleanup child");
        std::fs::set_permissions(&parent, std::fs::Permissions::from_mode(0o755))
            .expect("restore the parent");
        if place.exists() {
            assert_eq!(out.status.code(), Some(2));
            assert_eq!(out.stderr, b"the place the move made cannot be removed\n");
        }
        let _ = std::fs::remove_dir_all(&ws);
    }

    #[test]
    fn cleanup_slow_seam_holds_its_pid() {
        let ws = scratch("cleanup-slow");
        let seams = ws.join(".contexture/twin-seams");
        std::fs::create_dir_all(&seams).expect("the seam folder");
        std::fs::write(seams.join("slow-cleanup"), "1\n").expect("the slow-cleanup seam");
        let argv0 = ws.join("part/twin/hooks/cleanup");
        let mut c = hook_child("cleanup", &ws, &argv0);
        c.stdout(Stdio::null());
        c.stderr(Stdio::null());
        let mut guard = ChildGuard(Some(c.spawn().expect("the slow cleanup child")));
        assert!(
            wait_pid_file(
                guard.child(),
                &ws.join(".contexture/tmp/twin-cleanup.pid"),
                5
            ),
            "the slow-cleanup hold did not note its pid"
        );
        assert!(
            guard.child().try_wait().expect("try_wait").is_none(),
            "the slow-cleanup child should still be held"
        );
        guard.stop();
        let _ = std::fs::remove_dir_all(&ws);
    }
}
