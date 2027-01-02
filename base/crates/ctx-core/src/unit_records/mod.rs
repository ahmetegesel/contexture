//! The shared foundation of the record-based unit commands: declaration reads, the shared record
//! write helper wrapping the pure record write plan, the command refusal constructor and the
//! record answer helper, address splitting, and the pinned stored-form encodings of a scope's
//! plan, the unit's rhythm stamp, and a lane's brief and report. Pure: no file, clock, environment,
//! or process.

use crate::contract::{
    Answer, Bytes, Code, Data, Decision, Function, HookPoint, HookTell, Key, Lacked, Plan, Refusal,
    RefusalKind, ERR_CAPABILITY_UNSUPPORTED,
};
use crate::job::Caller;
use crate::record_write::plan::{plan_record_with, Outcome, RecordPlan, RecordWrite};
use crate::store_text::{Decl, Field, Record, Shape, StoreTextError};

pub mod convert;
pub mod declarations;
pub mod finding;
pub mod lane;
pub mod load;
pub mod note;
pub mod plan;
pub mod reads;
pub mod rhythm;
pub mod scope;
pub mod stamp;
pub mod unit;
pub mod update;
pub mod wait;

pub use crate::record_write::mechanical::fill_migrated;
pub use finding::stored_finding_name;

/// The reserved declaration area at the top of a module namespace.
pub const DECL_AREA: &[u8] = b"_decl";
/// The reserved trace area at the top of a module namespace.
pub const TRACE_AREA: &[u8] = b"_trace";
/// The internal record-job flag the engine's quiet aliases carry to record a fact the new act
/// requires and the old verb never took as `not_said` (never a user flag: no verb declares it).
pub const ALIAS_NOT_SAID_FLAG: &[u8] = b"alias-not-said";
/// The stored value an alias records where the new act requires a fact the old verb never took.
/// Answers render it as the words `not said`.
pub const NOT_SAID: &[u8] = b"not_said";
/// The internal record-job flag the `ctx lane create` alias carries when no `--part-of` was given:
/// two scopes in hand side by side fill the unit instead of refusing, as the old verb had no such
/// rule (never a user flag: no verb declares it).
pub const ALIAS_FILL_UNIT_FLAG: &[u8] = b"alias-fill-unit";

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

