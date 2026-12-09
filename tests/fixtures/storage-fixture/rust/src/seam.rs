//! The fixture driver's test seams. The fixture stays the storage core's posix driver carried
//! under the test suite's own name; the suite's twin helper copies the part under another driver
//! name and steers it through these seams, so one binary answers the store contract, the hooks,
//! and the failures the installer cases plant.
//!
//! A part's driver name is the name of the folder holding the executable (the folder above the
//! `hooks` folder for a hook). Its place is the part's `place` file when one stands, else
//! `.contexture/<name>`. The live seams sit under the workspace drawer's `.contexture/twin-seams`
//! folder, the folder the retired shell twin read; the behavior seams, `fail-behavior` and
//! `slow-behavior`, apply only to a copy the behavior test runs under `.contexture/tmp` and read
//! the drawer above that copy, as the shell seam did.

use std::ffi::OsStr;
use std::time::Duration;

use ctx_storage::sys::{dirname, env_bytes, is_file, mkdir_p, os_bytes, path_of, q, shell_pwd};

/// The last path segment of a byte path, a trailing slash aside.
fn base_of(path: &[u8]) -> Vec<u8> {
    let mut end = path.len();
    while end > 1 && path[end - 1] == b'/' {
        end -= 1;
    }
    let start = path[..end]
        .iter()
        .rposition(|&c| c == b'/')
        .map(|i| i + 1)
        .unwrap_or(0);
    path[start..end].to_vec()
}

/// The part folder holding the invoked binary: the driver's own folder, and for a hook the
/// folder above its `hooks` folder.
pub fn part_dir(argv0: &OsStr) -> Vec<u8> {
    let raw = os_bytes(argv0);
    let mut dir = if raw.contains(&b'/') {
        dirname(&raw)
    } else {
        shell_pwd()
    };
    if !dir.starts_with(b"/") {
        dir = q(&[&shell_pwd(), b"/", &dir]);
    }
    if matches!(
        base_of(&raw).as_slice(),
        b"prepare" | b"finish" | b"cleanup"
    ) {
        dir = dirname(&dir);
    }
    dir
}

/// The driver name a part carries: the name of its folder.
pub fn part_name(argv0: &OsStr) -> Vec<u8> {
    base_of(&part_dir(argv0))
}

/// The place a part declares: its `place` file read as the folder inside the workspace, else
/// `.contexture/<name>`. The caller validates the value against the workspace rule.
pub fn part_place(part: &[u8], name: &[u8]) -> Vec<u8> {
    let declared = std::fs::read(path_of(&q(&[part, b"/place"])))
        .ok()
        .map(|b| first_line(&b))
        .filter(|v| !v.is_empty());
    declared.unwrap_or_else(|| q(&[b".contexture/", name]))
}

/// The first line of a file's bytes, a trailing carriage return read away.
fn first_line(b: &[u8]) -> Vec<u8> {
    let line = b.split(|&c| c == b'\n').next().unwrap_or_default();
    line.strip_suffix(b"\r").unwrap_or(line).to_vec()
}

/// The workspace root: the engine's CTX_ROOT when set, else the drawer lookup from the working
/// folder, else the working folder.
pub(crate) fn workspace() -> Vec<u8> {
    let root = env_bytes("CTX_ROOT");
    if !root.is_empty() {
        return root;
    }
    match ctx_storage::drawer::find(&shell_pwd()) {
        Ok(dir) => ctx_storage::drawer::workspace_root(&dir),
        Err(_) => shell_pwd(),
    }
}

/// Whether the invoked binary is a behavior test's copy under the drawer's scratch folder.
fn behavior_copy(argv0: &OsStr) -> bool {
    absolute(argv0)
        .windows(b"/.contexture/tmp/".len())
        .any(|w| w == b"/.contexture/tmp/")
}

/// The invoked path as an absolute one, a relative path taken from the working folder.
fn absolute(argv0: &OsStr) -> Vec<u8> {
    let raw = os_bytes(argv0);
    if raw.starts_with(b"/") {
        raw
    } else {
        q(&[&shell_pwd(), b"/", &raw])
    }
}

