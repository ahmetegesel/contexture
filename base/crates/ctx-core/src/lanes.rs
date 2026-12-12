//! The lane read the get verb's address serves: lane.get decided from the storage's listing and
//! answered in the record's data protocol bytes. The decision asks the unit's prefix, then the
//! state and the named lane's artifacts in the listing's order, each as today's single get; it
//! refuses a unit the storage lacks and a lane none of whose artifacts is present. Nothing here
//! reads a file, the clock, the environment, or a stream, and nothing starts a program.

use crate::contract::{
    ident_valid, Answer, Bytes, Data, Decision, Field, Function, GroupAnswer, Key, Lacked, Landing,
    ListAnswer, Plan, ReadCall, Refusal, RefusalKind, Unit, Write, ERR_ENTITY_EXISTS,
    ERR_ENTITY_NOT_FOUND, ERR_INVALID_ARGUMENT, ERR_INVALID_TRANSITION, ERR_UNIT_CLOSED,
};
use crate::job::{LaneCreate, LaneGet, LaneRecord, LaneSource, LaneWriteReport, Refs};
use crate::model::{
    anchor_json, doc_json, is_date, item_text, laneentry_json, Art, BlockKind, Item, Kind, State,
};
use crate::tasks::{
    address_lack, addresses_seen, append_item, gen_slug, need, oneline, refs_check, refs_read,
};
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

// ---------------------------------------------------------------- the two writes

/// The lane and unit checks today's record dispatch made: the unit present and shaped, the lane
/// present and shaped. The app checks the same shapes first under its own label; a data door's
/// call meets these.
fn lane_checked(unit_raw: &[u8], lane: &[u8], function: Function) -> Result<Unit, Decision> {
    if unit_raw.is_empty() {
        return Err(Decision::refused(Refusal::new(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MissingUnit,
        )));
    }
    let unit = Unit::new(unit_raw).map_err(|_| {
        Decision::refused(Refusal::new(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MalformedUnit {
                unit: unit_raw.to_vec(),
            },
        ))
    })?;
    if lane.is_empty() {
        return Err(Decision::refused(Refusal::new(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MissingLane,
        )));
    }
    if !ident_valid(lane) {
        return Err(Decision::refused(Refusal::new(
            function,
            ERR_INVALID_ARGUMENT,
            RefusalKind::MalformedLane {
                lane: lane.to_vec(),
            },
        )));
    }
    Ok(unit)
}

/// The one lane artifact's relative key: `lanes/<lane>/<recipe|journal|report>`, its lane and its
/// artifact word.
fn lane_rel(rel: &[u8]) -> Option<(&[u8], &[u8])> {
    let rest = rel.strip_prefix(b"lanes/")?;
    let slash = rest.iter().position(|&c| c == b'/')?;
    let (name, art) = (&rest[..slash], &rest[slash + 1..]);
    if !ident_valid(name) {
        return None;
    }
    match art {
        b"recipe" | b"journal" | b"report" => Some((name, art)),
        _ => None,
    }
}

/// The keys a lane create or record read: the state and, all lanes' artifacts or the named lane's,
/// found through today's one prefix listing.
struct LaneRead {
    state: Option<Art>,
    parts: Vec<(Bytes, Art)>,
    names: Vec<Bytes>,
}

/// The fetched round: today's listing of the unit's prefix, then today's single get per found key in
/// the listing's order. A failed listing or get is the storage's refusal, never an absent key.
fn gather_lanes(
    data: &Data,
    unit: &Unit,
    lane: Option<&[u8]>,
    all: bool,
    function: Function,
) -> Result<LaneRead, Decision> {
    let prefix = Key::unit_prefix(unit);
    let keys = listing(data, &prefix, function)?;
    let mut found: Vec<(Bytes, Key)> = Vec::new();
    let mut names: Vec<Bytes> = Vec::new();
    for k in keys {
        let Some(rel) = k.strip_prefix(prefix.as_bytes()) else {
            continue;
        };
        if rel == b"state" {
            found.push((b"state".to_vec(), key(unit.as_bytes(), rel)));
            continue;
        }
        let Some((name, art)) = lane_rel(rel) else {
            continue;
        };
        if !names.iter().any(|n| n.as_slice() == name) {
            names.push(name.to_vec());
        }
        if all || lane == Some(name) {
            found.push((art.to_vec(), key(unit.as_bytes(), rel)));
        }
    }
    let mut read = LaneRead {
        state: None,
        parts: Vec::new(),
        names,
    };
    for (part, k) in found {
        if part.as_slice() == b"state" {
            read.state = one(data, k, None, function)?;
        } else {
            let block = if part.as_slice() == b"journal" {
                Some(BlockKind::LaneJournal)
            } else {
                None
            };
            if let Some(a) = one(data, k, block, function)? {
                read.parts.push((part, a));
            }
        }
    }
    Ok(read)
}

