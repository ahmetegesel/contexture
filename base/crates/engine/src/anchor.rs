//! The drawer's runtime anchor: one absolute entry at `.contexture/runtime` naming the machine
//! binary, with the seven storage and data entries following it. Under unix the anchor is a
//! symbolic link and each entry a relative link through it, so moving the binary re-points one
//! link; under Windows the anchor is one copied `runtime.exe` and each entry a hard link to it,
//! with plain copies as the fallback on a volume that refuses hard links, since a symbolic link
//! needs a privilege a standard user does not have. The anchor's stored name and the entries'
//! names carry the host's `.exe` suffix through [`ctx_storage::sys::placed`].

use std::fs;

#[cfg(unix)]
use ctx_storage::sys::is_file;
use ctx_storage::sys::{
    is_dir, lstat, mkdir_p, os_bytes, path_of, placed, q, remove_tree, searchable,
};

/// The drawer's one runtime anchor, the neutral name every storage and data entry points at: a
/// neutral name, never an engine entry (an engine entry at the drawer's top is the shell era
/// format marker the format gate refuses).
pub const ANCHOR: &[u8] = b"runtime";

/// The storage core and unit data entries a workspace's drawer links through the anchor: each
/// name is the entry's base name the binary dispatches on, the path relative to the drawer, and
/// the link's target relative to the entry's own folder (two folders up from `storage/scripts`
/// and `modules/unit/scripts`, three from `storage/drivers/posix`), so the anchor alone is
/// absolute and the seven follow it.
pub const LINKS: &[(&[u8], &[u8], &[u8])] = &[
    (
        b"storage/scripts/driver-resolver",
        b"driver-resolver",
        b"../../runtime",
    ),
    (
        b"storage/scripts/store-data",
        b"store-data",
        b"../../runtime",
    ),
    (
        b"storage/scripts/store-clear",
        b"store-clear",
        b"../../runtime",
    ),
    (
        b"storage/scripts/store-move",
        b"store-move",
        b"../../runtime",
    ),
    (
        b"storage/scripts/driver-behavior",
        b"driver-behavior",
        b"../../runtime",
    ),
    (
        b"storage/drivers/posix/driver",
        b"driver",
        b"../../../runtime",
    ),
    (b"modules/unit/scripts/data", b"data", b"../../../runtime"),
];

/// The anchor's stored name on this host: `runtime` under unix, `runtime.exe` on Windows.
pub fn anchor_name() -> Vec<u8> {
    placed(ANCHOR)
}

/// One entry's stored relative path: its base path with the host's suffix on the last segment.
pub fn entry_rel(rel: &[u8]) -> Vec<u8> {
    placed(rel)
}

/// One entry's link target: its relative path to the anchor with the host's suffix.
pub fn entry_target(target: &[u8]) -> Vec<u8> {
    placed(target)
}

/// The anchor's path under a drawer.
pub fn anchor_at(drawer: &[u8]) -> Vec<u8> {
    q(&[drawer, b"/", &anchor_name()])
}

/// One entry's path under a drawer.
pub fn entry_at(drawer: &[u8], rel: &[u8]) -> Vec<u8> {
    q(&[drawer, b"/", &entry_rel(rel)])
}

/// Whether the entry exists at all, a link not followed.
fn present(p: &[u8]) -> bool {
    lstat(p).is_some()
}

/// Writes the anchor itself: a symbolic link under unix, one copy of the running binary under
/// Windows, which needs no privilege and works on any volume.
#[cfg(unix)]
fn write_bin(at: &[u8], bin: &[u8]) -> bool {
    std::os::unix::fs::symlink(path_of(bin), path_of(at)).is_ok()
}

/// Writes the anchor itself under Windows: one copy of the machine binary.
#[cfg(windows)]
fn write_bin(at: &[u8], bin: &[u8]) -> bool {
    fs::copy(path_of(bin), path_of(at)).is_ok()
}

/// Writes the anchor itself off both hosts: no shape is known.
#[cfg(not(any(unix, windows)))]
fn write_bin(_at: &[u8], _bin: &[u8]) -> bool {
    false
}

