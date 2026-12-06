//! The built-in payload a fresh workspace's drawer is written from: the loader, the onboarding
//! text, the core law source, the builtin modules' declarations, laws and data, and the storage
//! core's configuration schema. The texts are the tracked base payload's, read at build time, so
//! the binary and the repository cannot drift apart, and a fresh workspace never names the
//! in-drawer path.

/// The loader written at the workspace root, or staged when a foreign AGENTS.md is preserved.
pub const LOADER: &[u8] = include_bytes!("../../../../AGENTS.md");

/// The adoption text written to .contexture/ONBOARDING.md.
pub const ONBOARDING: &[u8] = include_bytes!("../../../../.contexture/ONBOARDING.md");

/// The core law source and the builtin modules' files, relative to the drawer.
pub const DRAWER: &[(&[u8], &[u8])] = &[
    (
        b"laws/core.md",
        include_bytes!("../../../../.contexture/laws/core.md"),
    ),
    (
        b"modules/unit/module",
        include_bytes!("../../../../.contexture/modules/unit/module"),
    ),
    (
        b"modules/unit/config",
        include_bytes!("../../../../.contexture/modules/unit/config"),
    ),
    (
        b"modules/unit/laws",
        include_bytes!("../../../../.contexture/modules/unit/laws"),
    ),
    (
        b"modules/unit/data",
        include_bytes!("../../../../.contexture/modules/unit/data"),
    ),
    (
        b"modules/unit/README.md",
        include_bytes!("../../../../.contexture/modules/unit/README.md"),
    ),
    (
        b"modules/store/module",
        include_bytes!("../../../../.contexture/modules/store/module"),
    ),
    (
        b"modules/store/laws",
        include_bytes!("../../../../.contexture/modules/store/laws"),
    ),
    (
        b"modules/store/data",
        include_bytes!("../../../../.contexture/modules/store/data"),
    ),
    (
        b"modules/lane/module",
        include_bytes!("../../../../.contexture/modules/lane/module"),
    ),
    (
        b"modules/lane/laws",
        include_bytes!("../../../../.contexture/modules/lane/laws"),
    ),
    (
        b"modules/rhythm/module",
        include_bytes!("../../../../.contexture/modules/rhythm/module"),
    ),
    (
        b"modules/rhythm/README.md",
        include_bytes!("../../../../.contexture/modules/rhythm/README.md"),
    ),
    (
        b"storage/config",
        include_bytes!("../../../../.contexture/storage/config"),
    ),
];

/// The storage core and unit data entries a workspace's drawer points at the machine binary with:
/// each name is the entry's base name the binary dispatches on, the path relative to the drawer.
pub const LINKS: &[(&[u8], &[u8])] = &[
    (b"storage/scripts/driver-resolver", b"driver-resolver"),
    (b"storage/scripts/store-data", b"store-data"),
    (b"storage/scripts/store-clear", b"store-clear"),
    (b"storage/scripts/store-move", b"store-move"),
    (b"storage/scripts/driver-behavior", b"driver-behavior"),
    (b"storage/drivers/posix/driver", b"driver"),
    (b"modules/unit/scripts/data", b"data"),
];
