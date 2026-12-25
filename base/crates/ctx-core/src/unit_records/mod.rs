//! The shared foundation of the record-based unit commands: declaration reads, the shared record
//! write helper wrapping the pure record write plan, the command refusal constructor and the
//! record answer helper, address splitting, and the pinned stored-form encodings of a scope's
//! plan, the unit's rhythm stamp, and a lane's brief and report. Pure: no file, clock, environment,
//! or process.

use crate::contract::{
    Answer, Bytes, Code, Data, Decision, Function, HookTell, Key, Lacked, Plan, Refusal,
    RefusalKind, ERR_CAPABILITY_UNSUPPORTED,
};
use crate::record_write::plan::{plan_record_with, Outcome, RecordPlan, RecordWrite};
use crate::store_text::{Decl, Field, Record, Shape, StoreTextError};

pub use crate::record_write::mechanical::fill_migrated;

pub mod declarations;
pub mod finding;
pub mod lane;
pub mod note;
pub mod plan;
pub mod reads;
pub mod rhythm;
pub mod scope;
pub mod stamp;
pub mod unit;
pub mod update;
pub mod wait;

/// The reserved declaration area at the top of a module namespace.
pub const DECL_AREA: &[u8] = b"_decl";
/// The reserved trace area at the top of a module namespace.
pub const TRACE_AREA: &[u8] = b"_trace";

/// One error of a pinned stored-form encoding; the family demand maps it to its own refusal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FormatError {
    /// A plan body line that is neither `[ ] text` nor `[x] text`, or an empty text.
    PlanLine { line: usize },
    /// The rhythm stamp body is not exactly the three name, step, and gate fields.
    Stamp,
    /// A brief body line that is not `key: value`.
    BriefLine { line: usize },
    /// A report body line that is malformed or repeats a section name.
    Report { line: usize },
}

/// One scope plan line: its text and whether it is ticked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanLine {
    pub text: Vec<u8>,
    pub ticked: bool,
}

/// Parse a stored scope `plan` block body: one line per plan line, `[ ] text` unticked or
/// `[x] text` ticked, in position order.
///
/// # Errors
///
/// Returns [`FormatError::PlanLine`] naming the first malformed line.
pub fn parse_plan(body: &[u8]) -> Result<Vec<PlanLine>, FormatError> {
    let mut out = Vec::new();
    if body.is_empty() {
        return Ok(out);
    }
    for (i, raw) in body.split(|&c| c == b'\n').enumerate() {
        let line = raw.strip_suffix(b"\r").unwrap_or(raw);
        let (text, ticked) = if let Some(t) = line.strip_prefix(b"[ ] ") {
            (t, false)
        } else if let Some(t) = line.strip_prefix(b"[x] ") {
            (t, true)
        } else {
            return Err(FormatError::PlanLine { line: i + 1 });
        };
        if text.is_empty() {
            return Err(FormatError::PlanLine { line: i + 1 });
        }
        out.push(PlanLine {
            text: text.to_vec(),
            ticked,
        });
    }
    Ok(out)
}

/// Emit the stored scope `plan` block body: `[ ] text` or `[x] text` lines joined by newlines,
/// with no trailing newline; an empty plan is an empty body.
pub fn emit_plan(lines: &[PlanLine]) -> Vec<u8> {
    let mut out = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        if i > 0 {
            out.push(b'\n');
        }
        out.extend_from_slice(if l.ticked { b"[x] " } else { b"[ ] " });
        out.extend_from_slice(&l.text);
    }
    out
}

/// One unit rhythm stamp: the rhythm's name, the step's one-based number, and its gate.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RhythmStamp {
    pub name: Vec<u8>,
    pub step: u64,
    pub gate: Vec<u8>,
}

