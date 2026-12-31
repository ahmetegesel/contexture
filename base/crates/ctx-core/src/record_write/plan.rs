//! The shared record write plan: given a container's declaration, the old stored bytes or their
//! absence, the proposed content (declared field actions or one granular form), the update facts,
//! the clock reading, and the version condition, it checks the declaration and its rules, checks
//! every reference the write adds or changes, judges equality before the mechanical fill, fills
//! the mechanical fields, bumps the version, builds exactly one trace, and returns the
//! conditional actions (`PutIf`/`DeleteIf`) that land the change and its trace in one batch with
//! the answer's fields. A removal checks `remove: "never"`, the reason, the condition, and the
//! standing record, and returns the delete, the version-named trace, and the fixed removal record.
//! Pure: no file, clock, environment, or process.

use crate::contract::{
    Code, Data, Expect, Fingerprint, Function, Key, Lacked, ListAnswer, ReadCall, Refusal,
    RefusalKind, Write, ERR_CONFLICT, ERR_ENTITY_EXISTS, ERR_ENTITY_NOT_FOUND,
    ERR_INVALID_ARGUMENT,
};
use crate::record_write::granular::{apply_form, Form, GranularError};
use crate::record_write::mechanical::{
    changed, content_equal, emit, fill_birth, fill_birth_at, fill_migrated, is_mechanical,
    version_of, Change, REF,
};
use crate::record_write::refs::{check_refs, RefStop};
use crate::record_write::trace::{
    build_removal_record, build_removal_trace, build_trace, parse_removal_record, removal_key,
    trace_key, TraceSpec,
};
use crate::store_text::{
    apply_with, parse, removal_check, Action, ChangeFacts, Decl, Field, Record, RemovalRule, Shape,
    StoreTextError, StoreTextKind,
};

/// The version condition a record write carries: create only when absent, a named standing
/// version, or omitted (the record as the shared logic read it).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VersionCondition {
    Absent,
    Version(u64),
    Omitted,
}

/// Read an `if-version` value: `absent`, or a positive decimal version; `None` for empty,
/// non-numeric, zero, negative, or any other malformed value.
pub fn parse_condition(raw: &[u8]) -> Option<VersionCondition> {
    if raw == b"absent" {
        return Some(VersionCondition::Absent);
    }
    let text = std::str::from_utf8(raw).ok()?;
    if text.is_empty() || !text.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let n = text.parse::<u64>().ok()?;
    (n >= 1).then_some(VersionCondition::Version(n))
}

fn malformed_condition(raw: &[u8]) -> Refusal {
    Refusal::new(
        Function::RecordWrite,
        ERR_INVALID_ARGUMENT,
        RefusalKind::RecordMalformedCondition {
            value: raw.to_vec(),
        },
    )
}

/// Read an `if-version` value with the shared refusal a malformed one carries: `absent`, or a
/// positive decimal version; empty, non-numeric, zero, and negative refuse `ERR_INVALID_ARGUMENT`
/// with `RecordMalformedCondition` naming the value, and `absent` refuses on a removal because a
/// removal needs a standing record. The record write plan passes `removal = false` for create and
/// update, the removal plan `removal = true`.
///
/// # Errors
///
/// Returns the malformed-condition refusal of the shared record write family.
pub fn condition_from_raw(raw: &[u8], removal: bool) -> Result<VersionCondition, Box<Refusal>> {
    match parse_condition(raw) {
        Some(VersionCondition::Absent) if removal => Err(Box::new(malformed_condition(raw))),
        Some(c) => Ok(c),
        None => Err(Box::new(malformed_condition(raw))),
    }
}

/// The three granular forms, named by what the write asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GranularForm<'a> {
    Set {
        part: &'a [u8],
        value: &'a [u8],
    },
    Replace {
        part: &'a [u8],
        old: &'a [u8],
        with: &'a [u8],
    },
    Add {
        part: &'a [u8],
        text: &'a [u8],
    },
}

/// What a record write proposes: the declared field actions and the full proposed ref lines, or
/// one granular form over the stored record text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Proposal<'a> {
    Fields {
        actions: &'a [Action],
        refs: Vec<Vec<u8>>,
    },
    Granular(GranularForm<'a>),
}