/// The report sections a lane brief names: its `report: NAME :: what it carries` lines whose
/// value opens with a valid section head, in first order, a repeated name counted once; the
/// fixed report block line carries no valid section head and is skipped.
pub fn brief_report_sections(lines: &[BriefLine]) -> Vec<Vec<u8>> {
    let mut out: Vec<Vec<u8>> = Vec::new();
    for l in lines.iter().filter(|l| l.key == b"report") {
        let Some(name) = crate::lanes::section_head(&l.value) else {
            continue;
        };
        if !out.iter().any(|n| n == name) {
            out.push(name.to_vec());
        }
    }
    out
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
        let after = tail.strip_prefix(b" ::").unwrap_or(&[]);
        let inline: Vec<u8> = if after.is_empty() {
            Vec::new()
        } else if let Some(rest) = after.strip_prefix(b" ") {
            rest.trim_ascii().to_vec()
        } else {
            return Err(FormatError::Report { line: i + 1 });
        };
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
        if !inline.is_empty() {
            lines.push(inline);
        }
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
    /// The group holding the declaration failed to read.
    Failed(ReadFailed),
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
    let raw = match data.value_state(&k) {
        ValueRead::Unanswered => {
            return Err(DeclGap::Lacked(Decision::Lacked(Lacked::Group {
                keys: vec![k],
            })))
        }
        ValueRead::Absent => return Err(DeclGap::Absent),
        ValueRead::Value(v) => v,
        ValueRead::Failed(f) => return Err(DeclGap::Failed(f.clone())),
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

/// The `scope-in-hand` tell for one scope of one unit.
pub fn hook_scope_in_hand(unit: &[u8], scope: &[u8]) -> HookTell {
    HookTell {
        point: HookPoint::ScopeInHand,
        pairs: vec![(b"CTX_UNIT", unit.to_vec()), (b"CTX_SCOPE", scope.to_vec())],
    }
}

/// The `scope-concluded` tell for one scope of one unit.
pub fn hook_scope_concluded(unit: &[u8], scope: &[u8]) -> HookTell {
    HookTell {
        point: HookPoint::ScopeConcluded,
        pairs: vec![(b"CTX_UNIT", unit.to_vec()), (b"CTX_SCOPE", scope.to_vec())],
    }
}

/// The `scope-dropped` tell for one scope of one unit.
pub fn hook_scope_dropped(unit: &[u8], scope: &[u8]) -> HookTell {
    HookTell {
        point: HookPoint::ScopeDropped,
        pairs: vec![(b"CTX_UNIT", unit.to_vec()), (b"CTX_SCOPE", scope.to_vec())],
    }
}

/// The `scope-reopened` tell for one scope of one unit.
pub fn hook_scope_reopened(unit: &[u8], scope: &[u8]) -> HookTell {
    HookTell {
        point: HookPoint::ScopeReopened,
        pairs: vec![(b"CTX_UNIT", unit.to_vec()), (b"CTX_SCOPE", scope.to_vec())],
    }
}

/// The `close` tell for one unit.
pub fn hook_unit_close(unit: &[u8]) -> HookTell {
    HookTell {
        point: HookPoint::Close,
        pairs: vec![(b"CTX_UNIT", unit.to_vec())],
    }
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

// ---------------------------------------------------------------- family-one shared helpers

use crate::contract::{
    AddressOutcome, Fetched, GroupAnswer, Key as GroupKey, Lacked as SharedLacked, ListAnswer,
    ReadCall, ReadFailed, Ref, ValueRead, ERR_ENTITY_NOT_FOUND, ERR_INVALID_ARGUMENT,
};
use crate::record_write::mechanical::Change;
use crate::record_write::plan::{GranularForm, Proposal, VersionCondition};
use crate::store_text::{Action, ERR_SCHEMA_VIOLATION, REFERENCE_FIELDS};
use crate::wire::unit_text::RefusalText;
pub use crate::wire::unit_text::{scope_missing, scope_part_of_missing, scope_status};

/// One command refusal built from a text-home refusal's act label, why sentence, and next hint.
pub fn refuse_text(function: Function, code: Code, t: RefusalText) -> Decision {
    Decision::refused(command_refusal(function, code, &t.act, &t.why, &t.next))
}

/// The value at one key, asking the loop for its group when unanswered: `None` is a key answered
/// absent.
///
/// # Errors
///
/// Returns the lack to answer first, or the read failure's refusal.
pub fn need_value(
    data: &Data,
    key: &[u8],
    function: Function,
) -> Result<Option<Vec<u8>>, Decision> {
    let k = Key::new(key.to_vec());
    match data.value_state(&k) {
        ValueRead::Unanswered => Err(Decision::Lacked(Lacked::Group { keys: vec![k] })),
        ValueRead::Absent => Ok(None),
        ValueRead::Value(v) => Ok(Some(v.to_vec())),
        ValueRead::Failed(f) => Err(Decision::refused(Refusal::unreadable(
            function,
            ReadCall::Get,
            f.clone(),
        ))),
    }
}

/// Whether a unit key's rest names one of the old document artifacts the record migration
/// leaves beside the records until its cleanup: the unit's state, backlog, knowledge, or
/// journal document, or a lane's recipe, journal, or report document under `lanes/`.
pub fn old_unit_document_rest(rest: &[u8]) -> bool {
    matches!(rest, b"state" | b"backlog" | b"knowledge" | b"journal")
        || (rest.starts_with(b"lanes/")
            && (rest.ends_with(b"/recipe")
                || rest.ends_with(b"/journal")
                || rest.ends_with(b"/report")))
}

/// Whether a key in the unit namespace is an old document the record migration leaves in a
/// drawer whose cleanup is owed. The old documents stand beside the new records at their own
/// keys; the unit reads skip them so the load, get, list, events, search, and check answer over
/// the drawer, while the sweep still counts them as leftovers.
pub fn old_document_key(key: &[u8]) -> bool {
    let Some(slash) = key.iter().position(|&c| c == b'/') else {
        return false;
    };
    let unit = &key[..slash];
    if unit.is_empty() || unit.first() == Some(&b'_') {
        return false;
    }
    old_unit_document_rest(&key[slash + 1..])
}

/// The keys a prefix listing answers, asking the loop when unanswered. Old unit documents a
/// cleanup still owes are filtered out of every unit read, so a drawer at record format 2 whose
/// cleanup did not run answers its reads over the records that stand.
///
/// # Errors
///
/// Returns the lack to answer first, or the read failure's refusal.
pub fn need_prefix(
    data: &Data,
    prefix: &[u8],
    function: Function,
    _act: &[u8],
) -> Result<Vec<Vec<u8>>, Decision> {
    let k = Key::new(prefix.to_vec());
    match data.prefix(&k) {
        None => Err(Decision::Lacked(Lacked::Prefix { prefix: k })),
        Some(ListAnswer::Keys(keys)) => Ok(keys
            .iter()
            .filter(|key| !old_document_key(key))
            .cloned()
            .collect()),
        Some(ListAnswer::Failed(f)) => Err(Decision::refused(Refusal::unreadable(
            function,
            ReadCall::List,
            f.clone(),
        ))),
    }
}

/// One key with its stored bytes.
pub type KeyedBytes = (Vec<u8>, Vec<u8>);
/// One key with its stored bytes and its parsed record.
pub type KeyedRecord = (Vec<u8>, Vec<u8>, Record);

/// The values of a listed set of keys, asked as one group: the present pairs in key order.
///
/// # Errors
///
/// Returns the lack to answer first, or the read failure's refusal.
pub fn fetch_listed(
    data: &Data,
    keys: &[Vec<u8>],
    function: Function,
    _act: &[u8],
) -> Result<Vec<KeyedBytes>, Decision> {
    if keys.is_empty() {
        return Ok(Vec::new());
    }
    let keyobjs: Vec<GroupKey> = keys.iter().map(|k| GroupKey::new(k.clone())).collect();
    match data.group(&keyobjs) {
        None => return Err(Decision::Lacked(SharedLacked::Group { keys: keyobjs })),
        Some(GroupAnswer::Failed(f)) => {
            return Err(Decision::refused(Refusal::unreadable(
                function,
                ReadCall::Get,
                f.clone(),
            )))
        }
        Some(GroupAnswer::Keys(_)) => {}
    }
    let mut out = Vec::new();
    for k in keys {
        let key = GroupKey::new(k.clone());
        match data.value(&key) {
            Some(Fetched::Value(v)) => out.push((k.clone(), v.to_vec())),
            Some(Fetched::Absent) => {}
            None => return Err(Decision::Lacked(SharedLacked::Group { keys: vec![key] })),
        }
    }
    Ok(out)
}

/// One record parsed from bytes, a malformed record refused with the act's text.
///
/// # Errors
///
/// Returns the refusal for malformed stored bytes.
pub fn parsed(bytes: &[u8], function: Function, act: &[u8]) -> Result<Record, Decision> {
    crate::store_text::parse(bytes).map_err(|_| {
        refuse_text(
            function,
            ERR_SCHEMA_VIOLATION,
            crate::wire::unit_text::record_malformed(act),
        )
    })
}

/// Read one module declaration record at its key, asking its group first.
///
/// # Errors
///
/// Returns the lack to answer first, or a refusal when the declaration is absent or malformed.
pub fn need_decl(
    data: &Data,
    module: &[u8],
    segments: &[&[u8]],
    function: Function,
    act: &[u8],
) -> Result<Decl, Decision> {
    let key = decl_key(segments);
    match read_decl(data, module, &key) {
        Ok(d) => Ok(d),
        Err(DeclGap::Lacked(d)) => Err(d),
        Err(DeclGap::Failed(f)) => Err(Decision::refused(Refusal::unreadable(
            function,
            ReadCall::Get,
            f,
        ))),
        Err(DeclGap::Absent) | Err(DeclGap::Malformed(_)) => Err(refuse_text(
            function,
            ERR_SCHEMA_VIOLATION,
            crate::wire::unit_text::declaration_unreadable(act),
        )),
    }
}

/// The stored version of a record's bytes, one when unreadable.
pub fn version_bytes(bytes: &[u8]) -> u64 {
    crate::store_text::parse(bytes)
        .map(|r| crate::record_write::mechanical::version_of(&r))
        .unwrap_or(1)
}

/// The built-in `ref` lines of a record, past any declared `ref` field's leading value.
pub fn builtin_refs(rec: &Record, decl: &Decl) -> Vec<Vec<u8>> {
    rec.field(b"ref")
        .map(|f| {
            f.values
                .iter()
                .skip(decl.declared_ref_count())
                .cloned()
                .collect()
        })
        .unwrap_or_default()
}

/// The unit's record as one write reads it.
#[derive(Clone, Debug)]
pub struct UnitRec {
    pub unit: Vec<u8>,
    pub bytes: Vec<u8>,
    pub rec: Record,
}

/// One scope record as one write reads it.
#[derive(Clone, Debug)]
pub struct ScopeRec {
    pub name: Vec<u8>,
    pub key: Vec<u8>,
    pub bytes: Vec<u8>,
    pub rec: Record,
}

/// Read the unit record at its one-segment key.
///
/// # Errors
///
/// Returns the lack to answer first, or a malformed-record refusal.
pub fn load_unit(
    data: &Data,
    unit: &[u8],
    function: Function,
    act: &[u8],
) -> Result<Option<UnitRec>, Decision> {
    let Some(bytes) = need_value(data, unit, function)? else {
        return Ok(None);
    };
    let rec = parsed(&bytes, function, act)?;
    Ok(Some(UnitRec {
        unit: unit.to_vec(),
        bytes,
        rec,
    }))
}

/// Read every scope record of a unit through its scope prefix.
///
/// # Errors
///
/// Returns the lack to answer first, or a read refusal.
pub fn load_scopes(
    data: &Data,
    unit: &[u8],
    function: Function,
    act: &[u8],
) -> Result<Vec<ScopeRec>, Decision> {
    let prefix = record_name(&[unit, b"scope", b""]);
    let keys = need_prefix(data, &prefix, function, act)?;
    let rows = fetch_listed(data, &keys, function, act)?;
    let mut out = Vec::new();
    for (key, bytes) in rows {
        let name = key
            .rsplit(|&c| c == b'/')
            .next()
            .unwrap_or(key.as_slice())
            .to_vec();
        let rec = parsed(&bytes, function, act)?;
        out.push(ScopeRec {
            name,
            key,
            bytes,
            rec,
        });
    }
    Ok(out)
}

/// Read every record under a prefix: the key, its bytes, and its parsed record.
///
/// # Errors
///
/// Returns the lack to answer first, or a read refusal.
pub fn load_prefix(
    data: &Data,
    prefix: &[u8],
    function: Function,
    act: &[u8],
) -> Result<Vec<KeyedRecord>, Decision> {
    let keys = need_prefix(data, prefix, function, act)?;
    let rows = fetch_listed(data, &keys, function, act)?;
    let mut out = Vec::new();
    for (k, b) in rows {
        let rec = parsed(&b, function, act)?;
        out.push((k, b, rec));
    }
    Ok(out)
}

/// A unit's full address `unit#<unit>`.
pub fn unit_address(unit: &[u8]) -> Vec<u8> {
    let mut out = b"unit#".to_vec();
    out.extend_from_slice(unit);
    out
}

/// A scope's full address `unit#<unit>/scope/<scope>`.
pub fn scope_address(unit: &[u8], scope: &[u8]) -> Vec<u8> {
    let mut out = b"unit#".to_vec();
    out.extend_from_slice(unit);
    out.extend_from_slice(b"/scope/");
    out.extend_from_slice(scope);
    out
}

/// A record's `status` value.
pub fn status_of(rec: &Record) -> Vec<u8> {
    rec.value(b"status")
}

/// The status as the answers print it.
pub fn status_display(status: &[u8]) -> Vec<u8> {
    crate::wire::unit_text::status_word(status)
}

/// The parent scope's name named in a scope or unit `part_of` value, when it names a scope of a
/// unit.
pub fn parent_scope_of(part_of: &[u8]) -> Option<Vec<u8>> {
    let path = part_of.strip_prefix(b"unit#")?;
    let at = path.windows(7).position(|w| w == b"/scope/")?;
    Some(path[at + 7..].to_vec())
}

/// The scope's name named in a `part_of` value when that scope belongs to this unit.
pub fn own_scope_name(part_of: &[u8], unit: &[u8]) -> Option<Vec<u8>> {
    let path = part_of.strip_prefix(b"unit#")?;
    let at = path.windows(7).position(|w| w == b"/scope/")?;
    if &path[..at] == unit {
        Some(path[at + 7..].to_vec())
    } else {
        None
    }
}

/// The scopes in hand of a unit, as fills read them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InHand {
    None,
    One(Vec<u8>),
    Several(Vec<Vec<u8>>),
}

fn is_ancestor(anc: &[u8], desc: &[u8], scopes: &[ScopeRec]) -> bool {
    let mut cur = desc.to_vec();
    for _ in 0..32 {
        let Some(rec) = scopes.iter().find(|s| s.name == cur) else {
            return false;
        };
        let part_of = rec.rec.value(b"part_of");
        let Some(parent) = parent_scope_of(&part_of) else {
            return false;
        };
        if parent == anc {
            return true;
        }
        if parent == cur {
            return false;
        }
        cur = parent;
    }
    false
}

/// The unit's scopes in hand: none, the one innermost scope of one chain, or the side by side
/// innermost scopes when more than one chain is in hand.
pub fn in_hand(scopes: &[ScopeRec]) -> InHand {
    let names: Vec<Vec<u8>> = scopes
        .iter()
        .filter(|s| status_of(&s.rec) == b"in_hand")
        .map(|s| s.name.clone())
        .collect();
    if names.is_empty() {
        return InHand::None;
    }
    let innermost: Vec<Vec<u8>> = names
        .iter()
        .filter(|n| !names.iter().any(|m| m != *n && is_ancestor(n, m, scopes)))
        .cloned()
        .collect();
    match innermost.len() {
        0 => InHand::None,
        1 => InHand::One(innermost[0].clone()),
        _ => InHand::Several(innermost),
    }
}

/// The nodes of the ring a scope closes, starting at it and ending before its repeat, or none
/// when its parent chain does not return to it.
pub fn scope_ring_nodes(scope: &[u8], scopes: &[ScopeRec]) -> Option<Vec<Vec<u8>>> {
    let mut nodes: Vec<Vec<u8>> = Vec::new();
    let mut cur = scope.to_vec();
    for _ in 0..scopes.len().saturating_add(1) {
        let rec = scopes.iter().find(|s| s.name == cur)?;
        nodes.push(cur.clone());
        let part_of = rec.rec.value(b"part_of");
        let parent = parent_scope_of(&part_of)?;
        if parent == scope {
            return Some(nodes);
        }
        if nodes.contains(&parent) || !scopes.iter().any(|s| s.name == parent) {
            return None;
        }
        cur = parent;
    }
    None
}

/// The ring a scope stands in as `a > b > a`, or none.
pub fn scope_ring_cycle(scope: &[u8], scopes: &[ScopeRec]) -> Option<Vec<u8>> {
    let nodes = scope_ring_nodes(scope, scopes)?;
    let mut parts = nodes.clone();
    parts.push(nodes[0].clone());
    Some(parts.join(&b" > "[..]))
}

/// The ring a scope would close by taking `parent` as its parent, as
/// `<scope> > <parent> > ... > <scope>`, or none when no ring would form.
pub fn scope_parent_ring(scope: &[u8], parent: &[u8], scopes: &[ScopeRec]) -> Option<Vec<u8>> {
    if parent == scope {
        return Some([scope.to_vec(), scope.to_vec()].join(&b" > "[..]));
    }
    let mut chain: Vec<Vec<u8>> = vec![scope.to_vec()];
    let mut cur = parent.to_vec();
    for _ in 0..scopes.len().saturating_add(1) {
        if !scopes.iter().any(|s| s.name == cur) {
            return None;
        }
        chain.push(cur.clone());
        let rec = scopes.iter().find(|s| s.name == cur)?;
        let part_of = rec.rec.value(b"part_of");
        let next = parent_scope_of(&part_of)?;
        if next == scope {
            chain.push(scope.to_vec());
            return Some(chain.join(&b" > "[..]));
        }
        if chain.iter().any(|n| n == &next) {
            return None;
        }
        cur = next;
    }
    None
}

/// The ordering key of a ring candidate: a record with a birth time before one without, the
/// birth time, then the name.
type RingKey = (bool, Vec<u8>, Vec<u8>);

/// The scope that anchors a stored ring: the one in the ring born earliest, its name breaking
/// ties, so the check and the load name one scope and one break command.
fn ring_anchor_key(rec: &Record, name: &[u8]) -> RingKey {
    let born = rec.value(b"_born");
    (born.is_empty(), born, name.to_vec())
}

/// The first stored ring among a unit's scopes: the anchor's name and its cycle text, or none.
pub fn stored_scope_ring(scopes: &[ScopeRec]) -> Option<(Vec<u8>, Vec<u8>)> {
    let mut best: Option<(RingKey, Vec<u8>, Vec<u8>)> = None;
    for s in scopes {
        let Some(cycle) = scope_ring_cycle(&s.name, scopes) else {
            continue;
        };
        let key = ring_anchor_key(&s.rec, &s.name);
        if best.as_ref().is_none_or(|(k, _, _)| key < *k) {
            best = Some((key, s.name.clone(), cycle));
        }
    }
    best.map(|(_, name, cycle)| (name, cycle))
}

/// The anchor scope of the ring this scope stands in: the ring's first node in born order.
pub fn ring_anchor_scope(scope: &[u8], scopes: &[ScopeRec]) -> Option<Vec<u8>> {
    let nodes = scope_ring_nodes(scope, scopes)?;
    let mut best: Option<(RingKey, Vec<u8>)> = None;
    for n in &nodes {
        let Some(rec) = scopes.iter().find(|s| &s.name == n) else {
            continue;
        };
        let key = ring_anchor_key(&rec.rec, n);
        if best.as_ref().is_none_or(|(k, _)| key < *k) {
            best = Some((key, n.clone()));
        }
    }
    best.map(|(_, n)| n)
}

/// The chain line of a scope: the unit or nothing, the ancestors, and the scope. A ring stops at
/// its first repeated scope so the chain ends there and never loops.
pub fn chain_display(unit: &[u8], scope: &[u8], scopes: &[ScopeRec]) -> Vec<u8> {
    let mut ancestors: Vec<Vec<u8>> = Vec::new();
    let mut visited: Vec<Vec<u8>> = vec![scope.to_vec()];
    let mut cur = scope.to_vec();
    let mut base: Vec<u8> = crate::wire::unit_text::chain_base_unit();
    for _ in 0..32 {
        let Some(rec) = scopes.iter().find(|s| s.name == cur) else {
            break;
        };
        let part_of = rec.rec.value(b"part_of");
        let Some(parent) = parent_scope_of(&part_of) else {
            base = if part_of == unit_address(unit) {
                crate::wire::unit_text::chain_base_unit()
            } else if part_of.is_empty() || part_of == b"none" {
                crate::wire::unit_text::chain_base_nothing()
            } else {
                part_of
            };
            break;
        };
        if scopes.iter().any(|s| s.name == parent) {
            if visited.contains(&parent) {
                ancestors.push(parent);
                break;
            }
            visited.push(parent.clone());
            ancestors.push(parent.clone());
            cur = parent;
        } else {
            base = part_of;
            break;
        }
    }
    ancestors.reverse();
    let mut out = base;
    for a in ancestors {
        out.extend_from_slice(b" > ");
        out.extend_from_slice(&a);
    }
    out.extend_from_slice(b" > ");
    out.extend_from_slice(scope);
    out
}

/// Ensure the namespace listing and every record's bytes are in the data for the referrer scan.
///
/// # Errors
///
/// Returns the listing or group lack to answer first, or the read failure's refusal.
pub fn referrers_ensure(data: &Data, function: Function, _act: &[u8]) -> Result<(), Decision> {
    let k = GroupKey::new(Vec::new());
    let keys = match data.prefix(&k) {
        None => return Err(Decision::Lacked(SharedLacked::Prefix { prefix: k })),
        Some(ListAnswer::Keys(keys)) => keys.clone(),
        Some(ListAnswer::Failed(f)) => {
            return Err(Decision::refused(Refusal::unreadable(
                function,
                ReadCall::List,
                f.clone(),
            )))
        }
    };
    let keys: Vec<Vec<u8>> = keys
        .into_iter()
        .filter(|key| !key.starts_with(b"_decl") && !key.starts_with(b"_trace"))
        .collect();
    if keys.is_empty() {
        return Ok(());
    }
    let keyobjs: Vec<GroupKey> = keys.iter().map(|k| GroupKey::new(k.clone())).collect();
    match data.group(&keyobjs) {
        None => Err(Decision::Lacked(SharedLacked::Group { keys: keyobjs })),
        Some(GroupAnswer::Failed(f)) => Err(Decision::refused(Refusal::unreadable(
            function,
            ReadCall::Get,
            f.clone(),
        ))),
        Some(GroupAnswer::Keys(_)) => Ok(()),
    }
}

/// Every record address that refers to `target`: its built-in `ref` lines or a reference-valued
/// field naming the address, in the namespace listing's order.
pub fn referrers(data: &Data, target: &[u8]) -> Vec<Vec<u8>> {
    let k = GroupKey::new(Vec::new());
    let Some(ListAnswer::Keys(keys)) = data.prefix(&k) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for key in keys {
        if key.starts_with(b"_decl") || key.starts_with(b"_trace") {
            continue;
        }
        let gk = GroupKey::new(key.clone());
        let Some(Fetched::Value(v)) = data.value(&gk) else {
            continue;
        };
        let Ok(rec) = crate::store_text::parse(v) else {
            continue;
        };
        let mut hit = false;
        if let Some(f) = rec.field(b"ref") {
            if f.values.iter().any(|x| refs_same(x, target)) {
                hit = true;
            }
        }
        for name in REFERENCE_FIELDS {
            if let Some(f) = rec.field(name.as_bytes()) {
                if f.values.iter().any(|x| refs_same(x, target)) {
                    hit = true;
                }
            }
        }
        if let Some(f) = rec.field(b"ref_units") {
            let short = target.strip_prefix(b"unit#").filter(|r| !r.contains(&b'/'));
            if f.values
                .iter()
                .any(|x| refs_same(x, target) || short.is_some_and(|s| x.as_slice() == s))
            {
                hit = true;
            }
        }
        if hit {
            let mut addr = b"unit#".to_vec();
            addr.extend_from_slice(key);
            out.push(addr);
        }
    }
    out
}

/// One record write's shared inputs for the family-one planners.
pub struct PlanBase<'a> {
    pub function: Function,
    pub module: &'a [u8],
    pub decl: &'a Decl,
    pub record_name: &'a [u8],
    pub old: Option<&'a [u8]>,
    pub unit: &'a [u8],
    pub scope: Option<&'a [u8]>,
    pub now: &'a [u8],
    pub today: &'a [u8],
    pub caller: &'a Caller,
}

fn base_condition(old: Option<&[u8]>) -> VersionCondition {
    match old {
        None => VersionCondition::Absent,
        Some(b) => VersionCondition::Version(version_bytes(b)),
    }
}

/// Plan one declared-field write through the shared record plan.
///
/// # Errors
///
/// Returns the refusal, or the lack of a reference's address answer.
pub fn plan_fields(
    data: &Data,
    b: &PlanBase<'_>,
    actions: &[Action],
    refs: Vec<Vec<u8>>,
    how: Option<Change>,
    why: Option<&[u8]>,
    part: Option<&[u8]>,
) -> Result<RecordPlan, Decision> {
    // Walk only the reference-valued declared fields whose new value is an address: a semantic
    // value such as `none` is not a reference to check.
    let ref_fields: Vec<Vec<u8>> = b
        .decl
        .reference_fields()
        .into_iter()
        .filter(|name| {
            actions.iter().all(|a| {
                if a.field() != name.as_slice() {
                    return true;
                }
                match a {
                    Action::Set(_, v) | Action::Add(_, v) | Action::Remove(_, v) => {
                        crate::contract::ref_shape_ok(v)
                    }
                    Action::Unset(_) | Action::Block(_, _) => true,
                }
            })
        })
        .collect();
    let caller = b.caller.line();
    let w = RecordWrite {
        module: b.module,
        record_name: b.record_name,
        decl: b.decl,
        ref_fields: &ref_fields,
        old: b.old,
        removal: None,
        proposal: Proposal::Fields { actions, refs },
        how,
        why,
        part,
        caller: caller.as_deref(),
        unit: Some(b.unit),
        scope: b.scope,
        now: b.now,
        today: b.today,
        condition: base_condition(b.old),
    };
    write_record(data, b.function, &w)
}

/// Plan one declared-field write without walking its declared reference fields: used for a wait
/// whose `child` names the unit being created or closed in the same batch, which the decision
/// itself checked.
///
/// # Errors
///
/// Returns the refusal, or the lack of a reference's address answer.
pub fn plan_fields_unwalked(
    data: &Data,
    b: &PlanBase<'_>,
    actions: &[Action],
    refs: Vec<Vec<u8>>,
) -> Result<RecordPlan, Decision> {
    let empty: Vec<Vec<u8>> = Vec::new();
    let caller = b.caller.line();
    let w = RecordWrite {
        module: b.module,
        record_name: b.record_name,
        decl: b.decl,
        ref_fields: &empty,
        old: b.old,
        removal: None,
        proposal: Proposal::Fields { actions, refs },
        how: None,
        why: None,
        part: None,
        caller: caller.as_deref(),
        unit: Some(b.unit),
        scope: b.scope,
        now: b.now,
        today: b.today,
        condition: base_condition(b.old),
    };
    write_record(data, b.function, &w)
}

/// Plan one granular-form write through the shared record plan.
///
/// # Errors
///
/// Returns the refusal, or the lack of a reference's address answer.
pub fn plan_granular(
    data: &Data,
    b: &PlanBase<'_>,
    form: GranularForm<'_>,
    how: Option<Change>,
    why: Option<&[u8]>,
) -> Result<RecordPlan, Decision> {
    let ref_fields = b.decl.reference_fields();
    let caller = b.caller.line();
    let w = RecordWrite {
        module: b.module,
        record_name: b.record_name,
        decl: b.decl,
        ref_fields: &ref_fields,
        old: b.old,
        removal: None,
        proposal: Proposal::Granular(form),
        how,
        why,
        part: None,
        caller: caller.as_deref(),
        unit: Some(b.unit),
        scope: b.scope,
        now: b.now,
        today: b.today,
        condition: base_condition(b.old),
    };
    write_record(data, b.function, &w)
}

/// Check one address reference in the core's own decision: its full shape and its existence. A
/// finding address canonicalizes its finding segment before the shape check, the walk, and the
/// returned value.
///
/// # Errors
///
/// Returns `Lacked::Address` for the address question the loop must answer first, or the pinned
/// refusal for a malformed or missing address.
pub fn check_address_ref(
    data: &Data,
    r: &[u8],
    function: Function,
    act: &[u8],
    flag: &[u8],
    missing_next: &[u8],
) -> Result<Vec<u8>, Decision> {
    let Some((head, unit, seg)) = finding_address_parts(r) else {
        let Ok(rf) = Ref::new(r) else {
            let t = crate::wire::unit_text::ref_bad_shape(act, r, flag);
            return Err(refuse_text(function, ERR_INVALID_ARGUMENT, t));
        };
        return match data.address(&rf) {
            None => Err(Decision::Lacked(SharedLacked::Address { address: rf })),
            Some(Ok(AddressOutcome::Seen)) => Ok(r.to_vec()),
            Some(Err(f)) => Err(Decision::refused(Refusal::unreadable(
                function,
                f.call,
                f.failed.clone(),
            ))),
            Some(Ok(_)) => {
                let t = crate::wire::unit_text::ref_missing(act, r, missing_next, flag);
                Err(refuse_text(function, ERR_ENTITY_NOT_FOUND, t))
            }
        };
    };
    let names = finding_name_candidates(unit, seg);
    let rule_stored = stored_finding_name(seg);
    if names.is_empty() {
        let t = crate::wire::unit_text::finding_bad_name(act, seg);
        return Err(refuse_text(function, ERR_INVALID_ARGUMENT, t));
    }
    let mut resolved: Option<Vec<u8>> = None;
    for name in &names {
        let key = record_name(&[unit, b"finding", name]);
        if need_value(data, &key, function)?.is_some() {
            let mut addr = head.to_vec();
            addr.extend_from_slice(&key);
            resolved = Some(addr);
            break;
        }
    }
    let canon = match resolved {
        Some(c) => c,
        None => {
            let Some(stored) = rule_stored else {
                let t = crate::wire::unit_text::finding_bad_name(act, seg);
                return Err(refuse_text(function, ERR_INVALID_ARGUMENT, t));
            };
            let mut addr = head.to_vec();
            addr.extend_from_slice(&record_name(&[unit, b"finding", &stored]));
            addr
        }
    };
    let Ok(rf) = Ref::new(&canon) else {
        let t = crate::wire::unit_text::ref_bad_shape(act, r, flag);
        return Err(refuse_text(function, ERR_INVALID_ARGUMENT, t));
    };
    match data.address(&rf) {
        None => Err(Decision::Lacked(SharedLacked::Address { address: rf })),
        Some(Ok(AddressOutcome::Seen)) => Ok(canon),
        Some(Err(f)) => Err(Decision::refused(Refusal::unreadable(
            function,
            f.call,
            f.failed.clone(),
        ))),
        Some(Ok(_)) => {
            let t = crate::wire::unit_text::ref_missing(act, &canon, missing_next, flag);
            Err(refuse_text(function, ERR_ENTITY_NOT_FOUND, t))
        }
    }
}

// ---------------------------------------------------------------- family-three shared helpers

/// The unit operand of a family-three command: a bare unit name or `unit#<name>`.
///
/// # Errors
///
/// Returns the pinned bad-name refusal for a missing or malformed unit name.
pub fn record_unit_op(
    job: &crate::job::RecordJob,
    function: Function,
    act: &[u8],
) -> Result<Vec<u8>, Decision> {
    let op = job.operand(0).unwrap_or(b"");
    let slug = op.strip_prefix(b"unit#").unwrap_or(op);
    if slug.is_empty() || slug.contains(&b'/') || crate::contract::Unit::new(slug).is_err() {
        return Err(refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            crate::wire::unit_text::bad_name(act, op, b"unit"),
        ));
    }
    Ok(slug.to_vec())
}