/// Parse a stored unit `rhythm_stamp` block body: exactly the three record lines `name`, `step`,
/// and `gate` in that order, the step a positive decimal integer.
///
/// # Errors
///
/// Returns [`FormatError::Stamp`] for any other body.
pub fn parse_stamp(body: &[u8]) -> Result<RhythmStamp, FormatError> {
    let rec = crate::store_text::parse(body).map_err(|_| FormatError::Stamp)?;
    if rec.fields.len() != 3 {
        return Err(FormatError::Stamp);
    }
    let one = |name: &[u8]| -> Option<Vec<u8>> {
        let f = rec.field(name)?;
        if f.shape != Shape::Line || f.values.len() != 1 {
            return None;
        }
        Some(f.values[0].clone())
    };
    let names: Vec<&[u8]> = rec.fields.iter().map(|f| f.name.as_slice()).collect();
    if names != [b"name".as_slice(), b"step", b"gate"] {
        return Err(FormatError::Stamp);
    }
    let name = one(b"name").ok_or(FormatError::Stamp)?;
    let step_raw = one(b"step").ok_or(FormatError::Stamp)?;
    let gate = one(b"gate").ok_or(FormatError::Stamp)?;
    if name.is_empty() || gate.is_empty() {
        return Err(FormatError::Stamp);
    }
    let step_text = std::str::from_utf8(&step_raw).map_err(|_| FormatError::Stamp)?;
    if step_text.is_empty() || !step_text.bytes().all(|c| c.is_ascii_digit()) {
        return Err(FormatError::Stamp);
    }
    let step = step_text.parse::<u64>().map_err(|_| FormatError::Stamp)?;
    if step == 0 {
        return Err(FormatError::Stamp);
    }
    Ok(RhythmStamp { name, step, gate })
}

/// Emit the stored unit `rhythm_stamp` block body: the three quoted record lines `name`, `step`,
/// and `gate` in that order.
pub fn emit_stamp(stamp: &RhythmStamp) -> Vec<u8> {
    let rec = Record {
        fields: vec![
            Field::line(b"name", vec![stamp.name.clone()]),
            Field::line(b"step", vec![stamp.step.to_string().into_bytes()]),
            Field::line(b"gate", vec![stamp.gate.clone()]),
        ],
    };
    let mut out = rec.emit(&[]);
    if out.last() == Some(&b'\n') {
        out.pop();
    }
    out
}

/// One line of a lane brief's block body: a key and its one-line value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BriefLine {
    pub key: Vec<u8>,
    pub value: Vec<u8>,
}

/// Emit a stored lane `brief` block body: one `key: value` line per part, joined by newlines, no
/// trailing newline. Values are one line each and keep any colon they hold.
pub fn emit_brief(lines: &[BriefLine]) -> Vec<u8> {
    let mut out = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        if i > 0 {
            out.push(b'\n');
        }
        out.extend_from_slice(&l.key);
        out.extend_from_slice(b": ");
        out.extend_from_slice(&l.value);
    }
    out
}

/// Parse a stored lane `brief` block body: one `key: value` line per part, the key ASCII
/// lowercase, digit, underscore, or dash, split at the first colon.
///
/// # Errors
///
/// Returns [`FormatError::BriefLine`] naming the first malformed line.
pub fn parse_brief(body: &[u8]) -> Result<Vec<BriefLine>, FormatError> {
    let mut out = Vec::new();
    if body.is_empty() {
        return Ok(out);
    }
    for (i, raw) in body.split(|&c| c == b'\n').enumerate() {
        let line = raw.strip_suffix(b"\r").unwrap_or(raw);
        let pos = line
            .iter()
            .position(|&c| c == b':')
            .ok_or(FormatError::BriefLine { line: i + 1 })?;
        let key = &line[..pos];
        let key_ok = key.first().is_some_and(u8::is_ascii_lowercase)
            && key
                .iter()
                .all(|&c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_' || c == b'-');
        if !key_ok {
            return Err(FormatError::BriefLine { line: i + 1 });
        }
        let rest = &line[pos..];
        if !rest.starts_with(b": ") {
            return Err(FormatError::BriefLine { line: i + 1 });
        }
        out.push(BriefLine {
            key: key.to_vec(),
            value: rest[2..].to_vec(),
        });
    }
    Ok(out)
}

/// One labelled section of a lane report.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReportSection {
    pub name: Vec<u8>,
    pub text: Vec<u8>,
}

