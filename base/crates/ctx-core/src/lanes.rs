//! The lane read the get verb's address serves: lane.get decided from the storage's listing and
//! answered in the record's data protocol bytes. The decision asks the unit's prefix, then the
//! state and the named lane's artifacts in the listing's order, each as today's single get; it
//! refuses a unit the storage lacks and a lane none of whose artifacts is present. Nothing here
//! reads a file, the clock, the environment, or a stream, and nothing starts a program.

use crate::contract::{
    ident_valid, Answer, Bytes, Data, Decision, Function, GroupAnswer, Key, Lacked, Landing,
    ListAnswer, Plan, ReadCall, Refusal, RefusalKind, Unit, ERR_ENTITY_NOT_FOUND,
    ERR_INVALID_ARGUMENT,
};
use crate::job::LaneGet;
use crate::model::{anchor_json, doc_json, laneentry_json, Art, BlockKind, Kind};
use crate::text::{jstr, jstr_opt, q_join};

/// The lane request's checks, at today's order: the unit and lane presence the dispatch read, the
/// lane's shape and the artifact's word the record checked, then the unit's shape the fetch read.
fn checked(job: &LaneGet) -> Result<Unit, Decision> {
    let function = Function::LaneGet;
    if job.unit.is_empty() {
        return Err(Decision::refused(Refusal::new(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MissingUnit,
        )));
    }
    if job.lane.is_empty() {
        return Err(Decision::refused(Refusal::new(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MissingLane,
        )));
    }
    if !ident_valid(&job.lane) {
        return Err(Decision::refused(Refusal::new(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MalformedLane {
                lane: job.lane.clone(),
            },
        )));
    }
    if !matches!(job.art.as_slice(), b"recipe" | b"report" | b"journal") {
        return Err(Decision::refused(Refusal::new(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::LaneGetTakes {
                artifact: job.art.clone(),
            },
        )));
    }
    Unit::new(&job.unit).map_err(|_| {
        Decision::refused(Refusal::new(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MalformedUnit {
                unit: job.unit.clone(),
            },
        ))
    })
}

/// The key one part of the fetched lane stands under.
fn key(unit: &[u8], rel: &[u8]) -> Key {
    Key::new(q_join(&[unit, b"/", rel]))
}

/// The unit prefix's listing: the one prefix ask today's lane fetch made.
fn listing(data: &Data, prefix: &Key, function: Function) -> Result<Vec<Bytes>, Decision> {
    match data.prefix(prefix) {
        None => Err(Decision::Lacked(Lacked::Prefix {
            prefix: prefix.clone(),
        })),
        Some(ListAnswer::Failed(f)) => Err(Decision::refused(Refusal::unreadable(
            function,
            ReadCall::List,
            f.clone(),
        ))),
        Some(ListAnswer::Keys(keys)) => Ok(keys.clone()),
    }
}

/// One key as today's single get: its value, absent, or the storage's failed read refused, never
/// read as absent.
fn one(
    data: &Data,
    key: Key,
    block: Option<BlockKind>,
    function: Function,
) -> Result<Option<Art>, Decision> {
    match data.group(std::slice::from_ref(&key)) {
        None => Err(Decision::Lacked(Lacked::Group { keys: vec![key] })),
        Some(GroupAnswer::Failed(f)) => Err(Decision::refused(Refusal::unreadable(
            function,
            ReadCall::Get,
            f.clone(),
        ))),
        Some(GroupAnswer::Keys(vals)) => Ok(vals
            .first()
            .and_then(|v| v.as_deref())
            .map(|v| Art::value(true, v, block))),
    }
}

/// The one part of a lane artifact's relative key, when the key names the lane's recipe, journal,
/// or report.
fn lane_part<'a>(rel: &'a [u8], lane: &[u8]) -> Option<&'a [u8]> {
    let rest = rel.strip_prefix(b"lanes/")?;
    let slash = rest.iter().position(|&c| c == b'/')?;
    let (name, art) = (&rest[..slash], &rest[slash + 1..]);
    if name != lane || !ident_valid(name) {
        return None;
    }
    match art {
        b"recipe" | b"report" | b"journal" => Some(art),
        _ => None,
    }
}