/// The drawer a behavior copy reads its seams from: the drawer above its `.contexture/tmp`
/// folder, the sandbox the test planted the seam in.
pub(crate) fn outer_drawer(argv0: &OsStr) -> Option<Vec<u8>> {
    let raw = absolute(argv0);
    let marker = b"/.contexture/tmp/";
    let at = raw.windows(marker.len()).rposition(|w| w == marker)?;
    Some(q(&[&raw[..at], b"/.contexture"]))
}

/// Whether a seam stands for this call. The two behavior seams answer only a behavior copy and
/// read the drawer above it; every other seam reads the calling workspace's drawer.
pub fn on(argv0: &OsStr, name: &str) -> bool {
    path(argv0, name).is_some_and(|p| is_file(&p))
}

/// The seam file when it stands.
fn path(argv0: &OsStr, name: &str) -> Option<Vec<u8>> {
    if matches!(name, "fail-behavior" | "slow-behavior") {
        if !behavior_copy(argv0) {
            return None;
        }
        let drawer = outer_drawer(argv0)?;
        return Some(q(&[&drawer, b"/twin-seams/", name.as_bytes()]));
    }
    Some(q(&[
        &workspace(),
        b"/.contexture/twin-seams/",
        name.as_bytes(),
    ]))
}

/// Hold this call: note its pid under the drawer's scratch folder, then sleep out the bound the
/// caller's signal ends.
pub fn hold(argv0: &OsStr, file: &str) {
    let ws = if matches!(file, "twin-behavior.pid") {
        outer_drawer(argv0)
            .map(|d| dirname(&d))
            .unwrap_or_else(workspace)
    } else {
        workspace()
    };
    note_pid(&ws, file, std::process::id());
    std::thread::sleep(Duration::from_secs(60));
}

/// Hold this call with a child of its own: the child sleeps, the parent waits, and both end with
/// the process group the caller signals.
pub fn hold_child(ws: &[u8], file: &str) {
    let child = std::process::Command::new("sleep").arg("60").spawn();
    if let Ok(mut child) = child {
        note_pid(ws, file, child.id());
        let _ = child.wait();
    }
}

/// Note a pid in the drawer's scratch folder, one line.
pub fn note_pid(ws: &[u8], file: &str, pid: u32) {
    let dir = q(&[ws, b"/.contexture/tmp"]);
    if mkdir_p(&dir) {
        let _ = std::fs::write(
            path_of(&q(&[&dir, b"/", file.as_bytes()])),
            format!("{pid}\n"),
        );
    }
}

/// Note the CTX_ environment a hook runs with, sorted, under the drawer's scratch folder.
pub fn note_env(ws: &[u8], file: &str) {
    let mut vars: Vec<(Vec<u8>, Vec<u8>)> = std::env::vars_os()
        .filter_map(|(k, v)| {
            let key = os_bytes(&k);
            if !key.starts_with(b"CTX_") {
                return None;
            }
            Some((key, os_bytes(&v)))
        })
        .collect();
    vars.sort();
    let mut out = Vec::new();
    for (key, value) in vars {
        out.extend_from_slice(&key);
        out.push(b'=');
        out.extend_from_slice(&value);
        out.push(b'\n');
    }
    let dir = q(&[ws, b"/.contexture/tmp"]);
    if mkdir_p(&dir) {
        let _ = std::fs::write(path_of(&q(&[&dir, b"/", file.as_bytes()])), out);
    }
}

/// Whether the workspace configuration names this driver as the configured one, read without a
/// write so a scan can decide whether to hold.
pub fn configured(ws: &[u8], name: &[u8]) -> bool {
    let Ok(text) = std::fs::read(path_of(&q(&[ws, b"/.contexture/config"]))) else {
        return false;
    };
    let want = q(&[b"storage.driver: ", name]);
    text.split(|&c| c == b'\n').any(|line| {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        line == want
    })
}