/// Emit a stored lane `report` block body: each section as a `NAME ::` head at column 0 followed
/// by its text lines indented two spaces, sections joined by newlines, no trailing newline.
pub fn emit_report(sections: &[ReportSection]) -> Vec<u8> {
    let mut out: Vec<Vec<u8>> = Vec::new();
    for s in sections {
        let mut head = s.name.clone();
        head.extend_from_slice(b" ::");
        out.push(head);
        if !s.text.is_empty() {
            for line in s.text.split(|&c| c == b'\n') {
                let mut body = b"  ".to_vec();
                body.extend_from_slice(line);
                out.push(body);
            }
        }
    }
    out.join(&b'\n')
}

/// Parse a stored lane `report` block body in the section grammar: `NAME ::` at column 0, its
/// text lines indented two spaces.
///
/// # Errors
///
/// Returns [`FormatError::Report`] naming the first malformed or duplicate section line.
pub fn parse_report(body: &[u8]) -> Result<Vec<ReportSection>, FormatError> {
    let mut out: Vec<ReportSection> = Vec::new();
    if body.is_empty() {
        return Ok(out);
    }
    let mut lines: Vec<Vec<u8>> = Vec::new();
    for (i, raw) in body.split(|&c| c == b'\n').enumerate() {
        let line = raw.strip_suffix(b"\r").unwrap_or(raw);
        if let Some(rest) = line.strip_prefix(b"  ") {
            if out.is_empty() && lines.is_empty() {
                return Err(FormatError::Report { line: i + 1 });
            }
            lines.push(rest.to_vec());
            continue;
        }
        if line.first() == Some(&b' ') || line.first() == Some(&b'\t') {
            return Err(FormatError::Report { line: i + 1 });
        }
        let Some(name) = crate::lanes::section_head(line) else {
            return Err(FormatError::Report { line: i + 1 });
        };
        let tail = &line[name.len()..];
        let tail = tail.strip_prefix(b" ::").unwrap_or(&[]);
        if !tail.trim_ascii().is_empty() {
            return Err(FormatError::Report { line: i + 1 });
        }
        if out.iter().any(|s| s.name == name) {
            return Err(FormatError::Report { line: i + 1 });
        }
        if let Some(prev) = out.last_mut() {
            if lines.is_empty() {
                prev.text = Vec::new();
            } else {
                prev.text = lines.join(&b'\n');
            }
        }
        lines.clear();
        out.push(ReportSection {
            name: name.to_vec(),
            text: Vec::new(),
        });
    }
    if let Some(prev) = out.last_mut() {
        if lines.is_empty() {
            prev.text = Vec::new();
        } else {
            prev.text = lines.join(&b'\n');
        }
    }
    Ok(out)
}

/// A full address split at its first `#`: the owner and the path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Address {
    pub owner: Vec<u8>,
    pub path: Vec<u8>,
}

/// Parse a full address `<owner>#<path>` of the reference shape; `None` for any malformed value.
pub fn parse_address(addr: &[u8]) -> Option<Address> {
    if !crate::contract::ref_shape_ok(addr) {
        return None;
    }
    let pos = addr.iter().position(|&c| c == b'#')?;
    Some(Address {
        owner: addr[..pos].to_vec(),
        path: addr[pos + 1..].to_vec(),
    })
}

/// A record name built from its path segments joined by `/`.
pub fn record_name(segments: &[&[u8]]) -> Vec<u8> {
    let mut out = Vec::new();
    for (i, s) in segments.iter().enumerate() {
        if i > 0 {
            out.push(b'/');
        }
        out.extend_from_slice(s);
    }
    out
}