/// One record write's inputs.
#[derive(Clone, Debug)]
pub struct RecordWrite<'a> {
    pub module: &'a [u8],
    pub record_name: &'a [u8],
    pub decl: &'a Decl,
    /// The declaration's reference-valued field names: the values a write adds or changes for
    /// these names are shape-checked and walked in addition to the built-in `ref` lines.
    pub ref_fields: &'a [Vec<u8>],
    /// The stored record's exact bytes when one stands at the name; `None` when absent.
    pub old: Option<&'a [u8]>,
    /// The fixed removal record's bytes when one stands at the name, read for a create's reuse
    /// check; `None` when the name was never removed.
    pub removal: Option<&'a [u8]>,
    pub proposal: Proposal<'a>,
    /// The explicit how (`changed`, `wrong`, or `not_said`) when the write says one.
    pub how: Option<Change>,
    pub why: Option<&'a [u8]>,
    pub part: Option<&'a [u8]>,
    pub caller: Option<&'a [u8]>,
    pub unit: Option<&'a [u8]>,
    pub scope: Option<&'a [u8]>,
    pub now: &'a [u8],
    pub today: &'a [u8],
    pub condition: VersionCondition,
}

/// One record removal's inputs.
#[derive(Clone, Debug)]
pub struct RecordRemove<'a> {
    pub module: &'a [u8],
    pub record_name: &'a [u8],
    pub decl: &'a Decl,
    pub old: Option<&'a [u8]>,
    pub reason: &'a [u8],
    pub caller: Option<&'a [u8]>,
    pub unit: Option<&'a [u8]>,
    pub scope: Option<&'a [u8]>,
    pub now: &'a [u8],
    pub condition: VersionCondition,
}

/// The answer's state word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordState {
    Created,
    Updated,
    Removed,
    Unchanged,
}

impl RecordState {
    pub fn as_bytes(self) -> &'static [u8] {
        match self {
            RecordState::Created => b"created",
            RecordState::Updated => b"updated",
            RecordState::Removed => b"removed",
            RecordState::Unchanged => b"unchanged",
        }
    }
}

/// One item's answer fields: the record's key (its name), the state, the version after the write
/// (for a removal the version removed at; for an unchanged write the standing version), the
/// sha256 hex of the record bytes the item leaves (for a removal the bytes removed), and the
/// version-named trace key (empty for a create and an unchanged write).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordAnswer {
    pub key: Vec<u8>,
    pub state: RecordState,
    pub version: u64,
    pub fingerprint: Vec<u8>,
    pub trace: Vec<u8>,
}

/// The conditional actions a plan lands as one batch, and the item's answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecordPlan {
    pub actions: Vec<Write>,
    pub answer: RecordAnswer,
}

/// What a plan returned: the conditional actions and answer, a refusal, or an address the data
/// must answer before the reference walk is decided.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Planned(RecordPlan),
    Refused(Box<Refusal>),
    Lacked(Lacked),
}

fn refused(function: Function, code: Code, kind: RefusalKind) -> Outcome {
    Outcome::Refused(Box::new(Refusal::new(function, code, kind)))
}

fn store_refused(function: Function, e: StoreTextError) -> Outcome {
    Outcome::Refused(Box::new(Refusal::new(
        function,
        e.code,
        RefusalKind::StoreGrammar {
            kind: e.kind,
            line: e.line,
        },
    )))
}

fn ref_stopped(stop: RefStop) -> Outcome {
    match stop {
        RefStop::Refused(r) => Outcome::Refused(r),
        RefStop::Lacked(l) => Outcome::Lacked(l),
    }
}

