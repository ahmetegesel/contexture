//! Family four: the rhythm module's two writing commands, `ctx rhythm write` and
//! `ctx rhythm remove`, over the pure rhythm record grammar and the shared record write plan.
//! The rhythm module's records live in its own namespace and are tied to no unit; the decisions
//! ask the data only for the standing workspace record and answer from the plan's landed writes
//! and the data the decision already fetched.

use crate::contract::{
    Answer, Data, Decision, Expect, Fetched, Fingerprint, Function, Key, Landing, Plan, Write,
    ERR_ENTITY_NOT_FOUND, ERR_INVALID_ARGUMENT, ERR_STORAGE_CORRUPT,
};
use crate::job::RecordJob;
use crate::record_write::mechanical::Change;
use crate::record_write::plan::{Proposal, RecordWrite, VersionCondition};
use crate::record_write::trace::{build_trace, fingerprint, trace_key, TraceSpec};
use crate::rhythm_records::{
    emit_rhythm_record, key_matches, name_ok, parse_rhythm_record, parse_rhythm_text, RhythmDraft,
    RhythmOrigin, RhythmRecord, RhythmStandingLine, RhythmStatus, RhythmStepDef, RhythmTextError,
};
use crate::store_text::Action;
use crate::unit_records::declarations::rhythm_declaration;
use crate::unit_records::{need_value, record_answer, refuse_text, write_record};
use crate::wire::unit_text;

fn steps_block(steps: &[RhythmStepDef]) -> Vec<u8> {
    let mut out = Vec::new();
    for (i, s) in steps.iter().enumerate() {
        if i > 0 {
            out.push(b'\n');
        }
        out.extend_from_slice((i + 1).to_string().as_bytes());
        out.extend_from_slice(b". ");
        out.extend_from_slice(&s.gate);
        out.extend_from_slice(b": ");
        out.extend_from_slice(&s.outcome);
    }
    out
}

fn lines_block(lines: &[RhythmStandingLine]) -> Vec<u8> {
    let mut out = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        if i > 0 {
            out.push(b'\n');
        }
        out.extend_from_slice(&l.name);
        out.extend_from_slice(b": ");
        out.extend_from_slice(&l.text);
    }
    out
}

fn write_actions(draft: &RhythmDraft, old_exists: bool) -> Vec<Action> {
    let mut actions = vec![
        Action::Set(b"name".to_vec(), draft.name.clone()),
        Action::Set(b"use_when".to_vec(), draft.use_when.clone()),
        Action::Set(b"activation".to_vec(), draft.activation.as_bytes().to_vec()),
        Action::Block(b"steps".to_vec(), steps_block(&draft.steps)),
        Action::Set(b"status".to_vec(), b"in_use".to_vec()),
    ];
    if !draft.lines.is_empty() {
        actions.push(Action::Block(b"lines".to_vec(), lines_block(&draft.lines)));
    } else if old_exists {
        actions.push(Action::Unset(b"lines".to_vec()));
    }
    actions
}

fn rhythm_decl(job: &RecordJob) -> Option<crate::store_text::Decl> {
    rhythm_declaration(job.now.as_slice()).decl().ok()
}

fn old_record(data: &Data, name: &[u8]) -> Option<RhythmRecord> {
    match data.value(&Key::new(name.to_vec())) {
        Some(Fetched::Value(bytes)) => parse_rhythm_record(name, bytes).ok(),
        _ => None,
    }
}

fn plan_puts_record(plan: &Plan, name: &[u8]) -> bool {
    plan.writes
        .iter()
        .any(|w| matches!(w, Write::PutIf { key, .. } if key.as_bytes() == name))
}

