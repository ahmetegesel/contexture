//! The shared logic's record path at the resolver front door: direct `record.get`, `record.list`,
//! `record.put`, `record.delete`, and `record.batch` entry points that carry the record-path
//! admission, with no wire header and no data-program flag. Each maps to its store method for the
//! gate and the driver, admitting valid keys and listing prefixes under storage's reserved `_decl`
//! and `_trace` areas while the module data program and plain store paths keep the strict key
//! rule and namespace pattern.

pub use crate::front::Admission;

/// One key's raw value on the record path.
pub const GET: &[u8] = b"record.get";
/// One listing under a prefix on the record path.
pub const LIST: &[u8] = b"record.list";
/// One key's raw write on the record path.
pub const PUT: &[u8] = b"record.put";
/// One key's delete on the record path.
pub const DELETE: &[u8] = b"record.delete";
/// One all-or-nothing conditional batch on the record path.
pub const BATCH: &[u8] = b"record.batch";

/// The admission and the storage method a resolver command takes when it is one of the record
/// path's commands; `None` for every plain store command and every other resolver command.
pub fn route(command: &[u8]) -> Option<(Admission, &'static [u8])> {
    match command {
        GET => Some((Admission::RecordPath, b"store.get")),
        LIST => Some((Admission::RecordPath, b"store.list")),
        PUT => Some((Admission::RecordPath, b"store.put")),
        DELETE => Some((Admission::RecordPath, b"store.delete")),
        BATCH => Some((Admission::RecordPath, b"store.batch")),
        _ => None,
    }
}