fn granular_form(form: GranularForm<'_>) -> Form<'_> {
    match form {
        GranularForm::Set { part, value } => Form::Set { part, value },
        GranularForm::Replace { part, old, with } => Form::Replace { part, old, with },
        GranularForm::Add { part, text } => Form::Add { part, text },
    }
}

fn granular_refused(function: Function, err: GranularError) -> Outcome {
    match err {
        GranularError::Store(e) => store_refused(function, e),
        GranularError::StretchMissing { part, .. } => refused(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::RecordStretchMissing { part },
        ),
        GranularError::StretchRepeated { part, .. } => refused(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::RecordStretchRepeated { part },
        ),
    }
}

/// The record with every ref line and mechanical field stripped, then the proposed ref lines
/// appended as built-in `ref` lines. When the declaration declares a `ref` field of its own, the
/// first `ref` value is that declared field and is kept at its declaration position, and the
/// proposed built-in ref lines follow it.
fn assemble(content: &[u8], refs: &[Vec<u8>], decl: &Decl) -> Result<Record, StoreTextError> {
    let rec = parse(content)?;
    let ref_declared = decl.declares_ref();
    let mut out = Record::default();
    for f in rec.fields {
        if is_mechanical(&f.name) {
            continue;
        }
        if f.name == REF {
            if ref_declared {
                if let Some(v) = f.values.first() {
                    out.fields.push(Field::line(REF, vec![v.clone()]));
                }
            }
            continue;
        }
        out.fields.push(f);
    }
    if !refs.is_empty() {
        match out.field_mut(REF) {
            Some(f) if f.shape == Shape::Line => f.values.extend(refs.iter().cloned()),
            _ => out.fields.push(Field::line(REF, refs.to_vec())),
        }
    }
    Ok(out)
}

/// The built-in ref lines of a record: every `ref` value when the declaration does not declare
/// `ref`, and every `ref` value after the declared field's first when it does.
fn ref_lines(rec: &Record, decl: &Decl) -> Vec<Vec<u8>> {
    rec.field(REF)
        .map(|f| {
            f.values
                .iter()
                .skip(decl.declared_ref_count())
                .cloned()
                .collect()
        })
        .unwrap_or_default()
}

/// The values a record holds for the reference-valued declared fields the write names: every
/// line value in order, or a block field's body as one value.
pub(crate) fn field_ref_values(rec: &Record, fields: &[Vec<u8>]) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    for name in fields {
        if is_mechanical(name) {
            continue;
        }
        if let Some(f) = rec.field(name) {
            match f.shape {
                Shape::Line => out.extend(f.values.iter().cloned()),
                Shape::Block => out.push(f.body.clone()),
            }
        }
    }
    out
}

fn standing_removal_refusal(
    function: Function,
    record_name: &[u8],
    removal_bytes: &[u8],
) -> Refusal {
    let why = parse_removal_record(removal_bytes)
        .map(|r| r.why)
        .or_else(|| parse(removal_bytes).ok().map(|r| r.value(b"why")))
        .unwrap_or_default();
    Refusal::new(
        function,
        ERR_ENTITY_EXISTS,
        RefusalKind::RecordRemovedNameReused {
            record: record_name.to_vec(),
            why,
        },
    )
}

fn first_mechanical(actions: &[Action]) -> Option<Vec<u8>> {
    actions
        .iter()
        .find(|a| is_mechanical(a.field()))
        .map(|a| a.field().to_vec())
}

fn record_key(record_name: &[u8]) -> Key {
    Key::new(record_name.to_vec())
}

fn trace_parts(
    w: &RecordWrite<'_>,
    old_version: u64,
    old_bytes: &[u8],
    part: Option<&[u8]>,
) -> (Vec<u8>, Vec<u8>) {
    let spec = TraceSpec {
        module: w.module,
        record_name: w.record_name,
        version: old_version,
        at: w.now,
        change: w.how.unwrap_or(Change::NotSaid),
        why: w.why,
        part,
        caller: w.caller,
        unit: w.unit,
        scope: w.scope,
        old_bytes,
    };
    (trace_key(w.record_name, old_version), build_trace(&spec))
}

fn unchanged_outcome(old_bytes: &[u8], old_version: u64, record_name: &[u8]) -> Outcome {
    Outcome::Planned(RecordPlan {
        actions: Vec::new(),
        answer: RecordAnswer {
            key: record_name.to_vec(),
            state: RecordState::Unchanged,
            version: old_version,
            fingerprint: crate::record_write::trace::fingerprint(old_bytes),
            trace: Vec::new(),
        },
    })
}