/// The unit absent or CLOSED checks every lane write makes, today's two lines.
fn lane_unit_open(read: &LaneRead, unit: &Unit, function: Function) -> Result<(), Decision> {
    let Some(state) = &read.state else {
        return Err(Decision::refused(Refusal::new(
            function,
            ERR_ENTITY_NOT_FOUND,
            RefusalKind::UnitNotFound {
                unit: unit.as_bytes().to_vec(),
            },
        )));
    };
    if State::from_art(state).status == b"CLOSED" {
        return Err(Decision::refused(Refusal::new(
            function,
            ERR_UNIT_CLOSED,
            RefusalKind::UnitClosed {
                unit: unit.as_bytes().to_vec(),
            },
        )));
    }
    Ok(())
}

/// The recipe's key: `lanes/<lane>/recipe` under the unit.
fn recipe_key(unit: &Unit, lane: &[u8]) -> Key {
    Key::new(q_join(&[unit.as_bytes(), b"/lanes/", lane, b"/recipe"]))
}

/// The lane journal's key: `lanes/<lane>/journal` under the unit.
fn journal_key(unit: &Unit, lane: &[u8]) -> Key {
    Key::new(q_join(&[unit.as_bytes(), b"/lanes/", lane, b"/journal"]))
}

/// The report's key: `lanes/<lane>/report` under the unit.
fn report_key(unit: &Unit, lane: &[u8]) -> Key {
    Key::new(q_join(&[unit.as_bytes(), b"/lanes/", lane, b"/report"]))
}

/// The REFS block items of a recipe a door handed in: the first token of each indented line under a
/// column-0 REFS head, shape-checked as today's record checked them.
fn recipe_refs_check(function: Function, doc: &[u8]) -> Result<(), Decision> {
    let mut refs: Vec<Bytes> = Vec::new();
    let mut in_refs = false;
    for line in doc.split(|&c| c == b'\n') {
        let starts = line.first().is_some_and(|&c| c != b' ' && c != b'\t');
        if starts {
            in_refs = line.starts_with(b"REFS")
                && line
                    .iter()
                    .skip(4)
                    .all(|&c| c == b' ' || c == b'\t' || c == b':');
            continue;
        }
        if in_refs && line.first().is_some_and(|&c| c == b' ' || c == b'\t') {
            let w = line.trim_ascii_start();
            let end = w
                .iter()
                .position(|&c| c == b' ' || c == b'\t')
                .unwrap_or(w.len());
            if end > 0 {
                refs.push(w[..end].to_vec());
            }
        }
    }
    refs_check(function, &refs)
}

/// The addresses a brief asks about: its refs, then its tasks, then its decisions, the app's order.
fn brief_refs(brief: &crate::job::LaneBrief) -> Vec<Bytes> {
    let mut all = brief.refs.clone();
    all.extend(brief.tasks.iter().cloned());
    all.extend(brief.decisions.iter().cloned());
    all
}

