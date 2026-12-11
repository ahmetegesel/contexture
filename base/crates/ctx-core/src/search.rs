//! ctx unit search: the record entities of the active units, one unit, or every unit, in the
//! shared search syntax, its rows merged in the board's unit order. The scope is the active
//! listing's answer; the fan-out is one question per unit put to the unit module, answered by the
//! loop and read here as flattened result lines; the answer is today's search rows, and a child's
//! failure travels as the failure answer the app prints. Nothing here reads a file, the clock, the
//! environment, or a stream, and nothing starts a program.

use crate::contract::{Answer, Bytes, Data, Decision, Function, Lacked, Landing, Plan, SearchLine};
use crate::job::{ListForm, Search};

/// Whether the fan-out gate names a type the record does not hold: its rows are none.
fn unknown_type(job: &Search) -> bool {
    job.fanout
        && !matches!(
            job.etype.as_slice(),
            b"" | b"all" | b"session" | b"task" | b"entry" | b"finding" | b"lane" | b"lane_entry"
        )
}

/// The units the search covers, with their statuses, in the order today's rows merged them: the
/// active listing sorted by unit, narrowed to one unit or widened to every unit, then filtered to
/// the ACTIVE ones by default.
fn scope(job: &Search, data: &Data) -> Result<Vec<(Bytes, Bytes)>, Decision> {
    let form = if job.unit.is_empty() {
        ListForm::Active
    } else {
        ListForm::One(job.unit.clone())
    };
    let mut units = crate::units::active_units(form, data, Function::SessionActive)?;
    units.sort();
    let mut scope: Vec<(Bytes, Bytes)> = Vec::new();
    if !job.unit.is_empty() {
        match units.iter().find(|(u, _)| u == &job.unit) {
            Some((_, s)) => scope.push((job.unit.clone(), s.clone())),
            None => scope.push((job.unit.clone(), Vec::new())),
        }
    } else if job.all {
        scope = units;
    } else {
        scope = units.into_iter().filter(|(_, s)| s == b"ACTIVE").collect();
    }
    if unknown_type(job) {
        scope.clear();
    }
    Ok(scope)
}

/// ctx unit search's decision: the scope's reads, then one module search per unit in that order,
/// stopping at the first child failure (its answer carries the failure), and no write.
pub fn decide_search(job: &Search, data: &Data) -> Decision {
    let scope = match scope(job, data) {
        Ok(s) => s,
        Err(d) => return d,
    };
    for (unit, _) in &scope {
        match data.owner_search(unit) {
            None => {
                return Decision::Lacked(Lacked::OwnerSearch {
                    owner: b"unit".to_vec(),
                    unit: unit.clone(),
                    mode: job.mode.clone(),
                    query: job.query.clone(),
                });
            }
            Some(Err(_)) => return Decision::Planned(Plan::read()),
            Some(Ok(_)) => {}
        }
    }
    Decision::Planned(Plan::read())
}

/// ctx unit search's answer: the merged rows, or the first fan-out child's failure as values.
pub fn answer_search(job: &Search, data: &Data, _plan: &Plan, landing: &Landing) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let scope = scope(job, data).ok()?;
    let mut found: Vec<(Bytes, Bytes, Vec<SearchLine>)> = Vec::new();
    for (unit, status) in &scope {
        match data.owner_search(unit)? {
            Err(f) => {
                return Some(Answer::Searched {
                    wire: None,
                    failure: Some(f.clone()),
                })
            }
            Ok(lines) => found.push((unit.clone(), status.clone(), lines.clone())),
        }
    }
    Some(Answer::Searched {
        wire: Some(crate::wire::search_wire(job, &found)),
        failure: None,
    })
}