fn update_outcome(
    w: &RecordWrite<'_>,
    old_bytes: &[u8],
    old_rec: &Record,
    old_version: u64,
    proposed: &Record,
    part: Option<&[u8]>,
) -> Outcome {
    if content_equal(old_rec, proposed, w.how) {
        return unchanged_outcome(old_bytes, old_version, w.record_name);
    }
    let Some(new_rec) = changed(old_rec, proposed, w.how, w.now) else {
        return unchanged_outcome(old_bytes, old_version, w.record_name);
    };
    let next_version = version_of(&new_rec);
    let new_bytes = emit(&new_rec, &w.decl.names());
    let old_fp = crate::record_write::trace::fingerprint(old_bytes);
    let (tkey, trace_bytes) = trace_parts(w, old_version, old_bytes, part);
    let actions = vec![
        Write::PutIf {
            key: record_key(w.record_name),
            value: new_bytes.clone(),
            expect: Expect::Fingerprint(Fingerprint::new(old_fp)),
        },
        Write::PutIf {
            key: Key::new(tkey.clone()),
            value: trace_bytes,
            expect: Expect::Absent,
        },
    ];
    Outcome::Planned(RecordPlan {
        actions,
        answer: RecordAnswer {
            key: w.record_name.to_vec(),
            state: RecordState::Updated,
            version: next_version,
            fingerprint: crate::record_write::trace::fingerprint(&new_bytes),
            trace: tkey,
        },
    })
}

/// Plan one record write: create when no record stands, change in place when one stands, or the
/// unchanged answer when the content equals the standing record's. References the write adds or
/// changes are shape-checked and their targets walked through the data's address answers; an
/// unchanged old reference is not re-walked. One trace is built for a change in place and lands
/// with the change in the same batch.
pub fn plan_record(data: &Data, w: &RecordWrite<'_>) -> Outcome {
    plan_record_with(Function::RecordWrite, data, w)
}

/// Plan one record write under the refusing command's function, so every refusal the plan makes
/// (grammar, declaration rule, reference check, version condition) carries that function. The
/// private door's `record.write` path keeps [`plan_record`].
pub fn plan_record_with(function: Function, data: &Data, w: &RecordWrite<'_>) -> Outcome {
    match w.old {
        None => plan_create(function, data, w),
        Some(old_bytes) => plan_change(function, data, w, old_bytes),
    }
}

/// The key prefix under which a record name's traces and fixed removal record stand:
/// `_trace/<record-name>/`.
fn trace_prefix(record_name: &[u8]) -> Vec<u8> {
    let mut out = crate::record_write::trace::TRACE_AREA.to_vec();
    out.push(b'/');
    out.extend_from_slice(record_name);
    out.push(b'/');
    out
}

/// The last version in a record name's history, read from the version-named keys under
/// `_trace/<record-name>/`: the largest positive decimal segment, ignoring the fixed `removed`
/// record and any other key. Zero when the history holds none.
fn last_trace_version(function: Function, data: &Data, record_name: &[u8]) -> Result<u64, Outcome> {
    let prefix = trace_prefix(record_name);
    let key = Key::new(prefix.clone());
    let Some(answer) = data.prefix(&key) else {
        return Err(Outcome::Lacked(Lacked::Prefix { prefix: key }));
    };
    match answer {
        ListAnswer::Failed(f) => Err(Outcome::Refused(Box::new(Refusal::unreadable(
            function,
            ReadCall::List,
            f.clone(),
        )))),
        ListAnswer::Keys(keys) => {
            let mut last = 0u64;
            for k in keys {
                let Some(rest) = k.strip_prefix(prefix.as_slice()) else {
                    continue;
                };
                let Ok(text) = std::str::from_utf8(rest) else {
                    continue;
                };
                if text.is_empty() || !text.bytes().all(|c| c.is_ascii_digit()) {
                    continue;
                }
                if let Ok(n) = text.parse::<u64>() {
                    if n >= 1 && n > last {
                        last = n;
                    }
                }
            }
            Ok(last)
        }
    }
}

