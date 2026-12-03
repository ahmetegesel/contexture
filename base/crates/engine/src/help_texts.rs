//! The top table's extension rows, the one place they are spelled, so the extension verb can print
//! them without reaching the help module.

pub const PACKAGE_INSTALL: &[u8] = b"  ctx extension install [<extension>]  install or update an extension (a catalog name or an extension folder path; --as=<module>=<alias> renames a module; a driver extension moves the record into its driver, --backup-old|--delete-old answering for the old copy and --driver-config=<key>=<value> setting the driver), or bare every declared one but the driver extensions, on the human's explicit go at the act";
pub const PACKAGE_UNINSTALL: &[u8] = b"  ctx extension uninstall <extension> [--keep-data|--delete-data] [--backup-old|--delete-old]  remove an installed extension (its name or its extension folder path), its modules' data kept or deleted and a driver's old copy backed up or deleted as the human answers, the configured driver's record moved back into posix, on the human's explicit go at the act";
pub const PACKAGE_LIST: &[u8] = b"  ctx extension list                 the declared extensions against the installed ones: versions, modules, aliases, drift, and kept data; read only";
pub const PACKAGE_CATALOG: &[u8] = b"  ctx extension catalog [--names] [--probe|--no-probe] [--json]  list available catalog extensions with value, install status, and host readiness; read only";
pub const PACKAGE_INFO: &[u8] = b"  ctx extension info <extension> [--probe|--no-probe] [--json]     show one extension's metadata, parts, install status, and host readiness; read only";