/// A declaration record's key from its container path segments: `_decl/<segments...>`.
pub fn decl_key(segments: &[&[u8]]) -> Vec<u8> {
    let mut out = DECL_AREA.to_vec();
    for s in segments {
        out.push(b'/');
        out.extend_from_slice(s);
    }
    out
}

/// Why a declaration read did not yield its typed declaration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeclGap {
    /// The declaration was not asked yet: the decision lacks its group.
    Lacked(Decision),
    /// The namespace holds no declaration at that key.
    Absent,
    /// The stored declaration bytes do not parse or do not match their key.
    Malformed(StoreTextError),
}

/// Read one module declaration from the data the decision was handed: ask its one key as a group,
/// then parse it at its module namespace and key and return the typed declaration its rules check.
///
/// # Errors
///
/// Returns [`DeclGap::Lacked`] before the group is answered, [`DeclGap::Absent`] when the key is
/// absent, and [`DeclGap::Malformed`] for bad bytes.
pub fn read_decl(data: &Data, module: &[u8], key: &[u8]) -> Result<Decl, DeclGap> {
    let k = Key::new(key.to_vec());
    let Some(fetched) = data.value(&k) else {
        return Err(DeclGap::Lacked(Decision::Lacked(Lacked::Group {
            keys: vec![k],
        })));
    };
    let raw = match fetched {
        crate::contract::Fetched::Absent => return Err(DeclGap::Absent),
        crate::contract::Fetched::Value(v) => v,
    };
    match crate::record_write::declaration::DeclarationRecord::parse_at(module, key, raw) {
        Ok(rec) => rec.decl().map_err(DeclGap::Malformed),
        Err(e) => Err(DeclGap::Malformed(e)),
    }
}

/// Run one record write through the pure plan under `function`, so every refusal names the
/// command's function and the plan's conditional actions land in one batch: `Ok` is the plan to
/// land, `Err` is the refusal or the lack the decision returns.
///
/// # Errors
///
/// Returns `Decision::Refused` or `Decision::Lacked` as the plan stopped.
pub fn write_record(
    data: &Data,
    function: Function,
    w: &RecordWrite<'_>,
) -> Result<RecordPlan, Decision> {
    match plan_record_with(function, data, w) {
        Outcome::Planned(p) => Ok(p),
        Outcome::Refused(r) => Err(Decision::Refused(r)),
        Outcome::Lacked(l) => Err(Decision::Lacked(l)),
    }
}

/// The planned decision that lands one record write's actions with its hook tells.
pub fn planned_decision(plan: RecordPlan, hooks: Vec<HookTell>) -> Decision {
    Decision::Planned(Plan {
        writes: plan.actions,
        upkeep: None,
        hooks,
    })
}

/// The answer helper of a record command: the function and the exact printed output and stderr
/// bytes the engine writes.
pub fn record_answer(function: Function, out: Bytes, err: Bytes) -> Answer {
    Answer::RecordVerb { function, out, err }
}

/// The refusal constructor of the record commands: the act label, the why sentence, and the next
/// command hint render through the one renderer's refused form as
/// `refused: <act>: <why>; <next>` with the stable code in the refusal and not printed.
pub fn command_refusal(
    function: Function,
    code: Code,
    act: &[u8],
    why: &[u8],
    next: &[u8],
) -> Refusal {
    Refusal::new(
        function,
        code,
        RefusalKind::RecordCommand {
            act: act.to_vec(),
            why: why.to_vec(),
            next: next.to_vec(),
        },
    )
}

/// The stub refusal of a step-five command whose family module is not filled yet.
pub fn not_built(function: Function) -> Decision {
    Decision::refused(command_refusal(
        function,
        ERR_CAPABILITY_UNSUPPORTED,
        function.name(),
        crate::wire::unit_decl::NOT_BUILT_WHY,
        crate::wire::unit_decl::NOT_BUILT_NEXT,
    ))
}

// The migrated record's mechanical fields are in the mechanical module and re-exported above;
// the migrated plan in `record_write::plan::plan_migrated` lands with them and no trace.
