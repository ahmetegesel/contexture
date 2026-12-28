//! The trace record, the removal record, and their keys: one reserved `_trace` area at the top of
//! every module namespace holds a trace for each change in place (key `_trace/<record-name>/<N>`
//! for the version replaced) and, for a module that removes, the fixed removal record
//! `_trace/<record-name>/removed` carrying `removed`, `why`, and `at`. The trace's fingerprint is
//! the sha256 hex of the exact stored bytes that stood before, and its `whole` block holds those
//! bytes indented two more spaces so they recover exactly. Pure: no file, clock, environment, or
//! process.

use crate::record_write::mechanical::Change;
use crate::store_text::{parse, Field, Record};

/// Storage's reserved trace area at the top of every module namespace.
pub const TRACE_AREA: &[u8] = b"_trace";
/// The fixed removal record's last key segment.
pub const REMOVED: &[u8] = b"removed";
/// The removal record's `removed` line value.
pub const REMOVED_TRUE: &[u8] = b"true";

/// One change trace's inputs: the traced record's module and record name, the version it replaced,
/// the clock reading at the change, how it changed, the optional unsaid fields, and the exact old
/// stored bytes.
#[derive(Clone, Debug)]
pub struct TraceSpec<'a> {
    pub module: &'a [u8],
    pub record_name: &'a [u8],
    pub version: u64,
    pub at: &'a [u8],
    pub change: Change,
    pub why: Option<&'a [u8]>,
    pub part: Option<&'a [u8]>,
    pub caller: Option<&'a [u8]>,
    pub unit: Option<&'a [u8]>,
    pub scope: Option<&'a [u8]>,
    pub old_bytes: &'a [u8],
}

/// The sha256 hex of the exact stored bytes that stood before.
pub fn fingerprint(old_bytes: &[u8]) -> Vec<u8> {
    crate::sha256::hex(old_bytes)
}

/// The trace key for a change in place of `record_name` replacing `version`:
/// `_trace/<record-name>/<version>`.
pub fn trace_key(record_name: &[u8], version: u64) -> Vec<u8> {
    let mut out = TRACE_AREA.to_vec();
    out.push(b'/');
    out.extend_from_slice(record_name);
    out.push(b'/');
    out.extend_from_slice(version.to_string().as_bytes());
    out
}

/// The fixed removal record's key `_trace/<record-name>/removed`.
pub fn removal_key(record_name: &[u8]) -> Vec<u8> {
    let mut out = TRACE_AREA.to_vec();
    out.push(b'/');
    out.extend_from_slice(record_name);
    out.push(b'/');
    out.extend_from_slice(REMOVED);
    out
}

fn put_line(out: &mut Record, name: &[u8], value: &[u8]) {
    out.fields.push(Field::line(name, vec![value.to_vec()]));
}

fn put_opt(out: &mut Record, name: &[u8], value: Option<&[u8]>) {
    if let Some(v) = value {
        if !v.is_empty() {
            put_line(out, name, v);
        }
    }
}

fn whole_body(old_bytes: &[u8]) -> Vec<u8> {
    old_bytes.strip_suffix(b"\n").unwrap_or(old_bytes).to_vec()
}

/// The change trace's exact stored bytes: the fields in their fixed order `record`, `version`,
/// `at`, `change`, `why`, `part`, `caller`, `unit`, `scope`, `fingerprint`, `whole`; an unsaid
/// optional field is omitted and `whole` indents every old line two more spaces.
pub fn build_trace(spec: &TraceSpec<'_>) -> Vec<u8> {
    let mut rec = Record::default();
    let mut record = spec.module.to_vec();
    record.push(b'#');
    record.extend_from_slice(spec.record_name);
    put_line(&mut rec, b"record", &record);
    put_line(&mut rec, b"version", spec.version.to_string().as_bytes());
    put_line(&mut rec, b"at", spec.at);
    put_line(&mut rec, b"change", spec.change.as_bytes());
    put_opt(&mut rec, b"why", spec.why);
    put_opt(&mut rec, b"part", spec.part);
    put_opt(&mut rec, b"caller", spec.caller);
    put_opt(&mut rec, b"unit", spec.unit);
    put_opt(&mut rec, b"scope", spec.scope);
    put_line(&mut rec, b"fingerprint", &fingerprint(spec.old_bytes));
    rec.fields
        .push(Field::block(b"whole", whole_body(spec.old_bytes)));
    rec.emit(&[])
}

/// The removal trace's exact stored bytes: the same trace shape with `change` `not_said`, the
/// removal's reason in `why`, the optional caller line, and no part; the whole record as it stood
/// and its fingerprint hold.
#[expect(
    clippy::too_many_arguments,
    reason = "the removal trace builder names each trace field once, as the pinned example reads; a wrapper struct would carry no behavior"
)]
pub fn build_removal_trace(
    module: &[u8],
    record_name: &[u8],
    version: u64,
    at: &[u8],
    reason: &[u8],
    old_bytes: &[u8],
    caller: Option<&[u8]>,
    unit: Option<&[u8]>,
    scope: Option<&[u8]>,
) -> Vec<u8> {
    let spec = TraceSpec {
        module,
        record_name,
        version,
        at,
        change: Change::NotSaid,
        why: Some(reason),
        part: None,
        caller,
        unit,
        scope,
        old_bytes,
    };
    build_trace(&spec)
}

/// The fixed removal record's exact stored bytes: `removed: "true"`, `why`, and `at`.
pub fn build_removal_record(why: &[u8], at: &[u8]) -> Vec<u8> {
    let mut rec = Record::default();
    put_line(&mut rec, b"removed", REMOVED_TRUE);
    put_line(&mut rec, b"why", why);
    put_line(&mut rec, b"at", at);
    rec.emit(&[])
}

/// The fixed removal record read back: `removed` true, the reason, and the time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemovalRecord {
    pub why: Vec<u8>,
    pub at: Vec<u8>,
}

/// Parse the fixed removal record's bytes; `None` when they are malformed or do not carry
/// `removed: "true"` with `why` and `at`.
pub fn parse_removal_record(bytes: &[u8]) -> Option<RemovalRecord> {
    let rec = parse(bytes).ok()?;
    if rec.value(b"removed") != REMOVED_TRUE {
        return None;
    }
    let why = rec.value(b"why");
    let at = rec.value(b"at");
    if why.is_empty() || at.is_empty() {
        return None;
    }
    Some(RemovalRecord { why, at })
}