fn plan_create(function: Function, data: &Data, w: &RecordWrite<'_>) -> Outcome {
    if matches!(w.condition, VersionCondition::Version(_)) {
        return refused(
            function,
            ERR_ENTITY_NOT_FOUND,
            RefusalKind::RecordNotFound {
                record: w.record_name.to_vec(),
            },
        );
    }
    let mut free_version: Option<u64> = None;
    let mut give_way: Option<&[u8]> = None;
    if let Some(removal_bytes) = w.removal {
        match w.decl.removal {
            RemovalRule::Free => {
                if parse_removal_record(removal_bytes).is_none() {
                    return Outcome::Refused(Box::new(standing_removal_refusal(
                        function,
                        w.record_name,
                        removal_bytes,
                    )));
                }
                let last = match last_trace_version(function, data, w.record_name) {
                    Ok(last) => last,
                    Err(outcome) => return outcome,
                };
                free_version = Some(last.saturating_add(1));
                give_way = Some(removal_bytes);
            }
            RemovalRule::Retired | RemovalRule::Never => {
                return Outcome::Refused(Box::new(standing_removal_refusal(
                    function,
                    w.record_name,
                    removal_bytes,
                )));
            }
        }
    }
    let Proposal::Fields { actions, refs } = &w.proposal else {
        return refused(
            function,
            ERR_ENTITY_NOT_FOUND,
            RefusalKind::RecordNotFound {
                record: w.record_name.to_vec(),
            },
        );
    };
    if let Some(field) = first_mechanical(actions) {
        return refused(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::RecordMechanicalField { field },
        );
    }
    if let Err(stop) = check_refs(data, function, &[], refs) {
        return ref_stopped(stop);
    }
    let facts = ChangeFacts {
        how: w.how,
        why: w.why,
    };
    let new_core = match apply_with(w.decl, b"", actions, w.today, facts) {
        Ok(v) => v,
        Err(e) => return store_refused(function, e),
    };
    let mut proposed = match assemble(&new_core, refs, w.decl) {
        Ok(r) => r,
        Err(e) => return store_refused(function, e),
    };
    let field_refs = field_ref_values(&proposed, w.ref_fields);
    if let Err(stop) = check_refs(data, function, &[], &field_refs) {
        return ref_stopped(stop);
    }
    let new_version = match free_version {
        Some(version) => {
            fill_birth_at(&mut proposed, w.now, version);
            version
        }
        None => {
            fill_birth(&mut proposed, w.now);
            1
        }
    };
    let new_bytes = emit(&proposed, &w.decl.names());
    let mut actions = vec![Write::PutIf {
        key: record_key(w.record_name),
        value: new_bytes.clone(),
        expect: Expect::Absent,
    }];
    if let Some(removal_bytes) = give_way {
        actions.push(Write::DeleteIf {
            key: Key::new(removal_key(w.record_name)),
            expect: Expect::Fingerprint(Fingerprint::new(crate::record_write::trace::fingerprint(
                removal_bytes,
            ))),
        });
    }
    Outcome::Planned(RecordPlan {
        actions,
        answer: RecordAnswer {
            key: w.record_name.to_vec(),
            state: RecordState::Created,
            version: new_version,
            fingerprint: crate::record_write::trace::fingerprint(&new_bytes),
            trace: Vec::new(),
        },
    })
}

