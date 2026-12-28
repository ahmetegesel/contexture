//! The private door's record-write wire: a whole request on standard input, items `item=record`
//! (container, address, optional condition and update facts, and the record's fields and `ref`
//! lines in the stored record grammar) or `item=remove` (container, address, optional condition,
//! and the required reason). Blank lines are skipped; headers stand one per line at column 0 at
//! most once per item; a malformed item, header, condition, or field line refuses under the
//! `record.write` label with the item number. Pure: no file, clock, environment, or process.

use crate::contract::{
    Bytes, Function, RecordWireProblem, Refusal, RefusalKind, ERR_INVALID_ARGUMENT,
};
use crate::record_write::mechanical::{is_mechanical, Change, REF};
use crate::record_write::plan::{condition_from_raw, VersionCondition};
use crate::store_text::{parse, Record, Shape};
use crate::text::unescape;

/// The request item word that writes a whole record.
pub const ITEM_RECORD: &[u8] = b"record";
/// The request item word that removes a record.
pub const ITEM_REMOVE: &[u8] = b"remove";

/// The headers a request item may carry, each at most once per item.
const HEADERS: [&[u8]; 9] = [
    b"container",
    b"address",
    b"if-version",
    b"how",
    b"why",
    b"part",
    b"unit",
    b"scope",
    b"reason",
];

/// Whether a request item writes a record or removes one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemKind {
    Record,
    Remove,
}

/// One parsed request item: its kind, container, address, optional version condition and update
/// facts, and the whole record it carries (empty for a removal).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordItem {
    pub kind: ItemKind,
    pub container: Vec<u8>,
    pub address: Vec<u8>,
    pub condition: VersionCondition,
    pub how: Option<Change>,
    pub why: Option<Vec<u8>>,
    pub part: Option<Vec<u8>>,
    pub unit: Option<Vec<u8>>,
    pub scope: Option<Vec<u8>>,
    pub reason: Vec<u8>,
    pub fields: Record,
}

/// One parsed request list, in request order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordRequest {
    pub items: Vec<RecordItem>,
}

fn wire_refusal(item: usize, problem: RecordWireProblem) -> Box<Refusal> {
    Box::new(Refusal::new(
        Function::RecordWrite,
        ERR_INVALID_ARGUMENT,
        RefusalKind::RecordWire { item, problem },
    ))
}

/// Split one line of the request against the nine headers; a header stands at column 0 as
/// `name=value`.
fn split_header(line: &[u8]) -> Option<(&'static [u8], &[u8])> {
    for h in HEADERS {
        if let Some(rest) = line.strip_prefix(h) {
            if let Some(v) = rest.strip_prefix(b"=") {
                return Some((h, v));
            }
        }
    }
    None
}

fn raw_header(h: &[u8]) -> Bytes {
    let mut out = h.to_vec();
    out.push(b'=');
    out
}

#[derive(Default)]
struct OpenItem {
    kind: Option<ItemKind>,
    container: Option<Vec<u8>>,
    address: Option<Vec<u8>>,
    if_version: Option<Vec<u8>>,
    how: Option<Vec<u8>>,
    why: Option<Vec<u8>>,
    part: Option<Vec<u8>>,
    unit: Option<Vec<u8>>,
    scope: Option<Vec<u8>>,
    reason: Option<Vec<u8>>,
    fields: Vec<Vec<u8>>,
}

impl OpenItem {
    fn header_slot(&mut self, h: &[u8]) -> Option<&mut Option<Vec<u8>>> {
        match h {
            b"container" => Some(&mut self.container),
            b"address" => Some(&mut self.address),
            b"if-version" => Some(&mut self.if_version),
            b"how" => Some(&mut self.how),
            b"why" => Some(&mut self.why),
            b"part" => Some(&mut self.part),
            b"unit" => Some(&mut self.unit),
            b"scope" => Some(&mut self.scope),
            b"reason" => Some(&mut self.reason),
            _ => None,
        }
    }
}