/// Load the unit, its scopes, and the unit and scope declarations, refusing a unit that names
/// nothing.
///
/// # Errors
///
/// Returns the refusal or the lack to answer first.
pub(crate) fn need_unit_ctx(
    data: &Data,
    unit: &[u8],
    function: Function,
    act: &[u8],
) -> Result<scope::Ctx, Decision> {
    let ctx = scope::load_ctx(data, unit, function, act)?;
    if ctx.unit_rec.is_none() {
        return Err(refuse_text(
            function,
            ERR_ENTITY_NOT_FOUND,
            crate::wire::unit_text::unit_missing(act, unit),
        ));
    }
    Ok(ctx)
}

/// The next generated id suffix of `letter` not used in a listed set of keys: the highest
/// suffix plus one, or the lowest unused positive suffix when the highest would overflow `u64`.
pub fn max_generated(keys: &[Vec<u8>], letter: u8) -> u64 {
    let mut used: Vec<u64> = Vec::new();
    let mut max = 0u64;
    for k in keys {
        let tail = k.rsplit(|&c| c == b'/').next().unwrap_or(k);
        if tail.first() == Some(&letter) {
            let digits = &tail[1..];
            if !digits.is_empty() && digits.iter().all(u8::is_ascii_digit) {
                if let Ok(text) = std::str::from_utf8(digits) {
                    if let Ok(n) = text.parse::<u64>() {
                        used.push(n);
                        max = max.max(n);
                    }
                }
            }
        }
    }
    match max.checked_add(1) {
        Some(n) if !used.contains(&n) => n,
        _ => {
            let mut n = 1u64;
            while used.contains(&n) {
                n = match n.checked_add(1) {
                    Some(next) => next,
                    None => return 1,
                };
            }
            n
        }
    }
}

