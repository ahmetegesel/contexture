//! ctx unit search: the record entities of the active units, one unit, or every unit, in the
//! shared search syntax, its rows merged in the board's unit order. The scope is the active
//! listing's answer as before; the scope's documents are read in one group from the namespace
//! listing the scope asked for and matched here by the one exact line rule; the answer is today's
//! search rows. Nothing here reads a file, the clock, the environment, or a stream, and nothing
//! starts a program.

use crate::contract::{
    ident_valid, Answer, Bytes, Data, Decision, Function, GroupAnswer, Key, Lacked, Landing,
    ListAnswer, Plan, ReadCall, Refusal, RefusalKind, SearchLine, ERR_CAPABILITY_UNSUPPORTED,
    ERR_ENTITY_NOT_FOUND, ERR_INVALID_ARGUMENT,
};
use crate::job::{ListForm, Search};
use crate::owner_query::{artifacts, load_arts, scan};
use crate::text::escape;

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

/// The namespace listing: the listing the scope already asked for the active forms, or the one
/// empty-prefix listing a named unit asks for.
fn namespace_listing(data: &Data) -> Result<&[Bytes], Decision> {
    let prefix = Key::new(Vec::new());
    match data.prefix(&prefix) {
        None => Err(Decision::Lacked(Lacked::Prefix { prefix })),
        Some(ListAnswer::Failed(f)) => Err(Decision::refused(Refusal::unreadable(
            Function::SearchQuery,
            ReadCall::List,
            f.clone(),
        ))),
        Some(ListAnswer::Keys(keys)) => Ok(keys.as_slice()),
    }
}

/// Each scope unit's listed artifacts in the listing's order, preserving scope order across units.
fn found_for(scope: &[(Bytes, Bytes)], listing: &[Bytes]) -> Vec<Vec<(Bytes, Key)>> {
    scope
        .iter()
        .map(|(unit, _)| artifacts(unit, listing))
        .collect()
}

/// The first scope unit whose listing holds no state key, in scope order.
fn missing_state(scope: &[(Bytes, Bytes)], found: &[Vec<(Bytes, Key)>]) -> Option<Bytes> {
    scope
        .iter()
        .zip(found)
        .find(|(_, parts)| !parts.iter().any(|(part, _)| part == b"state"))
        .map(|((unit, _), _)| unit.clone())
}

/// Every artifact key of every scope unit, in scope order and each unit's listing order.
fn document_keys(found: &[Vec<(Bytes, Key)>]) -> Vec<Key> {
    let mut keys = Vec::new();
    for parts in found {
        for (_, key) in parts {
            keys.push(key.clone());
        }
    }
    keys
}

fn search_refusal(kind: RefusalKind) -> Decision {
    Decision::refused(Refusal::new(
        Function::SearchQuery,
        ERR_INVALID_ARGUMENT,
        kind,
    ))
}

/// ctx unit search's decision: the scope, its namespace listing, the state of every scope unit,
/// one batched document read of every artifact key in order, the blank-query check after the
/// reads, and no write.
pub fn decide_search(job: &Search, data: &Data) -> Decision {
    if job.mode != b"exact" {
        return Decision::refused(Refusal::new(
            Function::SearchQuery,
            ERR_CAPABILITY_UNSUPPORTED,
            RefusalKind::SearchModeUnsupported {
                mode: job.mode.clone(),
            },
        ));
    }
    if !job.unit.is_empty() && !ident_valid(&job.unit) {
        return search_refusal(RefusalKind::MalformedUnit {
            unit: job.unit.clone(),
        });
    }
    let scope = match scope(job, data) {
        Ok(s) => s,
        Err(d) => return d,
    };
    let listing = match namespace_listing(data) {
        Ok(k) => k,
        Err(d) => return d,
    };
    let found = found_for(&scope, listing);
    if let Some(unit) = missing_state(&scope, &found) {
        return Decision::refused(Refusal::new(
            Function::SearchQuery,
            ERR_ENTITY_NOT_FOUND,
            RefusalKind::UnitNotFound { unit },
        ));
    }
    let keys = document_keys(&found);
    if !keys.is_empty() {
        match data.group(&keys) {
            None => return Decision::Lacked(Lacked::Group { keys }),
            Some(GroupAnswer::Failed(f)) => {
                return Decision::refused(Refusal::unreadable(
                    Function::SearchQuery,
                    ReadCall::Get,
                    f.clone(),
                ))
            }
            Some(GroupAnswer::Keys(_)) => {}
        }
    }
    if job
        .query
        .iter()
        .all(|&c| matches!(c, b' ' | b'\t' | b'\r' | b'\n'))
    {
        return search_refusal(RefusalKind::SearchQueryEmpty);
    }
    Decision::Planned(Plan::read())
}

/// ctx unit search's answer: for every scope unit its artifacts' matching rows as the flattened
/// fields the module search once answered, merged by the search wire.
pub fn answer_search(job: &Search, data: &Data, _plan: &Plan, landing: &Landing) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let scope = scope(job, data).ok()?;
    let prefix = Key::new(Vec::new());
    let keys = match data.prefix(&prefix)? {
        ListAnswer::Keys(keys) => keys,
        ListAnswer::Failed(_) => return None,
    };
    let found = found_for(&scope, keys);
    if missing_state(&scope, &found).is_some() {
        return None;
    }
    let mut units: Vec<(Bytes, Bytes, Vec<SearchLine>)> = Vec::new();
    for ((unit, status), parts) in scope.iter().zip(&found) {
        let arts = load_arts(parts, data)?;
        let (_, rows) = scan(unit, &job.query, b"all", 0, parts, &arts);
        let mut lines: Vec<SearchLine> = Vec::new();
        for (i, (typ, id, section, snippet)) in rows.into_iter().enumerate() {
            let index = i + 1;
            let fields: [(&[u8], &[u8]); 4] = [
                (b"entity_type", &typ),
                (b"entity_id", &id),
                (b"section", &section),
                (b"snippet", &snippet),
            ];
            for (field, value) in fields {
                lines.push(SearchLine {
                    index,
                    field: field.to_vec(),
                    value: escape(value),
                });
            }
        }
        units.push((unit.clone(), status.clone(), lines));
    }
    Some(Answer::Searched {
        wire: Some(crate::wire::search_wire(job, &units)),
        failure: None,
    })
}
