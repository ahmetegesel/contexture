//! The board and the audit: the unit's two whole-record reads. Each decision fetches the state,
//! the backlog, and the journal, asks the smaller groups a failed one falls back to, refuses a
//! unit the storage lacks and a unit whose journal is absent, and plans no write; each answer is
//! the record's data protocol bytes, and the audit's answer says whether the record was clean so
//! the app chooses the exit code. Nothing here reads a file, the clock, the environment, or a
//! stream, and nothing starts a program.

use crate::contract::{
    Answer, Data, Decision, Function, Landing, Part, Plan, Refusal, RefusalKind, Unit,
    ERR_ENTITY_NOT_FOUND,
};
use crate::job::{Audit, Board};
use crate::model::board_json;
use crate::tasks::{fetch, known, present_unit, unit_of, Arts};

/// The unit and its parts, fetched as today's board and audit read them: the group first, the
/// smaller asks a failed group falls back to, unit-not-found when the state is absent, and the
/// journal's absence refused before either read answers.
fn fetched(raw: &[u8], function: Function, data: &Data) -> Result<(Unit, Arts), Decision> {
    present_unit(raw, function)?;
    let unit = unit_of(raw, function)?;
    let arts = fetch(data, &unit, &[Part::backlog(), Part::journal()], function)?;
    known(&arts.state, &unit, function)?;
    if !arts.journal.present {
        return Err(Decision::refused(Refusal::new(
            function,
            ERR_ENTITY_NOT_FOUND,
            RefusalKind::JournalMissing {
                unit: unit.as_bytes().to_vec(),
            },
        )));
    }
    Ok((unit, arts))
}

/// session.board's decision: a read job's plan, no write and no turn, after the fetch's lacks.
pub fn decide_board(job: &Board, data: &Data) -> Decision {
    match fetched(&job.unit, Function::SessionBoard, data) {
        Ok(_) => Decision::Planned(Plan::read()),
        Err(d) => d,
    }
}

/// session.board's answer: the board's data protocol bytes over the fetched parts.
pub fn answer_board(job: &Board, data: &Data, _plan: &Plan, landing: &Landing) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let (unit, arts) = fetched(&job.unit, Function::SessionBoard, data).ok()?;
    let wire = board_json(unit.as_bytes(), &arts.backlog, &arts.journal, true);
    Some(Answer::Boarded { unit, wire })
}

/// session.audit's decision: a read job's plan after the fetch's lacks.
pub fn decide_audit(job: &Audit, data: &Data) -> Decision {
    match fetched(&job.unit, Function::SessionAudit, data) {
        Ok(_) => Decision::Planned(Plan::read()),
        Err(d) => d,
    }
}

/// session.audit's answer: the audit's data protocol bytes and whether the record was clean.
pub fn answer_audit(job: &Audit, data: &Data, _plan: &Plan, landing: &Landing) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let (unit, arts) = fetched(&job.unit, Function::SessionAudit, data).ok()?;
    let verdict = crate::audit::audit(unit.as_bytes(), &arts.backlog, &arts.journal);
    Some(Answer::Audited {
        unit,
        wire: verdict.wire,
        clean: verdict.clean,
    })
}