/// Writes one entry under unix: a relative link to the anchor.
#[cfg(unix)]
fn write_entry(at: &[u8], _anchor: &[u8], target: &[u8], _links: bool) -> bool {
    std::os::unix::fs::symlink(path_of(target), path_of(at)).is_ok()
}

/// Writes one entry under Windows: a hard link to the anchor, or a plain copy on a volume that
/// refuses hard links (exFAT, FAT32), so the entry stands either way.
#[cfg(windows)]
fn write_entry(at: &[u8], anchor: &[u8], _target: &[u8], links: bool) -> bool {
    if links && fs::hard_link(path_of(anchor), path_of(at)).is_ok() {
        return true;
    }
    fs::copy(path_of(anchor), path_of(at)).is_ok()
}

/// Writes one entry off both hosts: no shape is known.
#[cfg(not(any(unix, windows)))]
fn write_entry(_at: &[u8], _anchor: &[u8], _target: &[u8], _links: bool) -> bool {
    false
}

/// The folder one path sits in, none for a name with no separator.
fn parent_of(at: &[u8]) -> Option<Vec<u8>> {
    at.iter()
        .rposition(|&c| c == b'/')
        .map(|i| at[..i].to_vec())
}

/// Writes the anchor and the seven entries under a drawer or a stage, the anchor first; a replace
/// run removes an old entry first, so a drawer normalizes to the one shape.
fn write_with(drawer: &[u8], bin: &[u8], replace: bool, links: bool) -> Result<(), i32> {
    let anchor = anchor_at(drawer);
    if replace {
        let _ = remove_tree(&anchor);
    }
    if present(&anchor) || !write_bin(&anchor, bin) {
        return Err(2);
    }
    for &(rel, _, target) in LINKS {
        let at = entry_at(drawer, rel);
        let Some(parent) = parent_of(&at) else {
            return Err(2);
        };
        if !mkdir_p(&parent) && !is_dir(&parent) {
            return Err(2);
        }
        if replace {
            let _ = remove_tree(&at);
            if !write_entry(&at, &anchor, &entry_target(target), links) {
                return Err(2);
            }
        } else if present(&at) || !write_entry(&at, &anchor, &entry_target(target), links) {
            return Err(2);
        }
    }
    Ok(())
}

/// Writes one engine entry (a stage's own ctx): a symbolic link under unix, a copy under Windows,
/// so the stage's children run the machine binary from the stage.
pub fn write_engine(at: &[u8], bin: &[u8]) -> bool {
    write_bin(at, bin)
}

/// Writes the anchor and the seven entries under a drawer or a stage.
///
/// # Errors
///
/// Returns 2 when the anchor or one entry cannot be written, or an entry already stands on a
/// fresh run.
pub fn write(drawer: &[u8], bin: &[u8], replace: bool) -> Result<(), i32> {
    write_with(drawer, bin, replace, true)
}

/// Writes the anchor and the seven entries to the running binary.
///
/// # Errors
///
/// Returns 2 when the running binary cannot be found, or the anchor or one entry cannot be
/// written.
pub fn write_running(drawer: &[u8]) -> Result<(), i32> {
    let Some(bin) = running_bin() else {
        return Err(2);
    };
    write(drawer, &bin, true)
}

/// The running binary's path, when it is a file this user may run.
fn running_bin() -> Option<Vec<u8>> {
    let p = std::env::current_exe().ok()?;
    let b = os_bytes(p.as_os_str());
    searchable(&b).then_some(b)
}

