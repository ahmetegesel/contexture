//! Family four: the rhythm module's two writing commands, `ctx rhythm write` and
//! `ctx rhythm remove`, over the pure rhythm record grammar and the shared record write plan.
//! The rhythm module's records live in its own namespace and are tied to no unit; the decisions
//! ask the data only for the standing workspace record and answer from the plan's landed writes
//! and the data the decision already fetched.

use crate::contract::{
    Answer, Data, Decision, Fetched, Function, Key, Landing, Plan, Write, ERR_ENTITY_NOT_FOUND,
    ERR_INVALID_ARGUMENT, ERR_STORAGE_CORRUPT,
};
use crate::job::RecordJob;
use crate::record_write::plan::{Proposal, RecordWrite, VersionCondition};
use crate::rhythm_records::{
    key_matches, name_ok, parse_rhythm_record, parse_rhythm_text, RhythmOrigin, RhythmRecord,
    RhythmStanding, RhythmStandingLine, RhythmStepDef, RhythmTextError,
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

fn write_actions(draft: &crate::rhythm_records::RhythmDraft, old_exists: bool) -> Vec<Action> {
    let mut actions = vec![
        Action::Set(b"name".to_vec(), draft.name.clone()),
        Action::Set(b"use_when".to_vec(), draft.use_when.clone()),
        Action::Set(b"activation".to_vec(), draft.activation.as_bytes().to_vec()),
        Action::Block(b"steps".to_vec(), steps_block(&draft.steps)),
        Action::Set(b"origin".to_vec(), b"workspace".to_vec()),
        Action::Set(b"standing".to_vec(), b"in_use".to_vec()),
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
        Some(Fetched::Value(bytes)) => parse_rhythm_record(bytes).ok(),
        _ => None,
    }
}

fn plan_puts_record(plan: &Plan, name: &[u8]) -> bool {
    plan.writes
        .iter()
        .any(|w| matches!(w, Write::PutIf { key, .. } if key.as_bytes() == name))
}

/// Decide `ctx rhythm write`: the whole workspace copy on standard input in the show layout,
/// made or replaced (or brought back from out of use) with its trace, never an extension's or
/// the builtin's copy.
///
/// # Errors
///
/// Returns the refusal for a malformed name, text that is no rhythm, a header naming another
/// name, or a malformed standing workspace record, or the shared plan's refusal or lack.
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
        Err(RhythmTextError::NoRhythm(_)) => {
            return refuse_text(
                function,
                ERR_INVALID_ARGUMENT,
                unit_text::rhythm_write_no_rhythm(name),
            );
        }
    };
    let old = match need_value(data, name) {
        Ok(v) => v,
        Err(d) => return d,
    };
    let old_rec = match &old {
        Some(bytes) => match parse_rhythm_record(bytes) {
            Ok(r) if key_matches(name, &r) && r.origin == RhythmOrigin::Workspace => Some(r),
            _ => {
                return refuse_text(
                    function,
                    ERR_STORAGE_CORRUPT,
                    unit_text::rhythm_unreadable(act, name),
                );
            }
        },
        None => None,
    };
    let Some(decl) = rhythm_decl(job) else {
        return refuse_text(
            function,
            ERR_STORAGE_CORRUPT,
            unit_text::rhythm_unreadable(act, name),
        );
    };
    let actions = write_actions(&draft, old.is_some());
    let condition = match &old_rec {
        Some(r) => VersionCondition::Version(r.version),
        None => VersionCondition::Absent,
    };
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
        caller: None,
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
            wrote && r.standing == RhythmStanding::OutOfUse,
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
    let old = match need_value(data, name) {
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
    let old_rec = match parse_rhythm_record(bytes) {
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
            unit_text::rhythm_unreadable(act, name),
        );
    };
    let actions = vec![Action::Set(b"standing".to_vec(), b"out_of_use".to_vec())];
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
        caller: None,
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