fn finalize(open: OpenItem, item_no: usize) -> Result<RecordItem, Box<Refusal>> {
    let Some(kind) = open.kind else {
        return Err(wire_refusal(item_no, RecordWireProblem::RecordMissingPiece));
    };
    let removal = kind == ItemKind::Remove;
    let container = match open.container {
        Some(c) if !c.is_empty() => c,
        _ => {
            return Err(wire_refusal(
                item_no,
                if removal {
                    RecordWireProblem::RemovalMissingPiece
                } else {
                    RecordWireProblem::RecordMissingPiece
                },
            ))
        }
    };
    let address = match open.address {
        Some(a) if !a.is_empty() => a,
        _ => {
            return Err(wire_refusal(
                item_no,
                if removal {
                    RecordWireProblem::RemovalMissingPiece
                } else {
                    RecordWireProblem::RecordMissingPiece
                },
            ))
        }
    };
    let reason = match open.reason {
        Some(r) if removal && !r.is_empty() => r,
        _ if removal => {
            return Err(wire_refusal(item_no, RecordWireProblem::RemovalNoReason));
        }
        _ => Vec::new(),
    };
    if !removal && open.fields.is_empty() {
        return Err(wire_refusal(item_no, RecordWireProblem::RecordMissingPiece));
    }
    let condition = match open.if_version.as_deref() {
        Some(raw) => match condition_from_raw(raw, removal) {
            Ok(c) => c,
            Err(_) => {
                return Err(wire_refusal(
                    item_no,
                    RecordWireProblem::MalformedCondition {
                        value: raw.to_vec(),
                    },
                ))
            }
        },
        None => VersionCondition::Omitted,
    };
    let how = match open.how.as_deref() {
        Some(raw) => match Change::parse(raw) {
            Some(c) => Some(c),
            None => {
                return Err(wire_refusal(
                    item_no,
                    RecordWireProblem::MalformedHow {
                        value: raw.to_vec(),
                    },
                ))
            }
        },
        None => None,
    };
    let fields = if removal {
        Record::default()
    } else {
        let mut text = Vec::new();
        for line in &open.fields {
            text.extend_from_slice(line);
            text.push(b'\n');
        }
        let rec = match parse(&text) {
            Ok(r) => r,
            Err(e) => {
                let line = if e.line > 0 { e.line } else { 1 };
                return Err(wire_refusal(
                    item_no,
                    RecordWireProblem::MalformedField { line },
                ));
            }
        };
        if let Some(f) = rec.field(REF) {
            if f.shape == Shape::Block {
                let line = open
                    .fields
                    .iter()
                    .position(|l| l.starts_with(b"ref ::"))
                    .map(|i| i + 1)
                    .unwrap_or(1);
                return Err(wire_refusal(
                    item_no,
                    RecordWireProblem::MalformedField { line },
                ));
            }
        }
        if let Some(field) = supplied_mechanical(&rec) {
            return Err(Box::new(Refusal::new(
                Function::RecordWrite,
                ERR_INVALID_ARGUMENT,
                RefusalKind::RecordMechanicalField { field },
            )));
        }
        rec
    };
    Ok(RecordItem {
        kind,
        container,
        address,
        condition,
        how,
        why: open.why,
        part: open.part,
        unit: open.unit,
        scope: open.scope,
        reason,
        fields,
    })
}

/// Finalize one parsed item, refusing an address an earlier item already named whole before the
/// item is pushed: one request names a record once, whether it writes or removes it.
fn push_item(
    items: &mut Vec<RecordItem>,
    open: OpenItem,
    item_no: usize,
) -> Result<(), Box<Refusal>> {
    if let Some(address) = open.address.as_deref().filter(|a| !a.is_empty()) {
        if let Some(first) = items.iter().position(|it| it.address.as_slice() == address) {
            return Err(wire_refusal(
                item_no,
                RecordWireProblem::RepeatedAddress {
                    address: address.to_vec(),
                    first_item: first + 1,
                },
            ));
        }
    }
    items.push(finalize(open, item_no)?);
    Ok(())
}