/// Whether the drawer's runtime is the anchor shape: under unix the anchor is an absolute link
/// and each entry a link whose target is that entry's own relative path to the anchor; under
/// Windows the anchor and each entry are plain files, the hard-link and copy shapes alike. A
/// drawer built before the anchor holds absolute links of its own and reads false, so ctx migrate
/// plans one runtime-anchor step to normalize it.
pub fn anchored(drawer: &[u8]) -> bool {
    #[cfg(unix)]
    {
        let Ok(anchor) = fs::read_link(path_of(&anchor_at(drawer))) else {
            return false;
        };
        if !anchor.is_absolute() {
            return false;
        }
        let target = os_bytes(anchor.as_os_str());
        if !is_file(&target) || !searchable(&target) {
            return false;
        }
        LINKS.iter().all(|&(rel, _, target)| {
            fs::read_link(path_of(&entry_at(drawer, rel)))
                .is_ok_and(|t| os_bytes(t.as_os_str()) == entry_target(target))
        })
    }
    #[cfg(not(unix))]
    {
        let Some(anchor) = lstat(&anchor_at(drawer)) else {
            return false;
        };
        if !anchor.file_type().is_file() {
            return false;
        }
        LINKS.iter().all(|&(rel, _, _)| {
            lstat(&entry_at(drawer, rel)).is_some_and(|m| m.file_type().is_file())
        })
    }
}

/// Whether the drawer's runtime is ready to run: the anchor names a usable binary and every one
/// of the seven entries resolves to a usable file. Under unix the anchor is an absolute symbolic
/// link to, or a plain regular, searchable file, and each entry resolves to a searchable file;
/// under Windows the anchor and each entry are regular nonempty files. A layout of seven plain
/// copies with no anchor is not ready, so an explicit compose normalizes it to the anchor shape;
/// a plain runnable anchor with its seven entries is ready and left alone.
pub fn runtime_ready(drawer: &[u8]) -> bool {
    #[cfg(unix)]
    {
        let anchor = anchor_at(drawer);
        let ready_anchor = match fs::read_link(path_of(&anchor)) {
            Ok(target) => {
                let t = os_bytes(target.as_os_str());
                target.is_absolute() && is_file(&t) && searchable(&t)
            }
            Err(_) => is_file(&anchor) && searchable(&anchor),
        };
        if !ready_anchor {
            return false;
        }
        LINKS.iter().all(|&(rel, _, _)| {
            let at = entry_at(drawer, rel);
            is_file(&at) && searchable(&at)
        })
    }
    #[cfg(not(unix))]
    {
        let ready = |at: &[u8]| lstat(at).is_some_and(|m| m.file_type().is_file() && m.len() > 0);
        ready(&anchor_at(drawer))
            && LINKS
                .iter()
                .all(|&(rel, _, _)| ready(&entry_at(drawer, rel)))
    }
}

/// Whether the drawer carries a link layout at all: its anchor or one of the seven entries is a
/// symbolic link. A runtime of plain files (a copied binary, the Windows anchor, or a hand copy
/// placed) runs as it stands and is left alone; only a link layout that is not the anchor shape
/// normalizes.
pub fn link_shaped(drawer: &[u8]) -> bool {
    let is_link = |at: &[u8]| lstat(at).is_some_and(|m| m.file_type().is_symlink());
    is_link(&anchor_at(drawer))
        || LINKS
            .iter()
            .any(|&(rel, _, _)| is_link(&entry_at(drawer, rel)))
}

