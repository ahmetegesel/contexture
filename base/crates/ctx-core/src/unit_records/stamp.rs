//! The unit rhythm stamp's check and next-gate line. The stamp flag `--rhythm="<name> <N> <GATE>"`
//! is parsed here and checked against the rhythm copy in effect: the core asks the rhythm source
//! through the data's `rhythm_in_force` seam, the steps the answer names, and refuses an unknown
//! name or a step or gate the rhythm lacks. The pinned stored-form parse and emit live in
//! `unit_records` mod.rs (`parse_stamp`, `emit_stamp`).

use crate::contract::{
    Data, Decision, Function, Lacked, Refusal, RhythmInForce, RhythmStep, ERR_ENTITY_NOT_FOUND,
    ERR_INVALID_ARGUMENT,
};
use crate::job::RecordJob;
use crate::record_write::plan::RecordPlan;
use crate::store_text::Action;
use crate::unit_records::{emit_stamp, plan_fields, refuse_text, PlanBase, RhythmStamp};

/// One stamp flag resolved against the rhythm in effect: the stamp to store and the next-gate
/// line its act prints after its answer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedStamp {
    pub stamp: RhythmStamp,
    pub gate_line: Vec<u8>,
}

/// Parse the stamp flag's value `<name> <N> <GATE>`: three space-separated fields, the step a
/// positive decimal integer, the name and gate non-empty. `None` for any other shape.
pub fn parse_stamp_flag(raw: &[u8]) -> Option<RhythmStamp> {
    let parts: Vec<&[u8]> = raw.split(|&c| c == b' ').collect();
    if parts.len() != 3 {
        return None;
    }
    let (name, step_raw, gate) = (parts[0], parts[1], parts[2]);
    if name.is_empty() || gate.is_empty() || step_raw.is_empty() {
        return None;
    }
    let step_text = std::str::from_utf8(step_raw).ok()?;
    let step = step_text.parse::<u64>().ok()?;
    if step == 0 {
        return None;
    }
    Some(RhythmStamp {
        name: name.to_vec(),
        step,
        gate: gate.to_vec(),
    })
}

/// Check one parsed stamp against the steps of the rhythm copy in effect and compose its
/// next-gate line: the step after N, or the last-step line when N is the rhythm's last step.
///
/// # Errors
///
/// Returns `Ok(Ok(next_line))` when the stamp matches, `Ok(Err(text))` naming the refusal text
/// for a step or gate the rhythm lacks.
pub fn check_stamp_against(
    stamp: &RhythmStamp,
    steps: &[RhythmStep],
    act: &[u8],
) -> Result<Vec<u8>, crate::wire::unit_text::RefusalText> {
    let step_text = stamp.step.to_string().into_bytes();
    let matched = steps
        .iter()
        .find(|s| s.step == stamp.step && s.gate == stamp.gate);
    if matched.is_none() {
        return Err(crate::wire::unit_text::stamp_no_step(
            act,
            &stamp.name,
            &step_text,
            &stamp.gate,
        ));
    }
    let next = steps.iter().find(|s| s.step == stamp.step + 1);
    let line = match next {
        Some(n) => crate::wire::unit_text::gate_next_line(n.step, &n.gate, &n.outcome),
        None => crate::wire::unit_text::gate_last_line(stamp.step, &stamp.gate, &stamp.name),
    };
    Ok(line)
}

/// Resolve the job's optional `--rhythm` flag against the rhythm copy in effect: `Ok(None)` when
/// the act carries no stamp, `Ok(Some(resolved))` when the stamp matches, and a refusal or lack
/// otherwise.
///
/// # Errors
///
/// Returns the lack of the rhythm-in-force answer, the unknown-name refusal, the unknown-step
/// refusal, or the malformed-flag refusal.
pub fn resolve_stamp(
    job: &RecordJob,
    data: &Data,
    function: Function,
    act: &[u8],
) -> Result<Option<ResolvedStamp>, Decision> {
    let Some(raw) = job.flag(b"rhythm") else {
        return Ok(None);
    };
    let Some(stamp) = parse_stamp_flag(raw) else {
        return Err(refuse_text(
            function,
            ERR_INVALID_ARGUMENT,
            crate::wire::unit_text::stamp_malformed(act, raw),
        ));
    };
    let Some(answer) = data.rhythm_in_force(Some(&stamp.name)) else {
        return Err(Decision::Lacked(Lacked::RhythmInForce {
            name: Some(stamp.name.clone()),
        }));
    };
    match answer {
        Err(f) => Err(Decision::refused(Refusal::unreadable(
            function,
            f.call,
            f.failed.clone(),
        ))),
        Ok(RhythmInForce::Steps { steps, .. }) => match check_stamp_against(&stamp, steps, act) {
            Ok(gate_line) => Ok(Some(ResolvedStamp { stamp, gate_line })),
            Err(t) => Err(refuse_text(function, ERR_INVALID_ARGUMENT, t)),
        },
        Ok(RhythmInForce::Missing | RhythmInForce::Absent | RhythmInForce::Present) => {
            Err(refuse_text(
                function,
                ERR_ENTITY_NOT_FOUND,
                crate::wire::unit_text::stamp_no_rhythm(act, &stamp.name),
            ))
        }
    }
}

/// The rhythm_stamp block action storing one stamp on the unit record.
pub fn stamp_action(stamp: &RhythmStamp) -> Action {
    Action::Block(b"rhythm_stamp".to_vec(), emit_stamp(stamp))
}

/// Plan the unit record update that stores only the new stamp: the unit's trace keeps the earlier
/// stamp and history keeps earlier stamps.
///
/// # Errors
///
/// Returns the shared plan's refusal or lack.
pub fn stamp_unit_plan(
    data: &Data,
    base: &PlanBase<'_>,
    old_refs: Vec<Vec<u8>>,
    stamp: &RhythmStamp,
) -> Result<RecordPlan, Decision> {
    let actions = vec![stamp_action(stamp)];
    plan_fields(data, base, &actions, old_refs, None, None, None)
}
