//! The private record door's wire: one whole record write item for the idea container, with its
//! condition on the version and the record's declared fields and ref lines in the stored record
//! grammar. The shared logic fills the mechanical fields, checks the declaration rules, and lands
//! the write and its trace as one batch; pick and drop keep their own OPEN-only and pairing
//! pre-checks in this module, so the declaration lists no moves and set is the free edit.

use crate::record::Record;
use crate::text::esc;

/// One `item=record` request for the idea container at the id, conditional on the version word
/// (`absent` for a create or the standing version number for a change in place), and the part
/// the change touched when the act changed one named field (the trace carries it).
pub fn record_item(id: &[u8], condition: &[u8], rec: &Record, part: Option<&[u8]>) -> Vec<u8> {
    let mut w = Vec::new();
    w.extend_from_slice(b"item=record\ncontainer=idea\naddress=");
    w.extend_from_slice(&esc(id));
    w.push(b'\n');
    w.extend_from_slice(b"if-version=");
    w.extend_from_slice(&esc(condition));
    w.push(b'\n');
    if let Some(p) = part.filter(|p| !p.is_empty()) {
        w.extend_from_slice(b"part=");
        w.extend_from_slice(&esc(p));
        w.push(b'\n');
    }
    w.extend_from_slice(&rec.emit());
    w
}