/// The name a part's old copy takes inside the backup folder: its `backup-name` file when one
/// stands, else the place folder's own name.
pub fn backup_name(part: &[u8], place: &std::path::Path) -> Option<Vec<u8>> {
    let declared = std::fs::read(path_of(&q(&[part, b"/backup-name"])))
        .ok()
        .map(|b| first_line(&b))
        .filter(|v| !v.is_empty());
    declared.or_else(|| {
        place
            .file_name()
            .map(os_bytes)
            .filter(|v| !v.is_empty())
    })
}

/// The scan flip the part declares: the namespace whose every scan changes a value.
pub fn declared_flip(part: &[u8], ns: &[u8]) -> bool {
    let Ok(b) = std::fs::read(path_of(&q(&[part, b"/scan-flip"]))) else {
        return false;
    };
    first_line(&b) == ns
}

/// The live scan flip: a counter under the drawer's scratch folder, the second scan on changed.
pub fn live_flip(ws: &[u8], ns: &[u8]) -> bool {
    let dir = q(&[ws, b"/.contexture/tmp"]);
    if !mkdir_p(&dir) {
        return false;
    }
    let file = q(&[&dir, b"/twin-scans.", ns]);
    let n = std::fs::read(path_of(&file))
        .ok()
        .and_then(|b| String::from_utf8(b).ok())
        .and_then(|s| s.trim().parse::<u64>().ok())
        .unwrap_or(0)
        + 1;
    if std::fs::write(path_of(&file), format!("{n}\n")).is_err() {
        return false;
    }
    n >= 2
}

/// The changed scan: every `"value_b64":"` body carried one fixed prefix further, so the stored
/// values still decode and the dump differs from the copy the check compares.
pub fn flip_values(answer: &[u8]) -> Vec<u8> {
    let needle = b"\"value_b64\":\"";
    let mut out = Vec::with_capacity(answer.len());
    let mut rest = answer;
    while let Some(at) = rest.windows(needle.len()).position(|w| w == needle) {
        out.extend_from_slice(&rest[..at + needle.len()]);
        out.extend_from_slice(b"QUFB");
        rest = &rest[at + needle.len()..];
    }
    out.extend_from_slice(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::{first_line, flip_values, part_dir, part_name, part_place};

    #[test]
    fn the_name_is_the_part_folder_and_hooks_rise_above_their_own() {
        assert_eq!(
            part_dir(std::ffi::OsStr::new("/w/drivers/twin/driver")),
            b"/w/drivers/twin"
        );
        assert_eq!(
            part_name(std::ffi::OsStr::new("/w/drivers/twin/driver")),
            b"twin"
        );
        assert_eq!(
            part_dir(std::ffi::OsStr::new("/w/drivers/twin/hooks/prepare")),
            b"/w/drivers/twin"
        );
        assert_eq!(
            part_name(std::ffi::OsStr::new("/w/drivers/twin/hooks/prepare")),
            b"twin"
        );
    }

    #[test]
    fn the_place_is_the_declared_file_else_the_name_folder() {
        let part = std::env::current_dir()
            .unwrap()
            .join(format!("target/fixture-place-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&part);
        std::fs::create_dir_all(&part).unwrap();
        let p = super::os_bytes(part.as_os_str());
        assert_eq!(part_place(&p, b"twin"), b".contexture/twin");
        std::fs::write(part.join("place"), b".contexture/other\n").unwrap();
        assert_eq!(part_place(&p, b"twin"), b".contexture/other");
        let _ = std::fs::remove_dir_all(&part);
    }

    #[test]
    fn the_flip_is_one_prefix_and_the_rest_bytes_equal() {
        let answer = br#"{"namespace":"n","items":[{"key":"a","value_b64":"YQ=="}]}"#;
        let flipped = flip_values(answer);
        assert_eq!(
            flipped,
            br#"{"namespace":"n","items":[{"key":"a","value_b64":"QUFBYQ=="}]}"#
        );
    }

    #[test]
    fn the_first_line_drops_a_carriage_return() {
        assert_eq!(first_line(b"a/b\r\nc\n"), b"a/b");
        assert_eq!(first_line(b"a/b"), b"a/b");
    }
}