/// Mint the next generated id and its record key under `<unit>/<container>/<id>`.
///
/// # Errors
///
/// Returns the prefix lack to answer first, or the read refusal.
pub fn mint_generated(
    data: &Data,
    unit: &[u8],
    container: &[u8],
    letter: u8,
    function: Function,
    act: &[u8],
) -> Result<(Vec<u8>, Vec<u8>), Decision> {
    let prefix = record_name(&[unit, container, b""]);
    let keys = need_prefix(data, &prefix, function, act)?;
    let n = max_generated(&keys, letter);
    let mut id = vec![letter];
    id.extend_from_slice(n.to_string().as_bytes());
    let key = record_name(&[unit, container, &id]);
    Ok((id, key))
}

/// Resolve one `--about` or `--set` scope list value: `none` is the empty list, otherwise comma
/// separated scope names or full scope addresses of the unit. `Err(item)` names the first item
/// that names no scope.
pub(crate) fn resolve_scopes(
    ctx: &scope::Ctx,
    unit: &[u8],
    raw: &[u8],
) -> Result<Vec<Vec<u8>>, Vec<u8>> {
    if raw == b"none" {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for item in raw.split(|&c| c == b',') {
        let v = item.trim_ascii();
        if v.is_empty() {
            continue;
        }
        if let Some(s) = ctx.scopes.iter().find(|s| s.name == v) {
            out.push(scope_address(unit, &s.name));
        } else if let Some(rest) = v.strip_prefix(&scope_address(unit, b"")[..]) {
            if ctx.scopes.iter().any(|s| s.name == rest) {
                out.push(scope_address(unit, rest));
            } else {
                return Err(v.to_vec());
            }
        } else {
            return Err(v.to_vec());
        }
    }
    Ok(out)
}

/// Resolve one scope name or full address to its record name and full address.
pub(crate) fn resolve_one_scope(
    ctx: &scope::Ctx,
    unit: &[u8],
    raw: &[u8],
) -> Option<(Vec<u8>, Vec<u8>)> {
    if let Some(s) = ctx.scopes.iter().find(|s| s.name == raw) {
        return Some((s.name.clone(), scope_address(unit, &s.name)));
    }
    let rest = raw.strip_prefix(&scope_address(unit, b"")[..])?;
    if ctx.scopes.iter().any(|s| s.name == rest) {
        Some((rest.to_vec(), scope_address(unit, rest)))
    } else {
        None
    }
}

/// The scope name a stored scope address carries, or the value untouched when it is not one.
pub fn scope_label(addr: &[u8]) -> Vec<u8> {
    if let Some(rest) = addr.strip_prefix(b"unit#") {
        if let Some(at) = rest.windows(7).position(|w| w == b"/scope/") {
            return rest[at + 7..].to_vec();
        }
    }
    addr.to_vec()
}

/// Stored scope addresses as their short names, for answers.
pub fn display_scopes(addrs: &[Vec<u8>]) -> Vec<Vec<u8>> {
    addrs.iter().map(|a| scope_label(a)).collect()
}

/// A list value as answers display it: `none` when empty, otherwise comma joined.
pub fn display_list(values: &[Vec<u8>]) -> Vec<u8> {
    if values.is_empty() {
        b"none".to_vec()
    } else {
        crate::wire::unit_text::join_labels(values)
    }
}

/// The scopes of a unit rebuilt from the data an answer was handed.
pub fn scopes_from_data(data: &Data, unit: &[u8]) -> Vec<ScopeRec> {
    let prefix = record_name(&[unit, b"scope", b""]);
    let k = GroupKey::new(prefix);
    let Some(ListAnswer::Keys(keys)) = data.prefix(&k) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for key in keys {
        let gk = GroupKey::new(key.clone());
        let Some(Fetched::Value(bytes)) = data.value(&gk) else {
            continue;
        };
        let Ok(rec) = crate::store_text::parse(bytes) else {
            continue;
        };
        let name = key
            .rsplit(|&c| c == b'/')
            .next()
            .unwrap_or(key.as_slice())
            .to_vec();
        out.push(ScopeRec {
            name,
            key: key.clone(),
            bytes: bytes.to_vec(),
            rec,
        });
    }
    out
}

/// A note's full address `unit#<unit>/note/<id>`.
pub fn note_address(unit: &[u8], id: &[u8]) -> Vec<u8> {
    let mut out = b"unit#".to_vec();
    out.extend_from_slice(&record_name(&[unit, b"note", id]));
    out
}

/// A wait's full address `unit#<unit>/wait/<id>`.
pub fn wait_address(unit: &[u8], id: &[u8]) -> Vec<u8> {
    let mut out = b"unit#".to_vec();
    out.extend_from_slice(&record_name(&[unit, b"wait", id]));
    out
}

/// A finding's full address `unit#<unit>/finding/<NAME>`.
pub fn finding_address(unit: &[u8], name: &[u8]) -> Vec<u8> {
    let mut out = b"unit#".to_vec();
    out.extend_from_slice(&record_name(&[unit, b"finding", name]));
    out
}

/// The head, unit, and given segment of an address holding a finding segment:
/// `[unit#]<unit>/finding/<segment>`. `None` when the value has another shape.
fn finding_address_parts(addr: &[u8]) -> Option<(&[u8], &[u8], &[u8])> {
    let (head, path) = match addr.iter().position(|&c| c == b'#') {
        Some(h) => {
            if &addr[..h] != b"unit" {
                return None;
            }
            (&addr[..=h], &addr[h + 1..])
        }
        None => (&[][..], addr),
    };
    let segs: Vec<&[u8]> = path.split(|&c| c == b'/').collect();
    match segs.as_slice() {
        [unit, b"finding", name] if !unit.is_empty() && !name.is_empty() => {
            Some((head, *unit, *name))
        }
        _ => None,
    }
}

/// The stored form of a name or address holding a finding segment: `unit#<unit>/finding/<spelling>`
/// or `<unit>/finding/<spelling>`. `Ok(None)` when the value is not a finding address,
/// `Ok(Some(stored))` when its segment stores a name, and `Err(segment)` when the segment leaves no
/// stored name.
pub fn stored_finding_address(addr: &[u8]) -> Result<Option<Vec<u8>>, Vec<u8>> {
    let Some((head, unit, name)) = finding_address_parts(addr) else {
        return Ok(None);
    };
    let Some(stored) = stored_finding_name(name) else {
        return Err(name.to_vec());
    };
    let mut out = head.to_vec();
    out.extend_from_slice(&record_name(&[unit, b"finding", &stored]));
    Ok(Some(out))
}

/// The candidate stored names of a finding's given spelling, in the one resolution order: the
/// exact spelling when it can be a stored key, the stored form the one rule turns it into, and
/// the storage renaming rule's spelling. A spelling that leaves no candidate answers empty.
pub fn finding_name_candidates(unit: &[u8], given: &[u8]) -> Vec<Vec<u8>> {
    if given.is_empty() {
        return Vec::new();
    }
    let mut names: Vec<Vec<u8>> = Vec::new();
    let exact_ok = given
        .iter()
        .all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-'));
    if exact_ok {
        names.push(given.to_vec());
    }
    if let Some(stored) = stored_finding_name(given) {
        if !names.contains(&stored) {
            names.push(stored);
        }
    }
    let normalized =
        crate::record_write::rename::normalize_name(&record_name(&[unit, b"finding", given]));
    if let Some(last) = normalized.rsplit(|&c| c == b'/').next() {
        let last = last.to_vec();
        if !last.is_empty() && !names.contains(&last) {
            names.push(last);
        }
    }
    names
}

/// The candidate stored addresses for a value holding a finding segment, in the one resolution
/// order: the exact stored key, the stored form the one rule turns it into, and the storage
/// renaming rule's spelling. `Ok(None)` when the value is not a finding address, `Err(segment)`
/// when its segment leaves no candidate, `Ok(Some(list))` otherwise, each keeping the value's
/// own `unit#` head.
pub fn finding_address_candidates(addr: &[u8]) -> Result<Option<Vec<Vec<u8>>>, Vec<u8>> {
    let Some((head, unit, seg)) = finding_address_parts(addr) else {
        return Ok(None);
    };
    let names = finding_name_candidates(unit, seg);
    if names.is_empty() {
        return Err(seg.to_vec());
    }
    let mut out = Vec::with_capacity(names.len());
    for name in names {
        let mut c = head.to_vec();
        c.extend_from_slice(&record_name(&[unit, b"finding", &name]));
        out.push(c);
    }
    Ok(Some(out))
}

/// Resolve a finding's given name against the data's stored keys in the one resolution order,
/// returning the first candidate whose record exists, or `None` when none exists.
///
/// # Errors
///
/// Returns the group lack or the read failure's refusal.
pub fn existing_finding_name(
    data: &Data,
    unit: &[u8],
    given: &[u8],
    function: Function,
) -> Result<Option<Vec<u8>>, Decision> {
    for name in finding_name_candidates(unit, given) {
        let key = record_name(&[unit, b"finding", &name]);
        if need_value(data, &key, function)?.is_some() {
            return Ok(Some(name));
        }
    }
    Ok(None)
}

/// The quiet form of `existing_finding_name` over data already answered: the first candidate
/// whose record is present, or `None`.
pub fn existing_finding_name_quiet(data: &Data, unit: &[u8], given: &[u8]) -> Option<Vec<u8>> {
    for name in finding_name_candidates(unit, given) {
        let key = record_name(&[unit, b"finding", &name]);
        let k = Key::new(key);
        if matches!(data.value_state(&k), ValueRead::Value(_)) {
            return Some(name);
        }
    }
    None
}

/// The stored address an answer prints for a reference value already checked: a finding address
/// resolves through the one order against the data's stored keys, and any other value or a value
/// with no present record answers the rule's stored form when it gives one, else the value.
pub fn resolved_ref_form(data: &Data, value: &[u8], function: Function) -> Vec<u8> {
    let Some((head, unit, seg)) = finding_address_parts(value) else {
        return value.to_vec();
    };
    for name in finding_name_candidates(unit, seg) {
        let key = record_name(&[unit, b"finding", &name]);
        if matches!(need_value(data, &key, function), Ok(Some(_))) {
            let mut out = head.to_vec();
            out.extend_from_slice(&key);
            return out;
        }
    }
    match stored_finding_name(seg) {
        Some(stored) => {
            let mut out = head.to_vec();
            out.extend_from_slice(&record_name(&[unit, b"finding", &stored]));
            out
        }
        None => value.to_vec(),
    }
}

/// A reference value with any finding segment in its stored form; any other value unchanged.
pub fn canonical_ref_form(v: &[u8]) -> Vec<u8> {
    match stored_finding_address(v) {
        Ok(Some(stored)) => stored,
        _ => v.to_vec(),
    }
}

/// Whether two reference values name the same address, comparing finding segments in stored form.
pub fn refs_same(a: &[u8], b: &[u8]) -> bool {
    a == b || canonical_ref_form(a) == canonical_ref_form(b)
}

/// An old entry's full address `unit#<unit>/entry/<slug>`.
pub fn entry_address(unit: &[u8], slug: &[u8]) -> Vec<u8> {
    let mut out = b"unit#".to_vec();
    out.extend_from_slice(&record_name(&[unit, b"entry", slug]));
    out
}

/// Split a comma-separated flag value into trimmed non-empty items.
pub fn split_csv(raw: &[u8]) -> Vec<Vec<u8>> {
    raw.split(|&c| c == b',')
        .map(|s| s.trim_ascii().to_vec())
        .filter(|s| !s.is_empty())
        .collect()
}
