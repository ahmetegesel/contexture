//! The thin second driver's place policy: the workspace configuration's `storage.root` when it
//! stands, else the part's `place` file, else `.contexture/<name>`; a relative folder inside the
//! workspace with no dot or parent segment. The product file driver trusts the validated value
//! handed to it and prefixes every declared root and fallback root with it.

use crate::seam;
use ctx_storage::sys::q;

pub(crate) const READ: &str = "ERR_STORAGE_READ";
pub(crate) const INVALID: &str = "ERR_INVALID_ARGUMENT";

/// The fixture's place: the configuration's storage.root, else the part's `place` file, else
/// .contexture/<name>, a relative folder inside the workspace with no dot or parent segment.
pub(crate) fn fixture_place(
    ws: &[u8],
    part: &[u8],
    name: &[u8],
) -> Result<Vec<u8>, (i32, &'static str, Vec<u8>)> {
    let file = q(&[ws, b"/.contexture/config"]);
    let mut place = match ctx_storage::conf::get_file(&file, b"storage.root") {
        Ok(Some(v)) => v,
        Ok(None) => seam::part_place(part, name),
        Err(_) => return Err((2, READ, b"cannot read the workspace configuration".to_vec())),
    };
    while place.last() == Some(&b'/') {
        place.pop();
    }
    let bad = place.is_empty()
        || place.first() == Some(&b'/')
        || place.split(|&c| c == b'/').any(|s| s == b".." || s == b".");
    if bad {
        return Err((
            1,
            INVALID,
            b"the fixture driver's place (storage.root) must name a folder inside the workspace"
                .to_vec(),
        ));
    }
    Ok(place)
}

#[cfg(test)]
mod tests {
    use super::{fixture_place, INVALID, READ};
    use std::path::{Path, PathBuf};

    fn scratch(label: &str) -> PathBuf {
        let root = std::env::current_dir()
            .expect("the fixture test's working folder")
            .join("target")
            .join(format!(
                "fixture-place-policy-{label}-{}",
                std::process::id()
            ));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join(".contexture")).expect("the fixture test's scratch");
        std::fs::write(root.join(".contexture/config"), "record.format: 1\n")
            .expect("the fixture test's scratch");
        root
    }

    fn bytes(p: &Path) -> Vec<u8> {
        ctx_storage::sys::os_bytes(p.as_os_str())
    }

    #[test]
    fn the_place_is_the_name_folder_then_the_part_file_then_the_config() {
        let root = scratch("default");
        let part = root.join("part");
        let _ = std::fs::create_dir_all(&part);
        let ws = bytes(&root);
        let part_b = bytes(&part);
        assert_eq!(
            fixture_place(&ws, &part_b, b"fixture").expect("the default place"),
            b".contexture/fixture"
        );
        std::fs::write(part.join("place"), "part/place/\r\nignored\n").expect("part place");
        assert_eq!(
            fixture_place(&ws, &part_b, b"fixture").expect("the part place"),
            b"part/place"
        );
        std::fs::write(
            root.join(".contexture/config"),
            "record.format: 1\nstorage.root: custom/place//\n",
        )
        .expect("the configured place");
        assert_eq!(
            fixture_place(&ws, &part_b, b"fixture").expect("the configured place"),
            b"custom/place"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_place_that_leaves_the_workspace_refuses_under_the_old_line() {
        let root = scratch("bad");
        let part = root.join("part");
        let ws = bytes(&root);
        let part_b = bytes(&part);
        for bad in ["../outside", "/absolute", "a/../b", "a/./b", "./a", "a/.."] {
            std::fs::write(
                root.join(".contexture/config"),
                format!("record.format: 1\nstorage.root: {bad}\n"),
            )
            .expect("the bad configured place");
            let err = fixture_place(&ws, &part_b, b"fixture").expect_err("the bad place");
            assert_eq!(err.0, 1, "{bad}");
            assert_eq!(err.1, INVALID);
            assert_eq!(
                err.2,
                b"the fixture driver's place (storage.root) must name a folder inside the workspace"
            );
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn an_unreadable_configuration_refuses_as_a_storage_read() {
        let root = scratch("unreadable");
        let part = root.join("part");
        let ws = bytes(&root);
        let part_b = bytes(&part);
        std::fs::write(root.join(".contexture/config"), [0xff, b'\n']).expect("latin1 config");
        let err = fixture_place(&ws, &part_b, b"fixture").expect_err("the unreadable config");
        assert_eq!(err.0, 2);
        assert_eq!(err.1, READ);
        assert_eq!(err.2, b"cannot read the workspace configuration");
        let _ = std::fs::remove_dir_all(&root);
    }
}