fn plan_change(function: Function, data: &Data, w: &RecordWrite<'_>, old_bytes: &[u8]) -> Outcome {
    let old_rec = match parse(old_bytes) {
        Ok(r) => r,
        Err(e) => return store_refused(function, e),
    };
    let old_version = version_of(&old_rec);
    match w.condition {
        VersionCondition::Absent => {
            return refused(
                function,
                ERR_ENTITY_EXISTS,
                RefusalKind::RecordAlreadyExists {
                    record: w.record_name.to_vec(),
                    version: old_version,
                },
            );
        }
        VersionCondition::Version(n) if n != old_version => {
            return refused(
                function,
                ERR_CONFLICT,
                RefusalKind::RecordVersionConflict {
                    record: w.record_name.to_vec(),
                    expected: n,
                    found: old_version,
                },
            );
        }
        _ => {}
    }
    let old_refs = ref_lines(&old_rec, w.decl);
    let facts = ChangeFacts {
        how: w.how,
        why: w.why,
    };
    let (proposed, part): (Record, Option<Vec<u8>>) = match &w.proposal {
        Proposal::Fields { actions, refs } => {
            if let Some(field) = first_mechanical(actions) {
                return refused(
                    function,
                    ERR_INVALID_ARGUMENT,
                    RefusalKind::RecordMechanicalField { field },
                );
            }
            if let Err(stop) = check_refs(data, function, &old_refs, refs) {
                return ref_stopped(stop);
            }
            let new_core = match apply_with(w.decl, old_bytes, actions, w.today, facts) {
                Ok(v) => v,
                Err(e) => return store_refused(function, e),
            };
            let proposed = match assemble(&new_core, refs, w.decl) {
                Ok(r) => r,
                Err(e) => return store_refused(function, e),
            };
            let old_field_refs = field_ref_values(&old_rec, w.ref_fields);
            let new_field_refs = field_ref_values(&proposed, w.ref_fields);
            if let Err(stop) = check_refs(data, function, &old_field_refs, &new_field_refs) {
                return ref_stopped(stop);
            }
            (proposed, w.part.map(<[u8]>::to_vec))
        }
        Proposal::Granular(form) => {
            let g = match apply_form(old_bytes, w.decl, granular_form(*form), facts) {
                Ok(g) => g,
                Err(e) => return granular_refused(function, e),
            };
            let rec = match parse(&g.content) {
                Ok(r) => r,
                Err(e) => return store_refused(function, e),
            };
            let refs = ref_lines(&rec, w.decl);
            if let Err(stop) = check_refs(data, function, &old_refs, &refs) {
                return ref_stopped(stop);
            }
            let proposed = match assemble(&g.content, &refs, w.decl) {
                Ok(r) => r,
                Err(e) => return store_refused(function, e),
            };
            let old_field_refs = field_ref_values(&old_rec, w.ref_fields);
            let new_field_refs = field_ref_values(&proposed, w.ref_fields);
            if let Err(stop) = check_refs(data, function, &old_field_refs, &new_field_refs) {
                return ref_stopped(stop);
            }
            let label = if g.part.is_empty() {
                w.part.map(<[u8]>::to_vec)
            } else {
                Some(g.part)
            };
            (proposed, label)
        }
    };
    update_outcome(
        w,
        old_bytes,
        &old_rec,
        old_version,
        &proposed,
        part.as_deref(),
    )
}

/// Plan one removal: a container with `remove: "never"` refuses, a removal carries its reason, the
/// condition is checked against the standing version, and the plan holds the conditional delete,
/// the version-named trace with the reason in `why`, and the fixed removal record, all in one
/// batch.
pub fn plan_remove(w: &RecordRemove<'_>) -> Outcome {
    if let Err(e) = removal_check(w.decl, &w.decl.container) {
        return store_refused(Function::RecordWrite, e);
    }
    if w.reason.is_empty() {
        return refused(
            Function::RecordWrite,
            ERR_INVALID_ARGUMENT,
            RefusalKind::RecordRemovalNoReason,
        );
    }
    if matches!(w.condition, VersionCondition::Absent) {
        return Outcome::Refused(Box::new(malformed_condition(b"absent")));
    }
    let Some(old_bytes) = w.old else {
        return refused(
            Function::RecordWrite,
            ERR_ENTITY_NOT_FOUND,
            RefusalKind::RecordNotFound {
                record: w.record_name.to_vec(),
            },
        );
    };
    let old_rec = match parse(old_bytes) {
        Ok(r) => r,
        Err(e) => return store_refused(Function::RecordWrite, e),
    };
    let old_version = version_of(&old_rec);
    if let VersionCondition::Version(n) = w.condition {
        if n != old_version {
            return refused(
                Function::RecordWrite,
                ERR_CONFLICT,
                RefusalKind::RecordVersionConflict {
                    record: w.record_name.to_vec(),
                    expected: n,
                    found: old_version,
                },
            );
        }
    }
    let old_fp = crate::record_write::trace::fingerprint(old_bytes);
    let tkey = trace_key(w.record_name, old_version);
    let trace_bytes = build_removal_trace(
        w.module,
        w.record_name,
        old_version,
        w.now,
        w.reason,
        old_bytes,
        w.caller,
        w.unit,
        w.scope,
    );
    let removed_bytes = build_removal_record(w.reason, w.now);
    let actions = vec![
        Write::DeleteIf {
            key: record_key(w.record_name),
            expect: Expect::Fingerprint(Fingerprint::new(old_fp.clone())),
        },
        Write::PutIf {
            key: Key::new(tkey.clone()),
            value: trace_bytes,
            expect: Expect::Absent,
        },
        Write::PutIf {
            key: Key::new(removal_key(w.record_name)),
            value: removed_bytes,
            expect: Expect::Absent,
        },
    ];
    Outcome::Planned(RecordPlan {
        actions,
        answer: RecordAnswer {
            key: w.record_name.to_vec(),
            state: RecordState::Removed,
            version: old_version,
            fingerprint: old_fp,
            trace: tkey,
        },
    })
}