/// lane.create's decision: the brief's rhythm checked before any storage read, every reference
/// asked of its owner through the loop, then the unit's listing, its open state, the lane's
/// existence or its unstarted journal for replace, and the plan of the recipe and the empty
/// journal (the recipe alone for replace).
pub fn decide_lane_create(job: &LaneCreate, data: &Data) -> Decision {
    let function = Function::LaneCreate;
    let unit = match lane_checked(&job.unit, &job.lane, function) {
        Ok(u) => u,
        Err(d) => return d,
    };
    if let LaneSource::Brief(brief) = &job.source {
        if !brief.rhythm.is_empty() {
            if let Err(d) = crate::entries::gate_of(function, &brief.rhythm, data) {
                return d;
            }
        }
        let all = brief_refs(brief);
        if let Some(d) = address_lack(data, &all) {
            return d;
        }
        if let Err(d) = addresses_seen(data, function, &all) {
            return d;
        }
    }
    let read = match gather_lanes(data, &unit, Some(&job.lane), !job.replace, function) {
        Ok(r) => r,
        Err(d) => return d,
    };
    if let Err(d) = lane_unit_open(&read, &unit, function) {
        return d;
    }
    if let LaneSource::Stored(doc) = &job.source {
        if let Err(d) = recipe_refs_check(function, doc) {
            return d;
        }
    }
    let held = read
        .names
        .iter()
        .any(|n| n.as_slice() == job.lane.as_slice());
    if job.replace {
        if !held {
            return Decision::refused(Refusal::new(
                function,
                ERR_ENTITY_NOT_FOUND,
                RefusalKind::LaneNotFound {
                    lane: job.lane.clone(),
                    unit: unit.as_bytes().to_vec(),
                },
            ));
        }
        let journal = read
            .parts
            .iter()
            .find(|(part, _)| part.as_slice() == b"journal")
            .map(|(_, a)| a);
        let started = journal.is_some_and(|j| {
            !j.items.is_empty() || j.preamble.as_ref().is_some_and(|p| !p.is_empty())
        });
        if started {
            return Decision::refused(Refusal::new(
                function,
                ERR_INVALID_TRANSITION,
                RefusalKind::LaneStarted {
                    lane: job.lane.clone(),
                },
            ));
        }
    } else if held {
        return Decision::refused(Refusal::new(
            function,
            ERR_ENTITY_EXISTS,
            RefusalKind::LaneExists {
                lane: job.lane.clone(),
                unit: unit.as_bytes().to_vec(),
            },
        ));
    }
    let recipe = match &job.source {
        LaneSource::Brief(brief) => crate::entry_text::lane_recipe(brief, &job.unit, &job.lane),
        LaneSource::Stored(doc) => doc.clone(),
    };
    let mut writes = vec![Write::Put {
        key: recipe_key(&unit, &job.lane),
        value: recipe,
    }];
    if !job.replace {
        writes.push(Write::Put {
            key: journal_key(&unit, &job.lane),
            value: Vec::new(),
        });
    }
    Decision::Planned(Plan::write(writes))
}

/// lane.create's answer: the unit and the lane, the record's data protocol.
pub fn answer_lane_create(job: &LaneCreate, plan: &Plan, landing: &Landing) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let unit = Unit::new(&job.unit).ok()?;
    plan.put(&recipe_key(&unit, &job.lane))?;
    Some(Answer::LaneCreated {
        unit,
        lane: job.lane.clone(),
    })
}

/// lane.record's decision: the references asked through the loop, the unit's listing and open
/// state, the lane present, the given slug's rule and held occurrence, the fields, the refs' shape,
/// the date and second when the slug is generated, and the plan of the appended lane journal.
pub fn decide_lane_record(job: &LaneRecord, data: &Data) -> Decision {
    let function = Function::LaneRecord;
    let unit = match lane_checked(&job.unit, &job.lane, function) {
        Ok(u) => u,
        Err(d) => return d,
    };
    let peek = job
        .refs
        .as_ref()
        .map(crate::tasks::refs_peek)
        .unwrap_or_default();
    if let Some(d) = address_lack(data, &peek) {
        return d;
    }
    if let Err(d) = addresses_seen(data, function, &peek) {
        return d;
    }
    let read = match gather_lanes(data, &unit, Some(&job.lane), false, function) {
        Ok(r) => r,
        Err(d) => return d,
    };
    if let Err(d) = lane_unit_open(&read, &unit, function) {
        return d;
    }
    if !read
        .names
        .iter()
        .any(|n| n.as_slice() == job.lane.as_slice())
    {
        return Decision::refused(Refusal::new(
            function,
            ERR_ENTITY_NOT_FOUND,
            RefusalKind::LaneNotFound {
                lane: job.lane.clone(),
                unit: unit.as_bytes().to_vec(),
            },
        ));
    }
    let mut journal = read
        .parts
        .iter()
        .find(|(part, _)| part.as_slice() == b"journal")
        .map(|(_, a)| a.clone())
        .unwrap_or_else(Art::absent);
    let given = match &job.slug {
        None => None,
        Some(s) => {
            if let Err(d) = oneline(function, Field::Slug, s) {
                return d;
            }
            if !ident_valid(s) {
                return Decision::refused(Refusal::new(
                    function,
                    ERR_INVALID_ARGUMENT,
                    RefusalKind::MalformedLaneSlug { slug: s.clone() },
                ));
            }
            if journal.held(s).is_some() {
                return Decision::refused(Refusal::new(
                    function,
                    ERR_ENTITY_EXISTS,
                    RefusalKind::LaneEntryExists {
                        lane: job.lane.clone(),
                        slug: s.clone(),
                        unit: unit.as_bytes().to_vec(),
                    },
                ));
            }
            Some(s.clone())
        }
    };
    let what = match need(function, b"what", job.what.as_ref()) {
        Ok(v) => v.to_vec(),
        Err(d) => return d,
    };
    if let Err(d) = oneline(function, Field::What, &what) {
        return d;
    }
    if let Some(t) = &job.thread {
        if let Err(d) = oneline(function, Field::Thread, t) {
            return d;
        }
    }
    let refs = match &job.refs {
        None => Vec::new(),
        Some(Refs::Handed(v)) => v.clone(),
        Some(Refs::Listed(l)) => match refs_read(function, b"refs", &Refs::Listed(l.clone())) {
            Ok(v) => v,
            Err(d) => return d,
        },
    };
    for r in &refs {
        if let Err(d) = oneline(function, Field::RefsElement, r) {
            return d;
        }
    }
    if let Err(d) = refs_check(function, &refs) {
        return d;
    }
    let slug = match given {
        Some(s) => s,
        None => {
            let date = match need(function, b"date", job.date.as_ref()) {
                Ok(v) => v.to_vec(),
                Err(d) => return d,
            };
            let epoch = match need(function, b"epoch", job.epoch.as_ref()) {
                Ok(v) => v.to_vec(),
                Err(d) => return d,
            };
            if !is_date(&date) {
                return Decision::refused(Refusal::new(
                    function,
                    ERR_INVALID_ARGUMENT,
                    RefusalKind::DateMalformed,
                ));
            }
            if epoch.is_empty() || !epoch.iter().all(u8::is_ascii_digit) {
                return Decision::refused(Refusal::new(
                    function,
                    ERR_INVALID_ARGUMENT,
                    RefusalKind::EpochMalformed,
                ));
            }
            gen_slug(&journal, &q_join(&[&date, b"-event-", &epoch]))
        }
    };
    let it = Item {
        kind: Some(Kind::Entry),
        slug: Some(slug),
        what: Some(what),
        thread: job.thread.clone(),
        refs,
        ..Default::default()
    };
    append_item(
        &mut journal,
        BlockKind::LaneJournal,
        &item_text(&it, None),
        false,
    );
    Decision::Planned(Plan::write(vec![Write::Put {
        key: journal_key(&unit, &job.lane),
        value: journal.bytes(),
    }]))
}