/// The parts the fetched round holds: the state and the named lane's artifacts.
struct Read {
    state: Option<Art>,
    lane: Vec<(Bytes, Art)>,
}

/// The fetched round, called from the top after each lack is answered.
fn gather(job: &LaneGet, data: &Data, unit: &Unit) -> Result<Read, Decision> {
    let function = Function::LaneGet;
    let prefix = Key::unit_prefix(unit);
    let keys = listing(data, &prefix, function)?;
    let mut found: Vec<(Bytes, Key)> = Vec::new();
    for k in keys {
        let Some(rel) = k.strip_prefix(prefix.as_bytes()) else {
            continue;
        };
        if rel == b"state" {
            found.push((b"state".to_vec(), key(unit.as_bytes(), rel)));
        } else if let Some(art) = lane_part(rel, &job.lane) {
            found.push((art.to_vec(), key(unit.as_bytes(), rel)));
        }
    }
    let mut read = Read {
        state: None,
        lane: Vec::new(),
    };
    for (part, k) in found {
        if part == b"state" {
            read.state = one(data, k, None, function)?;
        } else {
            let block = if part.as_slice() == b"journal" {
                Some(BlockKind::LaneJournal)
            } else {
                None
            };
            if let Some(a) = one(data, k, block, function)? {
                read.lane.push((part, a));
            }
        }
    }
    Ok(read)
}

/// lane.get's decision: a read job's plan after the fetched round, refusing a unit the storage
/// lacks and a lane no artifact of which the unit holds.
pub fn decide_lane_get(job: &LaneGet, data: &Data) -> Decision {
    let unit = match checked(job) {
        Ok(u) => u,
        Err(d) => return d,
    };
    let function = Function::LaneGet;
    let read = match gather(job, data, &unit) {
        Ok(r) => r,
        Err(d) => return d,
    };
    if read.state.is_none() {
        return Decision::refused(Refusal::new(
            function,
            ERR_ENTITY_NOT_FOUND,
            RefusalKind::UnitNotFound {
                unit: unit.as_bytes().to_vec(),
            },
        ));
    }
    if read.lane.is_empty() {
        return Decision::refused(Refusal::new(
            function,
            ERR_ENTITY_NOT_FOUND,
            RefusalKind::LaneNotFound {
                lane: job.lane.clone(),
                unit: unit.as_bytes().to_vec(),
            },
        ));
    }
    Decision::Planned(Plan::read())
}

/// lane.get's answer: the artifact's wire, its journal with its entries, its recipe or report with
/// its content.
pub fn answer_lane_get(
    job: &LaneGet,
    data: &Data,
    _plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let unit = Unit::new(&job.unit).ok()?;
    let read = gather(job, data, &unit).ok()?;
    let art = read
        .lane
        .iter()
        .find(|(part, _)| part == &job.art)
        .map(|(_, a)| a)
        .cloned()
        .unwrap_or_else(Art::absent);
    let wire = if job.art.as_slice() == b"journal" {
        let mut items = vec![b'['];
        for (i, it) in art.items.iter().enumerate() {
            if i > 0 {
                items.push(b',');
            }
            if it.kind() == Kind::Anchor {
                items.extend_from_slice(&anchor_json(&art, i));
            } else {
                items.extend_from_slice(&laneentry_json(&art, i, &job.lane));
            }
        }
        items.push(b']');
        q_join(&[
            b"{\"unit\":",
            &jstr(&job.unit),
            b",\"lane\":",
            &jstr(&job.lane),
            b",\"artifact\":\"journal\",\"preamble\":",
            &jstr_opt(art.preamble.as_deref()),
            b",\"items\":",
            &items,
            b"}",
        ])
    } else {
        q_join(&[
            b"{\"unit\":",
            &jstr(&job.unit),
            b",\"lane\":",
            &jstr(&job.lane),
            b",\"artifact\":",
            &jstr(&job.art),
            b",\"content\":",
            &doc_json(&art),
            b"}",
        ])
    };
    Some(Answer::LaneGet { wire })
}