/// Plan a repair write over an unparsable standing workspace rhythm record: the new bytes are the
/// version-one workspace record from the draft, the condition holds the old exact bytes by
/// fingerprint, and one trace at `_trace/<name>/1` keeps those old raw bytes whole.
fn plan_repair(job: &RecordJob, name: &[u8], draft: RhythmDraft, old_bytes: &[u8]) -> Decision {
    let function = Function::RecordRhythmWrite;
    let act: &[u8] = unit_text::ACT_RHYTHM_WRITE;
    if rhythm_decl(job).is_none() {
        return refuse_text(
            function,
            ERR_STORAGE_CORRUPT,
            unit_text::declaration_unreadable(act),
        );
    }
    let new_rec = RhythmRecord::from_draft(draft, RhythmOrigin::Workspace, None).with_mechanical(
        Some(job.now.as_slice().to_vec()),
        Some(job.now.as_slice().to_vec()),
        Change::NotSaid,
        1,
    );
    let Ok(new_bytes) = emit_rhythm_record(&new_rec) else {
        return refuse_text(
            function,
            ERR_STORAGE_CORRUPT,
            unit_text::rhythm_unreadable(act, name),
        );
    };
    let old_fp = fingerprint(old_bytes);
    let caller = job.caller.line();
    let trace_bytes = build_trace(&TraceSpec {
        module: b"rhythm",
        record_name: name,
        version: 1,
        at: job.now.as_slice(),
        change: Change::NotSaid,
        why: None,
        part: None,
        caller: caller.as_deref(),
        unit: None,
        scope: None,
        old_bytes,
    });
    Decision::Planned(Plan {
        writes: vec![
            Write::PutIf {
                key: Key::new(name.to_vec()),
                value: new_bytes,
                expect: Expect::Fingerprint(Fingerprint::new(old_fp)),
            },
            Write::PutIf {
                key: Key::new(trace_key(name, 1)),
                value: trace_bytes,
                expect: Expect::Absent,
            },
        ],
        upkeep: None,
        hooks: Vec::new(),
    })
}

/// Decide `ctx rhythm write`: the whole workspace copy on standard input in the show layout,
/// made or replaced (or brought back from out of use) with its trace, never an extension's or
/// the builtin's copy. A malformed standing workspace record is repaired by the same write: the
/// raw old bytes stand in one trace and the new record lands at version one.
///
/// # Errors
///
/// Returns the refusal for a malformed name, text that is no rhythm, a header naming another
/// name, a missing declaration, or the shared plan's refusal or lack.
pub fn decide_rhythm_write(job: &RecordJob, data: &Data) -> Decision {
    let function = Function::RecordRhythmWrite;
    let act: &[u8] = unit_text::ACT_RHYTHM_WRITE;
    let Some(name) = job.operand(0) else {
        return refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::rhythm_write_bad_name(b""),
        );
    };
    if !name_ok(name) {
        return refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            unit_text::rhythm_write_bad_name(name),
        );
    }
    let draft = match parse_rhythm_text(&job.stdin, name) {
        Ok(d) => d,
        Err(RhythmTextError::HeaderOther { other }) => {
            return refuse_text(
                function,
                ERR_INVALID_ARGUMENT,
                unit_text::rhythm_write_header_other(&other, name),
            );
        }
        Err(RhythmTextError::NoRhythm(defect)) => {
            let (line, reason) = defect.describe(&job.stdin, name);
            let detail = match line {
                Some(n) => {
                    let mut v = b"line ".to_vec();
                    v.extend_from_slice(n.to_string().as_bytes());
                    v.extend_from_slice(b": ");
                    v.extend_from_slice(&reason);
                    v
                }
                None => reason,
            };
            return refuse_text(
                function,
                ERR_INVALID_ARGUMENT,
                unit_text::rhythm_write_no_rhythm(name, &detail),
            );
        }
    };
    let old = match need_value(data, name, function) {
        Ok(v) => v,
        Err(d) => return d,
    };
    let old_rec = match &old {
        Some(bytes) => match parse_rhythm_record(name, bytes) {
            Ok(r) if key_matches(name, &r) && r.origin == RhythmOrigin::Workspace => Some(r),
            _ => return plan_repair(job, name, draft, bytes),
        },
        None => None,
    };
    let Some(decl) = rhythm_decl(job) else {
        return refuse_text(
            function,
            ERR_STORAGE_CORRUPT,
            unit_text::declaration_unreadable(act),
        );
    };
    let actions = write_actions(&draft, old.is_some());
    let condition = match &old_rec {
        Some(r) => VersionCondition::Version(r.version),
        None => VersionCondition::Absent,
    };
    let caller = job.caller.line();
    let w = RecordWrite {
        module: b"rhythm",
        record_name: name,
        decl: &decl,
        ref_fields: &[],
        old: old.as_deref(),
        removal: None,
        proposal: Proposal::Fields {
            actions: &actions,
            refs: Vec::new(),
        },
        how: None,
        why: None,
        part: None,
        caller: caller.as_deref(),
        unit: None,
        scope: None,
        now: job.now.as_slice(),
        today: job.today.as_slice(),
        condition,
    };
    match write_record(data, function, &w) {
        Ok(p) => Decision::Planned(Plan {
            writes: p.actions,
            upkeep: None,
            hooks: Vec::new(),
        }),
        Err(d) => d,
    }
}