/// lane.record's answer: the appended entry as the record's data protocol prints it, its lane
/// carried beside it.
pub fn answer_lane_record(
    job: &LaneRecord,
    _data: &Data,
    plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let unit = Unit::new(&job.unit).ok()?;
    let journal = Art::value(
        true,
        plan.put(&journal_key(&unit, &job.lane))?,
        Some(BlockKind::LaneJournal),
    );
    let at = journal.items.len().checked_sub(1)?;
    Some(Answer::LaneRecorded {
        unit,
        lane: job.lane.clone(),
        entry: laneentry_json(&journal, at, &job.lane),
    })
}

/// lane.write_report's decision: the unit's listing and open state, the lane present, and the plan
/// of the report body whole. The body arrives already normalized and validated by the caller.
pub fn decide_lane_write_report(job: &LaneWriteReport, data: &Data) -> Decision {
    let function = Function::LaneWriteReport;
    let unit = match lane_checked(&job.unit, &job.lane, function) {
        Ok(u) => u,
        Err(d) => return d,
    };
    let read = match gather_lanes(data, &unit, None, true, function) {
        Ok(r) => r,
        Err(d) => return d,
    };
    if let Err(d) = lane_unit_open(&read, &unit, function) {
        return d;
    }
    if !read
        .names
        .iter()
        .any(|n| n.as_slice() == job.lane.as_slice())
    {
        return Decision::refused(Refusal::new(
            function,
            ERR_ENTITY_NOT_FOUND,
            RefusalKind::LaneNotFound {
                lane: job.lane.clone(),
                unit: unit.as_bytes().to_vec(),
            },
        ));
    }
    Decision::Planned(Plan::write(vec![Write::Put {
        key: report_key(&unit, &job.lane),
        value: job.body.clone(),
    }]))
}

/// lane.write_report's answer: the unit, the lane, and the stored report's byte count as digits.
pub fn answer_lane_write_report(
    job: &LaneWriteReport,
    plan: &Plan,
    landing: &Landing,
) -> Option<Answer> {
    if !landing.landed() {
        return None;
    }
    let unit = Unit::new(&job.unit).ok()?;
    let body = plan.put(&report_key(&unit, &job.lane))?;
    Some(Answer::LaneReported {
        unit,
        lane: job.lane.clone(),
        bytes: body.len().to_string().into_bytes(),
    })
}