/// Parse a whole record-write request into its items in request order.
///
/// # Errors
///
/// Returns a `record.write` refusal naming the item and the first malformed line: an empty
/// request, an unknown item word, a missing piece, a malformed field line, a stray or duplicate
/// header, a header outside its item kind, a malformed condition or `how`, a removal without its
/// reason, or an address an earlier item already named.
pub fn parse_request(wire: &[u8]) -> Result<RecordRequest, Box<Refusal>> {
    let mut items: Vec<RecordItem> = Vec::new();
    let mut open: Option<OpenItem> = None;
    for raw in wire.split(|&c| c == b'\n') {
        let line = raw.strip_suffix(b"\r").unwrap_or(raw);
        if line.is_empty() {
            continue;
        }
        if let Some(kind_word) = line.strip_prefix(b"item=") {
            if let Some(prev) = open.take() {
                let item_no = items.len() + 1;
                push_item(&mut items, prev, item_no)?;
            }
            let item_no = items.len() + 1;
            let kind = match kind_word {
                k if k == ITEM_RECORD => ItemKind::Record,
                k if k == ITEM_REMOVE => ItemKind::Remove,
                other => {
                    return Err(wire_refusal(
                        item_no,
                        RecordWireProblem::UnknownItem {
                            word: other.to_vec(),
                        },
                    ))
                }
            };
            open = Some(OpenItem {
                kind: Some(kind),
                ..OpenItem::default()
            });
            continue;
        }
        if let Some((h, v)) = split_header(line) {
            let item_no = items.len() + 1;
            let Some(cur) = open.as_mut() else {
                return Err(wire_refusal(
                    item_no,
                    RecordWireProblem::StrayHeader { raw: raw_header(h) },
                ));
            };
            let removal = cur.kind == Some(ItemKind::Remove);
            let allowed = matches!(h, b"container" | b"address" | b"if-version")
                || (removal && h == b"reason")
                || (!removal && matches!(h, b"how" | b"why" | b"part" | b"unit" | b"scope"));
            if !allowed {
                return Err(wire_refusal(
                    item_no,
                    RecordWireProblem::UnexpectedHeader {
                        raw: raw_header(h),
                        removal,
                    },
                ));
            }
            let value = unescape(v);
            let Some(slot) = cur.header_slot(h) else {
                return Err(wire_refusal(
                    item_no,
                    RecordWireProblem::UnexpectedHeader {
                        raw: raw_header(h),
                        removal,
                    },
                ));
            };
            if slot.is_some() {
                return Err(wire_refusal(
                    item_no,
                    RecordWireProblem::DuplicateHeader { raw: raw_header(h) },
                ));
            }
            *slot = Some(value);
            continue;
        }
        let item_no = items.len() + 1;
        let Some(cur) = open.as_mut() else {
            return Err(wire_refusal(
                item_no,
                RecordWireProblem::StrayLine { raw: line.to_vec() },
            ));
        };
        if cur.kind == Some(ItemKind::Remove) {
            return Err(wire_refusal(
                item_no,
                RecordWireProblem::UnexpectedLine {
                    raw: line.to_vec(),
                    removal: true,
                },
            ));
        }
        cur.fields.push(line.to_vec());
    }
    if let Some(prev) = open.take() {
        let item_no = items.len() + 1;
        push_item(&mut items, prev, item_no)?;
    }
    if items.is_empty() {
        return Err(wire_refusal(0, RecordWireProblem::EmptyRequest));
    }
    Ok(RecordRequest { items })
}

/// Whether a parsed field is one the shared logic fills rather than the caller (`_born`,
/// `_changed`, `_change`, `_version`).
pub fn supplied_mechanical(rec: &Record) -> Option<Vec<u8>> {
    rec.fields
        .iter()
        .find(|f| is_mechanical(&f.name))
        .map(|f| f.name.clone())
}