/// Answer `ctx rhythm write` after its landing.
pub fn answer_rhythm_write(
    job: &RecordJob,
    data: &Data,
    plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let name = job.operand(0)?;
    let draft = parse_rhythm_text(&job.stdin, name).ok()?;
    let old = old_record(data, name);
    let wrote = plan_puts_record(plan, name);
    let (version, back_in_use) = match &old {
        Some(r) => (
            if wrote { r.version + 1 } else { r.version },
            wrote && r.status == RhythmStatus::OutOfUse,
        ),
        None => (1, false),
    };
    let out = unit_text::rhythm_write_answer(name, version, draft.steps.len(), back_in_use);
    Some(record_answer(Function::RecordRhythmWrite, out, Vec::new()))
}

/// Decide `ctx rhythm remove`: the workspace copy marked out of use in place with one trace,
/// keeping the record and writing no removal record.
///
/// # Errors
///
/// Returns the refusal for no workspace copy or a malformed standing record, or the shared
/// plan's refusal or lack.
pub fn decide_rhythm_remove(job: &RecordJob, data: &Data) -> Decision {
    let function = Function::RecordRhythmRemove;
    let act: &[u8] = unit_text::ACT_RHYTHM_REMOVE;
    let Some(name) = job.operand(0) else {
        return refuse_text(
            function,
            ERR_ENTITY_NOT_FOUND,
            unit_text::rhythm_remove_no_copy(b""),
        );
    };
    if !name_ok(name) {
        return refuse_text(
            function,
            ERR_ENTITY_NOT_FOUND,
            unit_text::rhythm_remove_no_copy(name),
        );
    }
    let old = match need_value(data, name, function) {
        Ok(v) => v,
        Err(d) => return d,
    };
    let Some(bytes) = old.as_deref() else {
        return refuse_text(
            function,
            ERR_ENTITY_NOT_FOUND,
            unit_text::rhythm_remove_no_copy(name),
        );
    };
    let old_rec = match parse_rhythm_record(name, bytes) {
        Ok(r) if key_matches(name, &r) && r.origin == RhythmOrigin::Workspace => r,
        _ => {
            return refuse_text(
                function,
                ERR_STORAGE_CORRUPT,
                unit_text::rhythm_unreadable(act, name),
            );
        }
    };
    let Some(decl) = rhythm_decl(job) else {
        return refuse_text(
            function,
            ERR_STORAGE_CORRUPT,
            unit_text::declaration_unreadable(act),
        );
    };
    let actions = vec![Action::Set(b"status".to_vec(), b"out_of_use".to_vec())];
    let caller = job.caller.line();
    let w = RecordWrite {
        module: b"rhythm",
        record_name: name,
        decl: &decl,
        ref_fields: &[],
        old: Some(bytes),
        removal: None,
        proposal: Proposal::Fields {
            actions: &actions,
            refs: Vec::new(),
        },
        how: None,
        why: None,
        part: None,
        caller: caller.as_deref(),
        unit: None,
        scope: None,
        now: job.now.as_slice(),
        today: job.today.as_slice(),
        condition: VersionCondition::Version(old_rec.version),
    };
    match write_record(data, function, &w) {
        Ok(p) => Decision::Planned(Plan {
            writes: p.actions,
            upkeep: None,
            hooks: Vec::new(),
        }),
        Err(d) => d,
    }
}

/// Answer `ctx rhythm remove` after its landing.
pub fn answer_rhythm_remove(
    job: &RecordJob,
    _data: &Data,
    plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let name = job.operand(0)?;
    let out = if plan_puts_record(plan, name) {
        unit_text::rhythm_remove_answer(name)
    } else {
        unit_text::rhythm_remove_unchanged(name)
    };
    Some(record_answer(Function::RecordRhythmRemove, out, Vec::new()))
}