/// The refusal line ctx migrate prints when a current drawer's runtime anchor names no runnable
/// binary while the seven entries are the product's own: record reads and writes need no anchor,
/// since the core file driver is called in process, but the tools, moves, and hooks started
/// through the entries do, so ctx migrate refuses before the plan naming the one re-point that is
/// the whole fix. None in every other state (a working anchor, or entries that are not the
/// product's).
pub fn repair_line(drawer: &[u8]) -> Option<Vec<u8>> {
    #[cfg(unix)]
    {
        let links_ok = LINKS.iter().all(|&(rel, _, target)| {
            fs::read_link(path_of(&entry_at(drawer, rel)))
                .is_ok_and(|t| os_bytes(t.as_os_str()) == entry_target(target))
        });
        if !links_ok {
            return None;
        }
        let anchor = anchor_at(drawer);
        let usable = fs::read_link(path_of(&anchor))
            .ok()
            .map(|t| os_bytes(t.as_os_str()))
            .is_some_and(|t| !t.is_empty() && is_file(&t) && searchable(&t))
            || (is_file(&anchor) && searchable(&anchor));
        if usable {
            return None;
        }
        Some(b"the drawer's runtime anchor names no runnable binary, and the seven storage and data entries are links through it, so the tools, moves, and hooks started through them cannot run until it names one (a driver extension's tools, the move, and a hook's way back among them): re-point it at this ctx (ln -sfn \"$(command -v ctx)\" .contexture/runtime), then retry".to_vec())
    }
    #[cfg(not(unix))]
    {
        let files_ok = LINKS.iter().all(|&(rel, _, _)| {
            lstat(&entry_at(drawer, rel)).is_some_and(|m| m.file_type().is_file())
        });
        if !files_ok {
            return None;
        }
        let anchor = anchor_at(drawer);
        let usable = lstat(&anchor).is_some_and(|m| {
            m.file_type().is_file() && fs::metadata(path_of(&anchor)).is_ok_and(|m| m.len() > 0)
        });
        if usable {
            return None;
        }
        Some(b"the drawer's runtime anchor names no runnable binary, and the seven storage and data entries are files through it, so the tools, moves, and hooks started through them cannot run until it names one (a driver extension's tools, the move, and a hook's way back among them): copy the machine ctx.exe over the anchor (or reinstall the machine ctx), then retry".to_vec())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ctx_storage::sys::is_file;
    use std::sync::atomic::{AtomicU64, Ordering};

    static N: AtomicU64 = AtomicU64::new(0);

    fn scratch(label: &str) -> std::path::PathBuf {
        let n = N.fetch_add(1, Ordering::SeqCst);
        let p = std::env::temp_dir().join(format!("ctx-anchor-{}-{label}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).expect("the scratch folder is creatable");
        p
    }

    fn bytes(p: &std::path::Path) -> Vec<u8> {
        os_bytes(p.as_os_str())
    }

    /// A scratch drawer with a planted machine binary.
    fn planted(label: &str) -> (std::path::PathBuf, Vec<u8>, Vec<u8>) {
        let root = scratch(label);
        let drawer = root.join(".contexture");
        fs::create_dir_all(&drawer).expect("the drawer is creatable");
        let bin = root.join("bin");
        fs::write(&bin, b"ctx binary\n").expect("the planted binary is writable");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&bin, fs::Permissions::from_mode(0o755))
                .expect("the planted binary is executable");
        }
        (root, bytes(&drawer), bytes(&bin))
    }

    #[test]
    fn the_anchor_and_the_seven_entries_take_the_hosts_shape() {
        let (root, drawer, bin) = planted("shape");
        write(&drawer, &bin, false).expect("the anchor writes");
        assert!(anchored(&drawer));
        #[cfg(unix)]
        {
            assert!(link_shaped(&drawer));
            let anchor = anchor_at(&drawer);
            assert!(lstat(&anchor)
                .expect("the anchor exists")
                .file_type()
                .is_symlink());
            assert_eq!(
                fs::read_link(path_of(&anchor))
                    .ok()
                    .map(|t| os_bytes(t.as_os_str())),
                Some(bin)
            );
            for &(rel, _, target) in LINKS {
                assert_eq!(
                    fs::read_link(path_of(&entry_at(&drawer, rel)))
                        .ok()
                        .map(|t| os_bytes(t.as_os_str())),
                    Some(entry_target(target))
                );
            }
        }
        #[cfg(windows)]
        {
            assert!(!link_shaped(&drawer));
            let anchor = anchor_at(&drawer);
            assert!(lstat(&anchor)
                .expect("the anchor exists")
                .file_type()
                .is_file());
            for &(rel, _, _) in LINKS {
                assert!(lstat(&entry_at(&drawer, rel))
                    .expect("the entry exists")
                    .file_type()
                    .is_file());
            }
        }
        for &(rel, _, _) in LINKS {
            assert_eq!(
                fs::read(path_of(&entry_at(&drawer, rel))).ok(),
                Some(b"ctx binary\n".to_vec()),
                "{}",
                String::from_utf8_lossy(rel)
            );
        }
        assert!(repair_line(&drawer).is_none());
        fs::remove_file(path_of(&anchor_at(&drawer))).expect("the anchor is removable");
        assert!(!anchored(&drawer));
        #[cfg(unix)]
        {
            let line = repair_line(&drawer).expect("a dangling anchor names the one re-point");
            let text = String::from_utf8_lossy(&line);
            assert!(text.contains("re-point"));
            assert!(text.contains("the tools, moves, and hooks started through them cannot run"));
            assert!(!text.contains("nothing reads"));
        }
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_plain_runnable_anchor_is_not_refused() {
        let (root, drawer, bin) = planted("plain-anchor");
        write(&drawer, &bin, false).expect("the anchor writes");
        let anchor = anchor_at(&drawer);
        fs::remove_file(path_of(&anchor)).expect("the link is removable");
        fs::copy(path_of(&bin), path_of(&anchor)).expect("the copy writes");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(path_of(&anchor), fs::Permissions::from_mode(0o755))
                .expect("the copy is executable");
            assert!(link_shaped(&drawer));
            assert!(!anchored(&drawer));
        }
        #[cfg(windows)]
        {
            assert!(anchored(&drawer));
            assert!(!link_shaped(&drawer));
        }
        assert!(runtime_ready(&drawer));
        assert!(repair_line(&drawer).is_none());
        let _ = fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn a_symlink_to_a_folder_at_the_anchor_is_refused() {
        let (root, drawer, bin) = planted("dir-anchor");
        write(&drawer, &bin, false).expect("the anchor writes");
        let anchor = anchor_at(&drawer);
        fs::remove_file(path_of(&anchor)).expect("the link is removable");
        let folder = root.join("folder");
        fs::create_dir(&folder).expect("the folder is creatable");
        std::os::unix::fs::symlink(&folder, path_of(&anchor)).expect("the folder link is writable");
        assert!(!anchored(&drawer));
        assert!(!runtime_ready(&drawer));
        assert!(repair_line(&drawer).is_some());
        let _ = fs::remove_dir_all(&root);
    }

    /// Writes the anchor or the seven entries as plain copies of the planted binary, with their
    /// parent folders, optionally omitting the anchor.
    fn plain_runtime(drawer: &[u8], bin: &[u8], with_anchor: bool) {
        let copy = |at: &[u8]| {
            if let Some(parent) = parent_of(at) {
                fs::create_dir_all(path_of(&parent)).expect("the parent folder is creatable");
            }
            fs::copy(path_of(bin), path_of(at)).expect("the plain copy writes");
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(path_of(at), fs::Permissions::from_mode(0o755))
                    .expect("the plain copy is executable");
            }
        };
        if with_anchor {
            copy(&anchor_at(drawer));
        }
        for &(rel, _, _) in LINKS {
            copy(&entry_at(drawer, rel));
        }
    }

    #[test]
    fn runtime_ready_reads_absent_dangling_and_partial_layouts() {
        let (root, drawer, bin) = planted("ready-matrix");
        assert!(!runtime_ready(&drawer), "an absent runtime is not ready");
        write(&drawer, &bin, false).expect("the anchor writes");
        assert!(runtime_ready(&drawer), "the anchor shape is ready");
        fs::remove_file(path_of(&anchor_at(&drawer))).expect("the anchor is removable");
        assert!(!runtime_ready(&drawer), "a missing anchor is not ready");
        write(&drawer, &bin, true).expect("the replace restores it");
        assert!(runtime_ready(&drawer));
        let first = entry_at(&drawer, LINKS[0].0);
        fs::remove_file(path_of(&first)).expect("one entry is removable");
        assert!(!runtime_ready(&drawer), "a missing entry is not ready");
        write(&drawer, &bin, true).expect("the replace restores all eight");
        assert!(runtime_ready(&drawer));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn runtime_ready_reads_host_specific_broken_paths() {
        let (root, drawer, bin) = planted("ready-broken");
        write(&drawer, &bin, false).expect("the anchor writes");
        let anchor = anchor_at(&drawer);
        #[cfg(unix)]
        {
            fs::remove_file(path_of(&anchor)).expect("the link is removable");
            let missing = bytes(&root.join("missing-binary"));
            std::os::unix::fs::symlink(path_of(&missing), path_of(&anchor))
                .expect("the dangling link is writable");
            assert!(!runtime_ready(&drawer), "a dangling anchor is not ready");
            fs::remove_file(path_of(&anchor)).expect("the dangling link is removable");
            let relative = b"../bin";
            std::os::unix::fs::symlink(path_of(relative), path_of(&anchor))
                .expect("the relative link is writable");
            assert!(
                !runtime_ready(&drawer),
                "a relative anchor link is not ready"
            );
            fs::remove_file(path_of(&anchor)).expect("the relative link is removable");
            fs::copy(path_of(&bin), path_of(&anchor)).expect("the plain anchor writes");
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(path_of(&anchor), fs::Permissions::from_mode(0o644))
                .expect("the anchor mode is writable");
            assert!(
                !runtime_ready(&drawer),
                "a non-executable anchor is not ready"
            );
            fs::set_permissions(path_of(&anchor), fs::Permissions::from_mode(0o755))
                .expect("the anchor mode is restorable");
            assert!(runtime_ready(&drawer), "a plain executable anchor is ready");
            let entry = entry_at(&drawer, LINKS[0].0);
            fs::remove_file(path_of(&entry)).expect("the entry link is removable");
            fs::copy(path_of(&bin), path_of(&entry)).expect("the plain entry writes");
            fs::set_permissions(path_of(&entry), fs::Permissions::from_mode(0o644))
                .expect("the entry mode is writable");
            assert!(
                !runtime_ready(&drawer),
                "a non-executable entry is not ready"
            );
            fs::set_permissions(path_of(&entry), fs::Permissions::from_mode(0o755))
                .expect("the entry mode is restorable");
            assert!(runtime_ready(&drawer), "a plain executable entry is ready");
        }
        #[cfg(windows)]
        {
            fs::write(path_of(&anchor), b"").expect("the zero-byte anchor writes");
            assert!(anchored(&drawer));
            assert!(!runtime_ready(&drawer), "a zero-byte anchor is not ready");
            let _ = fs::remove_file(path_of(&anchor));
            write(&drawer, &bin, true).expect("the replace restores it");
            assert!(runtime_ready(&drawer));
            let entry = entry_at(&drawer, LINKS[0].0);
            let _ = fs::remove_file(path_of(&entry));
            fs::write(path_of(&entry), b"").expect("the zero-byte entry writes");
            assert!(anchored(&drawer));
            assert!(!runtime_ready(&drawer), "a zero-byte entry is not ready");
            let _ = fs::remove_file(path_of(&entry));
            write(&drawer, &bin, true).expect("the replace restores it");
            assert!(runtime_ready(&drawer));
        }
        #[cfg(not(any(unix, windows)))]
        let _ = (&root, &anchor);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn complete_plain_copies_without_an_anchor_are_not_ready_and_normalize() {
        let (root, drawer, bin) = planted("plain-copies");
        plain_runtime(&drawer, &bin, false);
        assert!(
            !runtime_ready(&drawer),
            "plain copies with no anchor are not ready"
        );
        write(&drawer, &bin, true).expect("the normalization writes");
        assert!(runtime_ready(&drawer));
        assert!(anchored(&drawer));
        let _ = fs::remove_dir_all(&root);
        let (root, drawer, bin) = planted("plain-runtime");
        plain_runtime(&drawer, &bin, true);
        assert!(runtime_ready(&drawer), "a complete plain runtime is ready");
        let _ = fs::remove_dir_all(&root);
        let (root, drawer, bin) = planted("plain-anchor-only");
        plain_runtime(&drawer, &bin, true);
        fs::remove_file(path_of(&entry_at(&drawer, LINKS[0].0))).expect("one entry is removable");
        assert!(
            !runtime_ready(&drawer),
            "a plain anchor with a missing entry is not ready"
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn write_running_repairs_missing_parent_folders_and_refuses_an_unwritable_drawer() {
        let (root, drawer, bin) = planted("running-repair");
        write(&drawer, &bin, false).expect("the anchor writes");
        for rel in [b"storage".as_slice(), b"modules".as_slice()] {
            fs::remove_dir_all(path_of(&q(&[&drawer, b"/", rel])))
                .expect("the runtime folder is removable");
        }
        fs::remove_file(path_of(&anchor_at(&drawer))).expect("the anchor is removable");
        assert!(!runtime_ready(&drawer));
        write_running(&drawer).expect("write_running repairs the runtime");
        assert!(runtime_ready(&drawer));
        for &(rel, _, _) in LINKS {
            let at = entry_at(&drawer, rel);
            assert!(is_file(&at), "{}", String::from_utf8_lossy(rel));
        }
        let _ = fs::remove_dir_all(&root);
        let root = scratch("running-refusal");
        let blocked = root.join(".contexture");
        fs::write(&blocked, b"not a folder\n").expect("the blocking file writes");
        assert_eq!(write_running(&bytes(&blocked)), Err(2));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn replace_clears_a_directory_at_the_anchor_and_at_an_entry() {
        let (root, drawer, bin) = planted("replace-dirs");
        fs::create_dir(path_of(&anchor_at(&drawer))).expect("the anchor folder is creatable");
        let first = entry_at(&drawer, LINKS[0].0);
        if let Some(parent) = parent_of(&first) {
            fs::create_dir_all(path_of(&parent)).expect("the entry parent is creatable");
        }
        fs::create_dir(path_of(&first)).expect("the entry folder is creatable");
        assert!(!runtime_ready(&drawer));
        write(&drawer, &bin, true).expect("the replace clears both folders");
        assert!(runtime_ready(&drawer));
        assert!(anchored(&drawer));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_re_point_moves_the_anchor_and_the_entries_follow_it() {
        let (root, drawer, bin) = planted("repoint");
        write(&drawer, &bin, false).expect("the anchor writes");
        let moved = root.join("moved");
        fs::copy(path_of(&bin), &moved).expect("the moved binary is writable");
        let moved = bytes(&moved);
        assert!(write(&drawer, &moved, true).is_ok());
        assert!(anchored(&drawer));
        for &(rel, _, _) in LINKS {
            assert_eq!(
                fs::read(path_of(&entry_at(&drawer, rel))).ok(),
                Some(b"ctx binary\n".to_vec())
            );
        }
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_fresh_write_refuses_a_standing_entry_and_a_replace_clears_it() {
        let (root, drawer, bin) = planted("standing");
        write(&drawer, &bin, false).expect("the anchor writes");
        assert_eq!(write(&drawer, &bin, false), Err(2));
        assert_eq!(write(&drawer, &bin, true), Ok(()));
        assert!(anchored(&drawer));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn the_copy_fallback_stands_without_hard_links() {
        let (root, drawer, bin) = planted("copies");
        write_with(&drawer, &bin, false, false).expect("the copy shape writes");
        assert!(anchored(&drawer));
        #[cfg(windows)]
        {
            // a copy keeps its bytes when the anchor changes; a hard link would not
            fs::write(path_of(&anchor_at(&drawer)), b"changed\n").expect("the anchor is writable");
            for &(rel, _, _) in LINKS {
                assert_eq!(
                    fs::read(path_of(&entry_at(&drawer, rel))).ok(),
                    Some(b"ctx binary\n".to_vec()),
                    "{}",
                    String::from_utf8_lossy(rel)
                );
            }
        }
        #[cfg(unix)]
        {
            // the unix arm ignores the switch and writes the one link shape
            assert!(link_shaped(&drawer));
        }
        let _ = fs::remove_dir_all(&root);
    }
}