/// Plan a migrated record's create: the content's declared fields and built-in `ref` lines in
/// declaration order with the migrated mechanical fields (`_born` and `_changed` omitted,
/// `_change` `not_said`, `_version` one), one put-if-absent action, a `created` answer at version
/// one, and no trace. Pure: no clock, and an unknown old time is never invented.
pub fn plan_migrated(record_name: &[u8], decl: &Decl, content: &Record) -> Outcome {
    let names = decl.names();
    for f in &content.fields {
        if is_mechanical(&f.name) || f.name == REF {
            continue;
        }
        if !names.iter().any(|n| n == &f.name) {
            return refused(
                Function::RecordWrite,
                ERR_INVALID_ARGUMENT,
                RefusalKind::StoreGrammar {
                    kind: StoreTextKind::FieldNotDeclaredInContainer {
                        field: f.name.clone(),
                        container: decl.container.clone(),
                    },
                    line: 0,
                },
            );
        }
    }
    let mut rec = content.clone();
    rec.fields.retain(|f| !is_mechanical(&f.name));
    fill_migrated(&mut rec);
    let bytes = emit(&rec, &names);
    let actions = vec![Write::PutIf {
        key: record_key(record_name),
        value: bytes.clone(),
        expect: Expect::Absent,
    }];
    Outcome::Planned(RecordPlan {
        actions,
        answer: RecordAnswer {
            key: record_name.to_vec(),
            state: RecordState::Created,
            version: 1,
            fingerprint: crate::record_write::trace::fingerprint(&bytes),
            trace: Vec::new(),
        },
    })
}

/// The key a read checks for a removed name's fixed removal record: `_trace/<record-name>/removed`.
pub fn removal_read_key(record_name: &[u8]) -> Vec<u8> {
    removal_key(record_name)
}

/// The answer of a removed address: the key, the removal's reason, and its time, read from the
/// fixed removal record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemovedAnswer {
    pub key: Vec<u8>,
    pub why: Vec<u8>,
    pub at: Vec<u8>,
}

/// Read the answer of a removed address from its fixed removal record: `Ok(None)` when no removal
/// record stands (`None`), a parsed record answers its key, why, and at, and a standing record
/// that is malformed refuses `ERR_ENTITY_EXISTS` with the removed-name refusal instead of reading
/// as absent. The caller's `function` names the refusal's label: `record.write` for a door create
/// and `record.get` for a record read.
///
/// # Errors
///
/// Returns the removed-name refusal naming the record and the standing record's `why` when one is
/// readable, `ERR_ENTITY_EXISTS`.
pub fn removed_answer(
    function: Function,
    record_name: &[u8],
    removal_bytes: Option<&[u8]>,
) -> Result<Option<RemovedAnswer>, Box<Refusal>> {
    let Some(bytes) = removal_bytes else {
        return Ok(None);
    };
    let Some(rec) = parse_removal_record(bytes) else {
        return Err(Box::new(standing_removal_refusal(
            function,
            record_name,
            bytes,
        )));
    };
    Ok(Some(RemovedAnswer {
        key: record_name.to_vec(),
        why: rec.why,
        at: rec.at,
    }))
}
